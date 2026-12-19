# Mobun

Mobun is a Lua bundler. It is meant to:

- Bundle a Lua program and its dependencies into one file.
- Transpile between Lua versions, so one source runs on Lua 5.1 through 5.4 and LuaJIT.
- Include a dependency once even when several packages require it.

It is written in Rust, resolves packages with [lux-lib](https://crates.io/crates/lux-lib), and parses Lua with [full-moon](https://github.com/Kampfkarren/full-moon).

Mobun is at an early stage. For now it only parses an entry file and prints it back:

```sh
cargo run -- path/to/main.lua
```

Lua 5.5 support waits for full-moon (#1).

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option.

Mobun links [lux-lib](https://github.com/lumen-oss/lux), which is licensed under LGPL-3.0-or-later,
so a distributed Mobun binary also carries lux-lib under that license.
