//! Tokenizer lookup, token count estimation, exact encoding and embedded model data.
//!
//! This crate is an implementation detail. For the public Rust API, add
//! [`stopdividingbyfour`](https://docs.rs/stopdividingbyfour/) with `cargo add stopdividingbyfour`.

#![cfg_attr(not(any(feature = "std", test)), no_std)]

extern crate alloc;

use alloc::string::ToString;
use core::fmt;
use core::str::FromStr;

#[cfg(feature = "estimate")]
pub use stopdividingbyfour_core::{EstimateError, SingleUserEstimator};
pub use stopdividingbyfour_registry::{
    EstimatorAssignment, EstimatorId, ModelId, ModelResolver, TokenizerFamily, TokenizerId,
};

// Compatibility for callers of the original low-level estimator API.
#[cfg(feature = "estimate")]
#[doc(hidden)]
pub use stopdividingbyfour_core::{features, Spec, FEATURE_COUNT};

pub mod binding;
mod catalog;
mod countable;
mod error;
pub use catalog::BundledCatalog;
#[cfg(feature = "exact")]
pub use countable::Exact;
pub use countable::{Countable, Framing, Message, Messages, TokenCounter};
pub use error::{Error, Result};

#[cfg(feature = "exact")]
mod exact;
#[cfg(feature = "exact")]
use exact::ExactEncoder;

mod model {
    include!(concat!(env!("OUT_DIR"), "/model.rs"));
}

/// Every single-user-message estimator compiled in, sorted by provider model ID.
#[cfg(feature = "estimate")]
#[inline]
pub fn request_estimators() -> &'static [SingleUserEstimator<'static>] {
    &model::REQUESTS
}

/// Looks up a single-user-message estimator by its exact provider model ID.
#[cfg(feature = "estimate")]
#[inline]
pub fn request_estimator(model: &str) -> Option<&'static SingleUserEstimator<'static>> {
    let requests = request_estimators();
    requests
        .binary_search_by(|r| r.id.as_str().cmp(model))
        .ok()
        .map(|i| &requests[i])
}

/// A supported tokenizer. Cheap to copy.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tokenizer {
    id: TokenizerId<'static>,
    family: TokenizerFamily,
    #[cfg(feature = "estimate")]
    model: &'static Spec<'static>,
    #[cfg(feature = "exact")]
    exact: Option<exact::Encoding>,
}

/// An append-only estimate bound to one tokenizer. Clone it to branch from a known prefix.
#[cfg(feature = "estimate")]
pub type PrefixEstimate = stopdividingbyfour_core::PrefixEstimate<'static>;

impl Tokenizer {
    /// Looks up a tokenizer by its registry name, such as `"o200k_base"`.
    #[inline]
    pub fn from_name(name: &str) -> Result<Self> {
        Self::index_of(name)
            .map(|i| model::TOKENIZERS[i])
            .ok_or_else(|| Error::UnknownTokenizer {
                name: name.to_string(),
            })
    }

    /// Looks up a tokenizer by its registry ID.
    #[inline]
    pub fn from_id(id: TokenizerId<'_>) -> Result<Self> {
        Self::from_name(id.as_str())
    }

    /// Looks up a tokenizer by provider or checkpoint model ID, such as `"gpt-4o"`.
    ///
    /// Exact model IDs take precedence over the longest matching prefix. Models whose tokenizer
    /// is not compiled into this build return [`Error::UnsupportedTokenizer`].
    #[inline]
    pub fn from_model(model: &str) -> Result<Self> {
        Self::from_model_with(model, &BundledCatalog, &BundledCatalog)
    }

