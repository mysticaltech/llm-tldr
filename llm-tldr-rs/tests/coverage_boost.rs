use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};

use llm_tldr_rs::{
    api::get_with_retry,
    cli::{run_with, Cli, Command},
    config::{OutputMode, RuntimeConfig},
    engine,
};
use serial_test::serial;
use tempfile::tempdir;

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample")
}

fn spawn_server(
    responder: impl Fn(usize) -> String + Send + Sync + 'static,
) -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind listener");
    let addr = listener.local_addr().expect("local addr");
    let counter = Arc::new(AtomicUsize::new(0));
    let c2 = Arc::clone(&counter);
    let responder = Arc::new(responder);

    thread::spawn(move || {
        for stream in listener.incoming().take(4) {
            let mut stream = stream.expect("stream");
            let mut buf = [0_u8; 1024];
            let _ = stream.read(&mut buf);
            let n = c2.fetch_add(1, Ordering::SeqCst) + 1;
            let response = responder(n);
            let _ = stream.write_all(response.as_bytes());
        }
    });

    (format!("http://{}", addr), counter)
}

#[tokio::test]
async fn api_success_status_parses_json() {
    let out = get_with_retry("mock://ok", 2, 1)
        .await
        .expect("request should succeed");
    assert!(out.ok);
}

#[tokio::test]
async fn api_retriable_status_uses_retry_path() {
    let out = get_with_retry("mock://retriable", 2, 1)
        .await
        .expect("request should complete");
    assert!(!out.ok);
    assert!(out.message.contains("503"));
}

#[tokio::test]
async fn api_non_success_without_retry_returns_false() {
    let out = get_with_retry("mock://missing", 1, 1)
        .await
        .expect("request should complete");
    assert!(!out.ok);
    assert!(out.message.contains("404"));
}

#[tokio::test]
async fn api_retry_budget_exhaustion_returns_message() {
    let out = get_with_retry("mock://ok", 0, 1)
        .await
        .expect("zero attempts returns status");
    assert!(!out.ok);
    assert!(out.message.contains("retry budget exhausted"));
}

#[test]
#[serial]
fn config_loads_from_file_env_and_flags() {
    let dir = tempdir().expect("tempdir");
    let cfg_path = dir.path().join(".tldr-rs.toml");
    fs::write(
        &cfg_path,
        r#"
            default_project = "./abc"
            output = "json"
            deterministic = true
            max_results = 7
            log_json = true
        "#,
    )
    .expect("write config");

    std::env::set_var("TLDR_RS_PROJECT", "./from_env");
    std::env::set_var("TLDR_RS_FORMAT", "text");
    std::env::set_var("TLDR_RS_DETERMINISTIC", "yes");
    std::env::set_var("TLDR_RS_MAX_RESULTS", "11");
    std::env::set_var("TLDR_RS_LOG_JSON", "1");

    let loaded = RuntimeConfig::load(Some(&cfg_path), false, false).expect("load config");
    assert_eq!(loaded.default_project, PathBuf::from("./from_env"));
    assert!(matches!(loaded.output, OutputMode::Text));
    assert!(loaded.deterministic);
    assert_eq!(loaded.max_results, 11);
    assert!(loaded.log_json);

    std::env::remove_var("TLDR_RS_PROJECT");
    std::env::remove_var("TLDR_RS_FORMAT");
    std::env::remove_var("TLDR_RS_DETERMINISTIC");
    std::env::remove_var("TLDR_RS_MAX_RESULTS");
    std::env::remove_var("TLDR_RS_LOG_JSON");
}

#[test]
fn config_invalid_toml_fails() {
    let dir = tempdir().expect("tempdir");
    let cfg_path = dir.path().join("bad.toml");
    fs::write(&cfg_path, "not = [valid").expect("write invalid config");
    let err = RuntimeConfig::load(Some(&cfg_path), false, false).expect_err("must fail");
    assert!(format!("{err}").contains("config parse error"));
}

#[tokio::test]
async fn engine_tree_search_extract_cover_paths() {
    let dir = tempfile::Builder::new()
        .prefix("covdir")
        .tempdir_in(".")
        .expect("tempdir");
    let root = dir.path();
    fs::write(root.join("a.py"), "def alpha():\n    return 1\n").expect("write py");
    fs::write(root.join("b.rs"), "fn beta() -> i32 { 2 }\n").expect("write rs");
    fs::write(root.join("c.js"), "function gamma() { return 3; }\n").expect("write js");
    fs::create_dir(root.join(".hidden")).expect("hidden dir");
    fs::write(
        root.join(".hidden").join("d.py"),
        "def hidden():\n    pass\n",
    )
    .expect("hidden file");

    let tree_visible = engine::tree(root, &[], false, true).await.expect("tree");
    assert!(tree_visible.files.iter().any(|f| f.path == "a.py"));
    assert!(!tree_visible.files.iter().any(|f| f.path.contains("hidden")));

    let tree_all = engine::tree(root, &[], true, true)
        .await
        .expect("tree hidden");
    assert!(tree_all.files.iter().any(|f| f.path.contains("hidden")));

    let rs_only = engine::tree(root, &[".rs".to_string()], true, true)
        .await
        .expect("tree ext");
    assert!(rs_only.files.iter().any(|f| f.path == "b.rs"));
    assert!(!rs_only.files.iter().any(|f| f.path == "a.py"));

    let hits = engine::search(root, "alpha", &[], 10, true)
        .await
        .expect("search");
    assert_eq!(hits.len(), 1);

    let limited = engine::search(root, "return", &[], 1, true)
        .await
        .expect("search limited");
    assert_eq!(limited.len(), 1);

    let invalid = engine::search(root, "(", &[], 10, true).await;
    assert!(invalid.is_err());

    let py_extract = engine::extract(&root.join("a.py"), None, true)
        .await
        .expect("extract py");
    assert!(py_extract.symbols.iter().any(|s| s.name == "alpha"));

    let rs_extract = engine::extract(&root.join("b.rs"), None, true)
        .await
        .expect("extract rs");
    assert!(rs_extract.symbols.iter().any(|s| s.name == "beta"));

    let js_extract = engine::extract(&root.join("c.js"), None, true)
        .await
        .expect("extract js");
    assert!(js_extract.symbols.iter().any(|s| s.name == "gamma"));

    assert_eq!(
        engine::detect_language(PathBuf::from("x.jsx").as_path()),
        "javascript"
    );
    assert_eq!(
        engine::detect_language(PathBuf::from("x.tsx").as_path()),
        "typescript"
    );
}

