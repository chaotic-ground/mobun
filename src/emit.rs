use std::fmt::Write;

use crate::{graph::Graph, target::Target, transpile};

/// Loads each bundled module once, on first use, and hands each module a `require`
/// that resolves names to the versions that module's package depends on.
const RUNTIME: &str = r#"local __mobun_modules = {}
local __mobun_loaded = {}
local __mobun_loading = {}
local __mobun_host_require = require
local function __mobun_load(key, name)
  local loaded = __mobun_loaded[key]
  if loaded ~= nil then
    return loaded
  end
  if __mobun_loading[key] then
    error("loop or previous error loading module '" .. name .. "'", 3)
  end
  __mobun_loading[key] = true
  local result = __mobun_modules[key](name)
  __mobun_loading[key] = nil
  if result == nil then
    result = true
  end
  __mobun_loaded[key] = result
  return result
end
local function __mobun_requirer(keys)
  return function(name)
    local key = keys[name]
    if key == nil then
      return __mobun_host_require(name)
    end
    return __mobun_load(key, name)
  end
end
"#;

pub fn emit(graph: &Graph, target: Option<&Target>) -> String {
    let mut out = String::from(RUNTIME);
    if let Some(target) = target {
        out.push_str(&transpile::helper_definitions(&graph.helpers, target));
    }
    for (key, module) in &graph.modules {
        let keys: Vec<String> = module
            .requires
            .iter()
            .map(|(name, key)| format!("[{}] = {}", lua_string(name), lua_string(key)))
            .collect();
        let keys = if keys.is_empty() {
            "{}".to_owned()
        } else {
            format!("{{ {} }}", keys.join(", "))
        };
        let source = module.source.trim_end_matches('\n');
        writeln!(
            out,
            "__mobun_modules[{}] = function(...)\nlocal require = __mobun_requirer({})\n{source}\nend",
            lua_string(key),
            keys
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
