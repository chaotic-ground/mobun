use std::path::{Path, PathBuf};

use mlua::{Lua, MultiValue, Value};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// Runs `bundle` as a chunk with `args` and returns its results as strings.
fn run(bundle: &str, args: &[&str]) -> mlua::Result<Vec<String>> {
    let lua = Lua::new();
    let args: MultiValue = args
        .iter()
        .map(|arg| lua.create_string(arg).map(Value::String))
        .collect::<mlua::Result<_>>()?;
    let values: MultiValue = lua.load(bundle).call(args)?;
    values.into_iter().map(|value| value.to_string()).collect()
}

#[test]
fn bundles_project_modules() {
    let bundle = mobun::bundle(&fixture("simple"), "main").unwrap();
    insta::assert_snapshot!(bundle);

    let values = run(&bundle, &["arg"]).unwrap();
    assert_eq!(values, ["hello, LUA!", "1", "arg"], "util runs once");
}

#[test]
fn reports_require_cycles() {
    let bundle = mobun::bundle(&fixture("cycle"), "main").unwrap();
    let error = run(&bundle, &[]).unwrap_err().to_string();
    assert!(
        error.contains("loop or previous error loading module 'a'"),
        "{error}"
    );
}

#[test]
fn rejects_missing_entry() {
    let error = mobun::bundle(&fixture("simple"), "nope").unwrap_err();
    assert!(matches!(error, mobun::Error::EntryNotFound(name) if name == "nope"));
}

#[test]
fn rejects_dependencies_for_now() {
    let error = mobun::bundle(&fixture("with-dependency"), "main").unwrap_err();
    assert!(matches!(error, mobun::Error::HasDependencies(names) if names == ["inspect"]));
}

#[test]
fn rejects_a_directory_without_lux_toml() {
    let dir = tempfile::tempdir().unwrap();
    let error = mobun::bundle(dir.path(), "main").unwrap_err();
    assert!(matches!(error, mobun::Error::NotAProject(_)));
}
