use std::{fs, path::Path, process::Command};

use mobun::{Options, TARGETS, Target};

const EXPECTED: &str = "3 -4 8 15 6 16 16 255 1 3 b,a,first,body1,loop1,loop2,body3,loop3,stop1,stop2,try1,try2 10 AB\u{e9}";

/// Fixtures that print the same on every target, and what they print.
/// `shims` needs the debug library, which mlua leaves out, so it runs only on real interpreters.
const FIXTURES: &[(&str, &str)] = &[
    ("transpile", EXPECTED),
    ("luau", "26 big 8 3 2"),
    (
        "polyfill",
        "3 nil 15 1,1,2,3 7 nil true 5 ab-ab-ab [] 3 2 3.000 4 10 72,233,8364,128512 7 nil",
    ),
    (
        "string_pack",
        "feff0100007f0261626364003ff8000000000000 -2 65536 127 ab cd 1.5 21 3dcccccd 0.100000001 \
         -1 20 false integer overflow",
    ),
    (
        "polyfill54",
        "integer float nil true nil true false true true true false",
    ),
    ("extend", "HI! 42 aa"),
    (
        "shims",
        "hello lua legacy true 42 true 3 42 4 9 1024 12 0.75 4 1 0 1 3 0 1 3 \
         8 6 16 134217728 15 1280 2",
    ),
];

fn bundle(name: &str) -> String {
    bundle_fixture("transpile", name)
}

fn bundle_fixture(fixture: &str, name: &str) -> String {
    let target = Target::builtin(name).unwrap();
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

/// What Redis forbids a script: `require`, creating globals and reading unset ones.
const REDIS_SANDBOX: &str = "require = nil
setmetatable(_G, {
  __newindex = function(_, name) error('created global ' .. name) end,
  __index = function(_, name) error('read unset global ' .. name) end,
})
";

/// The interpreter that runs a target in CI, as packaged by Ubuntu or released by Luau.
/// Its LuaJIT predates the bit operators of the `luajit` target.
fn interpreter(target: &str) -> Option<&'static str> {
    match target {
        "lua5.1" => Some("lua5.1"),
        "lua5.2" | "factorio" => Some("lua5.2"),
        "lua5.3" => Some("lua5.3"),
        "lua5.4" => Some("lua5.4"),
        "luau" => Some("luau"),
        "luajit" => None,
        _ => Some("luajit"),
    }
}

#[test]
fn snapshots_each_target() {
    for target in TARGETS {
        insta::assert_snapshot!(target, bundle(target));
    }
}

#[test]
fn snapshots_polyfills_for_lua51() {
    insta::assert_snapshot!("polyfill-lua5.1", bundle_fixture("polyfill", "lua5.1"));
}

#[test]
fn runs_the_lua54_target_in_lua54() {
    let lua = mlua::Lua::new();
    let result: String = lua.load(bundle("lua5.4")).call(()).unwrap();
    assert_eq!(result, EXPECTED);
}

#[test]
#[ignore = "needs lua5.1, lua5.2, lua5.3, lua5.4, luajit and luau on PATH"]
fn runs_on_every_target() {
    let dir = tempfile::tempdir().unwrap();
    for &(fixture, expected) in FIXTURES {
        for target in TARGETS {
            // Lua 5.2 stands in for Factorio, which adds `string.pack` to it.
            if (fixture, target) == ("string_pack", "factorio") {
                continue;
            }
            run_on(dir.path(), fixture, target, expected);
        }
    }
}

fn run_on(dir: &Path, fixture: &str, target: &str, expected: &str) {
    let Some(interpreter) = interpreter(target) else {
        return;
    };
    // Lua 5.1 code that creates globals cannot run in the Redis sandbox,
    // and Luau has neither `module` nor the debug functions its shim needs.
    if fixture == "shims" && (target == "redis" || target == "luau") {
        return;
    }
    let bundle = bundle_fixture(fixture, target);
    let output = if target == "luau" {
        // The luau CLI runs only files, and has neither `dofile` nor `io`.
        let path = dir.join(format!("{fixture}.luau"));
        fs::write(&path, format!("print((function(...)\n{bundle}\nend)())\n")).unwrap();
        Command::new(interpreter).arg(&path).output()
    } else {
        let path = dir.join(format!("{fixture}-{target}.lua"));
        fs::write(&path, bundle).unwrap();
        let script = format!(
            "local write, run = io.write, dofile\n{}write((run({:?})))",
            if target == "redis" { REDIS_SANDBOX } else { "" },
            path.display().to_string()
        );
        Command::new(interpreter).args(["-e", &script]).output()
    }
    .unwrap_or_else(|error| panic!("cannot run {interpreter}: {error}"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{fixture} on {target}: {stderr}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stdout = if target == "luau" {
        stdout.strip_suffix('\n').unwrap_or(&stdout)
    } else {
        &stdout
    };
    assert_eq!(stdout, expected, "{fixture} on {target}");
}
