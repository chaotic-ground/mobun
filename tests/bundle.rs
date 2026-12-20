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

/// Options that bundle the fixtures' prepared install trees without touching the network.
fn offline() -> mobun::Options {
    mobun::Options {
        sync: false,
        ..mobun::Options::default()
    }
}

fn bundle(name: &str) -> Result<mobun::Bundle, Box<mobun::Error>> {
    mobun::bundle(&fixture(name), &offline()).map_err(Box::new)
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
    let bundle = bundle("simple").unwrap().code;
    insta::assert_snapshot!(bundle);

    let values = run(&bundle, &["arg"]).unwrap();
    assert_eq!(values, ["hello, LUA!", "1", "arg"], "util runs once");
}

#[test]
fn reports_require_cycles() {
    let bundle = bundle("cycle").unwrap().code;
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
        ..offline()
    };
    let error = mobun::bundle(&fixture("simple"), &options).unwrap_err();
    assert!(matches!(error, mobun::Error::EntryNotFound(name) if name == "nope"));
}

#[test]
fn bundles_installed_dependencies_once_per_version() {
    let bundle = bundle("dependencies").unwrap();
    assert_eq!(bundle.warnings, Vec::<String>::new());
    let bundle = bundle.code;
    insta::assert_snapshot!(bundle);
    assert_eq!(
        bundle
            .matches("__mobun_modules[\"strutil@1.0.0-1/strutil\"]")
            .count(),
        1
    );

    let values = run(&bundle, &[]).unwrap();
    assert_eq!(values, ["HELLO, LUA!", "true"]);
}

#[test]
fn asks_to_install_dependencies() {
    let dir = copy_fixture("dependencies");
    fs::remove_dir_all(dir.path().join(".lux")).unwrap();
    let error = mobun::bundle(dir.path(), &offline()).unwrap_err();
    assert!(matches!(error, mobun::Error::NotInstalled));
}

#[test]
fn bundles_each_version_for_the_package_that_needs_it() {
    let bundle = bundle("versions").unwrap();
    assert_eq!(
        bundle.warnings,
        ["package 'strutil' is bundled in several versions: \
          strutil@1.0.0-1 (required by greeting@0.2.0-1); \
          strutil@2.0.0-1 (required by shouty@1.1.0-1)"]
    );
    insta::assert_snapshot!(bundle.code);

    let values = run(&bundle.code, &[]).unwrap();
    assert_eq!(values, ["hello, LUA 1", "HEY! 2"]);
}

#[test]
fn strict_rejects_several_versions() {
    let options = mobun::Options {
        strict: true,
        ..offline()
    };
    let error = mobun::bundle(&fixture("versions"), &options).unwrap_err();
    assert!(matches!(error, mobun::Error::DuplicateVersions(_)));
}

fn unified() -> mobun::Options {
    mobun::Options {
        versions: mobun::Versions::Unify,
        ..offline()
    }
}

#[test]
fn keeps_compatible_versions_apart_by_default() {
    let bundle = bundle("unify").unwrap();
    assert_eq!(bundle.unified, Vec::<String>::new());
    assert_eq!(
        bundle.warnings,
        ["package 'strutil' is bundled in several versions: \
          strutil@1.0.0-1 (required by greeting@0.2.0-1); \
          strutil@1.2.0-1 (required by shouty@1.1.0-1)"]
    );
    let values = run(&bundle.code, &[]).unwrap();
    assert_eq!(values, ["hello, LUA 1", "HEY! 1.2"]);
}

#[test]
fn unify_merges_compatible_versions_into_the_newest() {
    let bundle = mobun::bundle(&fixture("unify"), &unified()).unwrap();
    assert_eq!(
        bundle.unified,
        ["using strutil@1.2.0-1 in place of strutil@1.0.0-1 (required by greeting@0.2.0-1)"]
    );
    assert_eq!(bundle.warnings, Vec::<String>::new());
    assert!(!bundle.code.contains("strutil@1.0.0-1"));

    let values = run(&bundle.code, &[]).unwrap();
    assert_eq!(values, ["hello, LUA 1.2", "HEY! 1.2"]);
}

#[test]
fn unify_keeps_incompatible_versions() {
    let bundle = mobun::bundle(&fixture("versions"), &unified()).unwrap();
    assert_eq!(bundle.unified, Vec::<String>::new());
    assert_eq!(bundle.warnings.len(), 1);
}

#[test]
fn rejects_a_directory_without_lux_toml() {
    let dir = tempfile::tempdir().unwrap();
    let error = mobun::bundle(dir.path(), &offline()).unwrap_err();
    assert!(matches!(error, mobun::Error::NotAProject(_)));
}

#[test]
fn skips_sync_without_dependencies() {
    let options = mobun::Options {
        locked: true,
        ..mobun::Options::default()
    };
    assert!(mobun::bundle(&fixture("simple"), &options).is_ok());
}

#[test]
fn bundles_luau_modules() {
    let bundle = bundle("luau").unwrap().code;
    insta::assert_snapshot!(bundle);
    assert_eq!(
        bundle.matches("if not table.find then").count(),
        1,
        "the shim both modules need is defined once"
    );

    let values = run(&bundle, &[]).unwrap();
    assert_eq!(values, ["26 big 8 3 2"]);
}

