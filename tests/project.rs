use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[test]
fn finds_project_modules() {
    let root = fixture("simple");
    let modules = mobun::modules(&root).unwrap();
    let names: Vec<&str> = modules.keys().map(String::as_str).collect();
    assert_eq!(names, ["greet", "main", "unused", "util"]);
    assert_eq!(modules["util"], root.join("src/util/init.lua"));
}

#[test]
fn rejects_dependencies_for_now() {
    let error = mobun::modules(&fixture("with-dependency")).unwrap_err();
    assert!(matches!(error, mobun::Error::HasDependencies(names) if names == ["inspect"]));
}

#[test]
fn rejects_a_directory_without_lux_toml() {
    let dir = tempfile::tempdir().unwrap();
    let error = mobun::modules(dir.path()).unwrap_err();
    assert!(matches!(error, mobun::Error::NotAProject(_)));
}
