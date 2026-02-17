use std::{
    env, fs,
    path::{Path, PathBuf},
};

use serde::Deserialize;

use crate::error::{Result, TldrError};

#[derive(Debug, Clone, Deserialize, Default)]
pub struct FileConfig {
    pub default_project: Option<PathBuf>,
    pub output: Option<OutputMode>,
    pub deterministic: Option<bool>,
    pub max_results: Option<usize>,
    pub log_json: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Copy)]
#[serde(rename_all = "lowercase")]
pub enum OutputMode {
    Text,
    Json,
}

#[derive(Debug, Clone)]
pub struct RuntimeConfig {
    pub default_project: PathBuf,
    pub output: OutputMode,
    pub deterministic: bool,
    pub max_results: usize,
    pub log_json: bool,
}

impl RuntimeConfig {
    pub fn load(
        config_path: Option<&Path>,
        json_flag: bool,
        deterministic_flag: bool,
    ) -> Result<Self> {
        let file_cfg = load_file_config(config_path)?;
        let default_project = env::var("TLDR_RS_PROJECT")
            .ok()
            .map(PathBuf::from)
            .or(file_cfg.default_project)
            .unwrap_or_else(|| PathBuf::from("."));

        let output = if json_flag {
            OutputMode::Json
        } else if let Ok(out) = env::var("TLDR_RS_FORMAT") {
            parse_output_mode(&out)
        } else {
            file_cfg.output.unwrap_or(OutputMode::Text)
        };

        let deterministic = if deterministic_flag {
            true
        } else if let Ok(val) = env::var("TLDR_RS_DETERMINISTIC") {
            matches!(val.as_str(), "1" | "true" | "yes")
        } else {
            file_cfg.deterministic.unwrap_or(false)
        };

        let max_results = env::var("TLDR_RS_MAX_RESULTS")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .or(file_cfg.max_results)
            .unwrap_or(100);

        let log_json = env::var("TLDR_RS_LOG_JSON")
            .ok()
            .map(|v| matches!(v.as_str(), "1" | "true" | "yes"))
            .or(file_cfg.log_json)
            .unwrap_or(false);

        Ok(Self {
            default_project,
            output,
            deterministic,
            max_results,
            log_json,
        })
    }
}

fn load_file_config(config_path: Option<&Path>) -> Result<FileConfig> {
    let path = config_path
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| PathBuf::from(".tldr-rs.toml"));
    if !path.exists() {
        return Ok(FileConfig::default());
    }
    let raw = fs::read_to_string(&path).map_err(|source| TldrError::Io {
        path: path.clone(),
        source,
    })?;
    toml::from_str(&raw).map_err(|source| TldrError::ConfigParse { path, source })
}

fn parse_output_mode(value: &str) -> OutputMode {
    match value {
        "json" => OutputMode::Json,
        _ => OutputMode::Text,
    }
}
