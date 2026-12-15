mod support;
use litetok_bench::{Error, Result};

fn main() -> Result<()> {
    let (name, model) = support::config()?;
    let estimator = litetok::Tokenizer::from_name(&name)?;
    support::measure(
        "litetok",
        &name,
        || move |s| Ok(estimator.count_estimate(s)),
    )?;
    // Fork only this untouched loader instance. Tokie copies its parent's piece cache.
    let seed = tokie::Tokenizer::from_json(model).map_err(Error::engine)?;
    support::measure("tokie", &name, || {
        let mut tokenizer = seed.fork();
        move |s| tokenizer.count_tokens(s).map_err(Error::engine)
    })
}
