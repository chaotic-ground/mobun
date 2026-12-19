use std::fmt::Write;

use crate::graph::Graph;

/// Defines `__mobun_require`, which loads bundled modules once and on first use.
const RUNTIME: &str = r#"local __mobun_modules = {}
local __mobun_loaded = {}
local __mobun_loading = {}
local __mobun_host_require = require
local function __mobun_require(name)
  local loaded = __mobun_loaded[name]
  if loaded ~= nil then
    return loaded
  end
  local module = __mobun_modules[name]
  if module == nil then
    return __mobun_host_require(name)
  end
  if __mobun_loading[name] then
    error("loop or previous error loading module '" .. name .. "'", 2)
  end
  __mobun_loading[name] = true
  local result = module(name)
  __mobun_loading[name] = nil
  if result == nil then
    result = true
  end
  __mobun_loaded[name] = result
  return result
end
"#;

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
