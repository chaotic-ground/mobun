# Mobun

Mobun is a Lua bundler. It:

- Bundles a Lua program and its dependencies into one file.
- Transpiles between Lua versions, so one source runs on Lua 5.1 through 5.4, LuaJIT and Luau.
- Includes a dependency once even when several packages require it.

It is written in Rust, resolves packages with [lux-lib](https://crates.io/crates/lux-lib), and parses Lua with [full-moon](https://github.com/Kampfkarren/full-moon).

## Installation

Download a binary for Linux, macOS or Windows from the [releases](https://github.com/chaotic-ground/mobun/releases),
or build one with Cargo:

```sh
cargo install --locked --git https://github.com/chaotic-ground/mobun --tag v0.2.0 mobun  # x-release-please-version
```

## Usage

Run Mobun in a [Lux](https://lux.lumen-labs.org) project:

```sh
mobun build -o dist/app.lua
```

Mobun reads `lux.toml`, finds the project's modules under `src/` and `lua/` the way Lux does,
and starts from the module `main` (`--entry` picks another).
It follows `require` calls whose argument is a string literal and writes those modules into one file.
Each module runs the first time it is required, as with Lua's own `require`.
A `require` of a module that is not in the project falls through to the host's `require`.

Project modules may be written in [Luau](https://luau.org) (`.luau`).
Mobun turns them into Lua with [kalua](https://crates.io/crates/kalua), the transpiler Lux builds Luau packages with:
it drops types and rewrites compound assignment, string interpolation, `continue` and `if` expressions.
Relative and alias requires (`./util`, `@pkg/util`) become module names,
loops over a table without `pairs` go through a helper that honors `__iter`,
and the Luau library functions the modules use (`table.find`, `string.split`, `bit32` and others)
are defined once at the top of the bundle when the runtime lacks them.
`--target` then rewrites `//` and the rest for the runtime, as for Lua modules.

Mobun cannot follow a `require` whose name is computed, such as `require(name)`, and warns about it.
List the modules such calls may load under `include` in a `[mobun]` table of `lux.toml`,
and Mobun bundles them, with what they require, for any `require` in the bundle to find:

```toml
[mobun]
include = ["plugins.*", "fallback"]
```

A trailing `*` takes every module whose name starts with the rest,
from the project and its dependencies; a pattern that matches nothing is an error.
`--include` adds patterns on the command line.

If the project has dependencies, Mobun first installs them through lux-lib, as `lx sync` does.
`--locked` installs only what `lux.lock` pins and fails if it is out of date.
`--no-sync` bundles the tree under `.lux/` as it is;
if that tree exists for several Lua versions, pick one with `--lua-version`.
Each package version is bundled once, however many packages depend on it.
When packages need different versions of one package, Mobun bundles each version
and gives every package the version it depends on, as `lux.loader` does at runtime.
Those copies keep separate state, so Mobun warns about them; `--strict` makes it an error.
`--unify` merges versions that Cargo would treat as compatible
(same major version, same minor for `0.x`, same patch for `0.0.x`) into the newest of them
and reports each replacement.
LuaRocks versions do not promise semantic versioning, and the bundle then differs from what `lx run` loads,
so whether a package's versions can stand in for each other is your call.
Mobun cannot bundle packages with native libraries.

`--target` rewrites the bundle for the runtime it will run on.
A target is a runtime profile: the syntax the runtime accepts and the libraries it provides.
The built-in targets are:

| Target | Runtime |
| --- | --- |
| `lua5.1`, `lua5.2`, `lua5.3`, `lua5.4` | PUC Lua |
| `luajit2.0` | LuaJIT 2.0 |
| `luajit2.1` | LuaJIT 2.1 builds before 2.1.1784535649, such as OpenResty's |
| `luajit` | The latest LuaJIT 2.1, with bit operators backported from LuaJIT 3.0 |
| `neovim` | Code that runs on both LuaJIT and Lua 5.1 builds of Neovim |
| `redis` | Redis scripts (Lua 5.1 with `bit`, no `require`) |
| `factorio` | Factorio mods (Lua 5.2 with `string.pack`) |
| `luau` | [Luau](https://luau.org), as in Roblox and Lune (Lua 5.1 with `//`, `bit32` and most later libraries) |

Mobun turns `//` and bitwise operators into helper functions
(through `bit32`, LuaJIT's `bit`, or plain Lua when the target has neither),
drops `<const>`, and rewrites `\x`, `\z` and `\u{}` string escapes.
Where the target lacks `goto`, it turns a `goto` to a label that ends a loop body, as in `goto continue`,
into a `break` out of `repeat ... until true`.
Mobun reports other uses of `goto` there instead of rewriting them.

Before Lua 5.4, Mobun lowers `<close>` variables:
the rest of the block runs inside `pcall`, and the variables' `__close` metamethods run in reverse order
when the block ends, by falling off its end, `return`, `break`, `goto` or an error, which is then raised again.
The raised error keeps its message but loses its traceback.
On PUC Lua 5.1, which cannot yield across `pcall`, a coroutine cannot yield inside such a block.
Mobun reports a `goto` that jumps into the scope of a `<close>` variable.

Targets before Lua 5.3 have no integer subtype, so the rewritten operators differ in edge cases:

| Expression | Lua 5.3+ | Lua 5.1 and 5.2 | LuaJIT (`bit`) |
| --- | --- | --- | --- |
| `7.0 // 2` | `3.0` | `3` | `3` |
| `7 // 0` | error | `inf` | `inf` |
| `~0` | `-1` | `4294967295` | `-1` |
| `-1 >> 1` | `9223372036854775807` | `2147483647` | `2147483647` |
| `1 << 32` | `4294967296` | `0` | `1` |
| `2^40 \| 0` | `1099511627776` | `0` | `0` |
| `5.5 & 1` | error | `0` | `0` |

The bitwise helpers agree with Lua 5.3 only on integers that fit in 32 bits
(and, through `bit`, only when read as signed),
and only on shift counts below 32.

On `luau`, the bitwise operators go through `bit32`, and `load` goes through `loadstring`,
which Roblox turns off unless a game enables it.
Luau keeps the standard library tables read-only, so where a module sets a field on one,
as in `function string.split(...)`, Mobun gives the bundle a local copy of that library:
the modules see the new field, but method calls on strings (`s:split()`) still reach Luau's own.
A `require` of a module that is not in the bundle still reaches the host's `require`,
which takes a string path in Lune but an instance in Roblox.

The code Mobun adds to a bundle creates no globals, so it runs where the host forbids them.
On targets without a host `require`, such as `redis`, requiring a module that is not in the bundle
is an error inside the bundle instead of a call to the host.

Mobun also adds the library functions a target lacks, when the code uses them:
`table.pack`, `table.unpack` and `table.move`,
`string.pack`, `string.unpack` and `string.packsize`,
and the Lua 5.2 forms of `load` (with an environment), `xpcall` (with arguments),
`string.rep` (with a separator) and `math.log` (with a base),
the Lua 5.3 integer functions, `warn` and `coroutine.close`,
and the `utf8` library of Lua 5.4, whose `charpattern` spells the zero byte `%z` for Lua 5.1.
The polyfills are locals at the top of the bundle and change no global.
A library a polyfill extends, such as `table`, becomes a local proxy:
writes go through to the real table, but `pairs(table)` lists only the polyfilled fields.
Method calls on strings, such as `s:rep(3, ",")`, still reach the host's `string` library.
Some polyfills can only approximate:

- Without an integer subtype, `math.type` calls any whole number in ±2^53 an integer, so `math.type(1.0)` is `"integer"`;
  `math.maxinteger` and `math.mininteger` are 2^53 - 1 and -2^53, the range where floats are exact.
- `warn` starts off, as in the standalone `lua`, and writes to `io.stderr` only where the host has `io`.
- `coroutine.close` returns `true` for a suspended or dead coroutine but cannot stop it,
  and cannot report the error a dead coroutine died with.
- `string.pack` follows Lua 5.4 on 64-bit Linux, little-endian with 8-byte `j` and `T`,
  but integers past 2^53 lose precision as the host's numbers do.

Code written for an older Lua also runs on a newer target.
Mobun points calls to functions the target removed, such as `unpack`, `loadstring`,
`setfenv`, `getfenv`, `module`, `table.getn`, `math.pow` and `bit32`, at shims in the bundle,
and leaves the global environment alone.
The `setfenv`, `getfenv` and `module` shims need the debug library,
and `setfenv` cannot change the global environment with level 0.
Mobun reports `newproxy`, which no shim can bring back.

For another runtime, pass a TOML profile, such as `--target defold.toml`:

```toml
# Start from a built-in target; without `base`, start from plain Lua 5.1.
base = "luajit2.1"
# Defaults to the file name.
name = "defold"
# Whether a module missing from the bundle goes to the host's `require` (default true).
host-require = true
# Whether the runtime keeps the standard library tables read-only, as Luau does (default false).
frozen-libraries = false
# Replaces the base's list.
libraries = ["bit", "load.env", "xpcall.args", "string.rep.sep", "math.log.base", "table.move"]
# Lua 5.1 functions the runtime dropped, so the bundle shims them; replaces the base's list.
removed = ["lua5.0"]

# Overrides single flags of the base.
[syntax]
attributes = false
floor-division = false
bitwise-operators = false
goto = true
hex-escapes = true
unicode-escapes = true
```

The libraries a profile can list are `bit`, `bit32`, `table.pack`, `table.move`, `load.env`,
`xpcall.args`, `string.rep.sep`, `math.log.base`, `utf8`, `string.pack`, `integers`, `warn`
and `coroutine.close`.
`removed` takes `lua5.0` (`math.mod`, `string.gfind`), `lua5.1` (what Lua 5.2 removed)
and `lua5.2` (what Lua 5.3 removed).

Errors raised in a bundle point at lines of the bundle, not of the source files;
each module starts at a `__mobun_modules["name"]` line.

Lua 5.5 support waits for full-moon ([#1](https://github.com/chaotic-ground/mobun/issues/1)),
and so does the syntax the latest LuaJIT backports from LuaJIT 3.0, such as `continue` and `!=` ([#22](https://github.com/chaotic-ground/mobun/issues/22)).

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option.

Mobun links [lux-lib](https://github.com/lumen-oss/lux) and kalua, which are licensed under LGPL-3.0-or-later,
so a distributed Mobun binary also carries them under that license.

Some polyfills are ported from the Lua source and keep its MIT notice,
in [`src/runtime/polyfill/LICENSE-Lua`](src/runtime/polyfill/LICENSE-Lua).
Bundles that include them carry a short copyright notice that links to the license.
