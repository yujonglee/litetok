use gigatoken_rs::load_tokenizer::hf::load_hf_bpe;
use stopdividingbyfour_bench::{model_path, Counter, Error, Result};
use std::path::Path;

pub fn load(engine: &str, _: &str, model: Option<&Path>) -> Result<Counter> {
    if engine != "gigatoken" {
        return Err(Error::UnknownEngine(engine.to_owned()));
    }
    let tokenizer = load_hf_bpe(model_path(model)?).map_err(|e| Error::engine(format!("{e:#}")))?;
    Ok(Box::new(counter(tokenizer)))
}

pub fn counter(mut tokenizer: gigatoken_rs::Tokenizer) -> impl FnMut(&str) -> Result<usize> {
    let mut ids = Vec::new();
    move |text| {
        ids.clear();
        let pieces = tokenizer.pretokenizer_type().pretokenize(text.as_bytes());
        tokenizer.memoized_encode_flat(pieces, &mut ids);
        Ok(ids.len())
    }
}
