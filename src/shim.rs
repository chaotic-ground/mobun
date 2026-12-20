//! Shims for functions that Lua 5.2 and 5.3 removed, so code written for an older Lua runs
//! on a newer runtime.

use std::{
    collections::{BTreeSet, HashSet},
    mem,
};

use full_moon::{
    ast::{
        Assignment, Ast, Block, Expression, FunctionBody, FunctionCall, FunctionDeclaration,
        GenericFor, Index, LocalAssignment, LocalFunction, NumericFor, Parameter, Prefix, Suffix,
        Var, VarExpression,
    },
    node::Node,
    tokenizer::{Token, TokenReference, TokenType},
    visitors::{Visitor, VisitorMut},
};

use crate::target::{Library, Removed, Target};

/// A definition the bundle carries in place of a function the target lacks.
/// Each shim keeps the runtime's own function when it has one, as some builds do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shim {
    Unpack,
    Loadstring,
    /// `setfenv` and `getfenv`, defined together. Sorted before [`Shim::Module`], which uses it.
    Fenv,
    Module,
    PackageSeeall,
    PackageLoaders,
    TableGetn,
    TableMaxn,
    TableForeach,
    TableForeachi,
    MathMod,
    StringGfind,
    Gcinfo,
    MathPow,
    MathLdexp,
    MathFrexp,
    MathCosh,
    MathSinh,
    MathTanh,
    MathAtan2,
    MathLog10,
    Bit32,
}

impl Shim {
    fn definition(self) -> &'static str {
        match self {
            Shim::Unpack => include_str!("runtime/shim/unpack.lua"),
            Shim::Loadstring => include_str!("runtime/shim/loadstring.lua"),
            Shim::Fenv => include_str!("runtime/shim/fenv.lua"),
            Shim::Module => include_str!("runtime/shim/module.lua"),
            Shim::PackageSeeall => include_str!("runtime/shim/package_seeall.lua"),
            Shim::PackageLoaders => include_str!("runtime/shim/package_loaders.lua"),
            Shim::TableGetn => include_str!("runtime/shim/table_getn.lua"),
            Shim::TableMaxn => include_str!("runtime/shim/table_maxn.lua"),
            Shim::TableForeach => include_str!("runtime/shim/table_foreach.lua"),
            Shim::TableForeachi => include_str!("runtime/shim/table_foreachi.lua"),
            Shim::MathMod => include_str!("runtime/shim/math_mod.lua"),
            Shim::StringGfind => include_str!("runtime/shim/string_gfind.lua"),
            Shim::Gcinfo => include_str!("runtime/shim/gcinfo.lua"),
            Shim::MathPow => include_str!("runtime/shim/math_pow.lua"),
            Shim::MathLdexp => include_str!("runtime/shim/math_ldexp.lua"),
            Shim::MathFrexp => include_str!("runtime/shim/math_frexp.lua"),
            Shim::MathCosh => include_str!("runtime/shim/math_cosh.lua"),
            Shim::MathSinh => include_str!("runtime/shim/math_sinh.lua"),
            Shim::MathTanh => include_str!("runtime/shim/math_tanh.lua"),
            Shim::MathAtan2 => include_str!("runtime/shim/math_atan2.lua"),
            Shim::MathLog10 => include_str!("runtime/shim/math_log10.lua"),
            Shim::Bit32 => include_str!("runtime/shim/bit32.lua"),
        }
    }
}

/// Lua that defines `shims` and the shims they use, in dependency order.
pub fn definitions(shims: impl IntoIterator<Item = Shim>) -> String {
    let mut all: BTreeSet<Shim> = shims.into_iter().collect();
    if all.contains(&Shim::Module) {
        all.insert(Shim::Fenv);
    }
    all.into_iter().map(Shim::definition).collect()
}

/// A removed global, or a removed field of a standard library when `library` is set.
struct Removal {
    library: Option<&'static str>,
    name: &'static str,
    local: &'static str,
    shim: Shim,
    removed: Removed,
}

const fn global(name: &'static str, local: &'static str, shim: Shim, removed: Removed) -> Removal {
    Removal {
        library: None,
        name,
        local,
        shim,
        removed,
    }
}

const fn field(
    library: &'static str,
    name: &'static str,
    local: &'static str,
    shim: Shim,
    removed: Removed,
) -> Removal {
    Removal {
        library: Some(library),
        name,
        local,
        shim,
        removed,
    }
}

