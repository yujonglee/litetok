//! Train and score table-free heads on complete rendered conversation requests.
use super::feature_candidates::additive_inputs;
use crate::{
    fit, labels,
    workspace::{Env, Workspace},
};
use cpu_time::ThreadTime;
use flate2::read::GzDecoder;
use ndarray::{s, Array1, Array2};
use serde::Deserialize;
use std::{
    fs::File,
    hint::black_box,
    io::{BufRead, BufReader, BufWriter, Write},
    path::Path,
};
use stopdividingbyfour_core::{features, FEATURE_COUNT};
use stopdividingbyfour_registry::Registry;

#[derive(Deserialize)]
struct Request {
    id: String,
    group: String,
    split: String,
    count: usize,
    text: String,
}

fn heads<'a>(rows: impl Iterator<Item = (&'a [u8], usize)>) -> [Vec<f32>; 2] {
    let (x, y): (Vec<_>, Vec<_>) = rows
        .map(|(raw, count)| (additive_inputs(&features(raw)), count as f64))
        .unzip();
    let xs = Array2::from_shape_fn((x.len(), x[0].len()), |(i, j)| f64::from(x[i][j]));
    let ys = Array1::from_vec(y);
    [FEATURE_COUNT, xs.ncols()].map(|n| {
        fit::fit(&xs.slice(s![.., ..n]).to_owned(), &ys)
            .iter()
            .map(|&w| w as f32)
            .collect()
    })
}

fn round(x: &[f32], head: &[f32]) -> usize {
    x.iter()
        .zip(head)
        .map(|(v, w)| v * w)
        .sum::<f32>()
        .round()
        .max(1.) as usize
}

fn predict(raw: &[u8], head: &[f32]) -> usize {
    let x = features(raw);
    if head.len() == FEATURE_COUNT {
        round(&x, head)
    } else {
        round(&additive_inputs(&x), head)
    }
}

fn quarter(length: usize) -> usize {
    ((length + 2) / 4).max(1)
}

fn time_heads(id: &str, heads: &[Vec<f32>; 2], requests: &[Request]) {
    for (min, max) in [
        (0, 4096),
        (4096, 16384),
        (16384, 65536),
        (65536, usize::MAX),
    ] {
        let rows: Vec<_> = requests
            .iter()
            .filter(|r| r.split == "test" && (min..max).contains(&r.text.len()))
            .take(512)
            .collect();
        if rows.is_empty() {
            continue;
        }
        let bytes: usize = rows.iter().map(|r| r.text.len()).sum();
        let repeats = (8usize << 20).div_ceil(bytes);
        for r in 0..8 {
            for i in 0..4 {
                let m = (i + r) % 4;
                let start = ThreadTime::try_now().unwrap();
                for _ in 0..repeats {
                    for row in &rows {
                        let text = black_box(row.text.as_str());
                        let count = match m {
                            0 | 1 => predict(text.as_bytes(), &heads[m]),
                            2 => quarter(text.chars().count()),
                            _ => quarter(text.len()),
                        };
                        black_box(count);
                    }
                }
                let ns = start.try_elapsed().unwrap().as_secs_f64() * 1e9;
                if r > 0 {
                    println!(
                        "cpu {id} {min} {m} {} {} {:.4} {:.4}",
                        rows.len(),
                        bytes,
                        ns / (repeats * bytes) as f64,
                        ns / (repeats * rows.len()) as f64 / 1000.
                    );
                }
            }
        }
    }
}

fn write_scores(
    path: &Path,
    requests: &[Request],
    frozen: &[Vec<f32>; 2],
    adapted: &[Vec<f32>; 2],
) {
    let mut out = BufWriter::new(File::create(path).unwrap());
    writeln!(
        out,
        "id,group,split,bytes,truth,frozen_text,frozen_additive,chat_text,chat_additive,char4,byte4"
    )
    .unwrap();
    for row in requests {
        if row.split == "train" {
            continue;
        }
        let x = additive_inputs(&features(row.text.as_bytes()));
        writeln!(
            out,
            "{},{},{},{},{},{},{},{},{},{},{}",
            row.id,
            row.group,
            row.split,
            row.text.len(),
            row.count,
            round(&x, &frozen[0]),
            round(&x, &frozen[1]),
            round(&x, &adapted[0]),
            round(&x, &adapted[1]),
            quarter(row.text.chars().count()),
            quarter(row.text.len())
        )
        .unwrap();
    }
    out.flush().unwrap();
}

