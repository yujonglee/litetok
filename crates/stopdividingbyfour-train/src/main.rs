//! Trains stopdividingbyfour's model data.
//!
//! ```text
//! cargo run --release -p stopdividingbyfour-train -- train [OWNER/REPO[=ID] ...]
//! cargo run --release -p stopdividingbyfour-train -- resolve MODEL ...
//! ```
//!
//! `train` pins the given Hub repositories, counts the frozen corpus with every tokenizer that has
//! no current labels, decides which tokenizers share a fit, and rebuilds every generated file of
//! crates/stopdividingbyfour-registry. If any step fails, nothing is written.
//!
//! A raw-text fit needs only each text's exact token count, from data/labels. Request fits use
//! labeled totals. The model is evaluated in memory with `stopdividingbyfour_core::Spec`, so the numbers in
//! the report are the shipped runtime's. Raw-text fits need a validation MAPE of at most
//! `MAX_VALIDATION_MAPE`, and request fits a test MAPE of at most `MAX_TEST_MAPE`.
//!
//! The generated files are a pure function of the repository's inputs, `workspace::build`. A test
//! compares them with the committed files.

mod cli;
mod counts;
mod dataset;
mod error;
mod eval;
mod files;
mod fit;
mod labels;
mod requests;
mod resolve;
mod sharing;
mod sources;
#[cfg(test)]
mod testing;
mod training;
mod workspace;

#[cfg(test)]
#[path = "../research/ablation.rs"]
mod ablation;

use std::process::ExitCode;

use cli::Command;
use error::Result;
use workspace::Env;

fn run(command: Command) -> Result<()> {
    match command {
        Command::Resolve(models) => resolve::run(&models),
        Command::Train(pins) => {
            let env = Env::load()?;
            let corpus = env.load_corpus()?;
            let root = workspace::root();
            workspace::train(root, corpus, env.alternate(), &pins, &sources::fetch)
        }
    }
}

fn main() -> ExitCode {
    let Some(command) = Command::parse(pico_args::Arguments::from_env()) else {
        eprintln!("{}", cli::USAGE);
        return ExitCode::from(2);
    };
    match run(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
