//! Compare references on identical target identities. Pooled tables are rounded
//! slot by slot before scoring, so each candidate really uses one u8 lookup.
use super::{counts, report, request_rows, score, SPLITS};
use crate::{
    context::{self, Tables},
    dataset::{Corpus, FOLDS},
    fit,
    labels::{self, LabeledCorpus, Sample},
    workspace::Workspace,
};
use ndarray::{s, Array2, Axis};
use std::path::Path;
use stopdividingbyfour_core::FEATURE_COUNT;
use stopdividingbyfour_registry::Registry;

pub(super) const REFERENCES: [&str; 5] =
    ["cl100k_base", "o200k_base", "llama3", "bert-uncased", "t5"];

pub(super) fn average(tables: &[Tables]) -> Tables {
    let first = &tables[0];
    assert!(tables
        .iter()
        .all(|t| t.keys3 == first.keys3 && t.keys4 == first.keys4));
    let mean = |get: fn(&Tables) -> &[u8]| {
        let mut sums = vec![0u32; get(first).len()];
        for table in tables {
            for (sum, &value) in sums.iter_mut().zip(get(table)) {
                *sum += u32::from(value);
            }
        }
        sums.into_iter()
            .map(|v| (f64::from(v) / tables.len() as f64).round_ties_even() as u8)
            .collect::<Box<[_]>>()
    };
    Tables {
        keys3: first.keys3.clone(),
        keys4: first.keys4.clone(),
        pairs: mean(|t| &t.pairs[..]).try_into().unwrap(),
        probs3: mean(|t| &t.probs3[..]).try_into().unwrap(),
        probs4: mean(|t| &t.probs4[..]).try_into().unwrap(),
    }
}

fn inputs(corpus: &Corpus, references: &[LabeledCorpus<'_>]) -> Vec<Array2<f64>> {
    let mut all = SPLITS.map(|split| {
        let rows = corpus.split(split);
        let mut xs = Array2::zeros((rows.len(), FEATURE_COUNT + references.len() + 2));
        for (i, row) in rows.iter().enumerate() {
            for (j, v) in stopdividingbyfour_core::features(row.raw())
                .into_iter()
                .enumerate()
            {
                xs[[i, j]] = f64::from(v);
            }
        }
        xs
    });
    for held in (0..FOLDS).map(Some).chain([None]) {
        let mut tables: Vec<_> = references
            .iter()
            .map(|r| {
                context::fit(
                    r.split("train")
                        .iter()
                        .filter(|s| Some(s.row.fold) != held)
                        .map(Sample::context_bytes),
                )
            })
            .collect();
        let bpe_mean = average(&tables[..3]);
        let all_mean = average(&tables);
        tables.extend([bpe_mean, all_mean]);
        for (split, xs) in SPLITS.iter().zip(&mut all) {
            for (i, row) in corpus.split(split).iter().enumerate() {
                let needed = (*split == "train").then_some(row.fold);
                if needed == held {
                    for (k, table) in tables.iter().enumerate() {
                        xs[[i, FEATURE_COUNT + k]] = table.sum(row.raw());
                    }
                }
            }
        }
    }
    all.into()
}

#[rstest::rstest]
#[ignore = "requires the reference corpus and pinned tokenizer files"]
fn compare_reference_tables() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let corpus = Workspace::local().unwrap().corpus().unwrap();
    let cache = root.join("cache");
    let bundled = Registry::read(Registry::bundled_dir()).unwrap();
    let extra = Registry::read(&root.join("research/tokenizers")).unwrap();
    let references = REFERENCES.map(|id| {
        labels::label_corpus(
            bundled.get(id).or_else(|| extra.get(id)).unwrap(),
            &cache,
            &corpus,
        )
        .unwrap()
    });
    let all = inputs(&corpus, &references);
    let targets: Vec<_> = extra
        .entries()
        .iter()
        .filter(|entry| entry.id().as_str() != "pythia")
        .map(|e| (e.id(), labels::label_corpus(e, &cache, &corpus).unwrap()))
        .collect();
    let [(train_rows, ys), (test_rows, actual)] = request_rows(&corpus, &bundled);
    for (k, name) in REFERENCES
        .into_iter()
        .chain(["bpe-mean", "all-mean", "text"])
        .enumerate()
    {
        let xs: Vec<_> = all
            .iter()
            .map(|x| {
                if name == "text" {
                    return x.slice(s![.., ..FEATURE_COUNT]).to_owned();
                }
                let mut single = x.slice(s![.., ..=FEATURE_COUNT]).to_owned();
                single
                    .column_mut(FEATURE_COUNT)
                    .assign(&x.column(FEATURE_COUNT + k));
                single
            })
            .collect();
        for (id, labels) in &targets {
            let head = fit::fit(&xs[0], &counts(labels.split("train")));
            report(id.as_str(), name, labels, &xs, &head);
        }
        let head = fit::fit(&xs[0].select(Axis(0), &train_rows), &ys);
        let predictions = score(&xs[2].select(Axis(0), &test_rows), &head);
        let error: f64 = predictions
            .iter()
            .zip(&actual)
            .map(|(&p, &y)| (p.round().max(1.) - y).abs() / y)
            .sum();
        println!(
            "request {name} test {:.4}",
            100. * error / actual.len() as f64
        );
    }
}
