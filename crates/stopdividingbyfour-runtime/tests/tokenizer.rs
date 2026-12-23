#[cfg(any(feature = "estimate", feature = "exact"))]
use rstest::{fixture, rstest};
#[cfg(any(feature = "estimate", feature = "exact"))]
use stopdividingbyfour_runtime::{Framing, Message, Messages, TextTokenizer, TokenCounter};

#[cfg(any(feature = "estimate", feature = "exact"))]
#[fixture]
fn all_tokenizers() -> Vec<TextTokenizer> {
    TextTokenizer::all().collect()
}

#[cfg(any(feature = "estimate", feature = "exact"))]
#[fixture]
fn sample_messages() -> [Message<'static>; 2] {
    [
        Message {
            role: "system",
            name: None,
            content: "You are helpful.",
        },
        Message {
            role: "user",
            name: Some("ana"),
            content: "Hello, world!",
        },
    ]
}

#[cfg(feature = "estimate")]
mod estimate {
    use stopdividingbyfour_runtime::{Countable, TokenizerFamily, TokenizerId};

    use super::*;

    #[cfg(feature = "all-tokenizers")]
    #[rstest]
    #[case("gpt-6-astra", "o200k_base", None)]
    #[case("gemini-2.5-pro", "o200k_base", Some("no_estimator"))]
    #[case("gemini-3.5-flash", "gemma4-json", None)]
    #[case("grok-3", "grok-4.20", None)]
    #[case("grok-4.20-multi-agent-latest", "grok-4.20", None)]
    #[case("grok-4.3", "grok-4.20", None)]
    #[case("grok-4.3-latest", "grok-4.20", None)]
    #[case("grok-4.7", "grok-4.7", None)]
    #[case("grok-build-latest", "grok-4.7", None)]
    #[case("grok-4.7-unmeasured", "o200k_base", Some("unknown_model"))]
    #[case("gemini-3.1-flash-lite", "gemma4-json", None)]
    #[case("gemini-3.1-pro-preview", "gemma4-json", None)]
    #[case("mistral-medium-2312", "mistral-sp-v1", None)]
    #[case("mistral-large-2402", "mistral-sp-v1", None)]
    #[case("codestral-2405", "mistral-sp-v1", None)]
    #[case("pixtral-large-2411", "mistral-sp-v1", None)]
    #[case("mistral-small-2409", "mistral-nemo", None)]
    #[case("mistral-medium-3-5", "mistral-nemo", None)]
    #[case("mistral-5-flash", "nemochonk", None)]
    #[case("mistral-large-latest", "mistral-large-4", None)]
    #[case("meta-models/Muse-Spark-Open-816B-A42B", "muse-spark", None)]
    #[case("Qwen/Qwen3-8B", "qwen3", None)]
    #[case("Qwen/Qwen3.5-9B", "qwen3.5", None)]
    #[case("Qwen/Qwen4-35B-A3B", "qwen4-compat", None)]
    #[case("qwen3.7-plus", "o200k_base", Some("unknown_model"))]
    #[case("gemini-3.8-flash", "o200k_base", Some("unknown_model"))]
    fn best_effort_text(
        #[case] model: &str,
        #[case] estimator: &str,
        #[case] fallback: Option<&str>,
    ) {
        let text = "Hello, 세계!";
        let result = stopdividingbyfour_runtime::estimate_text(model, text).unwrap();
        assert_eq!(result.estimator, estimator);
        assert_eq!(result.fallback.map(|reason| reason.as_str()), fallback);
        assert_eq!(
            result.count,
            TextTokenizer::from_name(estimator)
                .unwrap()
                .count_estimate(text)
        );
        if fallback.is_some() {
            assert!(TextTokenizer::from_model(model).is_err());
        } else {
            let tokenizer = TextTokenizer::from_model(model).unwrap();
            assert_eq!(tokenizer.estimator().as_str(), estimator);
            assert!(!tokenizer.supports_exact());
        }
    }