    /// Looks up a tokenizer by model ID using a caller-supplied [`ModelResolver`] and
    /// [`EstimatorAssignment`].
    ///
    /// Models not found in `resolver` return [`Error::UnknownModel`]. Models whose assigned
    /// estimator is not compiled into this build return [`Error::UnsupportedTokenizer`].
    #[inline]
    pub fn from_model_with(
        model: &str,
        resolver: &impl ModelResolver,
        assignment: &impl EstimatorAssignment,
    ) -> Result<Self> {
        let id = ModelId::new(model)
            .and_then(|model| resolver.resolve(model))
            .ok_or_else(|| Error::UnknownModel {
                name: model.to_string(),
            })?;
        let estimator = assignment
            .estimator(id)
            .and_then(Self::from_estimator_id)
            .ok_or_else(|| Error::UnsupportedTokenizer {
                model: model.to_string(),
                tokenizer: id.as_str().to_string(),
            })?;
        match Self::from_id(id) {
            Ok(tokenizer) => {
                #[cfg(feature = "estimate")]
                let mut tokenizer = tokenizer;
                #[cfg(feature = "estimate")]
                {
                    tokenizer.model = estimator.model;
                }
                Ok(tokenizer)
            }
            Err(_) => {
                #[cfg(feature = "estimate")]
                {
                    #[cfg(feature = "exact")]
                    let mut estimator = estimator;
                    #[cfg(feature = "exact")]
                    {
                        estimator.exact = None;
                    }
                    Ok(estimator)
                }
                #[cfg(not(feature = "estimate"))]
                {
                    let _ = estimator;
                    Err(Error::UnsupportedTokenizer {
                        model: model.to_string(),
                        tokenizer: id.as_str().to_string(),
                    })
                }
            }
        }
    }

    #[inline]
    fn from_estimator_id(id: EstimatorId<'_>) -> Option<Self> {
        #[cfg(feature = "estimate")]
        {
            Self::index_of(id.as_str())
                .map(|i| model::TOKENIZERS[i])
                .filter(|t| t.estimator() == id)
                .or_else(|| {
                    model::TOKENIZERS
                        .iter()
                        .copied()
                        .find(|t| t.estimator() == id)
                })
        }
        #[cfg(not(feature = "estimate"))]
        {
            Self::index_of(id.as_str()).map(|i| model::TOKENIZERS[i])
        }
    }

    /// Returns the tokenizer at `index` in [`Tokenizer::all`], or `None` if out of bounds.
    #[inline]
    pub fn by_index(index: usize) -> Option<Self> {
        model::TOKENIZERS.get(index).copied()
    }

    /// Returns the index of the tokenizer named `name` in [`Tokenizer::all`], or `None` if unknown.
    #[inline]
    pub fn index_of(name: &str) -> Option<usize> {
        model::TOKENIZERS
            .binary_search_by(|tokenizer| tokenizer.name().cmp(name))
            .ok()
    }

    /// The registry ID.
    #[inline]
    pub fn id(self) -> TokenizerId<'static> {
        self.id
    }

    /// The segmentation algorithm its registry entry declares.
    #[inline]
    pub fn family(self) -> TokenizerFamily {
        self.family
    }

    /// Every tokenizer compiled in, sorted by name.
    #[inline]
    pub fn all() -> impl ExactSizeIterator<Item = Tokenizer> {
        model::TOKENIZERS.iter().copied()
    }

    /// The registry name, such as `"o200k_base"`.
    #[inline]
    pub fn name(self) -> &'static str {
        self.id.as_str()
    }

    /// Whether `encode` and `count_exact` work for this tokenizer in this build. Always false
    /// without the `exact` feature.
    #[inline]
    pub fn supports_exact(self) -> bool {
        #[cfg(feature = "exact")]
        return self.exact.is_some();
        #[cfg(not(feature = "exact"))]
        false
    }
}

