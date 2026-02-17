use criterion::{criterion_group, criterion_main, Criterion};
use llm_tldr_rs::engine;
use tokio::runtime::Runtime;

fn benchmark_search(c: &mut Criterion) {
    let rt = Runtime::new().expect("runtime");
    c.bench_function("search_fixture", |b| {
        b.iter(|| {
            rt.block_on(async {
                let _ = engine::search(
                    std::path::Path::new("tests/fixtures/sample"),
                    "login",
                    &[],
                    20,
                    true,
                )
                .await
                .expect("search");
            });
        })
    });
}

criterion_group!(benches, benchmark_search);
criterion_main!(benches);
