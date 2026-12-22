//! Research only. Every representation is fitted independently within each document fold.
use super::reference_selection::{average, REFERENCES};
use super::{counts, request_rows, SPLITS};
use crate::{
    context,
    dataset::{Row, FOLDS},
    fit,
    labels::{self, LabeledCorpus},
    workspace::{Env, Workspace},
};
use cpu_time::ThreadTime;
use ndarray::{s, Array1, Array2, Axis, Zip};
use std::{hint::black_box, path::Path};
use stopdividingbyfour_core::{features, FEATURE_COUNT as D};
use stopdividingbyfour_registry::Registry;

const TASKS: usize = REFERENCES.len();
const BINS: usize = 256;
const HIDDEN: usize = 12;
const METHODS: [&str; 5] = ["text", "additive", "relu", "ngrams", "boundary"];
const EXTRA: [usize; 5] = [0, D - 1, TASKS, TASKS, 1];
const WIDTH: usize = 2 * D - 1;

fn bucket(key: u32) -> usize {
    (key.wrapping_mul(2654435761) >> 25) as usize
}

fn hist(raw: &[u8]) -> [f32; BINS] {
    let mut h = [0.; BINS];
    for pair in raw.windows(2) {
        let key = (u32::from(pair[0]) << 8) | u32::from(pair[1]);
        h[bucket(key)] += 1.;
    }
    for tri in raw.windows(3) {
        let key = u32::from_be_bytes([0, tri[0], tri[1], tri[2]]);
        h[BINS / 2 + bucket(key)] += 1.;
    }
    h
}

// The activated table holds a signed contribution for each bucket. Look it
// up directly at each byte instead of constructing a histogram per request.
fn pattern_sum(raw: &[u8], weights: &[f32]) -> f32 {
    let Some(first) = raw.get(..2) else {
        return 0.;
    };
    let mut sum = f64::from(weights[bucket(u32::from_be_bytes([0, 0, first[0], first[1]]))]);
    for tri in raw.windows(3) {
        let key = u32::from_be_bytes([0, tri[0], tri[1], tri[2]]);
        sum +=
            f64::from(weights[bucket(key & 0xffff)]) + f64::from(weights[BINS / 2 + bucket(key)]);
    }
    sum as f32
}

// Ridge on relative residuals of the text-only fit, one direction per reference.
// Each target subsequently learns its own mixture of these five directions.
fn fit_patterns(x: &Array2<f64>, hist: &Array2<f64>, y: &Array2<f64>) -> Vec<Vec<f32>> {
    y.columns()
        .into_iter()
        .map(|col| {
            let y = col.to_owned();
            let residual = &y - &x.dot(&fit::fit(x, &y));
            let denom = y.mapv(|v| v.max(1.));
            let h = hist / &denom.view().insert_axis(Axis(1));
            let gram = h.t().dot(&h);
            let penalty = 0.5 * gram.diag().mean().unwrap();
            let mut system = Array2::zeros((BINS, BINS + 1));
            system.slice_mut(s![.., ..BINS]).assign(&gram);
            system.diag_mut().mapv_inplace(|v| v + penalty.max(1e-6));
            system
                .column_mut(BINS)
                .assign(&h.t().dot(&(residual / denom)));
            fit::solve(system).iter().map(|&v| v as f32).collect()
        })
        .collect()
}

struct Adam {
    first: Array2<f64>,
    second: Array2<f64>,
}
impl Adam {
    fn new(w: &Array2<f64>) -> Self {
        Self {
            first: Array2::zeros(w.dim()),
            second: Array2::zeros(w.dim()),
        }
    }
    fn step(&mut self, w: &mut Array2<f64>, grad: &Array2<f64>, t: i32) {
        let rate = 0.01 * (1. - 0.999f64.powi(t)).sqrt() / (1. - 0.9f64.powi(t));
        Zip::from(w)
            .and(grad)
            .and(&mut self.first)
            .and(&mut self.second)
            .for_each(|w, &g, m, v| {
                *m = 0.9 * *m + 0.1 * g;
                *v = 0.999 * *v + 0.001 * g * g;
                *w -= rate * *m / (v.sqrt() + 1e-8);
            });
    }
}

