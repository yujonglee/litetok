//! The public litetok calls that the `count` benchmarks do not cover: exact counting, the
//! single-user request estimator, chat messages, and text shapes that exercise the SIMD ASCII
//! fast path separately from multibyte UTF-8. `count` measures `count_estimate` on mixed text;
//! every tokenizer runs the same estimator with its own weights.

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use litetok::{Framing, Message, Messages, Tokenizer};
use litetok_bench::synthetic;
use std::hint::black_box;

const SIZES: [usize; 2] = [1024, 16384];

fn repeated(sample: &str, limit: usize) -> String {
    let mut text = String::with_capacity(limit + sample.len());
    while text.len() < limit {
        text.push_str(sample);
    }
    let mut end = limit.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    text
}

fn exact(c: &mut Criterion) {
    let mut group = c.benchmark_group("exact");
    for tokenizer in Tokenizer::all().filter(|t| t.supports_exact()) {
        for size in SIZES {
            let text = synthetic(0, size);
            group.throughput(Throughput::Bytes(text.len() as u64));
            let mut warmed = false;
            group.bench_with_input(
                BenchmarkId::new(tokenizer.name(), size),
                text.as_str(),
                |b, text| {
                    if !warmed {
                        // Build the vocabulary lazily so isolated CodSpeed processes only
                        // initialize the tokenizer they measure.
                        tokenizer.count_exact("warm up").unwrap();
                        warmed = true;
                    }
                    b.iter(|| tokenizer.count_exact(black_box(text)).unwrap());
                },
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
    let tokenizer = Tokenizer::from_name("o200k_base").unwrap();
    c.bench_function("messages/o200k_base/16", |b| {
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
        b.iter(|| tokenizer.count_estimate(black_box(chat)));
    });
}

/// Separates the SIMD ASCII fast path from 2-byte Latin-1 and multibyte CJK/emoji UTF-8.
fn shapes(c: &mut Criterion) {
    const SAMPLES: &[(&str, &str)] = &[
        (
            "ascii",
            "The quick brown fox jumps over the lazy dog, 12345 times! fn foo(bar: usize) -> usize { bar + 1 }\n",
        ),
        (
            "latin1",
            "Le café déjà vu coûte 12345 francs, señor! Über naïve résumé avec unités et dates.\n",
        ),
        (
            "cjk",
            "서울의 오늘 날씨는 어떤가요? 東京の気温を確認してください。🚲 → 🚉 08:45\n",
        ),
    ];
    let tokenizer = Tokenizer::from_name("o200k_base").unwrap();
    let mut group = c.benchmark_group("shapes");
    for &(shape, sample) in SAMPLES {
        for size in SIZES {
            let text = repeated(sample, size);
            group.throughput(Throughput::Bytes(text.len() as u64));
            group.bench_with_input(BenchmarkId::new(shape, size), text.as_str(), |b, text| {
                b.iter(|| tokenizer.count_estimate(black_box(text)));
            });
        }
    }
    group.finish();
}

criterion_group!(benches, exact, request, messages, shapes);
criterion_main!(benches);
