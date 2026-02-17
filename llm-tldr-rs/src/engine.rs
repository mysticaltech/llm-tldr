use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

use regex::Regex;
use tokio::{
    fs,
    io::{AsyncBufReadExt, BufReader},
};
use tracing::debug;
use walkdir::WalkDir;

use crate::{
    error::{Result, TldrError},
    model::{ExtractResult, FileEntry, SearchHit, Symbol, SymbolKind, TreeResult},
};

const KNOWN_EXTS: &[&str] = &[
    "py", "rs", "js", "ts", "tsx", "go", "java", "c", "cpp", "h", "hpp",
];

pub async fn tree(
    path: &Path,
    exts: &[String],
    show_hidden: bool,
    deterministic: bool,
) -> Result<TreeResult> {
    let mut files = Vec::new();
    collect_tree(path, path, exts, show_hidden, &mut files)?;
    if deterministic {
        files.sort();
    }
    Ok(TreeResult {
        root: path.to_string_lossy().to_string(),
        files,
    })
}

fn collect_tree(
    root: &Path,
    current: &Path,
    exts: &[String],
    show_hidden: bool,
    out: &mut Vec<FileEntry>,
) -> Result<()> {
    let rd = std::fs::read_dir(current).map_err(|source| TldrError::Io {
        path: current.to_path_buf(),
        source,
    })?;
    for item in rd {
        let item = item.map_err(|source| TldrError::Io {
            path: current.to_path_buf(),
            source,
        })?;
        let path = item.path();
        if !show_hidden && is_hidden(&path) {
            continue;
        }
        if !filter_by_ext(&path, exts) {
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .to_string();
        let is_dir = path.is_dir();
        out.push(FileEntry { path: rel, is_dir });
        if is_dir {
            collect_tree(root, &path, exts, show_hidden, out)?;
        }
    }
    Ok(())
}

pub async fn search(
    path: &Path,
    pattern: &str,
    exts: &[String],
    max_results: usize,
    deterministic: bool,
) -> Result<Vec<SearchHit>> {
    let regex = Regex::new(pattern).map_err(|source| TldrError::InvalidRegex {
        pattern: pattern.to_string(),
        source,
    })?;
    let files = candidate_files(path, exts, deterministic);
    let mut hits = Vec::new();

    for file in files {
        let f = fs::File::open(&file)
            .await
            .map_err(|source| TldrError::Io {
                path: file.clone(),
                source,
            })?;
        let mut lines = BufReader::new(f).lines();
        let mut line_no = 0;
        while let Some(line) = lines.next_line().await.map_err(|source| TldrError::Io {
            path: file.clone(),
            source,
        })? {
            line_no += 1;
            if regex.is_match(&line) {
                hits.push(SearchHit {
                    file: file.to_string_lossy().to_string(),
                    line: line_no,
                    text: line,
                });
                if hits.len() >= max_results {
                    return Ok(hits);
                }
            }
        }
    }
    Ok(hits)
}

pub async fn extract(
    file: &Path,
    language: Option<&str>,
    deterministic: bool,
) -> Result<ExtractResult> {
    let lang = language
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| detect_language(file));
    let source = fs::read_to_string(file)
        .await
        .map_err(|source| TldrError::Io {
            path: file.to_path_buf(),
            source,
        })?;
    let mut symbols = extract_symbols(&source, &lang);
    if deterministic {
        symbols.sort();
    }
    Ok(ExtractResult {
        file: file.to_string_lossy().to_string(),
        language: lang,
        symbols,
    })
}

pub fn detect_language(path: &Path) -> String {
    path.extension()
        .and_then(OsStr::to_str)
        .map(|e| {
            match e {
                "py" => "python",
                "rs" => "rust",
                "js" | "jsx" => "javascript",
                "ts" | "tsx" => "typescript",
                "go" => "go",
                "java" => "java",
                _ => "plain",
            }
            .to_string()
        })
        .unwrap_or_else(|| "plain".to_string())
}

fn extract_symbols(source: &str, language: &str) -> Vec<Symbol> {
    let patterns: &[(&str, SymbolKind)] = match language {
        "python" => &[
            (r"^\s*def\s+([A-Za-z_][A-Za-z0-9_]*)", SymbolKind::Function),
            (r"^\s*class\s+([A-Za-z_][A-Za-z0-9_]*)", SymbolKind::Class),
        ],
        "rust" => &[
            (r"^\s*fn\s+([A-Za-z_][A-Za-z0-9_]*)", SymbolKind::Function),
            (r"^\s*impl\s+([A-Za-z_][A-Za-z0-9_]*)", SymbolKind::Class),
        ],
        "javascript" | "typescript" => &[
            (
                r"^\s*function\s+([A-Za-z_][A-Za-z0-9_]*)",
                SymbolKind::Function,
            ),
            (r"^\s*class\s+([A-Za-z_][A-Za-z0-9_]*)", SymbolKind::Class),
        ],
        _ => &[],
    };

    let mut compiled = Vec::new();
    for (pat, kind) in patterns {
        if let Ok(re) = Regex::new(pat) {
            compiled.push((re, kind.clone()));
        }
    }

    let mut symbols = Vec::new();
    for (idx, line) in source.lines().enumerate() {
        for (regex, kind) in &compiled {
            if let Some(caps) = regex.captures(line) {
                if let Some(name) = caps.get(1) {
                    symbols.push(Symbol {
                        kind: kind.clone(),
                        name: name.as_str().to_string(),
                        line: idx + 1,
                        signature: line.trim().to_string(),
                    });
                }
            }
        }
    }

    debug!(count = symbols.len(), "extracted symbols");
    symbols
}

fn candidate_files(path: &Path, exts: &[String], deterministic: bool) -> Vec<PathBuf> {
    let mut files = WalkDir::new(path)
        .into_iter()
        .filter_map(std::result::Result::ok)
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .filter(|p| !is_hidden(p))
        .filter(|p| {
            let ext = p.extension().and_then(OsStr::to_str).unwrap_or_default();
            if exts.is_empty() {
                KNOWN_EXTS.contains(&ext)
            } else {
                exts.iter()
                    .map(|s| s.trim_start_matches('.'))
                    .any(|e| e == ext)
            }
        })
        .collect::<Vec<_>>();
    if deterministic {
        files.sort();
    }
    files
}

fn filter_by_ext(path: &Path, exts: &[String]) -> bool {
    let normalized: Vec<&str> = exts
        .iter()
        .map(|s| s.trim_start_matches('.'))
        .filter(|s| !s.is_empty())
        .collect();
    if normalized.is_empty() {
        return true;
    }
    if path.is_dir() {
        return true;
    }
    let ext = path.extension().and_then(OsStr::to_str).unwrap_or_default();
    normalized.contains(&ext)
}

fn is_hidden(path: &Path) -> bool {
    path.components()
        .any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_language_detection() {
        assert_eq!(detect_language(Path::new("a.py")), "python");
        assert_eq!(detect_language(Path::new("a.unknown")), "plain");
    }

    #[test]
    fn test_hidden_logic() {
        assert!(!is_hidden(Path::new("main.py")));
        assert!(is_hidden(Path::new(".git/config")));
    }

    #[tokio::test]
    async fn test_tree_has_fixture_files() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample");
        let out = tree(&path, &[], false, true).await.expect("tree");
        assert!(!out.files.is_empty());
    }
}