struct Network {
    hidden: Vec<Vec<f32>>,
    output: Vec<Vec<f32>>,
}
fn fit_network(x: &Array2<f64>, y: &Array2<f64>) -> Network {
    // ReLU is positively homogeneous. Dividing both sides by per-row mass
    // conditions training without introducing a length dependency at inference.
    let mass = y
        .mean_axis(Axis(1))
        .unwrap()
        .mapv(|v| v.max(1.))
        .insert_axis(Axis(1));
    let mut x = x / &mass;
    let scale = x
        .mapv(|v| v * v)
        .mean_axis(Axis(0))
        .unwrap()
        .mapv(|v| v.sqrt().max(0.03));
    x /= &scale;
    let floor = mass.mapv(f64::recip);
    let y = y / &mass;
    let denom = Array2::from_shape_fn(y.dim(), |(i, j)| y[[i, j]].max(floor[[i, 0]]));
    let mut seed = 2026u32;
    let mut init = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        f64::from(seed) / f64::from(u32::MAX)
    };
    let mut a = Array2::from_shape_fn((D, HIDDEN), |_| (init() - 0.45) * 0.35);
    let mut b = Array2::from_shape_fn((HIDDEN, TASKS), |_| init() * 0.25);
    let (mut opt_a, mut opt_b) = (Adam::new(&a), Adam::new(&b));
    for step in 1..=250 {
        let hidden = x.dot(&a).mapv(|v| v.max(0.));
        let relative = (hidden.dot(&b) - &y) / &denom;
        let grad = relative.mapv(|v| (v / 0.05).clamp(-1., 1.)) / &denom / (y.len() as f64);
        let gb = hidden.t().dot(&grad);
        let mut back = grad.dot(&b.t());
        back.zip_mut_with(&hidden, |g, &h| {
            if h == 0. {
                *g = 0.
            }
        });
        opt_a.step(&mut a, &x.t().dot(&back), step);
        opt_b.step(&mut b, &gb, step);
    }
    a /= &scale.insert_axis(Axis(1));
    let columns = |v: &Array2<f64>| {
        v.columns()
            .into_iter()
            .map(|c| c.iter().map(|&w| w as f32).collect())
            .collect()
    };
    Network {
        hidden: columns(&a),
        output: columns(&b),
    }
}

fn dot(x: &[f32], w: &[f32]) -> f32 {
    x.iter().zip(w).map(|(v, w)| v * w).sum()
}
pub(super) fn additive_inputs(text: &[f32; D]) -> [f32; WIDTH] {
    let mut out = [0.; WIDTH];
    out[..D].copy_from_slice(text);
    let mass = text[1] + text[2] + text[6] + text[8..].iter().sum::<f32>();
    for i in 1..D {
        out[D + i - 1] = (text[i] - 0.1 * mass).max(0.);
    }
    out
}

struct Basis {
    patterns: Vec<Vec<f32>>,
    network: Network,
    boundary: context::Tables,
}
impl Basis {
    fn design(&self, method: usize, raw: &[u8]) -> [f32; WIDTH] {
        let text = features(raw);
        let mut out = [0.; WIDTH];
        out[..D].copy_from_slice(&text);
        match method {
            0 => (),
            1 => return additive_inputs(&text),
            2 => {
                let hidden: [f32; HIDDEN] =
                    std::array::from_fn(|i| dot(&text, &self.network.hidden[i]).max(0.));
                for (i, w) in self.network.output.iter().enumerate() {
                    out[D + i] = dot(&hidden, w);
                }
            }
            3 => {
                let h = hist(raw);
                for (i, w) in self.patterns.iter().enumerate() {
                    out[D + i] = dot(&h, w);
                }
            }
            4 => out[D] = self.boundary.sum(raw) as f32,
            _ => unreachable!(),
        }
        out
    }
}

