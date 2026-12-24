//! Error metrics.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::{dataset::Row, error::Result};

/// How many times each domain's error counts in raw-text fits. Most domains are Wikipedia in other
/// languages, which would otherwise outweigh English, code and prompts. It is separate from the
/// recipe so that a recipe change can be judged by an unchanged metric. The reported MAPE and the
/// gates count every row once.
pub const METRIC: &[(&str, f64)] = &[
    ("prompt", 10.0),
    ("wiki-en", 3.0),
    ("python", 3.0),
    ("javascript", 3.0),
    ("json", 3.0),
];

/// A domain's entry in `table`, or 1.
pub fn weight(table: &[(&str, f64)], domain: &str) -> f64 {
    table
        .iter()
        .find(|(name, _)| *name == domain)
        .map_or(1.0, |&(_, weight)| weight)
}

/// Rounded to six decimals so reports stay readable and stable.
fn round6(v: f64) -> f64 {
    format!("{v:.6}").parse().unwrap()
}

fn mean(values: impl Iterator<Item = f64>) -> f64 {
    let (mut sum, mut n) = (0.0, 0usize);
    for v in values {
        sum += v;
        n += 1;
    }
    if n == 0 {
        0.0
    } else {
        sum / n as f64
    }
}

/// The absolute error of an estimate, as a fraction of the count.
pub fn ape(estimate: usize, count: usize) -> f64 {
    estimate.abs_diff(count) as f64 / count.max(1) as f64
}

/// One-sided 95% upper bounds on a mean difference between two estimators.
pub struct Bounds {
    /// Weighted by [`METRIC`], over every row.
    pub overall: f64,
    /// Over the rows of each corpus group. Fixture domains are too small to bound.
    pub domains: BTreeMap<String, f64>,
}

/// Bounds the mean of `diff`, which has one value per row. The samples of a document are not
/// independent, so the variance is that of the documents.
pub fn paired(rows: &[Row], diff: &[f64]) -> Bounds {
    assert_eq!(rows.len(), diff.len());
    let mut domains = BTreeMap::<&str, Vec<_>>::new();
    let mut all = Vec::with_capacity(rows.len());
    for (row, &value) in rows.iter().zip(diff) {
        let document = (row.domain.as_str(), row.doc);
        all.push((document, weight(METRIC, &row.domain), value));
        if !row.domain.starts_with("fixture-") {
            let domain = domains.entry(&row.domain).or_default();
            domain.push((document, 1.0, value));
        }
    }
    Bounds {
        overall: upper_bound(&all),
        domains: domains
            .into_iter()
            .map(|(name, rows)| (name.to_owned(), upper_bound(&rows)))
            .collect(),
    }
}

/// The bound on the weighted mean of `(document, weight, value)` rows. Fewer than two documents
/// have no bound.
fn upper_bound<D: Ord + Copy>(rows: &[(D, f64, f64)]) -> f64 {
    let total: f64 = rows.iter().map(|(_, weight, _)| weight).sum();
    let mean = rows.iter().map(|(_, w, value)| w * value).sum::<f64>() / total;
    let mut residuals = BTreeMap::<D, f64>::new();
    for &(document, weight, value) in rows {
        *residuals.entry(document).or_default() += weight * (value - mean);
    }
    let n = residuals.len() as f64;
    if n < 2.0 {
        return f64::INFINITY;
    }
    let squares: f64 = residuals.values().map(|r| r * r).sum();
    mean + 1.645 * (n / (n - 1.0) * squares).sqrt() / total
}

#[derive(Clone, Copy)]
struct Error {
    difference: f64,
    relative: f64,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LengthBand {
    Short,
    Medium,
    Long,
}

impl LengthBand {
    fn of(text: &str) -> Self {
        match text.chars().count() {
            0..=32 => Self::Short,
            33..=127 => Self::Medium,
            _ => Self::Long,
        }
    }
}

#[derive(Debug, Serialize)]
struct Summary {
    n: usize,
    mae: f64,
    mape: f64,
    p90_ape: f64,
    bias_tokens: f64,
    over_rate: f64,
}

fn summarize(errors: &[Error]) -> Summary {
    if errors.is_empty() {
        return Summary {
            n: 0,
            mae: 0.0,
            mape: 0.0,
            p90_ape: 0.0,
            bias_tokens: 0.0,
            over_rate: 0.0,
        };
    }
    let mut relative: Vec<_> = errors.iter().map(|e| e.relative).collect();
    relative.sort_by(f64::total_cmp);
    let n = errors.len();
    Summary {
        n,
        mae: round6(mean(errors.iter().map(|e| e.difference.abs()))),
        mape: round6(mean(relative.iter().copied())),
        p90_ape: round6(relative[(0.9 * n as f64).ceil() as usize - 1]),
        bias_tokens: round6(mean(errors.iter().map(|e| e.difference))),
        over_rate: round6(errors.iter().filter(|e| e.difference > 0.0).count() as f64 / n as f64),
    }
}

#[derive(Debug, Serialize)]
pub struct Metrics {
    #[serde(flatten)]
    domains: BTreeMap<String, Summary>,
    #[serde(flatten)]
    bands: BTreeMap<LengthBand, Summary>,
    all: Summary,
}

pub fn metrics<'a>(samples: impl Iterator<Item = (&'a Row, usize, usize)>) -> Metrics {
    let mut domains: BTreeMap<&str, Vec<Error>> = BTreeMap::new();
    let mut bands: BTreeMap<LengthBand, Vec<Error>> = BTreeMap::new();
    let errors: Vec<_> = samples
        .map(|(row, count, prediction)| {
            let error = Error {
                difference: prediction as f64 - count as f64,
                relative: ape(prediction, count),
            };
            domains.entry(&row.domain).or_default().push(error);
            bands
                .entry(LengthBand::of(&row.text))
                .or_default()
                .push(error);
            error
        })
        .collect();
    Metrics {
        domains: domains
            .into_iter()
            .map(|(k, members)| (k.to_owned(), summarize(&members)))
            .collect(),
        bands: bands
            .into_iter()
            .map(|(k, members)| (k, summarize(&members)))
            .collect(),
        all: summarize(&errors),
    }
}

