//! Hugging Face `tokenizers` raw-text encoding helpers.

use stopdividingbyfour_registry::TokenizerFamily;
use tokenizers::EncodeOptions;
pub use tokenizers::{Error, Result, Tokenizer};

/// Count literal special-token strings as text, independent of the checkpoint's defaults.
fn raw_options() -> EncodeOptions {
    EncodeOptions::no_specials()
        .with_encode_special_tokens(true)
        .without_truncation()
        .without_padding()
}

pub fn from_bytes(bytes: &[u8]) -> Result<Tokenizer> {
    tokenizers::from_bytes(bytes)
}

pub fn count_raw(tokenizer: &Tokenizer, text: &str) -> Result<usize> {
    let mut tokens = Vec::new();
    tokenizer.encode_into(text, &raw_options(), &mut tokens)?;
    Ok(tokens.len())
}

pub fn family(tokenizer: &tokenizers::Tokenizer) -> TokenizerFamily {
    use tokenizers::pipeline::Model;
    match tokenizer.get_model() {
        Model::BPE(_) => TokenizerFamily::Bpe,
        Model::WordPiece(_) => TokenizerFamily::WordPiece,
        Model::Unigram(_) => TokenizerFamily::Unigram,
        Model::WordLevel(_) => TokenizerFamily::WordLevel,
        _ => TokenizerFamily::Unknown,
    }
}
