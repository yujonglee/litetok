//! Fit and evaluate one tokenizer against the corpus.

use litetok_core::{Spec, FEATURE_COUNT};
use litetok_registry::Entry;
use ndarray::{Array1, Array2};
use serde_json::json;

use crate::{
    dataset::Corpus,
    error::Result,
    eval::{Evaluation, MAX_TEST_MAPE},
    fit,
    workspace::{Stage, Workspace},
};

pub struct Trainer<'a> {
    corpus: &'a Corpus,
    features: Vec<[f32; FEATURE_COUNT]>,
}

impl<'a> Trainer<'a> {
    pub fn new(corpus: &'a Corpus) -> Self {
        let features = corpus
            .split("train")
            .iter()
            .map(|row| litetok_core::features(row.raw()))
            .collect();
        Self { corpus, features }
    }

    /// Only passing candidates replace the tokenizer's staged artifacts.
    pub fn train(&self, entry: &Entry, workspace: &Workspace, stage: &Stage<'_>) -> Result<bool> {
        if let litetok_registry::Source::SingleUserCounts { sha256, .. } = &entry.source {
            return crate::requests::train(entry, sha256, self.corpus, stage);
        }
        let id = entry.id();
        eprintln!("[{id}] labeling");
        let labels = match workspace.label(entry, self.corpus) {
            Ok(labeled) => labeled,
            Err(e) => {
                eprintln!("[{id}] not eligible: {e}");
                return Ok(false);
            }
        };

        // The fit reads only each row's exact count.
        let train = labels.split("train");
        let xs = Array2::from_shape_fn((train.len(), FEATURE_COUNT), |(i, j)| {
            f64::from(self.features[i][j])
        });
        let ys = Array1::from_iter(train.iter().map(|s| s.count as f64));
        let coeffs = fit::fit(&xs, &ys);
        let spec = Spec {
            id,
            weights: std::array::from_fn(|j| coeffs[j] as f32),
        };
        let scores = Evaluation::measure(&spec, &labels);
        scores.print(id.as_str());
        if !scores.passed() {
            return Ok(false);
        }
        let report = json!({
            "tokenizer": id.as_str(), "family": entry.family, "source": toml::Table::try_from(&entry.source).unwrap(), "corpus": self.corpus.sha256,
            "count": "raw text; no BOS/EOS or template; special-token strings counted as text",
            "rows": labels.len(),
            "fit": {"objective": "MAPE by IRLS", "lam": fit::LAMBDA, "steps": fit::STEPS, "weights": FEATURE_COUNT},
            "gate": {"max_test_mape": MAX_TEST_MAPE, "passed": true},
            "test": scores.test, "test_chars_per_4": scores.baseline,
            "validation": scores.validation, "legacy_short": scores.legacy_short, "legacy_long": scores.legacy_long,
        });
        stage.write(&spec, &entry.source, &report);
        Ok(true)
    }
}

#[cfg(test)]
#[path = "../research/linear_adapters.rs"]
mod linear_adapters;
