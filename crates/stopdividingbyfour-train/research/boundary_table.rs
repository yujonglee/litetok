//! Research only: the byte-context boundary table that earlier models shipped with, kept so the
//! studies that compare against it still run. The shipped estimator has no table.
//!
//! The keys (which 3- and 4-byte contexts get one of SLOTS hashed slots) are chosen by how often
//! each context occurs. They never look at labels, so every tokenizer gets the same keys from the
//! same corpus. The probabilities are fitted on one tokenizer's token-start labels.

use std::collections::HashMap;

use ndarray::{Array1, Array2};
use stopdividingbyfour_core::{features, FEATURE_COUNT};

use crate::{dataset::FOLDS, fit as linear, labels::Sample};

pub const SLOTS: usize = 1 << 14;

/// The table model's inputs: the text features, then the context sum.
pub const WEIGHTS: usize = FEATURE_COUNT + 1;

/// Token-start probabilities for one tokenizer, in units of 1/255. Contexts are hashed into
/// `SLOTS` entries; the key arrays are shared by every tokenizer.
pub struct Context<'a> {
    pub keys3: &'a [u32; SLOTS],
    pub keys4: &'a [u32; SLOTS],
    pub pairs: &'a [u8; 1 << 16],
    pub probs3: &'a [u8; SLOTS],
    pub probs4: &'a [u8; SLOTS],
}

/// Top 14 bits of a multiplicative hash, always below `SLOTS`.
#[inline(always)]
pub fn slot(key: u32) -> usize {
    (key.wrapping_mul(2_654_435_761) >> 18) as usize
}

/// Probability that byte `i` starts a token: the four-byte context ending one byte past `i` if
/// stored, else the three-byte context, else the byte pair.
fn context_at(s: &[u8], i: usize, t: &Context) -> u32 {
    let pair = ((s[i - 1] as u32) << 8) | s[i] as u32;
    let tri = (pair << 8) | s.get(i + 1).map_or(0, |&b| b as u32);
    let quad = ((if i >= 2 { s[i - 2] as u32 } else { 0 }) << 24) | tri;
    let (k4, k3) = (slot(quad), slot(tri));
    if i >= 2 && t.keys4[k4] == quad {
        t.probs4[k4] as u32
    } else if t.keys3[k3] == tri {
        t.probs3[k3] as u32
    } else {
        t.pairs[pair as usize & 0xFFFF] as u32
    }
}

/// Expected number of token starts. The first byte always starts a token.
pub fn context(s: &[u8], t: &Context) -> f64 {
    if s.is_empty() {
        return 0.0;
    }
    let sum: u64 = 255
        + (1..s.len())
            .map(|i| context_at(s, i, t) as u64)
            .sum::<u64>();
    sum as f64 / 255.0
}

/// The table model as it shipped: exact digit and blank rules, then 27 weights in f32.
pub struct BoundarySpec<'a> {
    /// Digit group size for inputs of ASCII digits only, or 0 for no exact rule.
    pub digits: u8,
    pub ignores_blank: bool,
    pub weights: [f32; WEIGHTS],
    pub context: Context<'a>,
}

impl BoundarySpec<'_> {
    pub fn estimate_bytes(&self, s: &[u8]) -> usize {
        let blank = s.iter().all(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r'));
        if s.is_empty() || (self.ignores_blank && blank) {
            return 0;
        }
        let raw = if self.digits != 0 && s.iter().all(u8::is_ascii_digit) {
            s.len().div_ceil(self.digits as usize) as f64
        } else {
            let mut x = [0f32; WEIGHTS];
            x[..FEATURE_COUNT].copy_from_slice(&features(s));
            x[FEATURE_COUNT] = context(s, &self.context) as f32;
            let mut terms = x.iter().zip(&self.weights).map(|(a, b)| a * b);
            let first = terms.next().unwrap();
            terms.fold(first, |acc, t| acc + t) as f64
        };
        if raw < 1.0 {
            1
        } else {
            (raw + 0.5) as i32 as usize
        }
    }
}

