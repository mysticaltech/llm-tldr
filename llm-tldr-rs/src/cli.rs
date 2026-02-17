use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use crate::{
    api::get_with_retry,
    config::{OutputMode, RuntimeConfig},
    engine,
    error::Result,
    output::emit,
};

#[derive(Debug, Parser)]
#[command(name = "tldr-rs", about = "Rust-native TLDR CLI")]
pub struct Cli {
    #[arg(long)]
    pub config: Option<PathBuf>,
    #[arg(long)]
    pub json: bool,
    #[arg(long)]
    pub deterministic: bool,
    #[arg(long)]
    pub project: Option<PathBuf>,
    #[arg(long)]
    pub log_json: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    Tree {
        path: Option<PathBuf>,
        #[arg(long)]
        ext: Vec<String>,
        #[arg(long)]
        show_hidden: bool,
    },
    Search {
        pattern: String,
        path: Option<PathBuf>,
        #[arg(long)]
        ext: Vec<String>,
        #[arg(long)]
        max: Option<usize>,
    },
    Structure {
        path: Option<PathBuf>,
        #[arg(long)]
        ext: Vec<String>,
    },
    Extract {
        file: PathBuf,
        #[arg(long)]
        lang: Option<String>,
    },
    Health {
        #[arg(long)]
        url: String,
        #[arg(long, default_value_t = 3)]
        attempts: usize,
    },
}

pub async fn run() -> Result<()> {
    let cli = Cli::parse();
    let cfg = RuntimeConfig::load(cli.config.as_deref(), cli.json, cli.deterministic)?;
    init_tracing(cli.log_json || cfg.log_json);
    run_with(cli, cfg).await
}

pub async fn run_with(cli: Cli, cfg: RuntimeConfig) -> Result<()> {
    let project = cli.project.unwrap_or(cfg.default_project);
    let deterministic = cfg.deterministic;
    let output = if cli.json {
        OutputMode::Json
    } else {
        cfg.output
    };

    match cli.command {
        Command::Tree {
            path,
            ext,
            show_hidden,
        } => {
            let root = path.unwrap_or(project);
            let result = engine::tree(Path::new(&root), &ext, show_hidden, deterministic).await?;
            emit(&result, output)?;
        }
        Command::Search {
            pattern,
            path,
            ext,
            max,
        } => {
            let root = path.unwrap_or(project);
            let result = engine::search(
                Path::new(&root),
                &pattern,
                &ext,
                max.unwrap_or(cfg.max_results),
                deterministic,
            )
            .await?;
            emit(&result, output)?;
        }
        Command::Structure { path, ext } => {
            let root = path.unwrap_or(project);
            let files = engine::tree(Path::new(&root), &ext, false, deterministic).await?;
            let mut out = Vec::new();
            for entry in files.files.into_iter().filter(|e| !e.is_dir) {
                let file = Path::new(&root).join(&entry.path);
                let item = engine::extract(&file, None, deterministic).await?;
                if !item.symbols.is_empty() {
                    out.push(item);
                }
            }
            emit(&out, output)?;
        }
        Command::Extract { file, lang } => {
            let result = engine::extract(&file, lang.as_deref(), deterministic).await?;
            emit(&result, output)?;
        }
        Command::Health { url, attempts } => {
            let result = get_with_retry(&url, attempts, 100).await?;
            emit(&result, output)?;
        }
    }

    Ok(())
}

fn init_tracing(log_json: bool) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let registry = tracing_subscriber::registry().with(filter);
    if log_json {
        registry
            .with(tracing_subscriber::fmt::layer().json())
            .init();
    } else {
        registry.with(tracing_subscriber::fmt::layer()).init();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RuntimeConfig;

    #[tokio::test]
    async fn run_with_tree_works() {
        let cfg = RuntimeConfig {
            default_project: PathBuf::from("tests/fixtures/sample"),
            output: OutputMode::Json,
            deterministic: true,
            max_results: 100,
            log_json: false,
        };
        let cli = Cli {
            config: None,
            json: true,
            deterministic: true,
            project: None,
            log_json: false,
            command: Command::Tree {
                path: Some(PathBuf::from("tests/fixtures/sample")),
                ext: vec![],
                show_hidden: false,
            },
        };
        run_with(cli, cfg).await.expect("run_with tree");
    }
}
