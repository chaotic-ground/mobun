use std::{collections::BTreeSet, fmt::Write};

use full_moon::{
    ast::{
        Assignment, FunctionCall, FunctionDeclaration, Index, Prefix, Suffix, Var, VarExpression,
    },
    tokenizer::TokenReference,
    visitors::Visitor,
};

use crate::target::{Library, Target};

/// A global name a module reads, and the field it indexes on it with `.`, if any.
pub type Reference = (String, Option<String>);

/// What a polyfill replaces: a global, or a field of a library table.
#[derive(Debug, Clone, Copy)]
enum Slot {
    Global(&'static str),
    Field(&'static str, &'static str),
}

impl Slot {
    /// The local the polyfill's Lua defines for this slot.
    fn local(self) -> String {
        match self {
            Slot::Global(name) => format!("__mobun_{name}"),
            Slot::Field(library, field) => format!("__mobun_{library}_{field}"),
        }
    }

    fn is_referenced(self, references: &BTreeSet<Reference>) -> bool {
        let reference = match self {
            Slot::Global(name) => (name.to_owned(), None),
            Slot::Field(library, field) => (library.to_owned(), Some(field.to_owned())),
        };
        references.contains(&reference)
    }
}

/// Lua code that stands in for a library a target lacks.
struct Polyfill {
    library: Library,
    slots: &'static [Slot],
    lua: &'static str,
}

const POLYFILLS: &[Polyfill] = &[
    Polyfill {
        library: Library::TablePack,
        slots: &[Slot::Field("table", "pack"), Slot::Field("table", "unpack")],
        lua: include_str!("runtime/polyfill/table_pack.lua"),
    },
    Polyfill {
        library: Library::TableMove,
        slots: &[Slot::Field("table", "move")],
        lua: include_str!("runtime/polyfill/table_move.lua"),
    },
    Polyfill {
        library: Library::LoadEnv,
        slots: &[Slot::Global("load")],
        lua: include_str!("runtime/polyfill/load.lua"),
    },
    Polyfill {
        library: Library::XpcallArgs,
        slots: &[Slot::Global("xpcall")],
        lua: include_str!("runtime/polyfill/xpcall.lua"),
    },
    Polyfill {
        library: Library::StringRepSep,
        slots: &[Slot::Field("string", "rep")],
        lua: include_str!("runtime/polyfill/string_rep.lua"),
    },
    Polyfill {
        library: Library::MathLogBase,
        slots: &[Slot::Field("math", "log")],
        lua: include_str!("runtime/polyfill/math_log.lua"),
    },
    Polyfill {
        library: Library::StringPack,
        slots: &[
            Slot::Field("string", "pack"),
            Slot::Field("string", "unpack"),
            Slot::Field("string", "packsize"),
        ],
        lua: include_str!("runtime/polyfill/string_pack.lua"),
    },
    Polyfill {
        library: Library::Integers,
        slots: &[
            Slot::Field("math", "type"),
            Slot::Field("math", "tointeger"),
            Slot::Field("math", "ult"),
            Slot::Field("math", "maxinteger"),
            Slot::Field("math", "mininteger"),
        ],
        lua: include_str!("runtime/polyfill/integers.lua"),
    },
    Polyfill {
        library: Library::Warn,
        slots: &[Slot::Global("warn")],
        lua: include_str!("runtime/polyfill/warn.lua"),
    },
    Polyfill {
        library: Library::CoroutineClose,
        slots: &[Slot::Field("coroutine", "close")],
        lua: include_str!("runtime/polyfill/coroutine_close.lua"),
    },
    Polyfill {
        library: Library::Utf8,
        slots: &[Slot::Global("utf8")],
        lua: include_str!("runtime/polyfill/utf8.lua"),
    },
];

/// The standard library tables a target may freeze.
const LIBRARIES: [&str; 9] = [
    "bit32",
    "coroutine",
    "debug",
    "io",
    "math",
    "os",
    "string",
    "table",
    "utf8",
];

/// Lua that defines the polyfills `target` needs for `references` as locals that shadow globals;
/// a library table becomes a proxy that adds the missing fields and passes the rest through.
/// Where the target freezes libraries, a library in `written` keeps the fields set on it instead.
pub fn definitions(
    references: &BTreeSet<Reference>,
    written: &BTreeSet<String>,
    target: &Target,
) -> String {
    let used: Vec<&Polyfill> = POLYFILLS
        .iter()
        .filter(|polyfill| {
            !target.has(polyfill.library)
                && polyfill
                    .slots
                    .iter()
                    .any(|slot| slot.is_referenced(references))
        })
        .collect();
    let mut out = String::new();
    let mut globals = Vec::new();
    let mut fields: Vec<(&str, Vec<(&str, String)>)> = Vec::new();
    for polyfill in used {
        out.push_str(polyfill.lua);
        for slot in polyfill.slots {
            match *slot {
                Slot::Global(name) => globals.push((name, slot.local())),
                Slot::Field(library, field) => {
                    let entry = (field, slot.local());
                    match fields.iter_mut().find(|(name, _)| *name == library) {
                        Some((_, entries)) => entries.push(entry),
                        None => fields.push((library, vec![entry])),
                    }
                }
            }
        }
    }
    for (name, local) in globals {
        writeln!(out, "local {name} = {local}").expect("writing to a String does not fail");
    }
    if target.frozen_libraries {
        for library in LIBRARIES {
            if written.contains(library) && !fields.iter().any(|(name, _)| *name == library) {
                fields.push((library, Vec::new()));
            }
        }
    }
    for (library, entries) in fields {
        let entries: Vec<String> = entries
            .iter()
            .map(|(field, local)| format!("{field} = {local}"))
            .collect();
        let entries = if entries.is_empty() {
            "{}".to_owned()
        } else {
            format!("{{ {} }}", entries.join(", "))
        };
        let new_index = if target.frozen_libraries && written.contains(library) {
            String::new()
        } else {
            format!(", __newindex = {library}")
        };
        writeln!(
            out,
            "local {library} = setmetatable({entries}, {{ __index = {library}{new_index} }})",
        )
        .expect("writing to a String does not fail");
    }
    out
}

/// Collects the global names a module reads and the fields it takes from them,
/// and the globals it sets fields on. Locals that shadow a global count too.
#[derive(Default)]
pub struct ReferenceCollector {
    pub references: BTreeSet<Reference>,
    pub written: BTreeSet<String>,
}

impl ReferenceCollector {
    fn record<'a>(&mut self, prefix: &Prefix, mut suffixes: impl Iterator<Item = &'a Suffix>) {
        let Prefix::Name(name) = prefix else {
            return;
        };
        let name = name_of(name);
        if let Some(Suffix::Index(Index::Dot { name: field, .. })) = suffixes.next() {
            self.references.insert((name.clone(), Some(name_of(field))));
        }
        self.references.insert((name, None));
    }
}

