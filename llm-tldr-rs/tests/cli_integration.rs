use std::path::PathBuf;

use assert_cmd::Command;
use predicates::str::contains;

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample")
}

#[test]
fn tree_json_outputs_files() {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("llm-tldr-rs"));
    cmd.current_dir(fixture_dir())
        .args(["--json", "tree", fixture_dir().to_string_lossy().as_ref()])
        .assert()
        .success()
        .stdout(contains("main.py"));
}

#[test]
fn extract_detects_python_symbol() {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("llm-tldr-rs"));
    cmd.current_dir(fixture_dir())
        .args(["--json", "extract", "main.py"])
        .assert()
        .success()
        .stdout(contains("UserService"));
}