const REMOVALS: &[Removal] = &[
    global("unpack", "__mobun_unpack", Shim::Unpack, Removed::Lua51),
    global(
        "loadstring",
        "__mobun_loadstring",
        Shim::Loadstring,
        Removed::Lua51,
    ),
    global("setfenv", "__mobun_setfenv", Shim::Fenv, Removed::Lua51),
    global("getfenv", "__mobun_getfenv", Shim::Fenv, Removed::Lua51),
    global("module", "__mobun_module", Shim::Module, Removed::Lua51),
    global("gcinfo", "__mobun_gcinfo", Shim::Gcinfo, Removed::Lua51),
    global("bit32", "__mobun_bit32", Shim::Bit32, Removed::Lua52),
    field(
        "package",
        "seeall",
        "__mobun_package_seeall",
        Shim::PackageSeeall,
        Removed::Lua51,
    ),
    field(
        "package",
        "loaders",
        "__mobun_package_loaders",
        Shim::PackageLoaders,
        Removed::Lua51,
    ),
    field(
        "table",
        "getn",
        "__mobun_table_getn",
        Shim::TableGetn,
        Removed::Lua51,
    ),
    field(
        "table",
        "maxn",
        "__mobun_table_maxn",
        Shim::TableMaxn,
        Removed::Lua51,
    ),
    field(
        "table",
        "foreach",
        "__mobun_table_foreach",
        Shim::TableForeach,
        Removed::Lua51,
    ),
    field(
        "table",
        "foreachi",
        "__mobun_table_foreachi",
        Shim::TableForeachi,
        Removed::Lua51,
    ),
    field(
        "math",
        "mod",
        "__mobun_math_mod",
        Shim::MathMod,
        Removed::Lua50,
    ),
    field(
        "string",
        "gfind",
        "__mobun_string_gfind",
        Shim::StringGfind,
        Removed::Lua50,
    ),
    field(
        "math",
        "pow",
        "__mobun_math_pow",
        Shim::MathPow,
        Removed::Lua52,
    ),
    field(
        "math",
        "ldexp",
        "__mobun_math_ldexp",
        Shim::MathLdexp,
        Removed::Lua52,
    ),
    field(
        "math",
        "frexp",
        "__mobun_math_frexp",
        Shim::MathFrexp,
        Removed::Lua52,
    ),
    field(
        "math",
        "cosh",
        "__mobun_math_cosh",
        Shim::MathCosh,
        Removed::Lua52,
    ),
    field(
        "math",
        "sinh",
        "__mobun_math_sinh",
        Shim::MathSinh,
        Removed::Lua52,
    ),
    field(
        "math",
        "tanh",
        "__mobun_math_tanh",
        Shim::MathTanh,
        Removed::Lua52,
    ),
    field(
        "math",
        "atan2",
        "__mobun_math_atan2",
        Shim::MathAtan2,
        Removed::Lua52,
    ),
    field(
        "math",
        "log10",
        "__mobun_math_log10",
        Shim::MathLog10,
        Removed::Lua52,
    ),
];

/// Globals that no shim can bring back.
const UNSUPPORTED: &[(&str, Removed)] = &[("newproxy", Removed::Lua51)];

/// Whether `target` lacks a function; a target that has `bit32` keeps it whatever it removed.
fn lacks(target: &Target, removal: &Removal) -> bool {
    target.lacks(removal.removed) && !(removal.shim == Shim::Bit32 && target.has(Library::Bit32))
}

/// Points references in `ast` to functions `target` lacks at shims, unless a local or the module's
/// own assignment covers them. Returns the new tree, its shims, and what no shim covers.
pub fn apply(ast: Ast, target: &Target) -> (Ast, BTreeSet<Shim>, Vec<String>) {
    let mut assigned = AssignedNames::default();
    assigned.visit_ast(&ast);
    let mut shimmer = Shimmer {
        target: target.clone(),
        assigned: assigned.names,
        scopes: Vec::new(),
        pending: Vec::new(),
        saved: Vec::new(),
        shims: BTreeSet::new(),
        errors: Vec::new(),
    };
    let ast = shimmer.visit_ast(ast);
    (ast, shimmer.shims, shimmer.errors)
}

fn name_of(token: &TokenReference) -> String {
    token.token().to_string()
}

/// `table.getn` for `table` followed by `.getn`.
fn dotted(prefix: &Prefix, suffix: Option<&Suffix>) -> Option<(String, String)> {
    let (Prefix::Name(library), Some(Suffix::Index(Index::Dot { name, .. }))) = (prefix, suffix)
    else {
        return None;
    };
    Some((name_of(library), name_of(name)))
}

/// Names the module assigns as globals, such as `unpack` or `table.getn`.
#[derive(Default)]
struct AssignedNames {
    names: HashSet<String>,
}

impl Visitor for AssignedNames {
    fn visit_assignment(&mut self, assignment: &Assignment) {
        for var in assignment.variables() {
            match var {
                Var::Name(name) => {
                    self.names.insert(name_of(name));
                }
                Var::Expression(expression) => {
                    let mut suffixes = expression.suffixes();
                    if let (Some(dotted), None) = (
                        dotted(expression.prefix(), suffixes.next()),
                        suffixes.next(),
                    ) {
                        self.names.insert(format!("{}.{}", dotted.0, dotted.1));
                    }
                }
                _ => {}
            }
        }
    }

