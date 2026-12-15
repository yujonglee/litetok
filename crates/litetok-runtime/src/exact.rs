//! Exact encoders. For now each one is a `tiktoken-rs` encoding, built on first use.

use tiktoken_rs::CoreBPE;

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

    pub(crate) fn encode(self, text: &str) -> Vec<u32> {
        self.bpe().encode_ordinary(text)
    }
}
