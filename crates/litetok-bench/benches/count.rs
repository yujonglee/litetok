mod support;

use criterion::{criterion_group, criterion_main, Criterion};
use litetok::{PrefixEstimate, Tokenizer};
use std::hint::black_box;

// One entry per active conversation. The stored bytes belong to the cache,
// independent of the input buffer for the current request.
struct VerifiedPrefix {
    tokenizer: Tokenizer,
    previous: String,
    state: PrefixEstimate,
}

impl VerifiedPrefix {
    fn new(tokenizer: Tokenizer) -> Self {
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

fn count(c: &mut Criterion) {
    support::bench(c, "litetok", litetok_bench::engines::load);
    let env = support::Env::load();
    if env.engine.as_deref().unwrap_or("litetok") == "litetok" {
        let name = env.tokenizer.unwrap_or_else(|| "cl100k_base".into());
        support::growing(c, &format!("litetok/{name}/growing/verified"), || {
            let tokenizer = Tokenizer::from_name(&name).unwrap();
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
        support::growing(c, &format!("litetok/{name}/growing/append"), || {
            let tokenizer = litetok::Tokenizer::from_name(&name).unwrap();
            Box::new(move |conversation| {
                let mut prefix = tokenizer.prefix();
                for (_, suffix) in conversation.requests() {
                    prefix.append(std::hint::black_box(suffix));
                    std::hint::black_box(prefix.estimate());
                }
            })
        });
    }
}

criterion_group!(benches, count);
criterion_main!(benches);
