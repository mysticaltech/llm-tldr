use serde::Serialize;

use crate::{config::OutputMode, error::Result};

pub fn emit<T: Serialize>(value: &T, mode: OutputMode) -> Result<()> {
    match mode {
        OutputMode::Json => println!("{}", serde_json::to_string_pretty(value)?),
        OutputMode::Text => println!("{}", serde_json::to_string_pretty(value)?),
    }
    Ok(())
}
