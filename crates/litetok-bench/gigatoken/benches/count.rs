#[path = "../../benches/support/mod.rs"]
mod support;

use criterion::{criterion_group, criterion_main, Criterion};

fn count(c: &mut Criterion) {
    support::bench(c, "gigatoken", litetok_bench_gigatoken::load);
}

criterion_group!(benches, count);
criterion_main!(benches);
