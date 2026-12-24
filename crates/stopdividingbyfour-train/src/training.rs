//! Fit and evaluate one raw-text tokenizer against the corpus.

use std::collections::BTreeMap;

use ndarray::{Array1, Array2, Axis};
use rayon::prelude::*;
use serde::Serialize;
use stopdividingbyfour_core::{features, LinearV1Weights, Spec, FEATURE_COUNT};
use stopdividingbyfour_registry::{EstimatorId, Source, TokenizerFamily};

use crate::{
    dataset::{Corpus, Row},
    error::Result,
    eval::{gate, metrics, weight, Metrics, MAX_VALIDATION_MAPE},
    files::{self, Generated, GoldenTexts},
    fit::{self, Recipe},
    labels::Labels,
};

#[derive(Serialize)]
struct FitReport {
    objective: &'static str,
    #[serde(flatten)]
    recipe: Recipe,
    weights: usize,
}

#[derive(Serialize)]
struct GateReport {
    max_validation_mape: f64,
    passed: bool,
}

#[derive(Serialize)]
struct Report<'a> {
    tokenizer: &'a str,
    family: TokenizerFamily,
    source: &'a Source,
    corpus: &'a str,
    /// SHA-256 of the label file.
    labels_sha256: String,
    count: &'static str,
    rows: usize,
    fit: FitReport,
    gate: GateReport,
    test: Metrics,
    test_chars_per_4: Metrics,
    validation: Metrics,
}

/// The part of a fit that depends only on the texts, so every fit of the same rows shares it.
pub struct Design<'a> {
    rows: Vec<&'a Row>,
    xs: Array2<f64>,
    importance: Array1<f64>,
}

impl<'a> Design<'a> {
    pub fn new(rows: impl IntoIterator<Item = &'a Row>, recipe: &Recipe) -> Self {
        let rows: Vec<_> = rows.into_iter().collect();
        let importance = rows
            .iter()
            .map(|row| weight(recipe.importance, &row.domain))
            .collect();
        let xs = rows
            .iter()
            .flat_map(|row| features(row.raw()).map(f64::from))
            .collect();
        Self {
            xs: Array2::from_shape_vec((rows.len(), FEATURE_COUNT), xs).unwrap(),
            importance,
            rows,
        }
    }

    fn select(&self, rows: &[usize]) -> Self {
        Self {
            rows: rows.iter().map(|&i| self.rows[i]).collect(),
            xs: self.xs.select(Axis(0), rows),
            importance: self.importance.select(Axis(0), rows),
        }
    }
}

/// Fits one count per row of `design`.
pub fn train(design: &Design, recipe: &Recipe, counts: &[usize]) -> LinearV1Weights {
    let ys = counts.iter().map(|&count| count as f64).collect();
    let bound = recipe.min_cost.bound();
    let coeffs = fit::fit(recipe, &design.xs, &ys, &design.importance, &bound);
    fit::linear_weights(&coeffs)
}

const FOLDS: usize = 3;

/// The shipped estimate of every row by a fit that did not see the row's document.
pub fn out_of_fold(design: &Design, recipe: &Recipe, counts: &[usize]) -> Vec<usize> {
    let mut estimates = vec![0; counts.len()];
    for fold in 0..FOLDS {
        let (held_out, rest): (Vec<_>, Vec<_>) =
            (0..counts.len()).partition(|&i| design.rows[i].doc % FOLDS == fold);
        let rest_counts: Vec<_> = rest.iter().map(|&i| counts[i]).collect();
        let spec = Spec {
            id: EstimatorId::new("fold").unwrap(),
            weights: train(&design.select(&rest), recipe, &rest_counts),
        };
        for i in held_out {
            estimates[i] = spec.estimate_bytes(design.rows[i].raw());
        }
    }
    estimates
}

/// [`out_of_fold`] estimates of the train split for each tokenizer.
pub fn out_of_fold_by_id<'a>(
    design: &Design,
    labels: impl IntoIterator<Item = &'a Labels>,
) -> BTreeMap<String, Vec<usize>> {
    let labels: Vec<_> = labels.into_iter().collect();
    labels
        .into_par_iter()
        .map(|labels| {
            let estimates = out_of_fold(design, &fit::RAW, labels.split("train"));
            (labels.id.clone(), estimates)
        })
        .collect()
}

/// A raw-text fit to publish.
pub struct Fit<'a> {
    pub id: &'a str,
    pub family: TokenizerFamily,
    /// The tokenizer that was counted to train `weights`. It can differ from the one with this ID.
    pub source: &'a Source,
    pub weights: LinearV1Weights,
}

/// The generated files of one fit. `labels` are the counts of the tokenizer that uses it.
/// Validation decides whether the fit ships. Test errors are only reported.
pub fn generate(
    fit: Fit,
    labels: &Labels,
    corpus: &Corpus,
    golden: &GoldenTexts,
) -> Result<Generated> {
    let id = fit.id;
    let spec = Spec {
        id: EstimatorId::new(id).unwrap(),
        weights: fit.weights,
    };
    let score = |split, estimate: &dyn Fn(&Row) -> usize| {
        metrics(
            labels
                .rows(corpus, split)
                .map(|(row, count)| (row, count, estimate(row))),
        )
    };
    let fitted = |row: &Row| spec.estimate_bytes(row.raw());
    let validation = score("validation", &fitted);
    gate(id, "validation", validation.mape(), MAX_VALIDATION_MAPE)?;
    let report = Report {
        tokenizer: id,
        family: fit.family,
        source: fit.source,
        corpus: &corpus.sha256,
        labels_sha256: labels.sha256()?,
        count: "raw text; no BOS/EOS or template; special-token strings counted as text",
        rows: corpus.splits().map(|(_, rows)| rows.len()).sum(),
        fit: FitReport {
            objective: "MAPE by IRLS",
            recipe: fit::RAW,
            weights: FEATURE_COUNT,
        },
        gate: GateReport {
            max_validation_mape: MAX_VALIDATION_MAPE,
            passed: true,
        },
        test: score("test", &fitted),
        test_chars_per_4: score("test", &|row| {
            (row.text.chars().count() as f64 / 4.0 + 0.5) as usize
        }),
        validation,
    };
    files::tokenizer(golden, fit.source, &spec, &report)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::dataset;

    #[rstest]
    fn an_out_of_fold_estimate_never_sees_its_document() {
        let corpus = dataset::committed().unwrap();
        let rows = corpus.split("train").iter();
        let design = Design::new(rows.filter(|row| row.domain == "wiki-en"), &fit::RAW);
        let mut counts: Vec<_> = design
            .rows
            .iter()
            .map(|row| row.raw().len().div_ceil(4))
            .collect();
        let before = out_of_fold(&design, &fit::RAW, &counts);
        for (row, count) in design.rows.iter().zip(&mut counts) {
            if row.doc == 4 {
                *count *= 10;
            }
        }
        let after = out_of_fold(&design, &fit::RAW, &counts);
        let changed = |edited: bool| {
            let rows = design.rows.iter().zip(before.iter().zip(&after));
            let mut rows = rows.filter(|(row, _)| (row.doc == 4) == edited).peekable();
            assert!(rows.peek().is_some());
            rows.any(|(_, (before, after))| before != after)
        };
        assert!(!changed(true));
        assert!(changed(false));
    }
}
