#[cfg(feature = "engines")]
use crate::model_path;
use crate::{Counter, Error, Result};
use std::path::Path;

pub fn load(engine: &str, name: &str, model: Option<&Path>) -> Result<Counter> {
    if model.is_some() && !matches!(engine, "hf" | "tokie") {
        return Err(Error::ModelUnused(engine.to_owned()));
    }
    Ok(match engine {
        "noop" => Box::new(|_| Ok(0)),
        "stopdividingbyfour" => {
            let tokenizer = stopdividingbyfour::TextTokenizer::from_name(name)?;
            Box::new(move |s| Ok(tokenizer.count_estimate(s)))
        }
        #[cfg(feature = "engines")]
        "tiktoken" => {
            let tokenizer = match name {
                "cl100k_base" => tiktoken_rs::cl100k_base().map_err(Error::engine)?,
                "o200k_base" => tiktoken_rs::o200k_base().map_err(Error::engine)?,
                _ => return Err(Error::UnsupportedTiktoken(name.to_owned())),
            };
            Box::new(move |s| Ok(tokenizer.count_ordinary(s)))
        }
        #[cfg(feature = "engines")]
        "hf" => {
            let tokenizer = tokenizers::from_file(model_path(model)?).map_err(Error::engine)?;
            let options = tokenizers::EncodeOptions::no_specials()
                .without_truncation()
                .without_padding();
            let mut tokens = Vec::new();
            Box::new(move |s| {
                tokens.clear();
                tokenizer
                    .encode_into(s, &options, &mut tokens)
                    .map_err(Error::engine)?;
                Ok(tokens.len())
            })
        }
        #[cfg(feature = "engines")]
        "tokie" => {
            let mut tokenizer =
                tokie::Tokenizer::from_json(model_path(model)?).map_err(Error::engine)?;
            Box::new(move |s| tokenizer.count_tokens(s).map_err(Error::engine))
        }
        _ => return Err(Error::UnknownEngine(engine.to_owned())),
    })
}