    fn visit_function_declaration(&mut self, declaration: &FunctionDeclaration) {
        let name = declaration.name();
        if name.method_name().is_none() && name.names().len() <= 2 {
            let parts: Vec<String> = name.names().iter().map(name_of).collect();
            self.names.insert(parts.join("."));
        }
    }
}

struct Shimmer {
    target: Target,
    assigned: HashSet<String>,
    /// The locals in scope, innermost block last.
    scopes: Vec<Vec<String>>,
    /// Locals that the next block declares, such as parameters and loop variables.
    pending: Vec<String>,
    /// `pending` of enclosing loops while a function body inside their header is visited.
    saved: Vec<Vec<String>>,
    shims: BTreeSet<Shim>,
    errors: Vec<String>,
}

impl Shimmer {
    fn is_global(&self, name: &str) -> bool {
        !self.scopes.iter().flatten().any(|local| local == name)
    }

    fn declare(&mut self, names: impl IntoIterator<Item = String>) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.extend(names);
        }
    }

    /// The shim for global `name`, or for `name.field` when `field` is given.
    fn removal(&mut self, name: &TokenReference, field: Option<&str>) -> Option<&'static str> {
        let name = name_of(name);
        if !self.is_global(&name) {
            return None;
        }
        let removal = REMOVALS.iter().find(|removal| match field {
            None => removal.library.is_none() && removal.name == name,
            Some(field) => removal.library == Some(name.as_str()) && removal.name == field,
        })?;
        let path = field.map_or_else(|| name.clone(), |field| format!("{name}.{field}"));
        if !lacks(&self.target, removal) || self.assigned.contains(&path) {
            return None;
        }
        self.shims.insert(removal.shim);
        Some(removal.local)
    }

    fn check_unsupported(&mut self, token: &TokenReference) {
        let name = name_of(token);
        let unsupported = UNSUPPORTED
            .iter()
            .any(|(global, removed)| *global == name && self.target.lacks(*removed));
        if unsupported && self.is_global(&name) && !self.assigned.contains(&name) {
            let line = token
                .start_position()
                .map_or(0, full_moon::tokenizer::Position::line);
            self.errors.push(format!(
                "line {line}: {name} is not supported on {}",
                self.target
            ));
        }
    }

    /// The prefix and suffixes with a removed function replaced by its shim.
    fn rewrite(&mut self, prefix: &Prefix, suffixes: &[Suffix]) -> Option<(Prefix, Vec<Suffix>)> {
        let Prefix::Name(name) = prefix else {
            return None;
        };
        self.check_unsupported(name);
        if let Some(local) = self.removal(name, None) {
            return Some((Prefix::Name(renamed(name, name, local)), suffixes.to_vec()));
        }
        let (_, field) = dotted(prefix, suffixes.first())?;
        let local = self.removal(name, Some(&field))?;
        let Some(Suffix::Index(Index::Dot { name: last, .. })) = suffixes.first() else {
            unreachable!("dotted matched a dot index");
        };
        Some((
            Prefix::Name(renamed(name, last, local)),
            suffixes[1..].to_vec(),
        ))
    }
}

/// An identifier `local` with the leading trivia of `first` and the trailing trivia of `last`.
fn renamed(first: &TokenReference, last: &TokenReference, local: &str) -> TokenReference {
    TokenReference::new(
        first.leading_trivia().cloned().collect(),
        Token::new(TokenType::Identifier {
            identifier: local.into(),
        }),
        last.trailing_trivia().cloned().collect(),
    )
}

impl VisitorMut for Shimmer {
    fn visit_block(&mut self, block: Block) -> Block {
        self.scopes.push(mem::take(&mut self.pending));
        block
    }

    fn visit_block_end(&mut self, block: Block) -> Block {
        self.scopes.pop();
        block
    }

    fn visit_function_body(&mut self, body: FunctionBody) -> FunctionBody {
        let parameters = body
            .parameters()
            .iter()
            .filter_map(|parameter| match parameter {
                Parameter::Name(name) => Some(name_of(name)),
                _ => None,
            })
            .collect();
        self.saved.push(mem::replace(&mut self.pending, parameters));
        body
    }

    fn visit_function_body_end(&mut self, body: FunctionBody) -> FunctionBody {
        self.pending = self.saved.pop().unwrap_or_default();
        body
    }

    fn visit_local_function(&mut self, function: LocalFunction) -> LocalFunction {
        self.declare([name_of(function.name())]);
        function
    }

