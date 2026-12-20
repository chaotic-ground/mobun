use std::{path::Path, process::Command};

fn mobun() -> Command {
    Command::new(env!("CARGO_BIN_EXE_mobun"))
}

#[test]
fn creates_the_output_directory() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("dist/app.lua");
    let status = mobun()
        .arg("build")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/simple"))
        .arg("--no-sync")
        .arg("-o")
        .arg(&output)
        .status()
        .unwrap();
    assert!(status.success());
    assert!(output.is_file());
}

#[test]
fn names_the_profile_it_cannot_read() {
    let output = mobun()
        .args(["build", "--target", "missing.toml"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("failed to read missing.toml: "), "{stderr}");
}
