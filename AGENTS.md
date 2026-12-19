# Agents

- Write in English, the chaotic-ground organization's default.
- PR titles become the squash commit and release-please builds the changelog and version from them, so a change that touches only repository files is not `feat` or `fix` (CI checks this).
- Prefer an existing crate over hand-written code; the maintainer would rather take a dependency.
- Mobun reads projects and lockfiles through lux-lib rather than parsing Lux files itself, so it resolves packages the way Lux does.
- Lua that Mobun writes into bundles lives in `src/runtime/` as `.lua` files, so StyLua and selene check it; selene reads it as Lua 5.1, the oldest target.
- Lua 5.5 waits for full-moon to support it (#1), so do not patch around the parser.
- Bump rumdl, actionlint, StyLua and selene in `.tool-versions`, not in workflows: updatecli moves them there, and `GITHUB_TOKEN` cannot edit workflow files.
- `.tf/` is planned in CI and applied by a maintainer locally, so a change there does nothing until someone applies it.
