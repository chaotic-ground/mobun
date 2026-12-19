#![expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one runtime feature"
)]

use std::{fmt, str::FromStr};

/// A runtime the bundle has to run on, and what its Lua accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub name: &'static str,
    /// `<const>` and `<close>` (Lua 5.4).
    pub attributes: bool,
    /// `goto` and labels (Lua 5.2, LuaJIT).
    pub goto: bool,
    /// The `\x` and `\z` string escapes (Lua 5.2, LuaJIT).
    pub hex_escapes: bool,
    /// The `\u{...}` string escape (Lua 5.3, LuaJIT 2.1).
    pub unicode_escapes: bool,
}

const LUA54: Target = Target {
    name: "lua5.4",
    attributes: true,
    goto: true,
    hex_escapes: true,
    unicode_escapes: true,
};

const LUA53: Target = Target {
    name: "lua5.3",
    attributes: false,
    ..LUA54
};

const LUA52: Target = Target {
    name: "lua5.2",
    unicode_escapes: false,
    ..LUA53
};

const LUA51: Target = Target {
    name: "lua5.1",
    goto: false,
    hex_escapes: false,
    ..LUA52
};

const LUAJIT20: Target = Target {
    name: "luajit2.0",
    goto: true,
    hex_escapes: true,
    ..LUA51
};

const LUAJIT21: Target = Target {
    name: "luajit2.1",
    unicode_escapes: true,
    ..LUAJIT20
};

/// The built-in targets, oldest first within each family.
pub const TARGETS: [Target; 6] = [LUA51, LUA52, LUA53, LUA54, LUAJIT20, LUAJIT21];

impl FromStr for Target {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        TARGETS
            .into_iter()
            .find(|target| target.name == name)
            .ok_or_else(|| {
                let names: Vec<&str> = TARGETS.iter().map(|target| target.name).collect();
                format!(
                    "unknown target '{name}'; known targets: {}",
                    names.join(", ")
                )
            })
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name)
    }
}
