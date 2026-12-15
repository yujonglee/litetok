#[path = "../../examples/support/mod.rs"]
mod support;
use gigatoken_rs::load_tokenizer::hf::load_hf_bpe;
use litetok_bench::{Error, Result};

fn main() -> Result<()> {
    let (name, model) = support::config()?;
    let seed = load_hf_bpe(model).map_err(|e| Error::engine(format!("{e:#}")))?;
    support::measure("gigatoken", &name, || {
        litetok_bench_gigatoken::counter(seed.fork())
    })
}
