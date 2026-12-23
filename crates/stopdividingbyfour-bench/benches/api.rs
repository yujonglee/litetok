//! One call per iteration. Multi-request workloads live in the count target.

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use std::hint::black_box;
use stopdividingbyfour::{Framing, Message, Messages, TextTokenizer};
use stopdividingbyfour_bench::fixtures::{repeated, synthetic};

const SIZES: [usize; 2] = [1024, 16384];

fn exact(c: &mut Criterion) {
    let mut group = c.benchmark_group("exact");
    // Registry additions should not silently expand the regression suite.
    for name in ["cl100k_base", "o200k_base"] {
        let tokenizer = TextTokenizer::from_name(name).unwrap();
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
    let estimator = &stopdividingbyfour::request_model("claude-sonnet-5-5")
        .unwrap()
        .estimator;
    group.bench_with_input(
        BenchmarkId::new(estimator.id.as_str(), 1024),
        text.as_str(),
        |b, text| b.iter(|| estimator.estimate(black_box(text)).unwrap()),
    );
    group.finish();
}

/// A 16-message chat with OpenAI framing, about 8 KiB of content.
fn messages(c: &mut Criterion) {
    let tokenizer = TextTokenizer::from_name("o200k_base").unwrap();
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
    let tokenizer = TextTokenizer::from_name("o200k_base").unwrap();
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

fn chat_completions(c: &mut Criterion) {
    // Some malformed fixtures exceed serde_json's nesting limit. Borrow
    // the original JSON and time only the public request call.
    #[derive(serde::Deserialize)]
    struct Case<'a> {
        benchmark: Option<&'a str>,
        #[serde(borrow)]
        body: &'a serde_json::value::RawValue,
    }
    let cases: Vec<Case> = serde_json::from_str(include_str!(
        "../../stopdividingbyfour-providers/tests/requests.json"
    ))
    .unwrap();
    let mut group = c.benchmark_group("chat_completions");
    for case in cases {
        if let Some(id) = case.benchmark {
            group.bench_with_input(id, case.body.get(), |b, body| {
                b.iter(|| {
                    black_box(
                        stopdividingbyfour::providers::estimate_chat_completions(black_box(body))
                            .unwrap(),
                    )
                });
            });
        }
    }
    group.finish();
}

criterion_group!(benches, exact, request, messages, shapes, chat_completions);
criterion_main!(benches);
