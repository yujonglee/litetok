//! Fit request totals without a tokenizer vocabulary or token boundaries.
use std::collections::{BTreeMap, HashMap};

use ndarray::{Array1, Array2};
use serde::Serialize;
use stopdividingbyfour_core::{features, SingleUserEstimator, FEATURE_COUNT};
use stopdividingbyfour_registry::{Entry, Source, TokenizerFamily};

use crate::{
    dataset::{sha256_hex, Corpus, Row},
    error::{Error, Result},
    eval::{metrics, passes_mape_gate, GateReport, Metrics, MAX_TEST_MAPE},
    fit,
    training::{ArtifactBundle, TargetOutcome, TrainedArtifact},
};

#[derive(Debug, Serialize)]
pub struct RequestReport<'a> {
    pub model: &'a str,
    pub family: TokenizerFamily,
    pub count: &'static str,
    pub source: &'a Source,
    pub corpus: &'a str,
    pub train_rows: usize,
    pub calibration: Metrics,
    pub test: Metrics,
    pub gate: GateReport,
}

type Labeled<'a> = BTreeMap<&'static str, Vec<(&'a Row, usize)>>;

/// The corpus rows that have a recorded request count. The others are skipped.
fn label<'a>(entry: &Entry, pin: &str, corpus: &'a Corpus) -> Result<Labeled<'a>> {
    let id = entry.id();
    let path = entry.counts_path();
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(source) => return Err(Error::RequestFile { path, source }),
    };
    if sha256_hex(&bytes) != pin {
        return Err(Error::RequestDigest { id: id.to_string() });
    }
    let mut counts: HashMap<String, usize> =
        serde_json::from_slice(&bytes).map_err(|source| Error::RequestJson {
            id: id.to_string(),
            source,
        })?;
    let mut splits = BTreeMap::new();
    for (split, rows) in corpus.splits() {
        let mut labeled = Vec::new();
        for row in rows {
            if let Some(count) = counts.remove(&sha256_hex(row.raw())) {
                if row.text.is_empty() || count == 0 || count > i32::MAX as usize {
                    return Err(Error::InvalidRequestExample {
                        id: id.to_string(),
                        split,
                    });
                }
                labeled.push((row, count));
            }
        }
        splits.insert(split, labeled);
    }
    if !counts.is_empty()
        || ["train", "test", "calibration"]
            .iter()
            .any(|s| splits[s].is_empty())
    {
        return Err(Error::RequestCoverage { id: id.to_string() });
    }
    Ok(splits)
}

fn score(spec: &SingleUserEstimator<'_>, rows: &[(&Row, usize)]) -> Metrics {
    metrics(
        rows.iter()
            .map(|&(row, n)| (row, n, spec.estimate(&row.text).unwrap())),
    )
}

/// Scores installed weights on the labeled test rows.
pub fn evaluate(
    entry: &Entry,
    pin: &str,
    corpus: &Corpus,
    weights: [f32; FEATURE_COUNT],
) -> Result<Metrics> {
    let spec = SingleUserEstimator {
        id: entry
            .request_model()
            .expect("SingleUserCounts entry has a request model"),
        family: entry.family,
        source_sha256: entry.source.sha256(),
        trained: entry.trained_frame().unwrap(),
        weights: stopdividingbyfour_core::LinearV1Weights::new(weights)
            .expect("finite coefficients"),
    };
    Ok(score(&spec, &label(entry, pin, corpus)?["test"]))
}

pub fn train<'a>(entry: &'a Entry, pin: &str, corpus: &'a Corpus) -> Result<TargetOutcome<'a>> {
    let id = entry.id();
    let splits = label(entry, pin, corpus)?;
    let train = &splits["train"];
    let mut xs = Array2::zeros((train.len(), FEATURE_COUNT));
    for (mut x, (row, _)) in xs.rows_mut().into_iter().zip(train) {
        for (out, feature) in x.iter_mut().zip(features(row.raw())) {
            *out = f64::from(feature);
        }
    }
    let ys = Array1::from_iter(train.iter().map(|(_, n)| *n as f64));
    let coeffs = fit::fit(&xs, &ys);
    let model = entry
        .request_model()
        .expect("SingleUserCounts entry has a request model");
    let spec = SingleUserEstimator {
        id: model,
        family: entry.family,
        source_sha256: entry.source.sha256(),
        trained: entry.trained_frame().unwrap(),
        weights: stopdividingbyfour_core::LinearV1Weights::new(std::array::from_fn(|i| {
            coeffs[i] as f32
        }))
        .expect("finite coefficients"),
    };
    let evaluate = |split: &str| score(&spec, &splits[split]);
    let test = evaluate("test");
    let passed = passes_mape_gate(test.mape());
    eprintln!(
        "[{id}] single-user-message test MAPE {:.2}% -> {}",
        test.mape() * 100.0,
        if passed { "pass" } else { "FAIL" }
    );
    test.print_groups();
    if !passed {
        return Ok(TargetOutcome::FailedGate);
    }
    let report = Box::new(RequestReport {
        model: model.as_str(),
        family: entry.family,
        count: "one nonempty user text message, default settings",
        source: &entry.source,
        corpus: &corpus.sha256,
        train_rows: train.len(),
        calibration: evaluate("calibration"),
        test,
        gate: GateReport {
            max_test_mape: MAX_TEST_MAPE,
            passed: true,
        },
    });
    Ok(TargetOutcome::Passed(Box::new(ArtifactBundle {
        id,
        source: &entry.source,
        artifact: TrainedArtifact::Request { spec, report },
    })))
}