    #[test]
    fn best_effort_requires_a_valid_id_and_raw_weights() {
        use stopdividingbyfour_runtime::estimate_text;
        assert!(estimate_text("invalid id", "hi").is_err());
        let result = estimate_text("unknown-model", "");
        if TextTokenizer::all().len() == 0 {
            assert!(result.is_err());
        } else {
            assert_eq!(result.unwrap().count, 0);
        }
    }

    #[cfg(any(feature = "all-tokenizers", feature = "o200k_base"))]
    #[rstest]
    fn measured_provider_ids_share_only_the_estimate() {
        let reference = TextTokenizer::from_name("o200k_base").unwrap();
        let astra = TextTokenizer::from_model("gpt-6-astra").unwrap();
        assert_eq!(astra.estimator(), reference.estimator());
        assert!(!astra.supports_exact());
        assert!(TextTokenizer::from_model("gpt-6-astra-unmeasured").is_err());
    }

    #[rstest]
    fn lookup(all_tokenizers: Vec<TextTokenizer>) {
        let names: Vec<_> = all_tokenizers.iter().map(|t| t.name()).collect();
        assert!(names.windows(2).all(|w| w[0] < w[1]));
        for (index, t) in all_tokenizers.iter().copied().enumerate() {
            assert_eq!(TextTokenizer::by_index(index), Some(t));
            assert_eq!(TextTokenizer::index_of(t.name()), Some(index));
            assert_eq!(TextTokenizer::from_id(t.id()), Ok(t));
            assert_eq!(TokenizerId::new(t.name()), Some(t.id()));
            assert_eq!(TextTokenizer::from_name(t.name()), Ok(t));
            assert_eq!(t.name().parse::<TextTokenizer>(), Ok(t));
        }
        assert_eq!(TextTokenizer::by_index(all_tokenizers.len()), None);
        assert_eq!(TextTokenizer::index_of("o200k"), None);
        let err = TextTokenizer::from_name("o200k").unwrap_err();
        assert_eq!(err.name(), "o200k");
        // A build without `all-tokenizers` has only the tokenizers its features name.
        if cfg!(any(feature = "all-tokenizers", feature = "o200k_base")) {
            assert_eq!(
                TextTokenizer::from_name("o200k_base").unwrap().family(),
                TokenizerFamily::Bpe
            );
            assert!(err.to_string().contains("o200k_base"));
        }
        assert_eq!(
            TextTokenizer::from_name("cl100k_base").is_ok(),
            cfg!(any(feature = "all-tokenizers", feature = "cl100k_base"))
        );
    }

    #[rstest]
    fn empty_is_zero(all_tokenizers: Vec<TextTokenizer>) {
        for t in all_tokenizers {
            assert_eq!(t.count_estimate(""), 0);
        }
    }

    #[rstest]
    fn append_and_branch_match_full_rescan(all_tokenizers: Vec<TextTokenizer>) {
        let text = "123456789012AbcdefghijkLLL  \n。你好🐾한글Привет!!";
        for t in all_tokenizers {
            let mut prefix = t.prefix();
            for (offset, ch) in text.char_indices() {
                prefix.append("");
                assert_eq!(prefix.estimate(), t.count_estimate(&text[..offset]));
                for suffix in ["", "z", "12", "abc", "world", "👋！abc987654"] {
                    let mut branch = prefix.clone();
                    branch.append(suffix);
                    assert_eq!(
                        branch.estimate(),
                        t.count_estimate(format!("{}{suffix}", &text[..offset]))
                    );
                }
                let end = offset + ch.len_utf8();
                prefix.append(&text[offset..end]);
                let mut rest = prefix.clone();
                rest.append(&text[end..]);
                assert_eq!(rest.estimate(), t.count_estimate(text));
            }
            assert_eq!(prefix.byte_len(), text.len());
            assert_eq!(prefix.estimate(), t.count_estimate(text));
        }
    }

