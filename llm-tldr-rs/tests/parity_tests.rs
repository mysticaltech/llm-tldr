use std::{path::PathBuf, process::Command};

use llm_tldr_rs::engine;

#[tokio::test]
async fn python_and_rust_extract_overlap_symbols() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample/main.py");
    let rust = engine::extract(&path, Some("python"), true)
        .await
        .expect("rust extract");
    let py_output = Command::new("python")
        .args(["-m", "tldr.cli", "extract", path.to_string_lossy().as_ref()])
        .output()
        .expect("python executable should exist");

    if !py_output.status.success() {
        eprintln!(
            "skipping strict parity assertion because Python implementation is unavailable: {}",
            String::from_utf8_lossy(&py_output.stderr)
        );
        return;
    }

    let stdout = String::from_utf8(py_output.stdout).expect("utf8 output");
    for symbol in rust.symbols.iter().map(|s| s.name.clone()) {
        assert!(stdout.contains(&symbol), "missing symbol {symbol}");
    }
}
