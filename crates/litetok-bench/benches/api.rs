//! The public litetok calls that the `count` benchmarks do not cover: exact counting, the
//! single-user request estimator, and chat messages. `count` measures `count_estimate` itself;
//! every tokenizer runs the same estimator with its own weights.

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use litetok::{Framing, Message, Messages, Tokenizer};
use litetok_bench::synthetic;
use std::hint::black_box;

const SIZES: [usize; 2] = [1024, 16384];

fn exact(c: &mut Criterion) {
    let mut group = c.benchmark_group("exact");
    for tokenizer in Tokenizer::all().filter(|t| t.supports_exact()) {
        // Builds the vocabulary outside the measurement.
        tokenizer.count_exact("warm up").unwrap();
        for size in SIZES {
            let text = synthetic(0, size);
            group.throughput(Throughput::Bytes(text.len() as u64));
            group.bench_with_input(
                BenchmarkId::new(tokenizer.name(), size),
                text.as_str(),
                |b, text| b.iter(|| tokenizer.count_exact(black_box(text)).unwrap()),
            );
        }
    }
    group.finish();
}

fn request(c: &mut Criterion) {
    let mut group = c.benchmark_group("request");
    let text = synthetic(0, 1024);
    group.throughput(Throughput::Bytes(text.len() as u64));
    for estimator in litetok::request_estimators() {
        group.bench_with_input(
            BenchmarkId::new(estimator.id.as_str(), text.len()),
            text.as_str(),
            |b, text| b.iter(|| estimator.estimate(black_box(text)).unwrap()),
        );
    }
    group.finish();
}

/// A 16-message chat with OpenAI framing, about 8 KiB of content.
fn messages(c: &mut Criterion) {
    let contents: Vec<String> = (0..16).map(|i| synthetic(i, 512)).collect();
    let messages: Vec<Message> = contents
        .iter()
        .enumerate()
        .map(|(i, content)| Message {
            role: if i % 2 == 0 { "user" } else { "assistant" },
            name: None,
            content,
        })
        .collect();
    let chat = Messages {
        messages: &messages,
        framing: Framing::OPENAI,
    };
    let tokenizer = Tokenizer::from_name("o200k_base").unwrap();
    c.bench_function("messages/o200k_base/16", |b| {
        b.iter(|| tokenizer.count_estimate(black_box(chat)))
    });
}

criterion_group!(benches, exact, request, messages);
criterion_main!(benches);