    #[rstest]
    fn counts_every_text_and_the_overhead(
        all_tokenizers: Vec<TextTokenizer>,
        sample_messages: [Message<'static>; 2],
    ) {
        for t in all_tokenizers {
            let one = |text: &str| t.count_estimate(text);
            assert_eq!(t.count_estimate(["wor", "ld", ""]), one("wor") + one("ld"));
            assert_eq!(
                t.count_estimate(vec![String::from("Hello, world!"); 3]),
                3 * one("Hello, world!")
            );
            let texts: usize = ["system", "You are helpful.", "user", "Hello, world!", "ana"]
                .map(one)
                .iter()
                .sum();
            assert_eq!(
                t.count_estimate(Messages {
                    messages: &sample_messages,
                    framing: Framing::NONE
                }),
                texts
            );
            assert_eq!(
                t.count_estimate(Messages {
                    messages: &sample_messages,
                    framing: Framing::OPENAI
                }),
                texts + 10
            );
            assert_eq!(
                t.count_estimate(Messages {
                    messages: &[],
                    framing: Framing::OPENAI
                }),
                3
            );
        }
    }

    #[rstest]
    fn scripts_are_positive(
        all_tokenizers: Vec<TextTokenizer>,
        #[values("hello world", "你好世界", "안녕하세요", "Привет")] text: &str,
    ) {
        for t in all_tokenizers {
            assert!(t.count_estimate(text) > 0);
        }
    }

    #[rstest]
    fn token_counter_works_with_tokenizer_and_custom_stub(all_tokenizers: Vec<TextTokenizer>) {
        fn count_with<C: TokenCounter>(
            counter: &C,
            text: &str,
        ) -> core::result::Result<usize, C::Error> {
            counter.count(text)
        }

        struct ByteLenCounter;
        impl TokenCounter for ByteLenCounter {
            type Error = core::convert::Infallible;
            fn count(&self, input: impl Countable) -> core::result::Result<usize, Self::Error> {
                let mut total = input.overhead();
                input.texts(&mut |t| total += t.len());
                Ok(total)
            }
        }

        assert_eq!(count_with(&ByteLenCounter, "hello").unwrap(), 5);
        for t in all_tokenizers {
            assert_eq!(
                count_with(&t, "Hello, world!").unwrap(),
                t.count_estimate("Hello, world!")
            );
        }
    }
}

#[cfg(feature = "exact")]
mod exact {
    use stopdividingbyfour_runtime::{
        Countable, EstimatorAssignment, EstimatorId, ModelResolver, TokenizerId,
    };

    use super::*;

    struct Request {
        system: String,
        turns: Vec<String>,
    }

    impl Countable for Request {
        fn texts(&self, each: &mut dyn FnMut(&str)) {
            each(&self.system);
            self.turns.iter().for_each(|turn| each(turn));
        }

        fn overhead(&self) -> usize {
            7
        }
    }