#[test]
fn rejects_luau_without_a_lua_equivalent() {
    let dir = copy_fixture("luau");
    fs::write(dir.path().join("src/main.luau"), "task.wait(1)\n").unwrap();
    let error = mobun::bundle(dir.path(), &offline()).unwrap_err();
    assert!(matches!(error, mobun::Error::Luau { .. }), "{error}");
}

#[test]
fn bundles_included_modules_for_computed_requires() {
    let bundle = bundle("dynamic").unwrap();
    assert_eq!(bundle.warnings, Vec::<String>::new());
    let bundle = bundle.code;
    insta::assert_snapshot!(bundle);
    assert!(!bundle.contains("__mobun_modules[\"extra\"]"));

    let lua = Lua::new();
    let host_require = lua
        .create_function(|_, name: String| Ok(format!("host {name}")))
        .unwrap();
    lua.globals().set("require", host_require).unwrap();
    let (plugins, extra): (String, String) = lua.load(&bundle).call(()).unwrap();
    assert_eq!(plugins, "a,b!");
    assert_eq!(
        extra, "host extra",
        "modules not included stay with the host"
    );
}

#[test]
fn adds_included_modules_from_options() {
    let options = mobun::Options {
        include: vec!["extra".to_owned()],
        ..offline()
    };
    let bundle = mobun::bundle(&fixture("dynamic"), &options).unwrap().code;
    let (plugins, extra): (String, String) = Lua::new().load(&bundle).call(()).unwrap();
    assert_eq!((plugins.as_str(), extra.as_str()), ("a,b!", "extra"));
}

#[test]
fn includes_package_modules() {
    let options = mobun::Options {
        include: vec!["strutil".to_owned()],
        ..offline()
    };
    let bundle = mobun::bundle(&fixture("dependencies"), &options).unwrap();
    assert!(
        bundle
            .code
            .contains("__mobun_included[\"strutil\"] = \"strutil@1.0.0-1/strutil\""),
        "{}",
        bundle.code
    );
    assert!(
        bundle
            .warnings
            .iter()
            .all(|warning| !warning.contains("`include`")),
        "{:?}",
        bundle.warnings
    );
}

#[test]
fn rejects_includes_that_match_nothing() {
    for pattern in ["nope", "nope.*"] {
        let options = mobun::Options {
            include: vec![pattern.to_owned()],
            ..offline()
        };
        let error = mobun::bundle(&fixture("simple"), &options).unwrap_err();
        assert!(
            matches!(&error, mobun::Error::IncludeNotFound(name) if name == pattern),
            "{error}"
        );
    }
}

#[test]
fn warns_about_computed_requires_without_includes() {
    let dir = copy_fixture("dynamic");
    let toml = dir.path().join("lux.toml");
    let settings = fs::read_to_string(&toml).unwrap();
    fs::write(
        &toml,
        settings.replace("[mobun]\ninclude = [\"plugins.*\"]\n", ""),
    )
    .unwrap();
    let warnings = mobun::bundle(dir.path(), &offline()).unwrap().warnings;
    let main = Path::new("src").join("main.lua");
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(
        warnings[0].starts_with(&format!("{}:3: ", main.display())),
        "{warnings:?}"
    );
    assert!(
        warnings[1].starts_with(&format!("{}:6: ", main.display())),
        "{warnings:?}"
    );
}

#[test]
fn rejects_invalid_include_settings() {
    let dir = copy_fixture("dynamic");
    let toml = dir.path().join("lux.toml");
    let settings = fs::read_to_string(&toml).unwrap();
    fs::write(&toml, settings.replace("[\"plugins.*\"]", "\"plugins.*\"")).unwrap();
    let error = mobun::bundle(dir.path(), &offline()).unwrap_err();
    assert!(matches!(error, mobun::Error::Settings { .. }), "{error}");
}

#[test]
fn keeps_requires_inside_the_bundle_when_the_target_says_so() {
    let mut target = mobun::Target::builtin("lua5.4").unwrap();
    target.host_require = false;
    let options = mobun::Options {
        target: Some(target),
        ..offline()
    };
    let bundle = mobun::bundle(&fixture("sandbox"), &options).unwrap().code;

    // A host like Redis: no `require`, and touching an unset global is an error.
    let lua = Lua::new();
    lua.load(
        r#"
        require = nil
        setmetatable(_G, {
          __newindex = function(_, name) error("created global " .. name) end,
          __index = function(_, name) error("read unset global " .. name) end,
        })
        "#,
    )
    .exec()
    .unwrap();
    let values: MultiValue = lua.load(&bundle).call(()).unwrap();
    let values: Vec<String> = values
        .into_iter()
        .map(|value| value.to_string().unwrap())
        .collect();
    assert_eq!(values[..2], ["hi", "false"]);
    assert!(
        values[2].ends_with("module 'missing' not found in the bundle"),
        "{}",
        values[2]
    );
}