    fn visit_local_assignment_end(&mut self, assignment: LocalAssignment) -> LocalAssignment {
        self.declare(assignment.names().iter().map(name_of));
        assignment
    }

    fn visit_numeric_for(&mut self, for_loop: NumericFor) -> NumericFor {
        self.pending = vec![name_of(for_loop.index_variable())];
        for_loop
    }

    fn visit_generic_for(&mut self, for_loop: GenericFor) -> GenericFor {
        self.pending = for_loop.names().iter().map(name_of).collect();
        for_loop
    }

    fn visit_function_call_end(&mut self, call: FunctionCall) -> FunctionCall {
        let suffixes: Vec<Suffix> = call.suffixes().cloned().collect();
        match self.rewrite(call.prefix(), &suffixes) {
            Some((prefix, suffixes)) => call.with_prefix(prefix).with_suffixes(suffixes),
            None => call,
        }
    }

    fn visit_var_expression_end(&mut self, expression: VarExpression) -> VarExpression {
        let suffixes: Vec<Suffix> = expression.suffixes().cloned().collect();
        match self.rewrite(expression.prefix(), &suffixes) {
            Some((prefix, suffixes)) => expression.with_prefix(prefix).with_suffixes(suffixes),
            None => expression,
        }
    }

    fn visit_expression_end(&mut self, expression: Expression) -> Expression {
        match expression {
            Expression::Var(Var::Name(name)) => {
                self.check_unsupported(&name);
                match self.removal(&name, None) {
                    Some(local) => Expression::Var(Var::Name(renamed(&name, &name, local))),
                    None => Expression::Var(Var::Name(name)),
                }
            }
            // `table.getn` on its own, now a bare shim name.
            Expression::Var(Var::Expression(expression))
                if expression.suffixes().next().is_none() =>
            {
                match expression.prefix() {
                    Prefix::Name(name) => Expression::Var(Var::Name(name.clone())),
                    _ => Expression::Var(Var::Expression(expression)),
                }
            }
            expression => expression,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shimmed(source: &str, target: &str) -> (String, Vec<Shim>) {
        let target: Target = target.parse().unwrap();
        let (ast, shims, errors) = apply(full_moon::parse(source).unwrap(), &target);
        assert_eq!(errors, Vec::<String>::new());
        (ast.to_string(), shims.into_iter().collect())
    }

    #[test]
    fn points_removed_functions_at_shims() {
        assert_eq!(
            shimmed("local a, b = unpack(t)\nprint(table.getn(t), math.pow(2, 3))", "lua5.3"),
            (
                "local a, b = __mobun_unpack(t)\nprint(__mobun_table_getn(t), __mobun_math_pow(2, 3))"
                    .to_owned(),
                vec![Shim::Unpack, Shim::TableGetn, Shim::MathPow]
            )
        );
        assert_eq!(
            shimmed("local f = loadstring\nlocal g = table.maxn", "lua5.2"),
            (
                "local f = __mobun_loadstring\nlocal g = __mobun_table_maxn".to_owned(),
                vec![Shim::Loadstring, Shim::TableMaxn]
            )
        );
    }

    #[test]
    fn keeps_functions_the_target_has() {
        let source = "local a = unpack(t)\nlocal b = math.pow(2, 3)\nlocal c = bit32.band(1, 3)";
        assert_eq!(shimmed(source, "lua5.1"), (source.to_owned(), vec![]));
        assert_eq!(shimmed(source, "luajit2.1"), (source.to_owned(), vec![]));
        assert_eq!(
            shimmed(source, "lua5.2").0,
            "local a = __mobun_unpack(t)\nlocal b = math.pow(2, 3)\nlocal c = bit32.band(1, 3)"
        );
    }

    #[test]
    fn leaves_locals_and_assigned_globals_alone() {
        let source = "local unpack = unpack or table.unpack\nprint(unpack(t))\n\
                      local function f(table) return table.getn(table) end\n\
                      for _, math in ipairs(t) do math.pow() end\n\
                      function loadstring(s) end\nloadstring('x')";
        assert_eq!(
            shimmed(source, "lua5.4"),
            (
                source.replacen("unpack or", "__mobun_unpack or", 1),
                vec![Shim::Unpack]
            )
        );
    }

    #[test]
    fn reports_what_no_shim_covers() {
        let target: Target = "lua5.2".parse().unwrap();
        let (_, _, errors) = apply(
            full_moon::parse("local p = newproxy(true)").unwrap(),
            &target,
        );
        assert_eq!(errors, ["line 1: newproxy is not supported on lua5.2"]);
    }

    #[test]
    fn defines_what_a_shim_needs() {
        let lua = definitions([Shim::Module]);
        let fenv = lua.find("local __mobun_setfenv").unwrap();
        assert!(fenv < lua.find("local function __mobun_module").unwrap());
    }
}
