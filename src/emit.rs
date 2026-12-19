use std::fmt::Write;

use crate::graph::Graph;

/// Defines `__mobun_require`, which loads bundled modules once and on first use.
const RUNTIME: &str = include_str!("runtime/loader.lua");

pub fn emit(graph: &Graph) -> String {
    let mut out = String::from(RUNTIME);
    for (name, module) in &graph.modules {
        let source = module.source.trim_end_matches('\n');
        writeln!(
            out,
            "__mobun_modules[{}] = function(...)\nlocal require = __mobun_require\n{source}\nend",
            lua_string(name)
        )
        .expect("writing to a String does not fail");
    }
    writeln!(
        out,
        "return __mobun_modules[{}](...)",
        lua_string(&graph.entry)
    )
    .expect("writing to a String does not fail");
    out
}

/// Quotes `text` as a Lua string literal that every Lua version reads the same.
fn lua_string(text: &str) -> String {
    let mut quoted = String::from("\"");
    for byte in text.bytes() {
        match byte {
            b'"' | b'\\' => {
                quoted.push('\\');
                quoted.push(char::from(byte));
            }
            b' '..=b'~' => quoted.push(char::from(byte)),
            _ => write!(quoted, "\\{byte:03}").expect("writing to a String does not fail"),
        }
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_lua_strings() {
        assert_eq!(lua_string("a.b"), r#""a.b""#);
        assert_eq!(lua_string("q\"\\"), r#""q\"\\""#);
        assert_eq!(lua_string("é\n"), r#""\195\169\010""#);
    }
}
