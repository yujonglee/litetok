//! Hugging Face `tokenizers` raw-text encoding helpers.

pub use tokenizers::{EncodeOptions, Error, Result, Tokenizer};

/// Count literal special-token strings as text, independent of the checkpoint's defaults.
pub fn raw_options() -> EncodeOptions {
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
