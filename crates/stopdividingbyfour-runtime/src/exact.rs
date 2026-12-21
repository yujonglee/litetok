//! Exact encoders. For now each one is a `tiktoken-rs` encoding, built on first use.

use alloc::vec::Vec;
use tiktoken_rs::CoreBPE;

/// Exact vocabulary-backed encoder behind [`crate::Tokenizer::encode`] and
/// [`crate::Tokenizer::count_exact`].
pub(crate) trait ExactEncoder {
    /// Encodes `text` into token IDs, treating special-token strings as plain text.
    fn encode(&self, text: &str) -> Vec<u32>;
}

/// A bundled vocabulary. The build script picks the variant from the registry source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Encoding {
    // Unused when the tokenizer is not compiled in.
    #[allow(dead_code)]
    Cl100kBase,
    #[allow(dead_code)]
    O200kBase,
}

impl Encoding {
    fn bpe(self) -> &'static CoreBPE {
        match self {
            Self::Cl100kBase => tiktoken_rs::cl100k_base_singleton(),
            Self::O200kBase => tiktoken_rs::o200k_base_singleton(),
        }
    }
}

impl ExactEncoder for Encoding {
    fn encode(&self, text: &str) -> Vec<u32> {
        self.bpe().encode_ordinary(text)
    }
}
