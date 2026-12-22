//! Error metrics.

use std::collections::BTreeMap;

use crate::{dataset::Row, labels::LabeledCorpus};
use serde::Serialize;
use stopdividingbyfour_core::Spec;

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

#[derive(Debug, Serialize)]
pub struct Metrics {
    #[serde(flatten)]
    domains: BTreeMap<String, Summary>,
    #[serde(flatten)]
    bands: BTreeMap<LengthBand, Summary>,
    all: Summary,
    score: f64,
}

pub fn metrics<'a>(samples: impl Iterator<Item = (&'a Row, usize, usize)>) -> Metrics {
    let mut domains: BTreeMap<&str, Vec<Error>> = BTreeMap::new();
    let mut bands: BTreeMap<LengthBand, Vec<Error>> = BTreeMap::new();
    let errors: Vec<_> = samples
        .map(|(row, count, prediction)| {
            let error = Error {
                tokens: count,
                difference: prediction as f64 - count as f64,
            };
            domains.entry(&row.domain).or_default().push(error);
            bands
                .entry(LengthBand::of(&row.text))
                .or_default()
                .push(error);
            error
        })
        .collect();
    // Validation score gives each domain equal weight, with a five-token denominator floor.
    let score = mean(
        domains
            .values()
            .map(|members| mean(members.iter().map(|e| e.relative(5)))),
    );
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
        score: round6(score),
    }
}

pub const MAX_TEST_MAPE: f64 = 0.10;

pub fn passes_mape_gate(mape: f64) -> bool {
    mape.is_finite() && mape <= MAX_TEST_MAPE
}

#[derive(Debug, Serialize)]
pub struct GateReport {
    pub max_test_mape: f64,
    pub passed: bool,
}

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

    /// Prints the error of each group, worst first.
    pub fn print_groups(&self) {
        let mut groups: Vec<_> = self.domains.iter().collect();
        groups.sort_by(|(_, a), (_, b)| b.mape.total_cmp(&a.mape));
        for (name, group) in groups {
            eprintln!(
                "  {name:<16} MAPE {:>6.2}%  bias {:>+7.2} tokens  n {}",
                100.0 * group.mape,
                group.bias_tokens,
                group.n
            );
        }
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
        passes_mape_gate(self.test.mape())
    }

    pub fn print(&self, name: &str) {
        eprintln!(
            "[{name}] test MAPE {:.2}% (chars/4 {:.2}%) -> {}",
            100.0 * self.test.all.mape,
            100.0 * self.baseline.all.mape,
            if self.passed() { "pass" } else { "FAIL" }
        );
        self.test.print_groups();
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
            fold: 0,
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
        assert_eq!(passes_mape_gate(value), expected);
    }

    #[rstest]
    fn metrics_handles_empty_and_preserves_absent_bands() {
        let empty = metrics(std::iter::empty());
        assert_eq!(empty.all.n, 0);
        assert_eq!(empty.score, 0.0);

        let short_row = row("prose", "hello world");
        let m = metrics(std::iter::once((&short_row, 2, 2)));
        let json = serde_json::to_value(&m).unwrap();
        let obj = json.as_object().unwrap();
        assert!(obj.contains_key("prose"));
        assert!(obj.contains_key("short"));
        assert!(!obj.contains_key("medium"));
        assert!(!obj.contains_key("long"));
        assert!(obj.contains_key("all"));
        assert!(obj.contains_key("score"));
    }
}