fn read_requests(path: &Path) -> Vec<Request> {
    let file = File::open(path).unwrap();
    BufReader::new(GzDecoder::new(file))
        .lines()
        .map(|line| serde_json::from_str(&line.unwrap()).unwrap())
        .collect()
}

#[rstest::rstest]
#[ignore = "requires prepared WildChat conversations"]
fn compare_table_free_conversations() {
    let dir = Env::load()
        .unwrap()
        .conversations
        .expect("STOPDIVIDINGBYFOUR_CONVERSATIONS: path to prepared replays");
    let dir = Path::new(&dir);
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let corpus = Workspace::local().unwrap().corpus().unwrap();
    let bundled = Registry::read(Registry::bundled_dir()).unwrap();
    let extra = Registry::read(&root.join("research/tokenizers")).unwrap();
    for id in ["qwen3", "llama3"] {
        let e = if id == "llama3" {
            bundled.get(id)
        } else {
            extra.get(id)
        }
        .unwrap();
        let legacy = labels::label_corpus(e, &root.join("cache"), &corpus).unwrap();
        let frozen = heads(legacy.split("train").iter().map(|s| (s.row.raw(), s.count)));
        let requests = read_requests(&dir.join(format!("{id}.jsonl.gz")));
        let adapted = heads(
            requests
                .iter()
                .filter(|r| r.split == "train")
                .map(|r| (r.text.as_bytes(), r.count)),
        );
        write_scores(
            &dir.join(format!("{id}-scores.csv")),
            &requests,
            &frozen,
            &adapted,
        );
        for cohort in ["agent", "longbench"] {
            let input = dir.join(format!("{id}-{cohort}.jsonl.gz"));
            if input.is_file() {
                write_scores(
                    &dir.join(format!("{id}-{cohort}-scores.csv")),
                    &read_requests(&input),
                    &frozen,
                    &adapted,
                );
            }
        }
        time_heads(id, &adapted, &requests);
    }
}

#[rstest::rstest]
#[ignore = "requires prepared WildChat conversations"]
fn table_free_learning_curve() {
    let dir = Env::load()
        .unwrap()
        .conversations
        .expect("STOPDIVIDINGBYFOUR_CONVERSATIONS: path to prepared replays");
    for id in ["qwen3", "llama3"] {
        let requests = read_requests(&Path::new(&dir).join(format!("{id}.jsonl.gz")));
        let train: Vec<_> = requests.iter().filter(|r| r.split == "train").collect();
        let test: Vec<_> = requests
            .iter()
            .filter(|r| r.split == "test")
            .map(|r| (features(r.text.as_bytes()), r.count))
            .collect();
        let xs: Vec<_> = train.iter().map(|r| features(r.text.as_bytes())).collect();
        for seed in 0..5 {
            let mut order: Vec<_> = (0..train.len()).collect();
            order.sort_by_cached_key(|&i| {
                crate::dataset::sha256_hex(format!("{seed}/{}", train[i].id).as_bytes())
            });
            for n in [128, 512, 2048, 8192, train.len()] {
                if n > train.len() || (n == train.len() && seed != 0) {
                    continue;
                }
                let mut selected = order[..n].to_vec();
                selected.sort_unstable();
                let x = Array2::from_shape_fn((n, FEATURE_COUNT), |(i, j)| {
                    f64::from(xs[selected[i]][j])
                });
                let y = Array1::from_iter(selected.iter().map(|&i| train[i].count as f64));
                let head: Vec<_> = fit::fit(&x, &y).iter().map(|&w| w as f32).collect();
                let error = test
                    .iter()
                    .map(|(x, y)| y.abs_diff(round(x, &head)) as f64 / (*y).max(1) as f64)
                    .sum::<f64>();
                println!(
                    "curve {id} {seed} {n} {:.5}",
                    100. * error / test.len() as f64
                );
            }
        }
    }
}
