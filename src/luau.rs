use std::{collections::BTreeSet, sync::OnceLock};

use full_moon::{
    ast::{
        Expression, GenericFor, LastStmt, Prefix, Var,
        punctuated::{Pair, Punctuated},
    },
    visitors::VisitorMut,
};

/// A source that uses every standard library function kalua shims, so its output
/// lists every shim kalua knows, in the order kalua writes them.
const EVERY_SHIM: &str = "local _ = table.create, table.find, table.freeze, table.isfrozen, \
    table.clone, table.clear, table.move, table.pack, table.unpack, string.split, \
    string.pack, string.packsize, string.unpack, math.round, math.sign, math.clamp, \
    coroutine.isyieldable, typeof, gcinfo, bit32.band, utf8.char\n";

/// Lua a Luau module needs defined before it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shim {
    /// A standard library function, by its place in kalua's output.
    Library(usize),
    /// `__mobun_iterate`, for loops over a table without `pairs` (generalized iteration).
    Iterate,
}

/// The Lua of each shim kalua writes, so the bundle can define each one once
/// instead of once in every module that uses it.
fn shims() -> &'static [String] {
    static SHIMS: OnceLock<Vec<String>> = OnceLock::new();
    SHIMS.get_or_init(|| {
        let Ok(lua) = kalua::transpile(EVERY_SHIM, "shims") else {
            return Vec::new();
        };
        let Ok(ast) = full_moon::parse(&lua) else {
            return Vec::new();
        };
        let mut statements: Vec<String> = ast.nodes().stmts().map(ToString::to_string).collect();
        statements.pop();
        statements
    })
}

/// Rewrites the Luau module `module` as Lua, with its requires flattened to module names.
/// Returns the Lua without the shims it needs, and those shims.
pub fn transpile(source: &str, module: &str) -> Result<(String, BTreeSet<Shim>), kalua::Error> {
    let mut lua = kalua::transpile(source, module)?;
    let mut used = BTreeSet::new();
    // A shim kalua adds after this release stays in the module, which still works.
    while let Some(index) = shims().iter().position(|shim| lua.starts_with(shim)) {
        lua.drain(..shims()[index].len());
        used.insert(Shim::Library(index));
    }
    let ast = full_moon::parse(&lua).map_err(|errors| {
        let messages: Vec<String> = errors.iter().map(ToString::to_string).collect();
        kalua::Error::Transpile(messages.join("\n"))
    })?;
    let mut iteration = Iteration::default();
    let ast = iteration.visit_ast(ast);
    if iteration.used {
        used.insert(Shim::Iterate);
        lua = ast.to_string();
    }
    Ok((lua, used))
}

/// Lua that defines `used` shims, to go before the modules.
pub fn shim_definitions(used: &BTreeSet<Shim>) -> String {
    used.iter()
        .map(|shim| match shim {
            Shim::Library(index) => shims()[*index].as_str(),
            Shim::Iterate => include_str!("runtime/iterate.lua"),
        })
        .collect()
}

/// Luau loops over a table without `pairs` (`for k, v in t do`), which kalua leaves as is.
/// A loop over one value cannot be told apart from a Lua iterator until it runs,
/// so it goes through `__mobun_iterate`, which passes iterators through.
#[derive(Default)]
struct Iteration {
    used: bool,
}

impl VisitorMut for Iteration {
    fn visit_generic_for(&mut self, generic_for: GenericFor) -> GenericFor {
        let mut values = generic_for.expressions().iter();
        let (Some(value), None) = (values.next(), values.next()) else {
            return generic_for;
        };
        if is_lua_iterator(value) {
            return generic_for;
        }
        let text = value.to_string();
        let trimmed = text.trim_end();
        let code = format!(
            "return __mobun_iterate({trimmed}){}",
            &text[trimmed.len()..]
        );
        let ast = full_moon::parse(&code).expect("wrapping an expression in a call keeps it valid");
        let Some(LastStmt::Return(statement)) = ast.nodes().last_stmt() else {
            unreachable!("the wrapped expression is a return statement");
        };
        let Some(wrapped) = statement.returns().iter().next().cloned() else {
            unreachable!("the return statement returns the wrapped expression");
        };
        self.used = true;
        let mut expressions = Punctuated::new();
        expressions.push(Pair::End(wrapped));
        generic_for.with_expressions(expressions)
    }
}

/// `pairs(t)`, `ipairs(t)` or `next`, which loop the same in Lua and Luau.
fn is_lua_iterator(value: &Expression) -> bool {
    match value {
        Expression::Var(Var::Name(name)) => name.token().to_string() == "next",
        Expression::FunctionCall(call) => {
            matches!(call.prefix(), Prefix::Name(name)
                if matches!(name.token().to_string().as_str(), "pairs" | "ipairs"))
                && call.suffixes().count() == 1
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_every_shim() {
        let shims = shims();
        assert_eq!(shims.len(), 22);
        assert!(shims.iter().all(|shim| shim.starts_with("if not ")));
    }

    #[test]
    fn takes_shims_out_of_modules() {
        let (lua, used) =
            transpile("return table.find({ 1 }, 1), math.clamp(5, 1, 3)", "main").unwrap();
        assert_eq!(lua, "return table.find({ 1 }, 1), math.clamp(5, 1, 3)");
        let definitions = shim_definitions(&used);
        assert!(definitions.starts_with("if not table.find then"));
        assert!(definitions.contains("if not math.clamp then"));
    }

    #[test]
    fn wraps_generalized_iteration() {
        let source = "for k in t do end\nfor k in pairs(t) do end\nfor k in f, s do end";
        let (lua, used) = transpile(source, "main").unwrap();
        assert_eq!(
            lua,
            "for k in __mobun_iterate(t) do end\nfor k in pairs(t) do end\nfor k in f, s do end"
        );
        assert!(used.contains(&Shim::Iterate));
    }

    #[test]
    fn flattens_requires() {
        let (lua, _) = transpile(r#"local x = require("./sibling")"#, "a.b").unwrap();
        assert_eq!(lua, "local x = require('a.sibling')");
    }
}
