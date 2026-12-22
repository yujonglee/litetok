//! One iteration processes a warm prompt set or a complete growing conversation.
mod support;

use criterion::{criterion_group, criterion_main, Criterion};
use std::hint::black_box;
use stopdividingbyfour::{PrefixEstimate, TextTokenizer};
use support::Selection;

fn count(c: &mut Criterion) {
    // CI and the docs snapshot use the stopdividingbyfour-only build. Local comparisons
    // opt into environment overrides through the default engines feature.
    let selection = if cfg!(feature = "engines") {
        Selection::from_env("stopdividingbyfour")
    } else {
        Selection::new("stopdividingbyfour")
    };
    support::bench(c, &selection, stopdividingbyfour_bench::engines::load);
    if selection.engine == "stopdividingbyfour" {
        let tokenizer = TextTokenizer::from_name(&selection.tokenizer).unwrap();
        let group = format!("stopdividingbyfour/{}/growing", selection.tokenizer);
        verified(c, &group, tokenizer);
        append(c, &group, tokenizer);
    }
}

fn append(c: &mut Criterion, group: &str, tokenizer: TextTokenizer) {
    support::growing(c, &format!("{group}/append"), || {
        Box::new(move |conversation| {
            let mut prefix = tokenizer.prefix();
            for (_, suffix) in conversation.requests() {
                prefix.append(black_box(suffix));
                black_box(prefix.estimate());
            }
        })
    });
}

fn verified(c: &mut Criterion, group: &str, tokenizer: TextTokenizer) {
    support::growing(c, &format!("{group}/verified"), || {
        let mut check = VerifiedPrefix::new(tokenizer);
        for text in [
            "",
            "hi 🐾",
            "hi 🐾 again",
            "hi 🐾 again",
            "hi",
            "edited",
            "",
            "1234",
        ] {
            assert_eq!(check.count(text), tokenizer.count_estimate(text));
        }
        Box::new(move |conversation| {
            let mut cache = VerifiedPrefix::new(tokenizer);
            for (request, _) in conversation.requests() {
                black_box(cache.count(black_box(request)));
            }
        })
    });
}

// One entry per active conversation. The stored bytes belong to the cache,
// independent of the input buffer for the current request.
struct VerifiedPrefix {
    tokenizer: TextTokenizer,
    previous: String,
    state: PrefixEstimate,
}

impl VerifiedPrefix {
    fn new(tokenizer: TextTokenizer) -> Self {
        Self {
            tokenizer,
            previous: String::new(),
            state: tokenizer.prefix(),
        }
    }

    fn count(&mut self, request: &str) -> usize {
        if let Some(suffix) = request.strip_prefix(self.previous.as_str()) {
            self.state.append(suffix);
            self.previous.push_str(suffix);
        } else {
            self.state = self.tokenizer.prefix();
            self.state.append(request);
            self.previous.clear();
            self.previous.push_str(request);
        }
        self.state.estimate()
    }
}

criterion_group!(benches, count);
criterion_main!(benches);
