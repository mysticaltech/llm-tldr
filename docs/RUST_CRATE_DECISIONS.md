# Rust Crate Decisions

## Selected
- `clap`: typed CLI with env support and subcommand ergonomics.
- `serde` / `serde_json`: stable structured output contracts.
- `tokio`: async file IO + non-blocking streaming search.
- `reqwest`: resilient HTTP client for retried API health checks.
- `thiserror`: typed domain errors without `anyhow` erosion.
- `tracing` + `tracing-subscriber`: structured logging in text/JSON.
- `regex`: high-performance symbol extraction and search matching.
- `walkdir`: deterministic recursive traversal.
- `toml`: config file ingestion.
- `insta`: snapshot stability checks.
- `proptest`: malformed input/property testing.
- `criterion`: benchmark harness.

## Deferred / Not used
- `rayon`: async IO path already hides latency; no CPU-heavy stage yet.
- `anyhow`: avoided to preserve strongly typed error boundaries.
