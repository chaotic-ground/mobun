# Agents

- Write in English, the chaotic-ground organization's default.
- PR titles become the squash commit and release-please builds the changelog and version from them, so a change that touches only repository files is not `feat` or `fix` (CI checks this).
- Prefer an existing crate over hand-written code; the maintainer would rather take a dependency.
- Mobun reads projects and lockfiles through lux-lib rather than parsing Lux files itself, so it resolves packages the way Lux does.
- Mobun's own settings live in a `[mobun]` table of `lux.toml`, which Lux ignores; that table is the one part of `lux.toml` Mobun reads itself.
- Clippy runs with `pedantic` and CI denies warnings; fix a lint rather than allow it, and allow one only at the item with a reason.
- Raise `rust-version` in `Cargo.toml` only when a dependency or language feature needs it; CI builds with that version.
- Lua that Mobun writes into bundles lives in `src/runtime/` as `.lua` files, so StyLua and selene check it; selene reads it as Lua 5.1, the oldest target.
- Lua 5.5 waits for full-moon to support it (#1), so do not patch around the parser.
- Bump rumdl, actionlint, cargo-deny, cargo-machete, StyLua, selene and Luau in `.tool-versions`, not in workflows: updatecli moves them there, and `GITHUB_TOKEN` cannot edit workflow files.
- `.tf/` is planned in CI and applied by a maintainer locally, so a change there does nothing until someone applies it.
