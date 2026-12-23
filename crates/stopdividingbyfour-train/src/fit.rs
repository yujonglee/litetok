//! The linear model's weights: minimize training MAPE, sum |y - x.w| / max(1, y), by iteratively
//! reweighted least squares. Every round is an exact weighted ridge solve, so the result is
//! deterministic. Sums run in row order.
//!
//! Only `+ - * /`, `sqrt` and comparisons, one element at a time, so every platform gets the same
//! bits. Matrix products such as ndarray's `dot` would pick a kernel for the CPU at run time.

use ndarray::{s, Array1, Array2, Axis};
use serde::{Serialize, Serializer};
use stopdividingbyfour_core::{LinearV1Weights, FEATURE_COUNT};

use crate::eval::METRIC;

/// How weights are fitted. Every tokenizer uses the same recipe.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Recipe {
    /// Ridge penalty on columns scaled to unit weighted RMS.
    pub lam: f64,
    pub steps: usize,
    /// Residuals are floored at this fraction of the label, to keep the weights bounded.
    pub floor: f64,
    /// How many times a row's error counts, by domain. Domains not listed count once.
    #[serde(serialize_with = "by_domain")]
    pub importance: &'static [(&'static str, f64)],
}

fn by_domain<S: Serializer>(table: &[(&str, f64)], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_map(table.iter().copied())
}

pub const RAW: Recipe = Recipe {
    lam: 0.01,
    steps: 60,
    floor: 0.05,
    importance: METRIC,
};

/// Request samples are balanced across domains, so every row counts once.
pub const REQUEST: Recipe = Recipe {
    importance: &[],
    ..RAW
};

/// Gauss-Jordan elimination with partial pivoting. The last column holds the right-hand side.
fn solve(mut system: Array2<f64>) -> Array1<f64> {
    let n = system.nrows();
    for col in 0..n {
        let pivot = (col..n)
            .max_by(|&a, &b| {
                system[[a, col]]
                    .abs()
                    .partial_cmp(&system[[b, col]].abs())
                    .unwrap()
                    .then(b.cmp(&a))
            })
            .unwrap();
        if pivot != col {
            for j in col..=n {
                system.swap([col, j], [pivot, j]);
            }
        }
        let div = system[[col, col]];
        assert!(
            div.abs() >= 1e-12,
            "normal equations are singular; add more varied text"
        );
        let mut pivot_row = system.slice_mut(s![col, col..]);
        pivot_row /= div;
        let pivot_row = pivot_row.to_owned();
        for (i, mut row) in system
            .slice_mut(s![.., col..])
            .rows_mut()
            .into_iter()
            .enumerate()
        {
            if i != col {
                let factor = row[0];
                row.zip_mut_with(&pivot_row, |v, &p| *v -= factor * p);
            }
        }
    }
    system.column(n).to_owned()
}

/// Ridge on columns scaled to unit weighted RMS. Columns in `free` (the bias) are unpenalized.
fn weighted_ridge(
    rows: &[Vec<(usize, f64)>],
    ys: &Array1<f64>,
    weights: &Array1<f64>,
    free: &Array1<bool>,
    lam: f64,
) -> Array1<f64> {
    let d = free.len();
    // Accumulate the Gram matrix and right-hand side together, in corpus order.
    let mut system = Array2::<f64>::zeros((d, d + 1));
    for ((x, &y), &w) in rows.iter().zip(ys).zip(weights) {
        for &(i, xi) in x {
            let mut row = system.row_mut(i);
            let xw = xi * w;
            for &(j, xj) in x {
                row[j] += xw * xj;
            }
            row[d] += xw * y;
        }
    }

    let total: f64 = weights.iter().sum();
    let scale = system.diag().mapv(|v| {
        let rms = (v / total).sqrt();
        if rms == 0.0 {
            1.0
        } else {
            rms
        }
    });
    for (i, mut row) in system.rows_mut().into_iter().enumerate() {
        row.slice_mut(s![..d])
            .zip_mut_with(&scale, |v, &s| *v /= scale[i] * s);
        if !free[i] {
            row[i] += lam;
        }
        row[d] /= scale[i];
    }
    solve(system) / scale
}

pub fn linear_weights(coeffs: &Array1<f64>) -> LinearV1Weights {
    assert_eq!(coeffs.len(), FEATURE_COUNT);
    LinearV1Weights::new(std::array::from_fn(|i| coeffs[i] as f32)).expect("finite coefficients")
}

/// Each row's error counts `importance` times.
pub fn fit(
    recipe: &Recipe,
    xs: &Array2<f64>,
    ys: &Array1<f64>,
    importance: &Array1<f64>,
) -> Array1<f64> {
    assert_eq!(xs.nrows(), ys.len());
    assert_eq!(xs.nrows(), importance.len());
    // A column with no support has an independent ridge equation with solution zero.
    // Keep column zero in place so pruning cannot turn another constant into a free bias.
    let active: Vec<_> = (0..xs.ncols())
        .filter(|&i| i == 0 || xs.column(i).iter().any(|&v| v != 0.0))
        .collect();
    if active.len() == xs.ncols() {
        return irls(recipe, xs, ys, importance);
    }
    let fitted = irls(recipe, &xs.select(Axis(1), &active), ys, importance);
    let mut coeffs = Array1::zeros(xs.ncols());
    for (i, value) in active.into_iter().zip(fitted) {
        coeffs[i] = value;
    }
    coeffs
}

