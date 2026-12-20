use std::{collections::BTreeSet, fmt, fs, path::Path, str::FromStr};

use serde::Deserialize;

use crate::Error;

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

/// Syntax a runtime accepts beyond Lua 5.1.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one piece of syntax"
)]
pub struct Syntax {
    /// `<const>` and `<close>` (Lua 5.4).
    pub attributes: bool,
    /// The `//` operator (Lua 5.3).
    pub floor_division: bool,
    /// `&`, `|`, `~`, `<<` and `>>` (Lua 5.3, latest LuaJIT).
    pub bitwise_operators: bool,
    /// `goto` and labels (Lua 5.2, LuaJIT).
    pub goto: bool,
    /// The `\x` and `\z` string escapes (Lua 5.2, LuaJIT).
    pub hex_escapes: bool,
    /// The `\u{...}` string escape (Lua 5.3, LuaJIT 2.1).
    pub unicode_escapes: bool,
}

/// A library, or a library behaviour, that Lua 5.1 lacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum Library {
    /// LuaJIT's `bit` library.
    #[serde(rename = "bit")]
    Bit,
    /// The `bit32` library (Lua 5.2).
    #[serde(rename = "bit32")]
    Bit32,
    /// `table.pack` and `table.unpack` (Lua 5.2).
    #[serde(rename = "table.pack")]
    TablePack,
    /// `table.move` (Lua 5.3, LuaJIT 2.1).
    #[serde(rename = "table.move")]
    TableMove,
    /// `load` with an environment argument (Lua 5.2, LuaJIT).
    #[serde(rename = "load.env")]
    LoadEnv,
    /// `xpcall` passing extra arguments (Lua 5.2, LuaJIT).
    #[serde(rename = "xpcall.args")]
    XpcallArgs,
    /// `string.rep` with a separator (Lua 5.2, LuaJIT).
    #[serde(rename = "string.rep.sep")]
    StringRepSep,
    /// `math.log` with a base (Lua 5.2, LuaJIT).
    #[serde(rename = "math.log.base")]
    MathLogBase,
    /// The `utf8` library (Lua 5.3).
    #[serde(rename = "utf8")]
    Utf8,
    /// `string.pack`, `string.unpack` and `string.packsize` (Lua 5.3).
    #[serde(rename = "string.pack")]
    StringPack,
    /// The integer subtype and `math.type`, `math.tointeger`, `math.ult` (Lua 5.3).
    #[serde(rename = "integers")]
    Integers,
    /// `warn` (Lua 5.4).
    #[serde(rename = "warn")]
    Warn,
    /// `coroutine.close` (Lua 5.4).
    #[serde(rename = "coroutine.close")]
    CoroutineClose,
}

/// Functions of Lua 5.1 that a runtime dropped, which the bundle then shims.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum Removed {
    /// `math.mod` and `string.gfind` from Lua 5.0, kept by Lua 5.1's default build only.
    #[serde(rename = "lua5.0")]
    Lua50,
    /// What Lua 5.2 removed, such as `unpack`, `setfenv` and `module`.
    #[serde(rename = "lua5.1")]
    Lua51,
    /// What Lua 5.3 removed, such as `math.pow` and `bit32`.
    #[serde(rename = "lua5.2")]
    Lua52,
}

/// A runtime the bundle has to run on: the syntax it accepts, the libraries it provides,
/// and what the host lets a bundle do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub name: String,
    pub syntax: Syntax,
    pub libraries: BTreeSet<Library>,
    pub removed: BTreeSet<Removed>,
    /// Whether a module the bundle lacks falls back to the host's `require`.
    pub host_require: bool,
    /// Whether the standard library tables are read-only, as in Luau.
    pub frozen_libraries: bool,
}

/// The names of the built-in targets.
pub const TARGETS: [&str; 11] = [
    "lua5.1",
    "lua5.2",
    "lua5.3",
    "lua5.4",
    "luajit2.0",
    "luajit2.1",
    "luajit",
    "neovim",
    "redis",
    "factorio",
    "luau",
];

impl Target {
    fn new(name: &str, syntax: Syntax, libraries: &[Library]) -> Self {
        Self {
            name: name.to_owned(),
            syntax,
            libraries: libraries.iter().copied().collect(),
            removed: BTreeSet::new(),
            host_require: true,
            frozen_libraries: false,
        }
    }

    fn removing(mut self, removed: &[Removed]) -> Self {
        self.removed.extend(removed);
        self
    }

