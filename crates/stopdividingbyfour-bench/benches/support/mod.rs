//! Shared by the stable and standalone nightly count targets.
use criterion::{Criterion, Throughput};
use std::{
    env,
    hint::black_box,
    path::{Path, PathBuf},
};
use stopdividingbyfour_bench::{fixtures::Conversation, synthetic, Counter, Result};

pub struct Selection {
    pub engine: String,
    pub tokenizer: String,
    model: Option<PathBuf>,
}

impl Selection {
    pub fn new(engine: &str) -> Self {
        Self {
            engine: engine.into(),
            tokenizer: "cl100k_base".into(),
            model: None,
        }
    }

    pub fn from_env(default_engine: &str) -> Self {
        let mut selection = Self::new(default_engine);
        if let Ok(engine) = env::var("STOPDIVIDINGBYFOUR_BENCH_ENGINE") {
            selection.engine = engine;
        }
        selection.model = env::var_os("STOPDIVIDINGBYFOUR_BENCH_MODEL").map(PathBuf::from);
        if let Ok(name) = env::var("STOPDIVIDINGBYFOUR_BENCH_TOKENIZER") {
            selection.tokenizer = name;
        } else {
            assert!(
                selection.model.is_none(),
                "set STOPDIVIDINGBYFOUR_BENCH_TOKENIZER to label the model file"
            );
        }
        selection
    }
}

pub fn bench(
    c: &mut Criterion,
    selection: &Selection,
    load: fn(&str, &str, Option<&Path>) -> Result<Counter>,
) {
    let Selection {
        engine,
        tokenizer,
        model,
    } = selection;
    let label = format!("{engine}/{tokenizer}");
    let counter = || {
        load(engine, tokenizer, model.as_deref()).unwrap_or_else(|e| panic!("loading {label}: {e}"))
    };

    prompts(c, &label, counter);
    growing(c, &format!("{label}/growing/full"), || {
        let mut count = counter();
        Box::new(move |conversation| {
            for (request, _) in conversation.requests() {
                black_box(count(black_box(request)).unwrap());
            }
        })
    });
}

fn prompts(c: &mut Criterion, label: &str, load: impl Fn() -> Counter) {
    for (case, count) in [("repeat", 1), ("replay", 32)] {
        let mut group = c.benchmark_group(format!("{label}/{case}"));
        for limit in [256, 1024, 16384] {
            let prompts: Vec<_> = (0..count).map(|i| synthetic(i, limit)).collect();
            let bytes: usize = prompts.iter().map(String::len).sum();
            group.throughput(Throughput::Bytes(bytes as u64));
            let mut warmed_counter = None;
            group.bench_function(limit.to_string(), |b| {
                let counter = warmed_counter.get_or_insert_with(|| {
                    let mut counter = load();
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