fn irls(
    recipe: &Recipe,
    xs: &Array2<f64>,
    ys: &Array1<f64>,
    importance: &Array1<f64>,
) -> Array1<f64> {
    // Cache the nonzero terms once for every solve, preserving feature order.
    let rows: Vec<Vec<_>> = xs
        .rows()
        .into_iter()
        .map(|row| {
            row.iter()
                .copied()
                .enumerate()
                .filter(|&(_, v)| v != 0.0)
                .collect()
        })
        .collect();
    // Only the leading intercept is free. A small dataset may have other constant columns.
    let free = Array1::from_shape_fn(xs.ncols(), |i| {
        i == 0 && xs.column(0).iter().all(|&v| v == 1.0)
    });
    let scale = ys.mapv(|y| y.max(1.0));
    let mut weights = importance / &scale.mapv(|s| s * s);
    let mut coeffs = weighted_ridge(&rows, ys, &weights, &free, recipe.lam);
    for _ in 0..recipe.steps {
        for (i, x) in rows.iter().enumerate() {
            let prediction: f64 = x.iter().map(|&(j, value)| value * coeffs[j]).sum();
            let residual = (ys[i] - prediction).abs().max(recipe.floor * scale[i]);
            weights[i] = importance[i] / (scale[i] * residual);
        }
        coeffs = weighted_ridge(&rows, ys, &weights, &free, recipe.lam);
    }
    coeffs
}

#[cfg(test)]
mod tests {
    use ndarray::array;
    use rstest::{fixture, rstest};

    use super::*;

    #[rstest]
    fn importance_repeats_a_row() {
        let xs = array![[1.0, 1.0], [1.0, 2.0], [1.0, 4.0], [1.0, 4.0]];
        let ys = array![2.0, 5.0, 6.0, 6.0];
        let repeated = fit(&RAW, &xs, &ys, &Array1::ones(4));
        let weighted = fit(
            &RAW,
            &xs.slice(s![..3, ..]).to_owned(),
            &ys.slice(s![..3]).to_owned(),
            &array![1.0, 1.0, 2.0],
        );
        for (a, b) in repeated.iter().zip(&weighted) {
            assert!((a - b).abs() < 1e-9, "{a} != {b}");
        }
    }

    #[fixture]
    fn linear_samples() -> (Array2<f64>, Array1<f64>) {
        let mut xs = Array2::<f64>::zeros((60, 3));
        let mut ys = Array1::<f64>::zeros(60);
        for i in 0..60 {
            let a = (i % 10 + 1) as f64;
            let b = ((i * 7) % 11 + 1) as f64;
            xs[[i, 0]] = 1.0;
            xs[[i, 1]] = a;
            xs[[i, 2]] = b;
            ys[i] = 1.0 + 0.5 * a + 0.25 * b;
        }
        (xs, ys)
    }

    #[rstest]
    fn fit_recovers_linear_relationship_and_is_deterministic(
        linear_samples: (Array2<f64>, Array1<f64>),
    ) {
        let (xs, ys) = linear_samples;
        let first = fit(&RAW, &xs, &ys, &Array1::ones(60));
        let second = fit(&RAW, &xs, &ys, &Array1::ones(60));
        assert_eq!(first, second);

        for (row, &y) in xs.rows().into_iter().zip(&ys) {
            let pred: f64 = row.iter().zip(&first).map(|(a, b)| a * b).sum();
            let rel_err = (pred - y).abs() / y;
            assert!(
                rel_err < 0.02,
                "expected <2% error, got {rel_err} ({pred} vs {y})"
            );
        }
    }

    #[rstest]
    fn pruning_unsupported_columns_preserves_later_weights() {
        let xs = array![
            [1.0, 0.0, 10.0, 0.0, 2.0],
            [1.0, 0.0, 20.0, 0.0, 3.0],
            [1.0, 0.0, 40.0, 0.0, 1.0],
            [1.0, 0.0, 80.0, 0.0, 8.0],
        ];
        let ys = array![12.0, 22.0, 42.0, 82.0];
        let importance = array![1.0, 3.0, 10.0, 1.0];
        assert_eq!(
            fit(&RAW, &xs, &ys, &importance),
            irls(&RAW, &xs, &ys, &importance)
        );
    }

    #[rstest]
    fn fit_handles_zero_support_column_without_nan() {
        let xs = array![
            [1.0, 10.0, 0.0],
            [1.0, 20.0, 0.0],
            [1.0, 40.0, 0.0],
            [1.0, 80.0, 0.0],
        ];
        let ys = array![12.0, 22.0, 42.0, 82.0];

        let coeffs = fit(&RAW, &xs, &ys, &Array1::ones(4));
        assert!(coeffs.iter().all(|v| v.is_finite()));
        assert_eq!(coeffs[2], 0.0);
    }
}
