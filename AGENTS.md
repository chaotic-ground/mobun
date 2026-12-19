# Agents

- Write code, comments, commits and pull requests in English.
- Pull request titles follow Conventional Commits; release-please reads them.
- Before pushing, run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` (lefthook does this for you).
- Prefer existing crates over hand-written code where one fits.
- Run `lefthook install` once; its hooks run the same formatters and linters as CI.
- Pins no package manager sees (rumdl in `.tool-versions`) are moved by updatecli, not by hand.
- Repository settings live in `.tf/`. CI only plans them; a maintainer applies them locally.
