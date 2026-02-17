use llm_tldr_rs::engine;
use std::path::PathBuf;

#[tokio::test]
async fn extract_snapshot_stable() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample/main.py");
    let result = engine::extract(&path, None, true)
        .await
        .expect("extract should succeed");
    insta::assert_json_snapshot!(result);
}
