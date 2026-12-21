//! Opt-in experiment. Fits only on training documents and never installs a model.
use std::{
    cmp::Reverse,
    io::{Read, Write},
    path::PathBuf,
};

use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};

use crate::{
    context::{self, slot, BoundarySpec, Context, Tables, SLOTS, WEIGHTS},
    dataset::FOLDS,
    fit,
    labels::{self, Sample},
    workspace::Workspace,
};
use ndarray::{Array1, Array2};
use stopdividingbyfour_core::FEATURE_COUNT;
use stopdividingbyfour_registry::{Registry, TokenizerFamily};

const PAIRS: usize = 1 << 16;
const TOTAL: usize = PAIRS + 2 * SLOTS;

#[derive(Clone, Copy, Debug)]
enum Encoding {
    Dense,
    FourBit,
    Anchor,
    Hot(usize),
    Patch(usize),
    Codebook(usize),
}

const METHODS: &[Encoding] = &[
    Encoding::Dense,
    Encoding::FourBit,
    Encoding::Anchor,
    Encoding::Hot(4096),
    Encoding::Patch(1024),
    Encoding::Patch(4096),
    Encoding::Codebook(0),
    Encoding::Codebook(1024),
    Encoding::Codebook(4096),
];

fn fit_tables(samples: &[Sample<'_>], held: Option<usize>) -> Tables {
    context::fit(
        samples
            .iter()
            .filter(|s| Some(s.row.fold) != held)
            .map(Sample::context_bytes),
    )
}

// Count only the slot that actually contributes at each position after runtime backoff.
fn hits(samples: &[Sample<'_>], keys: &Tables, held: Option<usize>) -> Vec<u64> {
    let mut counts = vec![0; TOTAL];
    for sample in samples.iter().filter(|s| Some(s.row.fold) != held) {
        let bytes = sample.row.raw();
        for i in 1..bytes.len() {
            let pair = u32::from_be_bytes([0, 0, bytes[i - 1], bytes[i]]);
            let tri = pair << 8 | u32::from(*bytes.get(i + 1).unwrap_or(&0));
            let quad = u32::from(i.checked_sub(2).map_or(0, |j| bytes[j])) << 24 | tri;
            let index = if i >= 2 && keys.keys4[slot(quad)] == quad {
                PAIRS + SLOTS + slot(quad)
            } else if keys.keys3[slot(tri)] == tri {
                PAIRS + slot(tri)
            } else {
                pair as usize
            };
            counts[index] += 1;
        }
    }
    counts
}

fn values(t: &Tables) -> Vec<u8> {
    [&t.pairs[..], &t.probs3[..], &t.probs4[..]].concat()
}

fn compress(data: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

// A frozen anchor can also share weights exactly. Check the full decoded tables, including
// contexts that never occur in the evaluation corpus.
fn storage(id: &str, anchor: &[u8], target: &[u8]) {
    let dense = compress(target);
    let delta: Vec<u8> = target
        .iter()
        .zip(anchor)
        .map(|(t, a)| t.wrapping_sub(*a))
        .collect();
    let packed = compress(&delta);
    let mut restored = Vec::new();
    ZlibDecoder::new(&packed[..])
        .read_to_end(&mut restored)
        .unwrap();
    for (x, a) in restored.iter_mut().zip(anchor) {
        *x = x.wrapping_add(*a);
    }
    assert_eq!(restored, target);
    let nibble = |p: u8| ((u16::from(p) + 8) / 17) as u8;
    let (pairs, _) = target.as_chunks::<2>();
    let four: Vec<_> = pairs
        .iter()
        .map(|&[a, b]| (nibble(a) << 4) | nibble(b))
        .collect();
    println!(
        "storage {id} {} {} {}",
        dense.len(),
        packed.len(),
        compress(&four).len()
    );
}

struct Anchor {
    keys: Tables,
    values: Vec<u8>,
    frequency: Vec<u64>,
    buckets: Vec<usize>,
}

impl Anchor {
    fn new(references: &[labels::LabeledCorpus<'_>], held: Option<usize>) -> Self {
        let samples = references[0].split("train");
        let keys = fit_tables(samples, held);
        let base = values(&keys);
        let mut buckets: Vec<_> = base.iter().map(|&p| (usize::from(p) + 8) / 17).collect();
        for reference in &references[1..] {
            let values = values(&fit_tables(reference.split("train"), held));
            for (bucket, p) in buckets.iter_mut().zip(values) {
                *bucket = (*bucket << 4) | ((usize::from(p) + 8) / 17);
            }
        }
        Self {
            values: base,
            buckets,
            frequency: hits(samples, &keys, held),
            keys,
        }
    }

    fn encode(&self, method: Encoding, target: &[u8]) -> Vec<u8> {
        let mut base = self.values.clone();
        let (limit, use_delta) = match method {
            Encoding::Dense => return target.to_vec(),
            Encoding::FourBit => {
                return target
                    .iter()
                    .map(|&p| ((u16::from(p) + 8) / 17 * 17) as u8)
                    .collect()
            }
            Encoding::Anchor => return self.values.clone(),
            Encoding::Hot(k) => (k, false),
            Encoding::Patch(k) => (k, true),
            Encoding::Codebook(k) => {
                // The shared bucket id describes how three reference tokenizers see this slot.
                // Each target gets its own hit-weighted byte per bucket. One pseudo-observation
                // per slot also gives unseen contexts a defined value.
                let mut sums = [(0u64, 0u64); 4096];
                for ((&bucket, &hits), &p) in self.buckets.iter().zip(&self.frequency).zip(target) {
                    let weight = hits + 1;
                    sums[bucket].0 += u64::from(p) * weight;
                    sums[bucket].1 += weight;
                }
                for (p, &bucket) in base.iter_mut().zip(&self.buckets) {
                    let (sum, n) = sums[bucket];
                    *p = ((sum + n / 2) / n) as u8;
                }
                if k == 0 {
                    return base;
                }
                (k, true)
            }
        };
        let mut slots: Vec<_> = (0..TOTAL).collect();
        slots.select_nth_unstable_by_key(limit, |&i| {
            let difference = if use_delta {
                u64::from(base[i].abs_diff(target[i]))
            } else {
                1
            };
            (Reverse(self.frequency[i] * difference), i)
        });
        let mut out = base;
        for &i in &slots[..limit] {
            out[i] = target[i];
        }
        out
    }

    fn context<'a>(&'a self, bytes: &'a [u8]) -> Context<'a> {
        let (pairs, rest) = bytes.split_at(PAIRS);
        let (tri, quad) = rest.split_at(SLOTS);
        Context {
            keys3: &self.keys.keys3,
            keys4: &self.keys.keys4,
            pairs: pairs.try_into().unwrap(),
            probs3: tri.try_into().unwrap(),
            probs4: quad.try_into().unwrap(),
        }
    }
}

/// Print validation and test MAPE, plus per-domain test metrics for inspecting regressions.
/// Research manifests live outside the shipped registry.
#[rstest::rstest]
#[ignore = "research experiment requiring the reference corpus and tokenizer files"]
fn compare_context_encodings() {
    let workspace = Workspace::local().unwrap();
    let corpus = workspace.corpus().unwrap();
    let cache = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("cache");
    let bundled = Registry::read(Registry::bundled_dir()).unwrap();
    let extra =
        Registry::read(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("research/tokenizers"))
            .unwrap();
    let references: Vec<_> = ["cl100k_base", "llama3", "o200k_base"]
        .iter()
        .map(|id| labels::label_corpus(bundled.get(id).unwrap(), &cache, &corpus).unwrap())
        .collect();
    let folds: Vec<_> = (0..FOLDS).map(Some).chain([None]).collect();
    let anchors: Vec<_> = folds
        .iter()
        .map(|&held| Anchor::new(&references, held))
        .collect();
    println!("corpus {}", corpus.sha256);
    let used: std::collections::BTreeSet<_> = anchors[FOLDS].buckets.iter().collect();
    println!("occupied codebook entries {}", used.len());
    for entry in bundled
        .by_family(TokenizerFamily::Bpe)
        .chain(extra.by_family(TokenizerFamily::Bpe))
    {
        let id = entry.id();
        let labels = match labels::label_corpus(entry, &cache, &corpus) {
            Ok(labels) => labels,
            Err(e) => {
                println!("ineligible {id} {e}");
                continue;
            }
        };
        let train = labels.split("train");
        let targets: Vec<_> = folds
            .iter()
            .zip(&anchors)
            .map(|(&held, anchor)| {
                let t = fit_tables(train, held);
                assert_eq!(anchor.keys.keys3, t.keys3);
                assert_eq!(anchor.keys.keys4, t.keys4);
                values(&t)
            })
            .collect();
        storage(id.as_str(), &anchors[FOLDS].values, &targets[FOLDS]);
        let features: Vec<_> = train
            .iter()
            .map(|s| stopdividingbyfour_core::features(s.row.raw()))
            .collect();
        let ys = Array1::from_iter(train.iter().map(|s| s.count as f64));
        for &method in METHODS {
            let profiles: Vec<_> = anchors
                .iter()
                .zip(&targets)
                .map(|(a, t)| a.encode(method, t))
                .collect();
            let contexts: Vec<_> = anchors
                .iter()
                .zip(&profiles)
                .map(|(a, p)| a.context(p))
                .collect();
            let xs = Array2::from_shape_fn((train.len(), WEIGHTS), |(i, j)| {
                if j == FEATURE_COUNT {
                    context::context(train[i].row.raw(), &contexts[train[i].row.fold])
                } else {
                    f64::from(features[i][j])
                }
            });
            let head = fit::fit(&xs, &ys);
            let spec = BoundarySpec {
                digits: labels.digits,
                ignores_blank: false,
                weights: std::array::from_fn(|j| head[j] as f32),
                context: anchors[FOLDS].context(&profiles[FOLDS]),
            };
            for split in ["validation", "test"] {
                let mut groups = std::collections::BTreeMap::new();
                for s in labels.split(split) {
                    let error = spec.estimate_bytes(s.row.raw()).abs_diff(s.count) as f64
                        / s.count.max(1) as f64;
                    for group in ["all", &s.row.domain] {
                        let (total, n) = groups.entry(group).or_insert((0.0, 0));
                        *total += error;
                        *n += 1;
                    }
                }
                let metrics: std::collections::BTreeMap<_, _> = groups
                    .into_iter()
                    .map(|(g, (sum, n))| (g, 100.0 * sum / f64::from(n)))
                    .collect();
                println!(
                    "mape {id} {method:?} {split} {}",
                    serde_json::to_string(&metrics).unwrap()
                );
            }
        }
    }
}
