//! Trains stopdividingbyfour's model data.
//!
//! ```text
//! cargo run --release -p stopdividingbyfour-train -- tokenizer NAME [NAME ...]   label, fit, gate, install
//! cargo run --release -p stopdividingbyfour-train -- tokenizer --family bpe
//! cargo run --release -p stopdividingbyfour-train -- tokenizer --all
//! cargo run --release -p stopdividingbyfour-train -- evaluate --all      score the installed weights by group
//! ```
//!
//! Every tokenizer is trained on its own, from the frozen corpus and its pinned source, and owns
//! its folder (crates/stopdividingbyfour-registry/tokenizers/NAME/generated/): the source pin, one linear
//! weight per feature, golden results and report.json. Training one tokenizer writes only its own
//! folder, so it cannot change any other tokenizer's estimates.
//!
//! The fit needs only each text's exact token count: local tokenizers supply it from their pinned
//! files, and hosted request models from labeled totals. The model is evaluated in memory with
//! `stopdividingbyfour_core::Spec`, so the numbers in the report are the shipped runtime's. Installation
//! requires test MAPE at most `MAX_TEST_MAPE`. Before installing, `cargo test -p stopdividingbyfour-runtime`
//! runs against the staged data: the embedded weights must reproduce the golden results this
//! process computed.

mod cli;
#[cfg(test)]
#[path = "../research/boundary_table.rs"]
mod context;
mod counts;
mod dataset;
mod error;
mod eval;
mod files;
mod fit;
mod labels;
mod requests;
mod sources;
mod training;
mod workspace;

#[cfg(test)]
#[path = "../research/weight_sharing.rs"]
mod weight_sharing;

use std::process::ExitCode;

use cli::Command;
use error::{Error, Result};
use training::{TargetOutcome, Trainer};
use workspace::Workspace;

fn run(command: Command) -> Result<()> {
    let (selection, train) = match command {
        Command::Sources(pins) => return sources::generate(&pins),
        Command::Identify(path) => return sources::identify(&path),
        Command::Resolve(models) => return counts::resolve(&models),
        Command::Labels { targets, out } => return counts::generate(targets, &out),
        Command::Train(selection) => (selection, true),
        Command::Evaluate(selection) => (selection, false),
    };
    let workspace = Workspace::local()?;
    let entries = workspace.tokenizers(&selection)?;
    let corpus = workspace.corpus()?;
    if !train {
        for entry in entries {
            training::evaluate(entry, &workspace, &corpus)?;
        }
        return Ok(());
    }
    let trainer = Trainer::new(&corpus);
    let mut passed = Vec::new();
    let mut failed = Vec::new();

    for entry in entries {
        match trainer.train(entry, &workspace)? {
            TargetOutcome::Passed(bundle) => passed.push(*bundle),
            TargetOutcome::FailedGate | TargetOutcome::Ineligible => {
                failed.push(entry.id().as_str().to_owned());
            }
        }
    }
    workspace.commit(&passed)?;
    if !failed.is_empty() {
        return Err(Error::Kept(failed));
    }
    Ok(())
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
