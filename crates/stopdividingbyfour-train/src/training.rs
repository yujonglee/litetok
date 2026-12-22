//! Fit and evaluate one tokenizer against the corpus.

use ndarray::{Array1, Array2};
use serde::Serialize;
use stopdividingbyfour_core::{SingleUserEstimator, Spec, FEATURE_COUNT};
use stopdividingbyfour_registry::{Entry, EstimatorId, Source, TokenizerFamily, TokenizerId};

use crate::{
    dataset::Corpus,
    error::{Error, Result},
    eval::{Evaluation, GateReport, Metrics, MAX_TEST_MAPE},
    fit,
    requests::RequestReport,
    workspace::Workspace,
};

#[derive(Debug, Serialize)]
pub struct FitReport {
    pub objective: &'static str,
    pub lam: f64,
    pub steps: usize,
    pub weights: usize,
}

#[derive(Debug, Serialize)]
pub struct TokenizerReport<'a> {
    pub tokenizer: &'a str,
    pub family: TokenizerFamily,
    pub source: &'a Source,
    pub corpus: &'a str,
    pub count: &'static str,
    pub rows: usize,
    pub fit: FitReport,
    pub gate: GateReport,
    pub test: Metrics,
    pub test_chars_per_4: Metrics,
    pub validation: Metrics,
    pub legacy_short: Metrics,
    pub legacy_long: Metrics,
}

pub enum TrainedArtifact<'a> {
    Tokenizer {
        spec: Spec<'a>,
        report: Box<TokenizerReport<'a>>,
    },
    Request {
        spec: SingleUserEstimator<'a>,
        report: Box<RequestReport<'a>>,
    },
}

/// Pure output of training one registry entry; `id` is always `entry.id()`.
pub struct ArtifactBundle<'a> {
    pub id: TokenizerId<'a>,
    pub source: &'a Source,
    pub artifact: TrainedArtifact<'a>,
}

pub enum TargetOutcome<'a> {
    Passed(Box<ArtifactBundle<'a>>),
    FailedGate,
    Ineligible,
}

pub struct Trainer<'a> {
    corpus: &'a Corpus,
    features: Vec<[f32; FEATURE_COUNT]>,
}

impl<'a> Trainer<'a> {
    pub fn new(corpus: &'a Corpus) -> Self {
        let features = corpus
            .split("train")
            .iter()
            .map(|row| stopdividingbyfour_core::features(row.raw()))
            .collect();
        Self { corpus, features }
    }

    /// Fits and evaluates one entry without mutating the registry or stage.
    pub fn train<'e>(&self, entry: &'e Entry, workspace: &Workspace) -> Result<TargetOutcome<'e>>
    where
        'a: 'e,
    {
        if let Source::SingleUserCounts { sha256, .. } = &entry.source {
            return crate::requests::train(entry, sha256, self.corpus);
        }
        let id = entry.id();
        eprintln!("[{id}] labeling");
        let labels = match workspace.label(entry, self.corpus) {
            Ok(labeled) => labeled,
            Err(Error::Eligibility(e)) => {
                eprintln!("[{id}] not eligible: {e}");
                return Ok(TargetOutcome::Ineligible);
            }
            Err(e) => return Err(e),
        };

        // The fit reads only each row's exact count.
        let train = labels.split("train");
        let xs = Array2::from_shape_fn((train.len(), FEATURE_COUNT), |(i, j)| {
            f64::from(self.features[i][j])
        });
        let ys = Array1::from_iter(train.iter().map(|s| s.count as f64));
        let importance = self
            .corpus
            .split("train")
            .iter()
            .map(|row| importance(&row.domain))
            .collect();
        let coeffs = fit::fit_weighted(&xs, &ys, &importance);
        let spec = Spec {
            id: EstimatorId::new(id.as_str()).unwrap(),
            weights: stopdividingbyfour_core::LinearV1Weights::new(std::array::from_fn(|j| {
                coeffs[j] as f32
            }))
            .expect("finite coefficients"),
        };
        let scores = Evaluation::measure(&spec, &labels);
        scores.print(id.as_str());
        if !scores.passed() {
            return Ok(TargetOutcome::FailedGate);
        }
        let report = Box::new(TokenizerReport {
            tokenizer: id.as_str(),
            family: entry.family,
            source: &entry.source,
            corpus: &self.corpus.sha256,
            count: "raw text; no BOS/EOS or template; special-token strings counted as text",
            rows: labels.len(),
            fit: FitReport {
                objective: "MAPE by IRLS",
                lam: fit::LAMBDA,
                steps: fit::STEPS,
                weights: FEATURE_COUNT,
            },
            gate: GateReport {
                max_test_mape: MAX_TEST_MAPE,
                passed: true,
            },
            test: scores.test,
            test_chars_per_4: scores.baseline,
            validation: scores.validation,
            legacy_short: scores.legacy_short,
            legacy_long: scores.legacy_long,
        });
        Ok(TargetOutcome::Passed(Box::new(ArtifactBundle {
            id,
            source: &entry.source,
            artifact: TrainedArtifact::Tokenizer { spec, report },
        })))
    }
}

/// How many times a training row's error counts. Most groups are Wikipedia in other languages, which
/// would otherwise outweigh English, code and prompts.
fn importance(domain: &str) -> f64 {
    match domain {
        "prompt" => 10.0,
        "wiki-en" | "python" | "javascript" | "json" => 3.0,
        _ => 1.0,
    }
}

/// Scores the installed weights on the test split without changing them.
pub fn evaluate(entry: &Entry, workspace: &Workspace, corpus: &Corpus) -> Result<()> {
    let id = entry.id();
    let weights = entry
        .read_weights(
            stopdividingbyfour_core::LinearV1Weights::CONTRACT,
            &stopdividingbyfour_core::FEATURE_NAMES,
        )
        .map_err(|message| Error::ModelFile {
            path: entry.model_path(),
            message,
        })?;
    if let Source::SingleUserCounts { sha256, .. } = &entry.source {
        let test = crate::requests::evaluate(entry, sha256, corpus, weights)?;
        eprintln!(
            "[{id}] single-user-message test MAPE {:.2}%",
            100.0 * test.mape()
        );
        test.print_groups();
        return Ok(());
    }
    let spec = Spec {
        id: EstimatorId::new(id.as_str()).unwrap(),
        weights: stopdividingbyfour_core::LinearV1Weights::new(weights)
            .expect("finite coefficients"),
    };
    Evaluation::measure(&spec, &workspace.label(entry, corpus)?).print(id.as_str());
    Ok(())
}

#[cfg(test)]
#[path = "../research/linear_adapters.rs"]
mod linear_adapters;
