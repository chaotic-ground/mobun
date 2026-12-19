use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[test]
fn follows_static_requires_from_the_entry() {
    let modules = mobun::modules(&fixture("simple"), "main").unwrap();
    let names: Vec<&str> = modules.keys().map(String::as_str).collect();
    assert_eq!(names, ["greet", "main", "util"], "unused is left out");
    assert!(modules["main"].starts_with('\n'), "the shebang is dropped");
}

#[test]
fn rejects_missing_entry() {
    let error = mobun::modules(&fixture("simple"), "nope").unwrap_err();
    assert!(matches!(error, mobun::Error::EntryNotFound(name) if name == "nope"));
}

#[test]
fn rejects_dependencies_for_now() {
    let error = mobun::modules(&fixture("with-dependency"), "main").unwrap_err();
    assert!(matches!(error, mobun::Error::HasDependencies(names) if names == ["inspect"]));
}

#[test]
fn rejects_a_directory_without_lux_toml() {
    let dir = tempfile::tempdir().unwrap();
    let error = mobun::modules(dir.path(), "main").unwrap_err();
    assert!(matches!(error, mobun::Error::NotAProject(_)));
}