#[tokio::test]
async fn run_with_covers_remaining_cli_commands() {
    let fixture = fixture_dir();
    let cfg = RuntimeConfig {
        default_project: fixture.clone(),
        output: OutputMode::Json,
        deterministic: true,
        max_results: 5,
        log_json: false,
    };

    run_with(
        Cli {
            config: None,
            json: true,
            deterministic: false,
            project: Some(fixture.clone()),
            log_json: false,
            command: Command::Search {
                pattern: "login".to_string(),
                path: None,
                ext: vec![],
                max: Some(3),
            },
        },
        cfg.clone(),
    )
    .await
    .expect("cli search");

    run_with(
        Cli {
            config: None,
            json: true,
            deterministic: false,
            project: Some(fixture.clone()),
            log_json: false,
            command: Command::Structure {
                path: None,
                ext: vec![],
            },
        },
        cfg.clone(),
    )
    .await
    .expect("cli structure");

    run_with(
        Cli {
            config: None,
            json: true,
            deterministic: false,
            project: Some(fixture.clone()),
            log_json: false,
            command: Command::Extract {
                file: fixture.join("main.py"),
                lang: Some("python".to_string()),
            },
        },
        cfg,
    )
    .await
    .expect("cli extract");
}

#[tokio::test]
async fn cli_health_command_works() {
    std::env::set_var("NO_PROXY", "*");
    let (url, _) = spawn_server(|_| {
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{\"ok\":true,\"message\":\"healthy\"}"
            .to_string()
    });

    let cfg = RuntimeConfig {
        default_project: fixture_dir(),
        output: OutputMode::Json,
        deterministic: true,
        max_results: 5,
        log_json: false,
    };

    run_with(
        Cli {
            config: None,
            json: true,
            deterministic: false,
            project: None,
            log_json: false,
            command: Command::Health { url, attempts: 2 },
        },
        cfg,
    )
    .await
    .expect("cli health");

    tokio::time::sleep(Duration::from_millis(10)).await;
}

#[test]
#[serial]
fn config_defaults_and_flag_override_branches() {
    std::env::remove_var("TLDR_RS_PROJECT");
    std::env::remove_var("TLDR_RS_FORMAT");
    std::env::remove_var("TLDR_RS_DETERMINISTIC");
    std::env::remove_var("TLDR_RS_MAX_RESULTS");
    std::env::remove_var("TLDR_RS_LOG_JSON");

    let loaded = RuntimeConfig::load(None, false, true).expect("default load");
    assert!(matches!(loaded.output, OutputMode::Text));
    assert!(loaded.deterministic);
}

#[test]
fn config_directory_path_returns_io_error() {
    let dir = tempdir().expect("tempdir");
    let err =
        RuntimeConfig::load(Some(dir.path()), false, false).expect_err("dir read should fail");
    assert!(format!("{err}").contains("io error"));
}

#[tokio::test]
async fn engine_missing_paths_surface_io_errors() {
    let missing = PathBuf::from("definitely_missing_dir_12345");
    let err = engine::tree(&missing, &[], false, true)
        .await
        .expect_err("missing dir should error");
    assert!(format!("{err}").contains("io error"));

    let extract_err = engine::extract(PathBuf::from("missing.py").as_path(), None, true)
        .await
        .expect_err("missing file should error");
    assert!(format!("{extract_err}").contains("io error"));

    let dir = tempfile::Builder::new()
        .prefix("covplain")
        .tempdir_in(".")
        .expect("tempdir");
    std::fs::write(dir.path().join("note.txt"), "hello").expect("write plain");
    let out = engine::extract(&dir.path().join("note.txt"), Some("plain"), true)
        .await
        .expect("extract plain");
    assert!(out.symbols.is_empty());
}

#[tokio::test]
async fn cli_uses_config_output_when_json_flag_false() {
    let fixture = fixture_dir();
    let cfg = RuntimeConfig {
        default_project: fixture.clone(),
        output: OutputMode::Text,
        deterministic: true,
        max_results: 3,
        log_json: false,
    };

    run_with(
        Cli {
            config: None,
            json: false,
            deterministic: false,
            project: Some(fixture),
            log_json: false,
            command: Command::Tree {
                path: None,
                ext: vec![],
                show_hidden: false,
            },
        },
        cfg,
    )
    .await
    .expect("cli tree text mode");
}