impl Visitor for ReferenceCollector {
    fn visit_assignment(&mut self, assignment: &Assignment) {
        for var in assignment.variables() {
            if let Var::Expression(var) = var
                && let Prefix::Name(name) = var.prefix()
                && var.suffixes().count() == 1
                && matches!(var.suffixes().next(), Some(Suffix::Index(_)))
            {
                self.written.insert(name_of(name));
            }
        }
    }

    fn visit_function_declaration(&mut self, declaration: &FunctionDeclaration) {
        let name = declaration.name();
        let path = name.names().len() + usize::from(name.method_name().is_some());
        if path == 2
            && let Some(first) = name.names().iter().next()
        {
            self.written.insert(name_of(first));
        }
    }

    fn visit_function_call(&mut self, call: &FunctionCall) {
        self.record(call.prefix(), call.suffixes());
    }

    fn visit_var_expression(&mut self, var: &VarExpression) {
        self.record(var.prefix(), var.suffixes());
    }

    fn visit_var(&mut self, var: &Var) {
        if let Var::Name(name) = var {
            self.references.insert((name_of(name), None));
        }
    }
}

fn name_of(token: &TokenReference) -> String {
    token.token().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn references(source: &str) -> BTreeSet<Reference> {
        let mut collector = ReferenceCollector::default();
        collector.visit_ast(&full_moon::parse(source).unwrap());
        collector.references
    }

    #[test]
    fn collects_globals_and_their_fields() {
        let found = references("local t = table.pack(1)\nprint(load, x.y.z)\nstring.rep('a', 2)");
        for expected in [
            ("table", Some("pack")),
            ("print", None),
            ("load", None),
            ("x", Some("y")),
            ("string", Some("rep")),
        ] {
            let expected = (expected.0.to_owned(), expected.1.map(str::to_owned));
            assert!(found.contains(&expected), "{expected:?} in {found:?}");
        }
        assert!(!found.contains(&("y".to_owned(), None)));
    }

    #[test]
    fn emits_only_what_the_target_lacks_and_the_code_uses() {
        let found = references("return table.pack(1), table.move, load");
        let lua51 = Target::builtin("lua5.1").unwrap();
        let out = definitions(&found, &BTreeSet::new(), &lua51);
        assert!(out.contains("local load = __mobun_load\n"));
        assert!(out.contains(
            "local table = setmetatable({ pack = __mobun_table_pack, unpack = __mobun_table_unpack, \
             move = __mobun_table_move }, { __index = table, __newindex = table })\n"
        ));
        assert!(!out.contains("__mobun_string_rep"));

        let luajit = Target::builtin("luajit2.1").unwrap();
        let out = definitions(&found, &BTreeSet::new(), &luajit);
        assert!(out.contains("__mobun_table_pack"));
        assert!(!out.contains("__mobun_table_move"));
        assert!(!out.contains("__mobun_load"));
        assert_eq!(
            definitions(
                &found,
                &BTreeSet::new(),
                &Target::builtin("lua5.4").unwrap()
            ),
            ""
        );
    }

    #[test]
    fn polyfills_string_pack_where_the_target_lacks_it() {
        let found = references("return string.unpack('i4', s)");
        let out = definitions(
            &found,
            &BTreeSet::new(),
            &Target::builtin("lua5.2").unwrap(),
        );
        assert!(out.contains("unpack = __mobun_string_unpack"));
        assert_eq!(
            definitions(
                &found,
                &BTreeSet::new(),
                &Target::builtin("factorio").unwrap()
            ),
            ""
        );
    }

    #[test]
    fn keeps_fields_set_on_frozen_libraries() {
        let mut collector = ReferenceCollector::default();
        collector.visit_ast(
            &full_moon::parse(
                "function string.split() end\nfunction table:x() end\nmath.tau = 6\nfoo.bar.baz = 1\n\
                 function os.a.b() end\nlocal t = {}\nt.x = 1",
            )
            .unwrap(),
        );
        let expected: BTreeSet<String> = ["string", "table", "math", "t"].map(str::to_owned).into();
        assert_eq!(collector.written, expected);

        let luau = Target::builtin("luau").unwrap();
        let out = definitions(&collector.references, &collector.written, &luau);
        assert!(out.contains("local string = setmetatable({}, { __index = string })\n"));
        assert!(out.contains("local math = setmetatable({}, { __index = math })\n"));
        assert!(!out.contains("local foo"));
        let lua51 = Target::builtin("lua5.1").unwrap();
        assert_eq!(
            definitions(&collector.references, &collector.written, &lua51),
            ""
        );
    }
}