    /// The built-in target called `name`, if there is one.
    #[must_use]
    pub fn builtin(name: &str) -> Option<Self> {
        use Library::{CoroutineClose, StringPack, Warn};
        use Removed::{Lua50, Lua51, Lua52};
        let target = match name {
            "lua5.1" => Self::new(name, Syntax::default(), &[]),
            "lua5.2" => Self::new(name, LUA52_SYNTAX, &LUA52_LIBRARIES).removing(&[Lua50, Lua51]),
            "lua5.3" => {
                Self::new(name, LUA53_SYNTAX, &LUA53_LIBRARIES).removing(&[Lua50, Lua51, Lua52])
            }
            "lua5.4" => {
                let mut target = Self::new(name, LUA53_SYNTAX, &LUA53_LIBRARIES)
                    .removing(&[Lua50, Lua51, Lua52]);
                target.syntax.attributes = true;
                target.libraries.extend([Warn, CoroutineClose]);
                target
            }
            "luajit2.0" => Self::new(name, LUA52_SYNTAX, &LUAJIT20_LIBRARIES).removing(&[Lua50]),
            "luajit2.1" => Self::new(name, LUAJIT21_SYNTAX, &LUAJIT21_LIBRARIES).removing(&[Lua50]),
            "luajit" => Self::new(
                name,
                Syntax {
                    bitwise_operators: true,
                    ..LUAJIT21_SYNTAX
                },
                &LUAJIT21_LIBRARIES,
            )
            .removing(&[Lua50]),
            // Neovim may run on LuaJIT or PUC Lua 5.1, and ships `bit` with both.
            "neovim" => Self::new(name, Syntax::default(), &[Library::Bit]).removing(&[Lua50]),
            // Redis scripts have no `require` and may neither create nor read unset globals.
            "redis" => Self {
                host_require: false,
                ..Self::new(name, Syntax::default(), &[Library::Bit]).removing(&[Lua50])
            },
            "factorio" => {
                let mut target =
                    Self::new(name, LUA52_SYNTAX, &LUA52_LIBRARIES).removing(&[Lua50, Lua51]);
                target.libraries.insert(StringPack);
                target
            }
            // Luau is Lua 5.1 with `//`, the newer escapes and most later libraries,
            // but no `goto`, attributes, bit operators, integers, `load` or `warn`.
            "luau" => Self {
                frozen_libraries: true,
                ..Self::new(
                    name,
                    Syntax {
                        floor_division: true,
                        hex_escapes: true,
                        unicode_escapes: true,
                        ..Syntax::default()
                    },
                    &LUAU_LIBRARIES,
                )
            },
            _ => return None,
        };
        Some(target)
    }

    /// Reads a target from a TOML profile; see the README for its keys.
    ///
    /// # Errors
    /// Fails if the file cannot be read, is not a valid profile, or names an unknown base.
    pub fn load(path: &Path) -> Result<Self, Error> {
        let text = fs::read_to_string(path).map_err(|source| Error::Read {
            path: path.to_path_buf(),
            source,
        })?;
        let invalid = |message: String| Error::Profile {
            path: path.to_path_buf(),
            message,
        };
        let profile: Profile = toml::from_str(&text).map_err(|error| invalid(error.to_string()))?;
        let mut target = match &profile.base {
            Some(base) => Self::builtin(base).ok_or_else(|| invalid(unknown_target(base)))?,
            None => Self::new("", Syntax::default(), &[]),
        };
        target.name = profile.name.unwrap_or_else(|| {
            path.file_stem()
                .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
        });
        profile.syntax.apply(&mut target.syntax);
        if let Some(libraries) = profile.libraries {
            target.libraries = libraries;
        }
        if let Some(removed) = profile.removed {
            target.removed = removed;
        }
        if let Some(host_require) = profile.host_require {
            target.host_require = host_require;
        }
        if let Some(frozen_libraries) = profile.frozen_libraries {
            target.frozen_libraries = frozen_libraries;
        }
        Ok(target)
    }

    #[must_use]
    pub fn has(&self, library: Library) -> bool {
        self.libraries.contains(&library)
    }

    #[must_use]
    pub fn lacks(&self, removed: Removed) -> bool {
        self.removed.contains(&removed)
    }

    /// How the bundle does bitwise operations on this target.
    #[must_use]
    pub fn bitwise(&self) -> Bitwise {
        if self.syntax.bitwise_operators {
            Bitwise::Operators
        } else if self.has(Library::Bit32) {
            Bitwise::Bit32
        } else if self.has(Library::Bit) {
            Bitwise::Bit
        } else {
            Bitwise::None
        }
    }
}

const LUA52_SYNTAX: Syntax = Syntax {
    attributes: false,
    floor_division: false,
    bitwise_operators: false,
    goto: true,
    hex_escapes: true,
    unicode_escapes: false,
};

const LUA53_SYNTAX: Syntax = Syntax {
    floor_division: true,
    bitwise_operators: true,
    unicode_escapes: true,
    ..LUA52_SYNTAX
};

const LUAJIT21_SYNTAX: Syntax = Syntax {
    unicode_escapes: true,
    ..LUA52_SYNTAX
};

const LUA52_LIBRARIES: [Library; 6] = [
    Library::Bit32,
    Library::TablePack,
    Library::LoadEnv,
    Library::XpcallArgs,
    Library::StringRepSep,
    Library::MathLogBase,
];

const LUA53_LIBRARIES: [Library; 9] = [
    Library::TablePack,
    Library::TableMove,
    Library::LoadEnv,
    Library::XpcallArgs,
    Library::StringRepSep,
    Library::MathLogBase,
    Library::Utf8,
    Library::StringPack,
    Library::Integers,
];