fn fit_basis(refs: &[LabeledCorpus<'_>], held: Option<usize>) -> Basis {
    let train = refs[0].split("train");
    let idx: Vec<_> = (0..train.len())
        .filter(|&i| Some(train[i].row.fold) != held)
        .collect();
    let matrix =
        |d: usize, values: Vec<f64>| Array2::from_shape_vec((idx.len(), d), values).unwrap();
    let x = matrix(
        D,
        idx.iter()
            .flat_map(|&i| features(train[i].row.raw()).map(f64::from))
            .collect(),
    );
    let h = matrix(
        BINS,
        idx.iter()
            .flat_map(|&i| hist(train[i].row.raw()).map(f64::from))
            .collect(),
    );
    let y = Array2::from_shape_fn((idx.len(), TASKS), |(i, j)| {
        refs[j].split("train")[idx[i]].count as f64
    });
    let tables: Vec<_> = refs
        .iter()
        .map(|r| context::fit(idx.iter().map(|&i| r.split("train")[i].context_bytes())))
        .collect();
    Basis {
        patterns: fit_patterns(&x, &h, &y),
        network: fit_network(&x, &y),
        boundary: average(&tables),
    }
}

// Collapse consecutive linear layers once when activating a target. Only the
// resulting per-active-ID scratch weights are extra resident bytes.
struct Active<'a> {
    basis: &'a Basis,
    method: usize,
    weights: Vec<f32>,
    fused: Vec<f32>,
}
impl<'a> Active<'a> {
    fn new(basis: &'a Basis, method: usize, head: &Array1<f64>) -> Self {
        let weights: Vec<_> = head.iter().map(|&w| w as f32).collect();
        let matrix = match method {
            2 => &basis.network.output[..],
            3 => &basis.patterns[..],
            _ => &[],
        };
        let fused = matrix.first().map_or_else(Vec::new, |row| {
            (0..row.len())
                .map(|i| {
                    matrix
                        .iter()
                        .zip(&weights[D..])
                        .map(|(w, &a)| w[i] * a)
                        .sum()
                })
                .collect()
        });
        Self {
            basis,
            method,
            weights,
            fused,
        }
    }
    fn predict(&self, raw: &[u8]) -> usize {
        if raw.is_empty() {
            return 0;
        }
        let value = match self.method {
            0 => dot(&features(raw), &self.weights),
            1 => dot(&self.basis.design(1, raw), &self.weights),
            2 => {
                let x = features(raw);
                let mut sum = dot(&x, &self.weights[..D]);
                for (w, &coef) in self.basis.network.hidden.iter().zip(&self.fused) {
                    sum += coef * dot(&x, w).max(0.);
                }
                sum
            }
            3 => dot(&features(raw), &self.weights[..D]) + pattern_sum(raw, &self.fused),
            4 => {
                dot(&features(raw), &self.weights[..D])
                    + self.weights[D] * self.basis.boundary.sum(raw) as f32
            }
            _ => unreachable!(),
        };
        value.round().clamp(1., i32::MAX as f32) as usize
    }
}

fn evaluate(id: &str, split: &str, data: impl Iterator<Item = (usize, usize)>, method: usize) {
    let mut errors: Vec<f64> = data
        .map(|(y, p)| (y as f64 - p as f64) / y.max(1) as f64)
        .collect();
    if Env::load().unwrap().report_row_errors.is_some() {
        println!(
            "row_errors {id} {split} {} {}",
            METHODS[method],
            serde_json::to_string(&errors).unwrap()
        );
    }
    let n = errors.len();
    let mape = 100. * errors.iter().map(|e| e.abs()).sum::<f64>() / n as f64;
    let under = 100. * errors.iter().filter(|&&e| e > 0.10).count() as f64 / n as f64;
    errors.sort_by(f64::total_cmp);
    println!(
        "metric {id} {split} {} {mape:.5} {under:.5} {:.5}",
        METHODS[method],
        100. * errors[(n * 95).div_ceil(100) - 1].max(0.)
    );
}

