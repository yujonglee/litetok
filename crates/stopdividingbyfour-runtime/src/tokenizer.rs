use alloc::string::ToString;
#[cfg(feature = "exact")]
use alloc::vec::Vec;
use core::fmt;
use core::str::FromStr;

#[cfg(feature = "estimate")]
use stopdividingbyfour_core::{EstimateError, Spec};
use stopdividingbyfour_registry::{
    EstimatorAssignment, EstimatorId, ModelId, ModelResolver, Text, TokenizerFamily, TokenizerId,
};

#[cfg(feature = "exact")]
use crate::countable::Exact;
#[cfg(feature = "exact")]
use crate::exact::{self, ExactEncoder};
#[cfg(any(feature = "estimate", feature = "exact"))]
use crate::Countable;
use crate::{model, BundledCatalog, Error, Result};

/// A supported text tokenizer. Cheap to copy.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextTokenizer {
    pub(crate) id: TokenizerId<'static>,
    pub(crate) family: TokenizerFamily,
    #[cfg(feature = "estimate")]
    pub(crate) model: &'static Spec<'static>,
    #[cfg(feature = "exact")]
    pub(crate) exact: Option<exact::Encoding>,
}

/// An append-only text estimate bound to one tokenizer. Clone it to branch from a known prefix.
#[cfg(feature = "estimate")]
pub type PrefixEstimate = stopdividingbyfour_core::PrefixEstimate<'static>;

impl TextTokenizer {
    /// Looks up a text tokenizer by its registry name, such as `"o200k_base"`.
    #[inline]
    pub fn from_name(name: &str) -> Result<Self> {
        Self::index_of(name)
            .map(|i| model::TOKENIZERS[i])
            .ok_or_else(|| Error::UnknownTokenizer {
                name: name.to_string(),
            })
    }

    /// Looks up a text tokenizer by its registry ID.
    #[inline]
    pub fn from_id(id: TokenizerId<'_>) -> Result<Self> {
        Self::from_name(id.as_str())
    }

    /// Looks up a text tokenizer by provider or checkpoint model ID, such as `"gpt-4o"`.
    ///
    /// Exact model IDs take precedence over the longest matching prefix. A build knows only the
    /// models it can count, so any other returns [`Error::UnknownModel`]. Models that have a request
    /// estimator but no text tokenizer return [`Error::UnsupportedTokenizer`].
    #[inline]
    pub fn from_model(model: &str) -> Result<Self> {
        Self::from_model_with(model, &BundledCatalog, &BundledCatalog)
    }

    /// Looks up a text tokenizer by model ID using a caller-supplied [`ModelResolver<Text>`] and
    /// [`EstimatorAssignment`].
    ///
    /// Models not found in `resolver` return [`Error::UnknownModel`]. Models whose assigned
    /// estimator is not compiled into this build return [`Error::UnsupportedTokenizer`].
    #[inline]
    pub fn from_model_with(
        model: &str,
        resolver: &impl ModelResolver<Text>,
        assignment: &impl EstimatorAssignment,
    ) -> Result<Self> {
        let model_id = ModelId::new(model).ok_or_else(|| Error::UnknownModel {
            name: model.to_string(),
        })?;
        let id = resolver
            .resolve(model_id)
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
                #[cfg(any(feature = "estimate", feature = "exact"))]
                let mut tokenizer = tokenizer;
                #[cfg(feature = "exact")]
                if !resolver.allows_exact(model_id) {
                    tokenizer.exact = None;
                }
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

    /// Returns the tokenizer at `index` in [`TextTokenizer::all`], or `None` if out of bounds.
    #[inline]
    pub fn by_index(index: usize) -> Option<Self> {
        model::TOKENIZERS.get(index).copied()
    }

    /// Returns the index of the tokenizer named `name` in [`TextTokenizer::all`], or `None` if unknown.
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

    /// Every text tokenizer compiled in, sorted by name.
    #[inline]
    pub fn all() -> impl ExactSizeIterator<Item = TextTokenizer> {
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
impl TextTokenizer {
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
    /// any other [`Countable`] such as [`crate::Messages`]. Each text is estimated on its own, then
    /// the input's overhead is added.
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
impl TextTokenizer {
    /// Wraps this tokenizer as an [`Exact`] [`crate::TokenCounter`].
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
    /// such as [`crate::Messages`]. Each text counts as the length of [`TextTokenizer::encode`],
    /// then the input's overhead is added.
    pub fn count_exact(self, input: impl Countable) -> Result<usize> {
        let encoding = self
            .exact
            .ok_or(Error::ExactUnavailable { name: self.name() })?;
        let mut total = input.overhead();
        input.texts(&mut |text| total += ExactEncoder::encode(&encoding, text).len());
        Ok(total)
    }
}

impl fmt::Debug for TextTokenizer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("TextTokenizer").field(&self.name()).finish()
    }
}

impl fmt::Display for TextTokenizer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for TextTokenizer {
    type Err = Error;

    fn from_str(name: &str) -> Result<Self> {
        Self::from_name(name)
    }
}