#[cfg(feature = "estimate")]
impl Tokenizer {
    /// The estimator whose weights this tokenizer uses.
    #[inline]
    pub fn estimator(self) -> EstimatorId<'static> {
        self.model.id
    }

    /// Starts an empty text prefix. Append the exact serialized suffix on each turn.
    #[inline]
    pub fn prefix(self) -> PrefixEstimate {
        self.model.prefix()
    }

    /// Estimated token count for `input`, without special tokens: a text, several texts, or
    /// any other [`Countable`] such as [`Messages`]. Each text is estimated on its own, then the
    /// input's overhead is added.
    ///
    /// # Panics
    ///
    /// If a text is longer than `i32::MAX` bytes.
    #[inline]
    pub fn count_estimate(self, input: impl Countable) -> usize {
        let mut total = input.overhead();
        input.texts(&mut |text| total += self.model.estimate_bytes(text.as_bytes()));
        total
    }

    /// Estimated token count for raw UTF-8 bytes, returning [`EstimateError::TextTooLong`] when
    /// `bytes` is longer than `i32::MAX` bytes. Invalid sequences are counted byte by byte.
    #[inline]
    pub fn try_count_estimate_bytes(
        self,
        bytes: &[u8],
    ) -> core::result::Result<usize, EstimateError> {
        self.model.try_estimate_bytes(bytes)
    }

    /// Estimated token count for raw UTF-8 bytes. Invalid sequences are counted byte by byte.
    ///
    /// # Panics
    ///
    /// If `bytes` is longer than `i32::MAX` bytes.
    #[inline]
    pub fn count_estimate_bytes(self, bytes: &[u8]) -> usize {
        self.model.estimate_bytes(bytes)
    }

    #[doc(hidden)]
    /// The unrounded model output.
    #[inline]
    pub fn raw(self, s: &[u8]) -> f64 {
        self.model.raw(s)
    }
}

#[cfg(feature = "exact")]
impl Tokenizer {
    /// Wraps this tokenizer as an [`Exact`] [`TokenCounter`].
    #[inline]
    pub const fn exact(self) -> Exact {
        Exact(self)
    }

    /// The token IDs for `text`. Special-token strings such as `<|endoftext|>` are encoded as
    /// plain text, and nothing is added at either end.
    pub fn encode(self, text: &str) -> Result<Vec<u32>> {
        match self.exact {
            Some(encoding) => Ok(ExactEncoder::encode(&encoding, text)),
            None => Err(Error::ExactUnavailable { name: self.name() }),
        }
    }

    /// The exact token count for `input`: a text, several texts, or any other [`Countable`]
    /// such as [`Messages`]. Each text counts as the length of [`Tokenizer::encode`], then the
    /// input's overhead is added.
    pub fn count_exact(self, input: impl Countable) -> Result<usize> {
        let encoding = self
            .exact
            .ok_or(Error::ExactUnavailable { name: self.name() })?;
        let mut total = input.overhead();
        input.texts(&mut |text| total += ExactEncoder::encode(&encoding, text).len());
        Ok(total)
    }
}

impl fmt::Debug for Tokenizer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Tokenizer").field(&self.name()).finish()
    }
}

impl fmt::Display for Tokenizer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Tokenizer {
    type Err = Error;

    fn from_str(name: &str) -> Result<Self> {
        Self::from_name(name)
    }
}

#[cfg(all(test, feature = "estimate"))]
mod tests {
    use super::*;

    fn all() -> Vec<Tokenizer> {
        Tokenizer::all().collect()
    }

    #[test]
    fn lookup() {
        let names: Vec<_> = all().iter().map(|t| t.name()).collect();
        assert!(names.windows(2).all(|w| w[0] < w[1]));
        for (index, t) in all().into_iter().enumerate() {
            assert_eq!(Tokenizer::by_index(index), Some(t));
            assert_eq!(Tokenizer::index_of(t.name()), Some(index));
            assert_eq!(Tokenizer::from_id(t.id()), Ok(t));
            assert_eq!(TokenizerId::new(t.name()), Some(t.id()));
            assert_eq!(Tokenizer::from_name(t.name()), Ok(t));
            assert_eq!(t.name().parse::<Tokenizer>(), Ok(t));
        }
        assert_eq!(Tokenizer::by_index(all().len()), None);
        assert_eq!(Tokenizer::index_of("o200k"), None);
        let err = Tokenizer::from_name("o200k").unwrap_err();
        assert_eq!(err.name(), "o200k");
        // A build without `all-tokenizers` has only the tokenizers its features name.
        if cfg!(any(feature = "all-tokenizers", feature = "o200k_base")) {
            assert_eq!(
                Tokenizer::from_name("o200k_base").unwrap().family(),
                TokenizerFamily::Bpe
            );
            assert!(err.to_string().contains("o200k_base"));
        }
        assert_eq!(
            Tokenizer::from_name("cl100k_base").is_ok(),
            cfg!(any(feature = "all-tokenizers", feature = "cl100k_base"))
        );
    }

