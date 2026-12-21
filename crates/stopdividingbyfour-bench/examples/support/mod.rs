//! One full request per fresh worker. Keep fork/thread overhead visible separately.
use serde_json::json;
use std::{hint::black_box, path::PathBuf, time::Instant};
use stopdividingbyfour_bench::{synthetic, Error, Result};

pub fn config() -> Result<(String, PathBuf)> {
    let mut args = pico_args::Arguments::from_env();
    let tokenizer = args.value_from_str("--tokenizer")?;
    let model = args.value_from_str("--model")?;
    let extra = args.finish();
    if !extra.is_empty() {
        return Err(Error::UnexpectedArgs(extra));
    }
    Ok((tokenizer, model))
}

pub fn measure<C>(engine: &str, name: &str, fresh: impl Fn() -> C) -> Result<()>
where
    C: FnMut(&str) -> Result<usize> + Send,
{
    for bytes in [256, 4096, 16384] {
        let mut count_us = Vec::new();
        let mut lifecycle_us = Vec::new();
        let mut sum = 0;
        for i in 0..51 {
            let prompt = synthetic(i, bytes);
            let start = Instant::now();
            let mut counter = fresh();
            let (tokens, elapsed) = std::thread::scope(|scope| {
                scope
                    .spawn(move || -> Result<_> {
                        let counting = Instant::now();
                        let tokens = black_box(counter(black_box(&prompt))?);
                        Ok((tokens, counting.elapsed()))
                    })
                    .join()
                    .expect("token counter panicked")
            })?;
            lifecycle_us.push(start.elapsed().as_secs_f64() * 1e6);
            count_us.push(elapsed.as_secs_f64() * 1e6);
            sum += tokens;
        }
        count_us.sort_by(f64::total_cmp);
        lifecycle_us.sort_by(f64::total_cmp);
        println!(
            "{}",
            json!({
                "engine": engine, "tokenizer": name, "case": "request-local", "max_bytes": bytes,
                "requests": count_us.len(), "token_sum": sum,
                "median_count_us": count_us[count_us.len()/2],
                "median_lifecycle_us": lifecycle_us[lifecycle_us.len()/2],
            })
        );
    }
    Ok(())
}
