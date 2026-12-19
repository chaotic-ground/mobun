use std::{fmt, str::FromStr};

/// How a runtime offers bitwise operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bitwise {
    /// The Lua 5.3 operators.
    Operators,
    /// The `bit32` library of Lua 5.2.
    Bit32,
    /// LuaJIT's `bit` library.
    Bit,
    /// Nothing, so the bundle carries a pure Lua implementation.
    None,
}

/// A runtime the bundle has to run on, and what its Lua accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one runtime feature"
)]
pub struct Target {
    pub name: &'static str,
    /// `<const>` and `<close>` (Lua 5.4).
    pub attributes: bool,
    /// The `//` operator (Lua 5.3).
    pub floor_division: bool,
    pub bitwise: Bitwise,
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
    floor_division: true,
    bitwise: Bitwise::Operators,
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
    floor_division: false,
    bitwise: Bitwise::Bit32,
    unicode_escapes: false,
    ..LUA53
};

const LUA51: Target = Target {
    name: "lua5.1",
    bitwise: Bitwise::None,
    goto: false,
    hex_escapes: false,
    ..LUA52
};

const LUAJIT20: Target = Target {
    name: "luajit2.0",
    bitwise: Bitwise::Bit,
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
