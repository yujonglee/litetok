//! Opt-in transfer study. Only the dense comparator reads the target's token boundaries.
use std::path::Path;

use ndarray::{s, Array1, Array2, Axis};
use stopdividingbyfour_core::FEATURE_COUNT;
use stopdividingbyfour_registry::Registry;

use crate::{
    context,
    dataset::{sha256_hex, Corpus},
    fit, labels,
    labels::{LabeledCorpus, Sample},
    workspace::Workspace,
};

const ANCHORS: [&str; 3] = ["cl100k_base", "bert-uncased", "t5"];
const SPLITS: [&str; 3] = ["train", "validation", "test"];
const SMALL: usize = 128;

// The same text always maps to the same shared features for every target tokenizer.
fn shared_inputs(corpus: &Corpus, anchors: &[LabeledCorpus<'_>]) -> Vec<Array2<f64>> {
    let contexts: Vec<_> = anchors
        .iter()
        .map(|labels| {
            let train = labels.split("train");
            let tables = context::fit(train.iter().map(Sample::context_bytes));
            (context::held_out(train), tables)
        })
        .collect();
    SPLITS
        .iter()
        .map(|&split| {
            let rows = corpus.split(split);
            let mut xs = Array2::zeros((rows.len(), FEATURE_COUNT + anchors.len()));
            for (i, row) in rows.iter().enumerate() {
                for (j, f) in stopdividingbyfour_core::features(row.raw())
                    .into_iter()
                    .enumerate()
                {
                    xs[[i, j]] = f64::from(f);
                }
                for (k, (held, tables)) in contexts.iter().enumerate() {
                    xs[[i, FEATURE_COUNT + k]] = if split == "train" {
                        held[i]
                    } else {
                        tables.sum(row.raw())
                    };
                }
            }
            xs
        })
        .collect()
}

fn counts(rows: &[Sample<'_>]) -> Array1<f64> {
    Array1::from_iter(rows.iter().map(|s| s.count as f64))
}

// All reported heads are stored and scored as f32 in feature order, as in production.
fn score(xs: &Array2<f64>, head: &Array1<f64>) -> Array1<f64> {
    xs.rows()
        .into_iter()
        .map(|row| {
            f64::from(
                row.iter()
                    .zip(head)
                    .map(|(&x, &w)| x as f32 * w as f32)
                    .sum::<f32>(),
            )
        })
        .collect()
}

fn corrections(xs: &Array2<f64>, family_head: &Array1<f64>) -> Array2<f64> {
    let mut adapted = Array2::ones((xs.nrows(), 2 + ANCHORS.len()));
    adapted.column_mut(1).assign(&score(xs, family_head));
    adapted
        .slice_mut(s![.., 2..])
        .assign(&xs.slice(s![.., FEATURE_COUNT..]));
    adapted
}

fn mape(rows: &[Sample<'_>], predictions: impl Iterator<Item = usize>) -> f64 {
    let errors: f64 = rows
        .iter()
        .zip(predictions)
        .map(|(s, p)| s.count.abs_diff(p) as f64 / s.count.max(1) as f64)
        .sum();
    100.0 * errors / rows.len() as f64
}

fn report(
    id: &str,
    method: &str,
    labels: &LabeledCorpus<'_>,
    inputs: &[Array2<f64>],
    head: &Array1<f64>,
) {
    for (i, &split) in SPLITS.iter().enumerate().skip(1) {
        let rows = labels.split(split);
        let scores = score(&inputs[i], head);
        let preds = scores.iter().zip(rows).map(|(&p, s)| {
            if s.row.raw().is_empty() {
                0
            } else {
                p.round().clamp(1.0, i32::MAX as f64) as usize
            }
        });
        println!("result {id} {method} {split} {:.4}", mape(rows, preds));
    }
}

#[rstest::rstest]
#[ignore = "requires the reference corpus and pinned tokenizers"]
fn compare_linear_adapters() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cache = root.join("cache");
    let corpus = Workspace::local().unwrap().corpus().unwrap();
    let bundled = Registry::read(Registry::bundled_dir()).unwrap();
    let extra = Registry::read(&root.join("research/tokenizers")).unwrap();
    let entries = ANCHORS.map(|id| bundled.get(id).or_else(|| extra.get(id)).unwrap());
    let anchors = entries.map(|e| labels::label_corpus(e, &cache, &corpus).unwrap());
    let shared = shared_inputs(&corpus, &anchors);
    let heads = anchors
        .each_ref()
        .map(|a| fit::fit(&shared[0], &counts(a.split("train"))));
    let compact = heads.each_ref().map(|h| {
        shared
            .iter()
            .map(|xs| corrections(xs, h))
            .collect::<Vec<_>>()
    });
    let mut selected: Vec<_> = (0..shared[0].nrows()).collect();
    selected.sort_by_cached_key(|&i| sha256_hex(corpus.split("train")[i].raw()));
    selected.truncate(SMALL);
    selected.sort_unstable();
    println!(
        "corpus {} train {} validation {} test {}",
        corpus.sha256,
        shared[0].nrows(),
        shared[1].nrows(),
        shared[2].nrows()
    );
    let mut bpe_test_counts = Vec::new();
    for e in bundled.entries().iter().chain(extra.entries()) {
        let id = e.id();
        // Only evaluate tokenizer identities excluded from the shared representation.
        if ANCHORS.contains(&id.as_str())
            || matches!(
                e.source,
                stopdividingbyfour_registry::Source::SingleUserCounts { .. }
                    | stopdividingbyfour_registry::Source::RawTextCounts { .. }
            )
            || id.as_str() == "pythia"
        {
            continue;
        }
        let k = entries.iter().position(|a| a.family == e.family).unwrap();
        let target = labels::label_corpus(e, &cache, &corpus).unwrap();
        let train = target.split("train");
        let ys = counts(train);
        if e.family == stopdividingbyfour_registry::TokenizerFamily::Bpe {
            bpe_test_counts.push(counts(target.split("test")));
        }
        let single: Vec<_> = shared
            .iter()
            .map(|xs| xs.slice(s![.., ..FEATURE_COUNT + 1]).to_owned())
            .collect();
        let single_head = fit::fit(&single[0], &ys);
        report(id.as_str(), "one-table", &target, &single, &single_head);
        report(id.as_str(), "family", &target, &shared, &heads[k]);
        for (name, xs) in [("compact", &compact[k]), ("full", &shared)] {
            let head = fit::fit(&xs[0], &ys);
            report(id.as_str(), name, &target, xs, &head);
            let few = fit::fit(
                &xs[0].select(Axis(0), &selected),
                &ys.select(Axis(0), &selected),
            );
            report(id.as_str(), &format!("{name}-{SMALL}"), &target, xs, &few);
        }
        let tables = context::fit(train.iter().map(Sample::context_bytes));
        let model = context::BoundarySpec {
            digits: target.digits,
            ignores_blank: target.ignores_blank,
            weights: context::fit_weights(train),
            context: tables.context(),
        };
        for split in &SPLITS[1..] {
            let rows = target.split(split);
            println!(
                "result {id} dense {split} {:.4}",
                mape(rows, rows.iter().map(|s| model.estimate_bytes(s.row.raw())))
            );
        }
    }
    // An oracle sees all target counts and may pick the best integer for each text,
    // but must return the same prediction for every BPE ID. An optimal prediction
    // for weighted absolute error is always one of the observed counts.
    let best: f64 = (0..shared[2].nrows())
        .map(|i| {
            bpe_test_counts
                .iter()
                .map(|candidate| {
                    let p = candidate[i];
                    bpe_test_counts
                        .iter()
                        .map(|y| (p - y[i]).abs() / y[i].max(1.0))
                        .sum::<f64>()
                })
                .reduce(f64::min)
                .unwrap()
        })
        .sum();
    println!(
        "BPE family-only oracle {} tokenizers test MAPE {:.4}",
        bpe_test_counts.len(),
        best * 100.0 / (bpe_test_counts.len() * shared[2].nrows()) as f64
    );
}

fn request_rows(corpus: &Corpus, registry: &Registry) -> [(Vec<usize>, Array1<f64>); 2] {
    let id = "claude-sonnet-5-5";
    let entry = registry.get(id).unwrap();
    let bytes = std::fs::read(entry.counts_path()).unwrap();
    let stopdividingbyfour_registry::Source::SingleUserCounts { sha256, .. } = &entry.source else {
        panic!("expected request labels")
    };
    assert_eq!(&sha256_hex(&bytes), sha256);
    let counts: std::collections::HashMap<String, usize> = serde_json::from_slice(&bytes).unwrap();
    let labeled = |i: usize| {
        let (indices, ys): (Vec<_>, Vec<_>) = corpus
            .split(SPLITS[i])
            .iter()
            .enumerate()
            .filter_map(|(j, r)| counts.get(&sha256_hex(r.raw())).map(|&y| (j, y as f64)))
            .unzip();
        (indices, Array1::from_vec(ys))
    };
    [labeled(0), labeled(2)]
}

#[rstest::rstest]
#[ignore = "requires the same corpus, three reference tokenizers and pinned request counts"]
fn compare_request_adapter() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let corpus = Workspace::local().unwrap().corpus().unwrap();
    let registry = Registry::read(Registry::bundled_dir()).unwrap();
    let extra = Registry::read(&root.join("research/tokenizers")).unwrap();
    let anchors = ANCHORS.map(|id| {
        let entry = registry.get(id).or_else(|| extra.get(id)).unwrap();
        labels::label_corpus(entry, &root.join("cache"), &corpus).unwrap()
    });
    let inputs = shared_inputs(&corpus, &anchors);
    let [(train_rows, ys), (test_rows, actual)] = request_rows(&corpus, &registry);
    let train = inputs[0].select(Axis(0), &train_rows);
    let test = inputs[2].select(Axis(0), &test_rows);
    for (name, cols) in [
        ("text", FEATURE_COUNT),
        ("one-table", FEATURE_COUNT + 1),
        ("shared", train.ncols()),
    ] {
        let head = fit::fit(&train.slice(s![.., ..cols]).to_owned(), &ys);
        let predictions = score(&test.slice(s![.., ..cols]).to_owned(), &head);
        let error = predictions
            .iter()
            .zip(&actual)
            .map(|(&p, &y)| (p.round().clamp(1.0, i32::MAX as f64) - y).abs() / y)
            .sum::<f64>();
        println!(
            "request claude-sonnet-5-5 {name} train {} test {} MAPE {:.4}",
            ys.len(),
            actual.len(),
            100.0 * error / actual.len() as f64
        );
    }
}

#[path = "reference_selection.rs"]
mod reference_selection;

#[path = "feature_candidates.rs"]
mod feature_candidates;

#[path = "conversations/replay.rs"]
mod conversation_replay;
