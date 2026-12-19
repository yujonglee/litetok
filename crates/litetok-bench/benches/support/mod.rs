use criterion::{Criterion, Throughput};
use litetok_bench::{synthetic, Counter, Result};
use serde::Deserialize;
use std::{
    hint::black_box,
    path::{Path, PathBuf},
};

/// `LITETOK_BENCH_*` environment variables.
#[derive(Deserialize)]
pub struct Env {
    pub engine: Option<String>,
    pub model: Option<PathBuf>,
    pub tokenizer: Option<String>,
}

impl Env {
    pub fn load() -> Self {
        envy::prefixed("LITETOK_BENCH_")
            .from_env()
            .unwrap_or_else(|e| panic!("LITETOK_BENCH_*: {e}"))
    }
}

pub fn bench(
    c: &mut Criterion,
    default_engine: &str,
    load: fn(&str, &str, Option<&Path>) -> Result<Counter>,
) {
    let Env {
        engine,
        model,
        tokenizer,
    } = Env::load();
    let engine = engine.unwrap_or_else(|| default_engine.into());
    let tokenizer = tokenizer.unwrap_or_else(|| {
        assert!(
            model.is_none(),
            "set LITETOK_BENCH_TOKENIZER to label the model file"
        );
        "cl100k_base".into()
    });

    for (case, count) in [("repeat", 1), ("replay", 32)] {
        let mut group = c.benchmark_group(format!("{engine}/{tokenizer}/{case}"));
        for limit in [256, 1024, 16384] {
            let prompts: Vec<_> = (0..count).map(|i| synthetic(i, limit)).collect();
            let bytes: usize = prompts.iter().map(String::len).sum();
            group.throughput(Throughput::Bytes(bytes as u64));
            let mut warmed_counter = None;
            group.bench_function(limit.to_string(), |b| {
                let counter = warmed_counter.get_or_insert_with(|| {
                    let mut counter = load(&engine, &tokenizer, model.as_deref())
                        .unwrap_or_else(|e| panic!("loading {engine}/{tokenizer}: {e}"));
                    for prompt in &prompts {
                        counter(prompt).unwrap();
                    }
                    counter
                });
                b.iter(|| {
                    for prompt in &prompts {
                        black_box(counter(black_box(prompt.as_str())).unwrap());
                    }
                });
            });
        }
        group.finish();
    }
    growing(c, &format!("{engine}/{tokenizer}/growing/full"), || {
        let mut counter = load(&engine, &tokenizer, model.as_deref()).unwrap();
        Box::new(move |conversation| {
            for (request, _) in conversation.requests() {
                black_box(counter(black_box(request)).unwrap());
            }
        })
    });
}

/// A pre-serialized append-only conversation. The first request includes the
/// 8 KiB system prefix and the first turn. Each turn adds up to 1 KiB of text.
pub struct Conversation {
    text: String,
    ends: Vec<usize>,
}

impl Conversation {
    fn new(turns: usize) -> Self {
        let mut text = synthetic(0, 8192);
        let mut ends = Vec::with_capacity(turns);
        for turn in 1..=turns {
            text.push_str(&synthetic(turn, 1024));
            ends.push(text.len());
        }
        Self { text, ends }
    }

    pub fn requests(&self) -> impl Iterator<Item = (&str, &str)> {
        let mut start = 0;
        self.ends.iter().map(move |&end| {
            let suffix = &self.text[start..end];
            start = end;
            (&self.text[..end], suffix)
        })
    }
}

type Replay = Box<dyn FnMut(&Conversation)>;

pub fn growing(c: &mut Criterion, group: &str, setup: impl Fn() -> Replay) {
    let mut group = c.benchmark_group(group);
    for turns in [1, 8, 32, 64] {
        let mut state = None;
        group.bench_function(turns.to_string(), |b| {
            let (conversation, replay) = state.get_or_insert_with(|| {
                let conversation = Conversation::new(turns);
                let mut run = setup();
                run(&conversation); // Warm the underlying tokenizer before measurement.
                (conversation, run)
            });
            b.iter(|| replay(black_box(conversation)));
        });
    }
    group.finish();
}