/// Each row's context feature comes from tables fitted without its document fold.
pub fn held_out(train: &[Sample<'_>]) -> Vec<f64> {
    let mut held = vec![0.0; train.len()];
    for fold in 0..FOLDS {
        let tables = fit(train
            .iter()
            .filter(|s| s.row.fold != fold)
            .map(Sample::context_bytes));
        for (s, value) in train
            .iter()
            .zip(&mut held)
            .filter(|(s, _)| s.row.fold == fold)
        {
            *value = tables.sum(s.row.raw());
        }
    }
    held
}

/// The 27 weights of the table model for one tokenizer's training rows.
pub fn fit_weights(train: &[Sample<'_>]) -> [f32; WEIGHTS] {
    let held = held_out(train);
    let rows: Vec<_> = train.iter().map(|s| features(s.row.raw())).collect();
    let xs = Array2::from_shape_fn((train.len(), WEIGHTS), |(i, j)| {
        if j == FEATURE_COUNT {
            held[i]
        } else {
            f64::from(rows[i][j])
        }
    });
    let ys = Array1::from_iter(train.iter().map(|s| s.count as f64));
    let coeffs = linear::fit(&xs, &ys);
    std::array::from_fn(|j| coeffs[j] as f32)
}

/// Counts per key, iterated in first-seen order so slot ties resolve deterministically.
#[derive(Default)]
struct Counts {
    index: HashMap<u32, usize>,
    keys: Vec<u32>,
    /// (occurrences, token starts)
    values: Vec<(u64, u64)>,
}

impl Counts {
    fn add(&mut self, key: u32, start: u64) {
        let i = *self.index.entry(key).or_insert_with(|| {
            self.keys.push(key);
            self.values.push((0, 0));
            self.keys.len() - 1
        });
        self.values[i].0 += 1;
        self.values[i].1 += start;
    }

    fn get(&self, key: u32) -> (u64, u64) {
        self.index.get(&key).map_or((0, 0), |&i| self.values[i])
    }

    /// The most frequent key per slot; a key needs more than two occurrences.
    fn selected(&self) -> Vec<u32> {
        // Sentinels: 1 and 0 always hash to different slots.
        let mut keys = vec![0u32; SLOTS];
        keys[0] = 1;
        let mut best = vec![2u64; SLOTS];
        for (&key, &(n, _)) in self.keys.iter().zip(&self.values) {
            let s = slot(key);
            if n > best[s] {
                best[s] = n;
                keys[s] = key;
            }
        }
        keys
    }
}

/// The pair, tri and quad keys at byte i >= 1 (no quad at i == 1).
fn contexts(s: &[u8], i: usize) -> (u32, u32, Option<u32>) {
    let pair = (s[i - 1] as u32) << 8 | s[i] as u32;
    let tri = pair << 8 | s.get(i + 1).map_or(0, |&b| b as u32);
    let quad = (i >= 2).then(|| (s[i - 2] as u32) << 24 | tri);
    (pair, tri, quad)
}

/// round((starts * 255 + strength * prior) / (n + strength)), ties to even.
fn probability((n, starts): (u64, u64), prior: u8, strength: u64) -> u8 {
    let p = (starts * 255 + strength * prior as u64) as f64 / (n + strength) as f64;
    p.round_ties_even() as u8
}

/// One tokenizer's tables over the shared keys, in units of 1/255.
pub struct Tables {
    pub keys3: Box<[u32; SLOTS]>,
    pub keys4: Box<[u32; SLOTS]>,
    pub pairs: Box<[u8; 1 << 16]>,
    pub probs3: Box<[u8; SLOTS]>,
    pub probs4: Box<[u8; SLOTS]>,
}

impl Tables {
    pub fn context(&self) -> Context<'_> {
        Context {
            keys3: &self.keys3,
            keys4: &self.keys4,
            pairs: &self.pairs,
            probs3: &self.probs3,
            probs4: &self.probs4,
        }
    }

    /// Expected number of token starts, from the runtime's own scan.
    pub fn sum(&self, s: &[u8]) -> f64 {
        context(s, &self.context())
    }
}

fn boxed<T: Copy + Default, const N: usize>(values: Vec<T>) -> Box<[T; N]> {
    values
        .into_boxed_slice()
        .try_into()
        .unwrap_or_else(|_| panic!("table needs {N} entries"))
}

/// Fit probabilities from each text and its byte-aligned token-start indicators.
pub fn fit<'a>(samples: impl Iterator<Item = (&'a [u8], &'a [u8])>) -> Tables {
    let mut uni = [(0u64, 0u64); 256];
    let mut pair = vec![(0u64, 0u64); 1 << 16];
    let (mut tri, mut quad) = (Counts::default(), Counts::default());
    for (s, labels) in samples {
        for i in 1..s.len() {
            let a = labels[i] as u64;
            let (p, t, q) = contexts(s, i);
            uni[s[i] as usize].0 += 1;
            uni[s[i] as usize].1 += a;
            pair[p as usize].0 += 1;
            pair[p as usize].1 += a;
            tri.add(t, a);
            if let Some(q) = q {
                quad.add(q, a);
            }
        }
    }
    let uni_probs: Vec<u8> = uni.iter().map(|&c| probability(c, 85, 8)).collect();
    let pairs: Vec<u8> = (0..1usize << 16)
        .map(|i| probability(pair[i], uni_probs[i & 255], 8))
        .collect();
    let keys3 = tri.selected();
    let keys4 = quad.selected();
    let probs3: Vec<u8> = keys3
        .iter()
        .map(|&k| probability(tri.get(k), pairs[(k >> 8) as usize], 12))
        .collect();
    let probs4: Vec<u8> = keys4
        .iter()
        .map(|&k| {
            let t = k & 0xFF_FFFF;
            let index = slot(t);
            let prior = if keys3[index] == t {
                probs3[index]
            } else {
                pairs[(t >> 8) as usize]
            };
            probability(quad.get(k), prior, 12)
        })
        .collect();
    Tables {
        keys3: boxed(keys3),
        keys4: boxed(keys4),
        pairs: boxed(pairs),
        probs3: boxed(probs3),
        probs4: boxed(probs4),
    }
}
