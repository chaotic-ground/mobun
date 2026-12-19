# Agents

- Write code, comments, commits and pull requests in English.
- Pull request titles follow Conventional Commits; release-please reads them.
- Before pushing, run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`.
- Prefer existing crates over hand-written code where one fits.
- Run `lefthook install` once: it formats Rust on commit and runs the tests on push.
- Pins no package manager sees (rumdl and actionlint in `.tool-versions`) are moved by updatecli, not by hand.
- Repository settings live in `.tf/`. CI only plans them; a maintainer applies them locally.
