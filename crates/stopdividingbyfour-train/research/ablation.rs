//! Offline refits using only checked-in labels. See data/README.md for reproduction.
use std::{collections::BTreeMap, fs, path::Path};

use ndarray::{Array1, Array2};
use rayon::prelude::*;
use serde_json::{json, Value};
use stopdividingbyfour_core::{features, LinearV1Weights, Spec, FEATURE_COUNT, FEATURE_NAMES};
use stopdividingbyfour_registry::{Entry, EstimatorId, Source};

use crate::{
    cli::Selection,
    dataset::{Corpus, Row},
    fit, requests,
    sources::Reference,
    training::importance,
    workspace::Workspace,
};

type Samples<'a> = BTreeMap<&'static str, Vec<(&'a Row, usize)>>;
type Scores = BTreeMap<String, f64>;
type Trials = BTreeMap<&'static str, BTreeMap<&'static str, Scores>>;

fn samples<'a>(entry: &Entry, corpus: &'a Corpus) -> Samples<'a> {
    if let Source::SingleUserCounts { sha256, .. } = &entry.source {
        return requests::label(entry, sha256, corpus).unwrap();
    }
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("data/labels/{}.json", entry.id()));
    let reference = Reference::parse(&path, &fs::read(&path).unwrap(), corpus).unwrap();
    corpus
        .splits()
        .map(|(split, rows)| {
            (
                split,
                rows.iter()
                    .zip(reference.counts[split].iter().copied())
                    .collect(),
            )
        })
        .collect()
}

fn score(rows: &[(&Row, usize)], weights: LinearV1Weights) -> Scores {
    // Nonempty request totals use the same dot product and rounding as raw text.
    let spec = Spec {
        id: EstimatorId::new("ablation").unwrap(),
        weights,
    };
    let mut groups = BTreeMap::<&str, (f64, usize)>::new();
    for &(row, count) in rows {
        let error = spec.estimate_bytes(row.raw()).abs_diff(count) as f64 / count.max(1) as f64;
        for group in ["all", row.domain.as_str()] {
            let (sum, n) = groups.entry(group).or_default();
            *sum += error;
            *n += 1;
        }
    }
    groups
        .into_iter()
        .map(|(name, (sum, n))| (name.to_owned(), 100.0 * sum / n as f64))
        .collect()
}

// Compare unrounded scores on every split, including calibration and legacy fixtures.
fn check_dense_scores(splits: &Samples, weights: LinearV1Weights) {
    let spec = Spec {
        id: EstimatorId::new("ablation").unwrap(),
        weights,
    };
    for (row, _) in splits.values().flatten() {
        let values = features(row.raw());
        let mut dense = values[0] * weights[0];
        for i in 1..FEATURE_COUNT {
            dense += values[i] * weights[i];
        }
        assert_eq!(spec.raw(row.raw()).to_bits(), f64::from(dense).to_bits());
    }
}

// Each column sums the counters in its group. Expansion back to v1 preserves the SDK's
// accumulation order, including when several counters share the same learned coefficient.
type Groups = Vec<Vec<usize>>;

fn omit(removed: &[usize]) -> Groups {
    (0..FEATURE_COUNT)
        .filter(|i| !removed.contains(i))
        .map(|i| vec![i])
        .collect()
}

// Ward clustering on train-only slopes. Keep scalar counts and byte adjustments separate.
fn grouped(weights: &LinearV1Weights, width: usize) -> Groups {
    let mut groups = omit(&[]);
    while groups.len() > width {
        let mut best = (f64::INFINITY, 0, 0);
        for range in [9..15, 16..22] {
            for (i, a) in groups
                .iter()
                .enumerate()
                .filter(|(_, g)| range.contains(&g[0]))
            {
                for (j, b) in groups
                    .iter()
                    .enumerate()
                    .take(i)
                    .filter(|(_, g)| range.contains(&g[0]))
                {
                    let mean = |g: &[usize]| {
                        g.iter().map(|&k| f64::from(weights[k])).sum::<f64>() / g.len() as f64
                    };
                    let cost =
                        (mean(a) - mean(b)).powi(2) / (1.0 / a.len() as f64 + 1.0 / b.len() as f64);
                    if cost < best.0 {
                        best = (cost, i, j);
                    }
                }
            }
        }
        let (_, i, j) = best;
        let merged = groups.remove(i);
        groups[j].extend(merged);
    }
    groups
}

