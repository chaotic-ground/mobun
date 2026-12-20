# Mobun

Mobun is a Lua bundler. It is meant to:

- Bundle a Lua program and its dependencies into one file.
- Transpile between Lua versions, so one source runs on Lua 5.1 through 5.4 and LuaJIT.
- Include a dependency once even when several packages require it.

It is written in Rust, resolves packages with [lux-lib](https://crates.io/crates/lux-lib), and parses Lua with [full-moon](https://github.com/Kampfkarren/full-moon).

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
Mobun cannot bundle packages with native libraries.

`--target` rewrites the bundle for an older runtime:
`lua5.1`, `lua5.2`, `lua5.3`, `lua5.4`, `luajit2.0` or `luajit2.1`.
It turns `//` and bitwise operators into helper functions
(through `bit32`, LuaJIT's `bit`, or plain Lua on 5.1),
drops `<const>`, and rewrites `\x`, `\z` and `\u{}` string escapes.
The bitwise helpers agree with Lua 5.3 only on 32-bit values.
Mobun reports `<close>` (#9) and `goto` on Lua 5.1 (#10) instead of rewriting them.

Mobun is at an early stage.

Lua 5.5 support waits for full-moon (#1).

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option.

Mobun links [lux-lib](https://github.com/lumen-oss/lux), which is licensed under LGPL-3.0-or-later,
so a distributed Mobun binary also carries lux-lib under that license.