fn bench(models: &[Active<'_>], rows: &[Row]) {
    let bytes: usize = rows.iter().map(|r| r.raw().len()).sum();
    for round in 0..10 {
        for j in 0..models.len() {
            let m = (round + j) % models.len();
            let start = ThreadTime::try_now().unwrap();
            for _ in 0..50 {
                for row in rows {
                    black_box(models[m].predict(black_box(row.raw())));
                }
            }
            let ns = start.try_elapsed().unwrap().as_secs_f64() * 1e9;
            if round > 0 {
                println!("cpu {} {:.5}", METHODS[m], ns / (bytes * 50) as f64);
            }
        }
    }
}

fn verify_score(model: &Active<'_>, row: &Row) {
    let design = model.basis.design(model.method, row.raw());
    let unfused = if row.raw().is_empty() {
        0
    } else {
        dot(&design, &model.weights).round().max(1.) as usize
    };
    assert!(
        model.predict(row.raw()).abs_diff(unfused) <= 1,
        "active scorer diverged"
    );
}

#[rstest::rstest]
#[ignore = "reference corpus, tokenizer artifacts and native CPU measurement"]
fn compare_feature_candidates() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let corpus = Workspace::local().unwrap().corpus().unwrap();
    let cache = root.join("cache");
    let bundled = Registry::read(Registry::bundled_dir()).unwrap();
    let extra = Registry::read(&root.join("research/tokenizers")).unwrap();
    let refs = REFERENCES.map(|id| {
        labels::label_corpus(
            bundled.get(id).or_else(|| extra.get(id)).unwrap(),
            &cache,
            &corpus,
        )
        .unwrap()
    });
    let train = corpus.split("train");
    let mut inputs: Vec<_> = EXTRA
        .iter()
        .map(|n| Array2::zeros((train.len(), D + n)))
        .collect();
    for held in 0..FOLDS {
        let basis = fit_basis(&refs, Some(held));
        for (i, row) in train.iter().enumerate().filter(|(_, r)| r.fold == held) {
            for (m, xs) in inputs.iter_mut().enumerate() {
                let v = basis.design(m, row.raw());
                for (x, &value) in xs.row_mut(i).iter_mut().zip(&v) {
                    *x = f64::from(value);
                }
            }
        }
    }
    let basis = fit_basis(&refs, None);
    for e in extra
        .entries()
        .iter()
        .filter(|e| e.id().as_str() != "pythia")
    {
        let label = labels::label_corpus(e, &cache, &corpus).unwrap();
        let ys = counts(label.split("train"));
        let models: Vec<_> = inputs
            .iter()
            .enumerate()
            .map(|(m, x)| Active::new(&basis, m, &fit::fit(x, &ys)))
            .collect();
        for split in &SPLITS[1..] {
            for model in &models {
                let samples = label.split(split);
                evaluate(
                    e.id().as_str(),
                    split,
                    samples.iter().map(|s| {
                        verify_score(model, s.row);
                        (s.count, model.predict(s.row.raw()))
                    }),
                    model.method,
                );
            }
        }
        if e.id().as_str() == "qwen3" {
            bench(&models, corpus.split("test"));
        }
    }
    let [(tr, ys), (te, ytest)] = request_rows(&corpus, &bundled);
    for (m, x) in inputs.iter().enumerate() {
        let head = fit::fit(&x.select(Axis(0), &tr), &ys);
        let model = Active::new(&basis, m, &head);
        evaluate(
            "claude-sonnet-5-5",
            "test",
            te.iter()
                .zip(&ytest)
                .map(|(&i, &y)| (y as usize, model.predict(corpus.split("test")[i].raw()))),
            m,
        );
    }
}