fn measure(entry: &Entry, splits: &Samples) -> Trials {
    let request = matches!(entry.source, Source::SingleUserCounts { .. });
    let train = &splits["train"];
    let xs: Vec<_> = train.iter().map(|(row, _)| features(row.raw())).collect();
    let ys = Array1::from_iter(train.iter().map(|(_, count)| *count as f64));
    let importance = Array1::from_iter(train.iter().map(|(row, _)| {
        if request {
            1.0
        } else {
            importance(&row.domain)
        }
    }));
    let refit = |groups: &Groups| {
        let matrix = Array2::from_shape_fn((xs.len(), groups.len()), |(row, col)| {
            groups[col].iter().map(|&i| f64::from(xs[row][i])).sum()
        });
        let coeffs = fit::fit_weighted(&matrix, &ys, &importance);
        let mut weights = [0.0; FEATURE_COUNT];
        for (group, coeff) in groups.iter().zip(coeffs) {
            for &i in group {
                weights[i] = coeff as f32;
            }
        }
        LinearV1Weights::new(weights).unwrap()
    };
    let full = refit(&omit(&[]));
    let installed = entry
        .read_weights(LinearV1Weights::CONTRACT, &FEATURE_NAMES)
        .unwrap();
    assert_eq!(full.bits(), installed.map(f32::to_bits), "{}", entry.id());
    check_dense_scores(splits, full);
    let mut variants = vec![("full", omit(&[]))];
    variants.extend(
        FEATURE_NAMES
            .iter()
            .enumerate()
            .map(|(i, &name)| (name, omit(&[i]))),
    );
    if !request {
        let mut kana = omit(&[11]);
        kana[10].push(11);
        variants.extend([
            ("kana", kana),
            ("group18", grouped(&full, 18)),
            ("group16", grouped(&full, 16)),
            ("patterns", omit(&[2, 3, 4, 5, 6])),
            ("byte_corrections", omit(&[16, 17, 18, 19, 20, 21])),
            ("without_scripts", omit(&(8..22).collect::<Vec<_>>())),
        ]);
    }
    variants
        .into_par_iter()
        .map(|(name, groups)| {
            let weights = if name == "full" { full } else { refit(&groups) };
            let mut scores: BTreeMap<_, _> = [
                "train",
                if request { "calibration" } else { "validation" },
                "test",
            ]
            .into_iter()
            .map(|split| (split, score(&splits[split], weights)))
            .collect();
            if !request {
                let emoji: Vec<_> = ["legacy_short", "legacy_long"]
                    .into_iter()
                    .flat_map(|s| &splits[s])
                    .filter(|(row, _)| row.domain == "fixture-emoji")
                    .copied()
                    .collect();
                assert_eq!(emoji.len(), 2);
                scores.insert("emoji", score(&emoji, weights));
            }
            (name, scores)
        })
        .collect()
}

fn support(rows: &[(&Row, usize)]) -> Vec<usize> {
    let mut counts = vec![0; FEATURE_COUNT];
    for (row, _) in rows {
        for (n, value) in counts.iter_mut().zip(features(row.raw())) {
            *n += usize::from(value != 0.0);
        }
    }
    counts
}

fn rounded(value: f64) -> f64 {
    (value * 10000.0).round() / 10000.0
}

fn summarize(models: &BTreeMap<String, Trials>, samples: &Samples, check: &str) -> Value {
    let first = models.values().next().unwrap();
    let mut results = BTreeMap::new();
    for &variant in first.keys() {
        let mean = |split: &str, group: &str| {
            models
                .values()
                .map(|m| m[variant][split][group])
                .sum::<f64>()
                / models.len() as f64
        };
        let mut result = json!({
            "train": rounded(mean("train", "all")),
            "check": rounded(mean(check, "all")),
            "test": rounded(mean("test", "all")),
        });
        if check == "validation" {
            let mut worst = (f64::NEG_INFINITY, "", "");
            for (id, trials) in models {
                for (domain, mape) in &trials[variant][check] {
                    let change = mape - trials["full"][check][domain];
                    if domain != "all" && change > worst.0 {
                        worst = (change, id, domain);
                    }
                }
            }
            result["worstValidation"] = json!({
                "change": rounded(worst.0),
                "tokenizer": worst.1,
                "domain": worst.2,
            });
            let mut groups = BTreeMap::new();
            for group in first[variant]["test"].keys().filter(|g| *g != "all") {
                let baseline = models
                    .values()
                    .map(|m| m["full"]["test"][group])
                    .sum::<f64>()
                    / models.len() as f64;
                groups.insert(group, mean("test", group) - baseline);
            }
            let (group, change) = groups
                .into_iter()
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap();
            result["worstTest"] = json!({"change": rounded(change), "domain": group});
            if matches!(variant, "full" | "emoji") {
                result["legacyEmoji"] = json!(rounded(mean("emoji", "all")));
            }
        }
        results.insert(variant, result);
    }
    json!({
        "models": models.keys().collect::<Vec<_>>(),
        "train": support(&samples["train"]),
        "test": support(&samples["test"]),
        "results": results,
    })
}

#[test]
#[ignore = "refit every bundled model, offline"]
fn feature_ablation() {
    let workspace = Workspace::local().unwrap();
    let corpus = workspace.corpus().unwrap();
    let entries = workspace.tokenizers(&Selection::AllTokenizers).unwrap();
    let mut report = json!({"corpus": corpus.sha256, "features": FEATURE_NAMES});
    for (kind, check) in [("raw", "validation"), ("request", "calibration")] {
        let subset: Vec<_> = entries
            .iter()
            .copied()
            .filter(|e| matches!(e.source, Source::SingleUserCounts { .. }) == (kind == "request"))
            .collect();
        let results: BTreeMap<_, _> = subset
            .par_iter()
            .map(|entry| {
                (
                    entry.id().to_string(),
                    measure(entry, &samples(entry, &corpus)),
                )
            })
            .collect();
        report[kind] = summarize(&results, &samples(subset[0], &corpus), check);
    }
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/feature-ablation.json");
    fs::create_dir_all(out.parent().unwrap()).unwrap();
    fs::write(out, serde_json::to_string_pretty(&report).unwrap() + "\n").unwrap();
}
