//! Shared measurement loop for native token counters.
#[cfg(feature = "stopdividingbyfour")]
pub mod engines;
mod error;
pub mod fixtures;
mod workload;
pub use error::{Error, Result};
pub use fixtures::synthetic;

use cpu_time::{ProcessTime, ThreadTime};
use serde_json::json;
use std::{
    hint::black_box,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use workload::{Case, Workload};

pub type Counter = Box<dyn FnMut(&str) -> Result<usize>>;

pub fn model_path(model: Option<&Path>) -> Result<&Path> {
    model.ok_or(Error::MissingModel)
}

struct Config {
    engine: String,
    tokenizer: String,
    model: Option<PathBuf>,
    input: Option<PathBuf>,
    requests: usize,
    bytes: usize,
    rounds: usize,
    rps: u32,
    work_us: u64,
}

pub fn run(
    default_engine: &str,
    engines: &str,
    load: impl Fn(&str, &str, Option<&Path>) -> Result<Counter>,
) -> Result<()> {
    let mut args = pico_args::Arguments::from_env();
    if args.contains(["-h", "--help"]) {
        println!(
            "Native token-count benchmark (JSON Lines)\n\
          --engine NAME       {engines} (default {default_engine})\n\
          --tokenizer NAME    registry name (default cl100k_base) or label for --model\n\
          --model PATH        local tokenizer.json for file-backed engines\n\
          --case NAME         varied, replay, repeat, shared-prefix, all (default all)\n\
          --input PATH        one prompt per line (.jsonl for JSON strings, default synthetic mixed text)\n\
          --bytes N           maximum UTF-8 bytes per request (default 1024)\n\
          --requests N        requests per case (default 1000)\n\
          --rounds N          independent engine instances per case (default 1)\n\
          --rps N             scheduled requests/second (default 0, unpaced)\n\
          --work-us N         additional worker CPU microseconds/request (default 0)"
        );
        return Ok(());
    }
    let model: Option<PathBuf> = args.opt_value_from_str("--model")?;
    let name = args.opt_value_from_str("--tokenizer")?;
    if model.is_some() && name.is_none() {
        return Err(Error::MissingTokenizerLabel);
    }
    let config = Config {
        engine: args
            .opt_value_from_str("--engine")?
            .unwrap_or_else(|| default_engine.to_owned()),
        tokenizer: name.unwrap_or_else(|| "cl100k_base".into()),
        model,
        input: args.opt_value_from_str("--input")?,
        requests: args.opt_value_from_str("--requests")?.unwrap_or(1000),
        bytes: args.opt_value_from_str("--bytes")?.unwrap_or(1024),
        rounds: args.opt_value_from_str("--rounds")?.unwrap_or(1),
        rps: args.opt_value_from_str("--rps")?.unwrap_or(0),
        work_us: args.opt_value_from_str("--work-us")?.unwrap_or(0),
    };
    let cases = Case::select(
        &args
            .opt_value_from_str("--case")?
            .unwrap_or_else(|| String::from("all")),
    )?;
    let extra = args.finish();
    if !extra.is_empty() {
        return Err(Error::UnexpectedArgs(extra));
    }
    if config.bytes == 0 || config.requests == 0 || config.rounds == 0 {
        return Err(Error::NotPositive);
    }

    let count = if cases.contains(&Case::SharedPrefix) {
        config
            .requests
            .checked_add(1)
            .ok_or(Error::TooManyRequests)?
    } else if cases == [Case::Repeat] {
        1
    } else {
        config.requests
    };
    let source = workload::documents(config.input.as_deref(), count, config.bytes)?;
    for case in cases {
        let len = if case == Case::SharedPrefix {
            count
        } else {
            config.requests.min(count)
        };
        let workload = Workload::new(case, &source[..len], config.bytes);
        for round in 1..=config.rounds {
            let mut counter = load(&config.engine, &config.tokenizer, config.model.as_deref())?;
            for text in &workload.warmup {
                black_box(counter(text)?);
            }
            let row = measure(&config, case, round, &workload, counter)?;
            println!("{row}");
        }
    }
    Ok(())
}

fn measure(
    cfg: &Config,
    case: Case,
    round: usize,
    workload: &Workload,
    mut counter: Counter,
) -> Result<serde_json::Value> {
    let mut latencies = Vec::with_capacity(cfg.requests);
    let mut token_sum = 0u64;
    let mut bytes = 0u64;
    let work = Duration::from_micros(cfg.work_us);
    let cpu_start = ProcessTime::try_now()?;
    let start = Instant::now();
    for i in 0..cfg.requests {
        let arrival = if cfg.rps == 0 {
            Instant::now()
        } else {
            let due = start + Duration::from_secs_f64(i as f64 / f64::from(cfg.rps));
            if let Some(wait) = due.checked_duration_since(Instant::now()) {
                std::thread::sleep(wait);
            }
            due
        };
        if !work.is_zero() {
            let worker = ThreadTime::try_now()?;
            while worker.try_elapsed()? < work {
                std::hint::spin_loop();
            }
        }
        let doc = &workload.docs[i % workload.docs.len()];
        token_sum += black_box(counter(black_box(doc.as_str()))?) as u64;
        bytes += doc.len() as u64;
        latencies.push(arrival.elapsed());
    }
    let wall = start.elapsed().as_secs_f64();
    let cpu = cpu_start.try_elapsed()?.as_secs_f64();
    latencies.sort_unstable();
    let us = |p: usize| latencies[(latencies.len() * p).div_ceil(100) - 1].as_secs_f64() * 1e6;
    Ok(json!({
        "engine": cfg.engine, "tokenizer": cfg.tokenizer, "model": cfg.model, "input": cfg.input,
        "case": case.name(), "round": round, "max_bytes": cfg.bytes,
        "requests": cfg.requests, "bytes": bytes, "token_sum": token_sum,
        "target_rps": cfg.rps, "work_us": cfg.work_us, "wall_s": wall, "cpu_s": cpu,
        "cpu_pct_one_core": cpu / wall * 100., "cpu_us_per_request": cpu * 1e6 / cfg.requests as f64,
        "cpu_ms_per_mb": cpu * 1e9 / bytes as f64, "mb_per_s": bytes as f64 / 1e6 / wall,
        "requests_per_s": cfg.requests as f64 / wall,
        "latency_us": {"p50": us(50), "p95": us(95), "p99": us(99)}
    }))
}
