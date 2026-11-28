use std::path::Path;
use std::process::Command;

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_victi-config")).args(args).output().unwrap()
}

fn files(n: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/files").join(n).display().to_string()
}

#[test]
fn check_good_and_bad() {
    let ok = run(&["check", &files("good-victi.toml"), &files("good-metator.toml")]);
    assert!(ok.status.success());
    let bad = run(&["check", &files("good-victi.toml"), &files("bad-metator-key.toml")]);
    assert!(!bad.status.success());
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(stderr.contains("bad-metator-key.toml:4:"), "{stderr}");
}

#[test]
fn defaults_prints_the_file() {
    let out = run(&["defaults", "metator"]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("[[bindings]]"));
    assert!(!run(&["defaults", "nope"]).status.success());
}
