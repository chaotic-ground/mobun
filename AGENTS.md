# Agents

- Write in English, the chaotic-ground organization's default.
- Test with `cargo test --locked`; lint with `cargo clippy --all-targets --locked -- -D warnings`.
- PR titles become the squash commit and release-please builds the changelog and version from them, so a change that touches only repository files is not `feat` or `fix` (CI checks this).
- Prefer an existing crate over hand-written code; the maintainer would rather take a dependency.
- lux-lib is meant for package resolution but is added only with the code that uses it, because cargo fails on an unused dependency.
- Lua 5.5 waits for full-moon to support it (#1), so do not patch around the parser.
- Bump rumdl and actionlint in `.tool-versions`, not in workflows: updatecli moves them there, and `GITHUB_TOKEN` cannot edit workflow files.
- `.tf/` is planned in CI and applied by a maintainer locally, so a change there does nothing until someone applies it.
