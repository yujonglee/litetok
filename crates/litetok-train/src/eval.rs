//! Error metrics.

use std::collections::BTreeMap;

use crate::{dataset::Row, labels::LabeledCorpus};
use litetok_core::Spec;
use serde::Serialize;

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
    sum / n as f64
}

#[derive(Clone, Copy)]
struct Error {
    tokens: usize,
    difference: f64,
}

impl Error {
    fn relative(self, floor: usize) -> f64 {
        self.difference.abs() / self.tokens.max(floor) as f64
    }
}

#[derive(Serialize)]
struct Summary {
    n: usize,
    mae: f64,
    mape: f64,
    p90_ape: f64,
    bias_tokens: f64,
    over_rate: f64,
}

fn summarize(errors: &[Error]) -> Summary {
    let mut relative: Vec<_> = errors.iter().map(|e| e.relative(1)).collect();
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

#[derive(Serialize)]
pub struct Metrics {
    #[serde(flatten)]
    groups: BTreeMap<String, Summary>,
    all: Summary,
    score: f64,
}

pub fn metrics<'a>(samples: impl Iterator<Item = (&'a Row, usize, usize)>) -> Metrics {
    let mut groups: BTreeMap<&str, Vec<Error>> = BTreeMap::new();
    let errors: Vec<_> = samples
        .map(|(row, count, prediction)| {
            let error = Error {
                tokens: count,
                difference: prediction as f64 - count as f64,
            };
            let band = match row.text.chars().count() {
                0..=32 => "short",
                33..=127 => "medium",
                _ => "long",
            };
            groups.entry(&row.domain).or_default().push(error);
            groups.entry(band).or_default().push(error);
            error
        })
        .collect();
    // Validation score gives each domain equal weight, with a five-token denominator floor.
    let score = mean(
        groups
            .iter()
            .filter(|(name, _)| !["short", "medium", "long"].contains(name))
            .map(|(_, members)| mean(members.iter().map(|e| e.relative(5)))),
    );
    Metrics {
        groups: groups
            .into_iter()
            .map(|(k, members)| (k.to_owned(), summarize(&members)))
            .collect(),
        all: summarize(&errors),
        score: round6(score),
    }
}

pub const MAX_TEST_MAPE: f64 = 0.10;

pub struct Evaluation {
    pub test: Metrics,
    pub baseline: Metrics,
    pub validation: Metrics,
    pub legacy_short: Metrics,
    pub legacy_long: Metrics,
}

impl Metrics {
    pub fn mape(&self) -> f64 {
        self.all.mape
    }
}

impl Evaluation {
    pub fn measure(spec: &Spec<'_>, labels: &LabeledCorpus<'_>) -> Self {
        let score = |split| {
            metrics(
                labels
                    .split(split)
                    .iter()
                    .map(|s| (s.row, s.count, spec.estimate_bytes(s.row.raw()))),
            )
        };
        Self {
            test: score("test"),
            baseline: metrics(labels.split("test").iter().map(|s| {
                (
                    s.row,
                    s.count,
                    (s.row.text.chars().count() as f64 / 4.0 + 0.5) as usize,
                )
            })),
            validation: score("validation"),
            legacy_short: score("legacy_short"),
            legacy_long: score("legacy_long"),
        }
    }

    pub fn passed(&self) -> bool {
        self.test.all.mape <= MAX_TEST_MAPE
    }

    pub fn print(&self, name: &str) {
        eprintln!(
            "[{name}] test MAPE {:.2}% (chars/4 {:.2}%) -> {}",
            100.0 * self.test.all.mape,
            100.0 * self.baseline.all.mape,
            if self.passed() { "pass" } else { "FAIL" }
        );
    }
}
