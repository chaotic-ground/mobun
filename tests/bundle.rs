use std::{
    fs,
    path::{Path, PathBuf},
};

use mlua::{Lua, MultiValue, Value};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn bundle(name: &str) -> Result<String, mobun::Error> {
    mobun::bundle(&fixture(name), &mobun::Options::default())
}

/// Copies a fixture into a temporary directory that a test may change.
fn copy_fixture(name: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut pending = vec![fixture(name)];
    while let Some(from) = pending.pop() {
        let to = dir.path().join(from.strip_prefix(fixture(name)).unwrap());
        if from.is_dir() {
            fs::create_dir_all(&to).unwrap();
            pending.extend(
                fs::read_dir(&from)
                    .unwrap()
                    .map(|entry| entry.unwrap().path()),
            );
        } else {
            fs::copy(&from, &to).unwrap();
        }
    }
    dir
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
    let bundle = bundle("simple").unwrap();
    insta::assert_snapshot!(bundle);

    let values = run(&bundle, &["arg"]).unwrap();
    assert_eq!(values, ["hello, LUA!", "1", "arg"], "util runs once");
}

#[test]
fn reports_require_cycles() {
    let bundle = bundle("cycle").unwrap();
    let error = run(&bundle, &[]).unwrap_err().to_string();
    assert!(
        error.contains("loop or previous error loading module 'a'"),
        "{error}"
    );
}

#[test]
fn rejects_missing_entry() {
    let options = mobun::Options {
        entry: "nope".to_owned(),
        ..mobun::Options::default()
    };
    let error = mobun::bundle(&fixture("simple"), &options).unwrap_err();
    assert!(matches!(error, mobun::Error::EntryNotFound(name) if name == "nope"));
}

#[test]
fn bundles_installed_dependencies_once_per_version() {
    let bundle = bundle("dependencies").unwrap();
    insta::assert_snapshot!(bundle);
    assert_eq!(bundle.matches("__mobun_modules[\"strutil\"]").count(), 1);

    let values = run(&bundle, &[]).unwrap();
    assert_eq!(values, ["HELLO, LUA!", "true"]);
}

#[test]
fn asks_to_install_dependencies() {
    let dir = copy_fixture("dependencies");
    fs::remove_dir_all(dir.path().join(".lux")).unwrap();
    let error = mobun::bundle(dir.path(), &mobun::Options::default()).unwrap_err();
    assert!(matches!(error, mobun::Error::NotInstalled));
}

#[test]
fn rejects_different_code_for_one_module() {
    let dir = copy_fixture("dependencies");
    let tree = dir.path().join(".lux/5.4");
    let strutil = fs::read_dir(&tree)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.to_string_lossy().contains("strutil@"))
        .unwrap();
    fs::write(strutil.join("src/strutil.lua"), "return {}\n").unwrap();
    let error = mobun::bundle(dir.path(), &mobun::Options::default()).unwrap_err();
    assert!(matches!(error, mobun::Error::ConflictingModule { module, .. } if module == "strutil"));
}

#[test]
fn rejects_a_directory_without_lux_toml() {
    let dir = tempfile::tempdir().unwrap();
    let error = mobun::bundle(dir.path(), &mobun::Options::default()).unwrap_err();
    assert!(matches!(error, mobun::Error::NotAProject(_)));
}