    #[rstest]
    fn counts_every_text_and_the_overhead(sample_messages: [Message<'static>; 2]) {
        for t in TextTokenizer::all().filter(|t| t.supports_exact()) {
            let one = |text: &str| t.count_exact(text).unwrap();
            // Texts are counted apart: joined, "Hello" and ", world!" would still be 4 here,
            // but "wor" + "ld" is not "world".
            assert_eq!(t.count_exact(["wor", "ld"]), Ok(one("wor") + one("ld")));
            assert!(one("wor") + one("ld") > one("world"));
            assert_eq!(
                t.count_exact(vec![String::from("Hello, world!"); 3]),
                Ok(12)
            );
            let texts: usize = ["system", "You are helpful.", "user", "Hello, world!", "ana"]
                .map(one)
                .iter()
                .sum();
            assert_eq!(
                t.count_exact(Messages {
                    messages: &sample_messages,
                    framing: Framing::NONE
                }),
                Ok(texts)
            );
            // Two messages, one name and the reply: 2 * 3 + 1 + 3.
            assert_eq!(
                t.count_exact(Messages {
                    messages: &sample_messages,
                    framing: Framing::OPENAI
                }),
                Ok(texts + 10)
            );
            let request = Request {
                system: "You are helpful.".into(),
                turns: vec!["Hello, world!".into()],
            };
            assert_eq!(t.count_exact(&request), Ok(one("You are helpful.") + 4 + 7));
        }
    }

    #[rstest]
    #[case::cl100k("cl100k_base", [9906, 11, 1917, 0])]
    #[case::o200k("o200k_base", [13225, 11, 2375, 0])]
    fn encodes_known_ids(#[case] name: &str, #[case] ids: [u32; 4]) {
        // Training tests a staged registry that may leave a tokenizer out.
        let Ok(t) = TextTokenizer::from_name(name) else {
            return;
        };
        assert!(t.supports_exact());
        assert_eq!(t.encode("Hello, world!").unwrap(), ids);
        assert_eq!(t.count_exact("Hello, world!"), Ok(4));
        assert_eq!(t.count_exact(""), Ok(0));
        // A special-token string is plain text.
        assert!(t.count_exact("<|endoftext|>").unwrap() > 1);
    }

    #[rstest]
    fn unsupported_is_an_error() {
        for t in TextTokenizer::all().filter(|t| !t.supports_exact()) {
            let err = t.encode("hello").unwrap_err();
            assert_eq!(err.name(), t.name());
            assert_eq!(t.count_exact("hello"), Err(err.clone()));
            assert_eq!(t.exact().count("hello"), Err(err));
        }
        for t in TextTokenizer::all().filter(|t| t.supports_exact()) {
            assert_eq!(
                t.exact().count("Hello, world!"),
                t.count_exact("Hello, world!")
            );
        }
    }

    #[rstest]
    fn custom_assignment_preserves_resolved_exact_vocabulary() {
        let (Ok(cl100k), Ok(_o200k)) = (
            TextTokenizer::from_name("cl100k_base"),
            TextTokenizer::from_name("o200k_base"),
        ) else {
            return;
        };

        struct CustomResolver;
        impl ModelResolver for CustomResolver {
            fn exact(&self, model: &str) -> Option<TokenizerId<'_>> {
                match model {
                    "cl100k-with-o200k-weights" => TokenizerId::new("cl100k_base"),
                    "custom-uncompiled" => TokenizerId::new("custom_tok"),
                    _ => None,
                }
            }

            fn prefixes(&self) -> impl Iterator<Item = (&str, TokenizerId<'_>)> {
                core::iter::empty()
            }
        }

        struct CustomAssignment;
        impl EstimatorAssignment for CustomAssignment {
            fn estimator(&self, tokenizer: TokenizerId<'_>) -> Option<EstimatorId<'_>> {
                match tokenizer.as_str() {
                    "cl100k_base" | "custom_tok" => EstimatorId::new("o200k_base"),
                    _ => None,
                }
            }
        }

        let swapped = TextTokenizer::from_model_with(
            "cl100k-with-o200k-weights",
            &CustomResolver,
            &CustomAssignment,
        )
        .unwrap();
        assert_eq!(swapped.id(), cl100k.id());
        #[cfg(feature = "estimate")]
        {
            assert_eq!(swapped.estimator(), _o200k.estimator());
            assert_eq!(
                swapped.count_estimate("Hello, world!"),
                _o200k.count_estimate("Hello, world!")
            );
        }
        assert_eq!(
            swapped.encode("Hello, world!").unwrap(),
            cl100k.encode("Hello, world!").unwrap()
        );

        let custom =
            TextTokenizer::from_model_with("custom-uncompiled", &CustomResolver, &CustomAssignment);
        #[cfg(feature = "estimate")]
        {
            let custom = custom.unwrap();
            assert!(!custom.supports_exact());
            assert!(custom.encode("Hello, world!").is_err());
        }
        #[cfg(not(feature = "estimate"))]
        assert_eq!(
            custom,
            Err(stopdividingbyfour_runtime::Error::UnsupportedTokenizer {
                model: "custom-uncompiled".into(),
                tokenizer: "custom_tok".into(),
            })
        );
    }
}
