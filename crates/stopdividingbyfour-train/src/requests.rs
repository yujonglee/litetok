//! Fit request totals without a tokenizer vocabulary or token boundaries.
use std::collections::{BTreeMap, HashMap};

use serde::Serialize;
use stopdividingbyfour_core::{LinearV1Weights, SingleUserEstimator};
use stopdividingbyfour_registry::{Entry, Source, TokenizerFamily};

use crate::{
    dataset::{sha256_hex, Corpus, Row},
    error::{Error, Result},
    eval::{gate, metrics, Metrics, MAX_TEST_MAPE},
    files::{self, Generated, GoldenTexts},
    fit,
    training::{self, Design},
};

#[derive(Serialize)]
struct GateReport {
    max_test_mape: f64,
    passed: bool,
}

#[derive(Serialize)]
struct Report<'a> {
    model: &'a str,
    family: TokenizerFamily,
    count: &'static str,
    source: &'a Source,
    corpus: &'a str,
    train_rows: usize,
    calibration: Metrics,
    test: Metrics,
    gate: GateReport,
}

type Labeled<'a> = BTreeMap<&'static str, Vec<(&'a Row, usize)>>;

/// The corpus rows that have a count in `counts`, the entry's label file. The others are skipped.
pub(crate) fn label<'a>(entry: &Entry, counts: &[u8], corpus: &'a Corpus) -> Result<Labeled<'a>> {
    let id = entry.id();
    if sha256_hex(counts) != entry.source.sha256() {
        return Err(Error::RequestDigest { id: id.to_string() });
    }
    let mut counts: HashMap<String, usize> =
        serde_json::from_slice(counts).map_err(|source| Error::RequestJson {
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

fn estimator(entry: &Entry, weights: LinearV1Weights) -> SingleUserEstimator<'_> {
    SingleUserEstimator {
        id: entry
            .request_model()
            .expect("SingleUserCounts entry has a request model"),
        family: entry.family,
        source_sha256: entry.source.sha256(),
        trained: entry.trained_frame().unwrap(),
        weights,
    }
}

/// Fits labeled request totals.
pub fn fit(rows: &[(&Row, usize)]) -> LinearV1Weights {
    let design = Design::new(rows.iter().map(|&(row, _)| row), &fit::REQUEST);
    let counts: Vec<_> = rows.iter().map(|&(_, count)| count).collect();
    training::train(&design, &fit::REQUEST, &counts)
}

/// The generated files of one entry. `counts` is its label file.
pub fn generate(
    entry: &Entry,
    counts: &[u8],
    corpus: &Corpus,
    golden: &GoldenTexts,
) -> Result<Generated> {
    let splits = label(entry, counts, corpus)?;
    let train = &splits["train"];
    let spec = estimator(entry, fit(train));
    let test = score(&spec, &splits["test"]);
    gate(entry.id().as_str(), "test", test.mape(), MAX_TEST_MAPE)?;
    let report = Report {
        model: spec.id.as_str(),
        family: entry.family,
        count: "one nonempty user text message, default settings",
        source: &entry.source,
        corpus: &corpus.sha256,
        train_rows: train.len(),
        calibration: score(&spec, &splits["calibration"]),
        test,
        gate: GateReport {
            max_test_mape: MAX_TEST_MAPE,
            passed: true,
        },
    };
    files::request(golden, &entry.source, &spec, &report)
}

#[cfg(test)]
mod tests {
    use stopdividingbyfour_registry::Registry;

    use super::*;
    use crate::{dataset, workspace};

    #[test]
    fn test_error_and_the_pinned_digest_gate_request_fits() {
        const ID: &str = "claude-4.7-5.x";
        let corpus = dataset::committed().unwrap();
        let golden = GoldenTexts::load(workspace::root()).unwrap();
        let read = |file| std::fs::read_to_string(Registry::bundled_dir().join(ID).join(file));
        let (manifest, counts) = (
            read("tokenizer.toml").unwrap(),
            read("counts.json").unwrap(),
        );
        let run = |manifest: &str, counts: &str| {
            let registry = Registry::from_manifests(&[(ID, manifest)]).unwrap();
            generate(&registry.entries()[0], counts.as_bytes(), &corpus, &golden)
        };
        run(&manifest, &counts).unwrap();

        let mut wrong: BTreeMap<String, usize> = serde_json::from_str(&counts).unwrap();
        for row in corpus.split("test") {
            if let Some(count) = wrong.get_mut(&sha256_hex(row.raw())) {
                *count *= 10;
            }
        }
        let wrong = serde_json::to_string(&wrong).unwrap();
        assert!(matches!(
            run(&manifest, &wrong),
            Err(Error::RequestDigest { .. })
        ));
        let pin = |counts: &str| sha256_hex(counts.as_bytes());
        let manifest = manifest.replace(&pin(&counts), &pin(&wrong));
        assert!(matches!(
            run(&manifest, &wrong),
            Err(Error::Gate { split: "test", max, .. }) if max == 25.0
        ));
    }
}
