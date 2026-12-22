//! Offline feature export and in-process scoring benchmark for the Claude count experiment.
use std::{
    hint::black_box,
    io::{self, BufRead},
    time::Instant,
};

use stopdividingbyfour::{features, TextTokenizer, FEATURE_COUNT};
use stopdividingbyfour_bench::Result;

fn main() -> Result<()> {
    let proxy = TextTokenizer::from_name("o200k_base")?;
    let texts: Vec<String> = io::stdin()
        .lock()
        .lines()
        .map(|line| Ok(serde_json::from_str(&line?)?))
        .collect::<Result<_>>()?;

    if let Some(arg) = std::env::args().nth(1) {
        let weights: [f64; FEATURE_COUNT + 1] = serde_json::from_str(&arg)?;
        assert!(!texts.is_empty());
        let score = |text: &str| {
            let counts = features(text.as_bytes());
            let dot: f64 = counts
                .iter()
                .zip(weights.iter())
                .map(|(&x, w)| f64::from(x) * w)
                .sum();
            (dot + proxy.count_estimate(text) as f64 * weights[FEATURE_COUNT])
                .max(1.0)
                .round_ties_even() as u64
        };
        let mut timings = Vec::new();
        let mut checksum = 0;
        for pass in 0..101 {
            let start = Instant::now();
            checksum = texts.iter().map(|t| score(black_box(t))).sum::<u64>();
            black_box(checksum);
            if pass != 0 {
                timings.push(start.elapsed());
            }
        }
        timings.sort();
        println!(
            "{}",
            serde_json::json!({
                "median_batch_us_per_message": timings[50].as_secs_f64() * 1e6 / texts.len() as f64,
                "checksum": checksum
            })
        );
    } else {
        for text in texts {
            println!(
                "{}",
                serde_json::to_string(&(features(text.as_bytes()), proxy.count_estimate(&text)))?
            );
        }
    }
    Ok(())
}
