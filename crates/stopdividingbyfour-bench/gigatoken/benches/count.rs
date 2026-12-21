#[path = "../../benches/support/mod.rs"]
mod support;

use criterion::{criterion_group, criterion_main, Criterion};

fn count(c: &mut Criterion) {
    let selection = support::Selection::from_env("gigatoken");
    support::bench(c, &selection, stopdividingbyfour_bench_gigatoken::load);
}

criterion_group!(benches, count);
criterion_main!(benches);