/// The highest validation error of a raw-text fit that ships.
pub const MAX_VALIDATION_MAPE: f64 = 0.20;
/// The highest test error of a request fit that ships. Request counts have no validation split.
pub const MAX_TEST_MAPE: f64 = 0.25;

/// Fails unless the fit's error on `split` is a number no larger than `max`.
pub fn gate(id: &str, split: &'static str, mape: f64, max: f64) -> Result<()> {
    if mape.is_finite() && mape <= max {
        return Ok(());
    }
    Err(crate::error::Error::Gate {
        id: id.to_owned(),
        split,
        mape: 100.0 * mape,
        max: 100.0 * max,
    })
}

impl Metrics {
    pub fn mape(&self) -> f64 {
        self.all.mape
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn row(domain: &str, text: &str) -> Row {
        Row {
            text: text.to_owned(),
            domain: domain.to_owned(),
            doc: 0,
        }
    }

    #[rstest]
    #[case::zero(0.0, true)]
    #[case::at_threshold(MAX_TEST_MAPE, true)]
    #[case::above_threshold(MAX_TEST_MAPE + 1e-6, false)]
    #[case::nan(f64::NAN, false)]
    #[case::pos_inf(f64::INFINITY, false)]
    #[case::neg_inf(f64::NEG_INFINITY, false)]
    fn gate_rejects_nan_inf_and_above_threshold(#[case] value: f64, #[case] expected: bool) {
        let result = gate("example", "test", value, MAX_TEST_MAPE);
        assert_eq!(result.is_ok(), expected);
    }

    #[rstest]
    #[case::over(12, 10, 0.2)]
    #[case::under(8, 10, 0.2)]
    #[case::no_tokens(3, 0, 3.0)]
    fn ape_is_relative_to_the_count(
        #[case] estimate: usize,
        #[case] count: usize,
        #[case] expected: f64,
    ) {
        assert_eq!(ape(estimate, count), expected);
    }

    #[rstest]
    fn paired_bounds_cluster_by_document_and_weight_domains() {
        let rows = [
            ("prompt", 0),
            ("prompt", 0),
            ("prompt", 1),
            ("wiki-xx", 0),
            ("fixture-emoji", 7),
        ]
        .map(|(domain, doc)| Row {
            doc,
            ..row(domain, "text")
        });
        let bounds = paired(&rows, &[0.1, 0.3, 0.2, 0.4, 0.0]);

        // Two documents with means 0.2 and 0.2: their residuals cancel within the first one.
        assert!((bounds.domains["prompt"] - 0.2).abs() < 1e-12);
        // One document says nothing about others.
        assert_eq!(bounds.domains["wiki-xx"], f64::INFINITY);
        assert!(!bounds.domains.contains_key("fixture-emoji"));

        // Weights 10, 10, 10, 1, 1. Mean (1 + 3 + 2 + 0.4) / 32 = 0.2. Document residuals
        // 0, 0, 0.2 and -0.2, so the bound is 0.2 + 1.645 * sqrt(4 / 3 * 0.08) / 32.
        let expected = 0.2 + 1.645 * (0.32_f64 / 3.0).sqrt() / 32.0;
        assert!((bounds.overall - expected).abs() < 1e-12);

        // Without clusters, 0.1 and 0.3 would widen the bound. Apart, they do.
        let apart = [("wiki-xx", 0), ("wiki-xx", 1)].map(|(domain, doc)| Row {
            doc,
            ..row(domain, "text")
        });
        let bound = paired(&apart, &[0.1, 0.3]).domains["wiki-xx"];
        assert!((bound - (0.2 + 1.645 * 0.04_f64.sqrt() / 2.0)).abs() < 1e-12);
    }

    #[rstest]
    fn metrics_handles_empty_and_preserves_absent_bands() {
        let empty = metrics(std::iter::empty());
        assert_eq!(empty.all.n, 0);

        let short_row = row("prose", "hello world");
        let m = metrics(std::iter::once((&short_row, 2, 2)));
        let json = serde_json::to_value(&m).unwrap();
        let obj = json.as_object().unwrap();
        assert!(obj.contains_key("prose"));
        assert!(obj.contains_key("short"));
        assert!(!obj.contains_key("medium"));
        assert!(!obj.contains_key("long"));
        assert!(obj.contains_key("all"));
    }

    #[rstest]
    fn the_gated_error_counts_every_row_once() {
        let (prose, code) = (row("prose", "hi"), row("code", "x"));
        let m = metrics([(&prose, 1, 2), (&prose, 1, 2), (&code, 1, 1)].into_iter());
        assert_eq!(m.mape(), 0.666667);
    }
}
