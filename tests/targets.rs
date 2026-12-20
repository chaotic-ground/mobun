use std::{fs, path::Path, process::Command};

use mobun::{Options, TARGETS, Target};

/// Fixtures that every target runs, and what each returns.
const FIXTURES: [(&str, &str); 2] = [
    ("transpile", "3 -4 8 15 6 16 16 255 10 AB\u{e9}"),
    ("luau", "26 big 8 3 2"),
];

fn bundle(target: Target) -> String {
    bundle_fixture("transpile", target)
}

fn bundle_fixture(fixture: &str, target: Target) -> String {
    let project = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(fixture);
    let options = Options {
        target: Some(target),
        sync: false,
        ..Options::default()
    };
    mobun::bundle(&project, &options).unwrap().code
}

/// The interpreter that runs a target in CI, as packaged by Ubuntu.
fn interpreter(target: &Target) -> &'static str {
    match target.name {
        "lua5.1" => "lua5.1",
        "lua5.2" => "lua5.2",
        "lua5.3" => "lua5.3",
        "lua5.4" => "lua5.4",
        _ => "luajit",
    }
}

#[test]
fn snapshots_each_target() {
    for target in TARGETS {
        insta::assert_snapshot!(target.name, bundle(target));
    }
}

#[test]
fn runs_the_lua54_target_in_lua54() {
    let lua = mlua::Lua::new();
    let result: String = lua
        .load(bundle("lua5.4".parse().unwrap()))
        .call(())
        .unwrap();
    assert_eq!(result, FIXTURES[0].1);
}

#[test]
#[ignore = "needs lua5.1, lua5.2, lua5.3, lua5.4 and luajit on PATH"]
fn runs_on_every_target() {
    let dir = tempfile::tempdir().unwrap();
    for ((fixture, expected), target) in FIXTURES
        .into_iter()
        .flat_map(|fixture| TARGETS.map(|target| (fixture, target)))
    {
        let path = dir.path().join(format!("{fixture}-{}.lua", target.name));
        fs::write(&path, bundle_fixture(fixture, target)).unwrap();
        let script = format!("io.write((dofile({:?})))", path.display().to_string());
        let output = Command::new(interpreter(&target))
            .args(["-e", &script])
            .output()
            .unwrap_or_else(|error| panic!("cannot run {}: {error}", interpreter(&target)));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{fixture} on {target}: {stderr}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{fixture} on {target}"
        );
    }
}