    #[test]
    fn empty_is_zero() {
        for t in all() {
            assert_eq!(t.count_estimate(""), 0);
        }
    }

    #[test]
    fn append_and_branch_match_full_rescan() {
        let text = "123456789012AbcdefghijkLLL  \n。你好🐾한글Привет!!";
        for t in all() {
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

    #[test]
    fn counts_every_text_and_the_overhead() {
        let messages = [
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
        ];
        for t in all() {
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
                    messages: &messages,
                    framing: Framing::NONE
                }),
                texts
            );
            assert_eq!(
                t.count_estimate(Messages {
                    messages: &messages,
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

    #[test]
    fn scripts_are_positive() {
        for t in all() {
            for text in ["hello world", "你好世界", "안녕하세요", "Привет"] {
                assert!(t.count_estimate(text) > 0);
            }
        }
    }

    #[test]
    fn token_counter_works_with_tokenizer_and_custom_stub() {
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
        for t in all() {
            assert_eq!(
                count_with(&t, "Hello, world!").unwrap(),
                t.count_estimate("Hello, world!")
            );
        }
    }
}

#[cfg(all(test, feature = "exact"))]
mod exact_tests {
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

    #[test]
    fn counts_every_text_and_the_overhead() {
        let messages = [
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
        ];
        for t in Tokenizer::all().filter(|t| t.supports_exact()) {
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
                    messages: &messages,
                    framing: Framing::NONE
                }),
                Ok(texts)
            );
            // Two messages, one name and the reply: 2 * 3 + 1 + 3.
            assert_eq!(
                t.count_exact(Messages {
                    messages: &messages,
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

    #[test]
    fn encodes_known_ids() {
        for (name, ids) in [
            ("cl100k_base", [9906, 11, 1917, 0]),
            ("o200k_base", [13225, 11, 2375, 0]),
        ] {
            // Training tests a staged registry that may leave a tokenizer out.
            let Ok(t) = Tokenizer::from_name(name) else {
                continue;
            };
            assert!(t.supports_exact());
            assert_eq!(t.encode("Hello, world!").unwrap(), ids);
            assert_eq!(t.count_exact("Hello, world!"), Ok(4));
            assert_eq!(t.count_exact(""), Ok(0));
            // A special-token string is plain text.
            assert!(t.count_exact("<|endoftext|>").unwrap() > 1);
        }
    }

    #[test]
    fn unsupported_is_an_error() {
        for t in Tokenizer::all().filter(|t| !t.supports_exact()) {
            let err = t.encode("hello").unwrap_err();
            assert_eq!(err.name(), t.name());
            assert_eq!(t.count_exact("hello"), Err(err.clone()));
            assert_eq!(t.exact().count("hello"), Err(err));
        }
        for t in Tokenizer::all().filter(|t| t.supports_exact()) {
            assert_eq!(
                t.exact().count("Hello, world!"),
                t.count_exact("Hello, world!")
            );
        }
    }

    #[test]
    fn custom_assignment_preserves_resolved_exact_vocabulary() {
        let (Ok(cl100k), Ok(_o200k)) = (
            Tokenizer::from_name("cl100k_base"),
            Tokenizer::from_name("o200k_base"),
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

        let swapped = Tokenizer::from_model_with(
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
            Tokenizer::from_model_with("custom-uncompiled", &CustomResolver, &CustomAssignment);
        #[cfg(feature = "estimate")]
        {
            let custom = custom.unwrap();
            assert!(!custom.supports_exact());
            assert!(custom.encode("Hello, world!").is_err());
        }
        #[cfg(not(feature = "estimate"))]
        assert_eq!(
            custom,
            Err(Error::UnsupportedTokenizer {
                model: "custom-uncompiled".into(),
                tokenizer: "custom_tok".into(),
            })
        );
    }
}
