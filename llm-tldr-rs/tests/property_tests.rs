use llm_tldr_rs::engine;
use proptest::prelude::*;
use std::path::Path;

proptest! {
    #[test]
    fn detect_language_never_panics(name in "[a-zA-Z0-9_\\.-]{1,40}") {
        let _ = engine::detect_language(Path::new(&name));
    }
}