const LUAJIT20_LIBRARIES: [Library; 5] = [
    Library::Bit,
    Library::LoadEnv,
    Library::XpcallArgs,
    Library::StringRepSep,
    Library::MathLogBase,
];

const LUAJIT21_LIBRARIES: [Library; 6] = [
    Library::Bit,
    Library::LoadEnv,
    Library::XpcallArgs,
    Library::StringRepSep,
    Library::MathLogBase,
    Library::TableMove,
];

const LUAU_LIBRARIES: [Library; 8] = [
    Library::Bit32,
    Library::TablePack,
    Library::TableMove,
    Library::XpcallArgs,
    Library::MathLogBase,
    Library::Utf8,
    Library::StringPack,
    Library::CoroutineClose,
];

fn unknown_target(name: &str) -> String {
    format!(
        "unknown target '{name}'; known targets: {}",
        TARGETS.join(", ")
    )
}

/// A target profile file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct Profile {
    name: Option<String>,
    base: Option<String>,
    #[serde(default)]
    syntax: SyntaxProfile,
    libraries: Option<BTreeSet<Library>>,
    removed: Option<BTreeSet<Removed>>,
    host_require: Option<bool>,
    frozen_libraries: Option<bool>,
}

/// Syntax flags a profile sets; the others come from its base.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct SyntaxProfile {
    attributes: Option<bool>,
    floor_division: Option<bool>,
    bitwise_operators: Option<bool>,
    goto: Option<bool>,
    hex_escapes: Option<bool>,
    unicode_escapes: Option<bool>,
}

impl SyntaxProfile {
    fn apply(&self, syntax: &mut Syntax) {
        let flags = [
            (self.attributes, &mut syntax.attributes),
            (self.floor_division, &mut syntax.floor_division),
            (self.bitwise_operators, &mut syntax.bitwise_operators),
            (self.goto, &mut syntax.goto),
            (self.hex_escapes, &mut syntax.hex_escapes),
            (self.unicode_escapes, &mut syntax.unicode_escapes),
        ];
        for (value, flag) in flags {
            if let Some(value) = value {
                *flag = value;
            }
        }
    }
}

impl FromStr for Target {
    type Err = String;

    /// A built-in target by name, or a profile from a path ending in `.toml`.
    fn from_str(name: &str) -> Result<Self, Self::Err> {
        if Path::new(name)
            .extension()
            .is_some_and(|extension| extension == "toml")
        {
            return Self::load(Path::new(name)).map_err(|error| chain(&error));
        }
        Self::builtin(name).ok_or_else(|| unknown_target(name))
    }
}

/// An error and its causes on one line, since clap shows only the message.
fn chain(error: &dyn std::error::Error) -> String {
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        message.push_str(": ");
        message.push_str(&cause.to_string());
        source = cause.source();
    }
    message
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_every_builtin_target() {
        for name in TARGETS {
            assert_eq!(Target::builtin(name).unwrap().name, name);
        }
        assert!(Target::builtin("lua5.5").is_none());
    }

    #[test]
    fn picks_bitwise_operations_from_syntax_and_libraries() {
        let bitwise = |name| Target::builtin(name).unwrap().bitwise();
        assert_eq!(bitwise("lua5.1"), Bitwise::None);
        assert_eq!(bitwise("lua5.2"), Bitwise::Bit32);
        assert_eq!(bitwise("factorio"), Bitwise::Bit32);
        assert_eq!(bitwise("luau"), Bitwise::Bit32);
        assert_eq!(bitwise("luajit2.1"), Bitwise::Bit);
        assert_eq!(bitwise("redis"), Bitwise::Bit);
        assert_eq!(bitwise("luajit"), Bitwise::Operators);
        assert_eq!(bitwise("lua5.3"), Bitwise::Operators);
    }

    #[test]
    fn loads_a_profile_on_top_of_its_base() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("defold.toml");
        fs::write(
            &path,
            "base = \"luajit2.1\"\nhost-require = false\nlibraries = [\"bit\", \"utf8\"]\n[syntax]\nunicode-escapes = false\n",
        )
        .unwrap();
        let target = Target::load(&path).unwrap();
        assert_eq!(target.name, "defold");
        assert!(target.syntax.goto);
        assert!(!target.syntax.unicode_escapes);
        assert!(!target.host_require);
        assert_eq!(
            target.libraries,
            BTreeSet::from([Library::Bit, Library::Utf8])
        );
        assert_eq!(target.removed, BTreeSet::from([Removed::Lua50]));
    }

    #[test]
    fn rejects_unknown_profile_keys() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.toml");
        fs::write(&path, "base = \"lua5.6\"\n").unwrap();
        assert!(
            Target::load(&path)
                .unwrap_err()
                .to_string()
                .contains("lua5.6")
        );
        fs::write(&path, "libraries = [\"cjson\"]\n").unwrap();
        assert!(Target::load(&path).is_err());
        fs::write(&path, "[syntax]\ncontinue = true\n").unwrap();
        assert!(Target::load(&path).is_err());
    }
}
