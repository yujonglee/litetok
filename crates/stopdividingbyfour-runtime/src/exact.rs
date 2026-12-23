//! Exact encoders. For now each one is a `tiktoken-rs` encoding, built on first use.

use alloc::vec::Vec;
pub(crate) use stopdividingbyfour_registry::BuiltInEncoding as Encoding;

/// Exact vocabulary-backed encoder behind [`crate::Tokenizer::encode`] and
/// [`crate::Tokenizer::count_exact`].
pub(crate) trait ExactEncoder {
    /// Encodes `text` into token IDs, treating special-token strings as plain text.
    fn encode(&self, text: &str) -> Vec<u32>;
}

impl ExactEncoder for Encoding {
    fn encode(&self, text: &str) -> Vec<u32> {
        let bpe = match self {
            Self::Cl100kBase => tiktoken_rs::cl100k_base_singleton(),
            Self::O200kBase => tiktoken_rs::o200k_base_singleton(),
        };
        bpe.encode_ordinary(text)
    }
}
