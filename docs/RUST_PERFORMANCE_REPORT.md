# Rust Performance Report

## Method
- Benchmarked streaming regex search on fixture corpus using Criterion (`benches/search_bench.rs`).
- Focus area: file traversal + line streaming.

## Optimizations applied
- Async buffered line streaming (`tokio::io::BufReader`) avoids loading full files for search.
- Deterministic mode sorts once after collection.
- Borrowing-heavy pipelines avoid clone-heavy transformations.

## Expected scaling
- Search cost is O(total scanned lines), bounded by max results with early exit.
- Deterministic sort overhead O(n log n) only when explicitly enabled.

## Next optimization candidates
- Parallel extraction with bounded task pool.
- Extension-specific parser plug-ins for higher fidelity at lower false-positive rate.
- Persistent incremental index for repeated queries.
