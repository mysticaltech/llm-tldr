use llm_tldr_rs::{config::OutputMode, output::emit};
use serde::Serialize;

#[derive(Serialize)]
struct Payload {
    ok: bool,
}

#[test]
fn emit_json_and_text_modes() {
    let p = Payload { ok: true };
    emit(&p, OutputMode::Json).expect("json emit");
    emit(&p, OutputMode::Text).expect("text emit");
}
