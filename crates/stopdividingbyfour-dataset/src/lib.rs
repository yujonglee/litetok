//! Pinned text datasets: a snapshot is a directory of JSONL files of documents, each assigned to
//! one split and holding text samples. Reading verifies the snapshot's SHA-256, rejects duplicate
//! documents and samples, and assigns every document a fold within its split and domain. How the
//! documents are divided into files is free: it changes neither their order nor the digest.
//!
//! One line per document:
//!
//! ```json
//! {"source": "doc-id", "domain": "code", "split": "train", "samples": [["kind", "text"]]}
//! ```

use std::collections::{BTreeMap, HashSet};

use sha2::{Digest, Sha256};

mod error;
mod snapshot;
pub mod source;

pub use error::{Error, Location, Result};
pub use source::Source;

/// The splits a snapshot may use and how many folds each split's documents are dealt into.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub splits: &'static [&'static str],
    pub folds: usize,
}

pub struct Row {
    pub text: String,
    pub domain: String,
    /// Document-level fold in `0..Layout::folds`, dealt round-robin per split and domain.
    pub fold: usize,
}

impl Row {
    pub fn raw(&self) -> &[u8] {
        self.text.as_bytes()
    }
}

pub struct Dataset {
    layout: Layout,
    sets: BTreeMap<&'static str, Vec<Row>>,
    seen: HashSet<String>,
    /// SHA-256 of the snapshot's document lines in dataset order, lowercase hex.
    pub sha256: String,
}

impl Dataset {
    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// Every split in layout order.
    pub fn splits(&self) -> impl Iterator<Item = (&'static str, &[Row])> {
        self.layout
            .splits
            .iter()
            .map(|name| (*name, self.split(name)))
    }

    /// Panics if `name` is not in the layout.
    pub fn split(&self, name: &str) -> &[Row] {
        &self.sets[name]
    }

    /// Appends rows to a split, skipping any that duplicate a sample already present.
    /// Returns how many were added. Panics if `split` is not in the layout.
    pub fn extend(&mut self, split: &str, rows: impl IntoIterator<Item = Row>) -> usize {
        let set = self
            .sets
            .get_mut(split)
            .expect("split is not in the layout");
        let before = set.len();
        for row in rows {
            if self.seen.insert(key(&row.text)) {
                set.push(row);
            }
        }
        set.len() - before
    }

    /// Fails on the first split without samples.
    pub fn require_nonempty(&self) -> Result<()> {
        match self.splits().find(|(_, rows)| rows.is_empty()) {
            Some((name, _)) => Err(Error::EmptySplit(name)),
            None => Ok(()),
        }
    }
}

/// Whitespace-collapsed, lowercased text: two samples with the same key are duplicates.
fn key(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A stable fold for an item outside the snapshot, derived from its name.
pub fn fold_of(name: &str, folds: usize) -> usize {
    let digest = sha256_hex(name.as_bytes());
    u32::from_str_radix(&digest[..8], 16).unwrap() as usize % folds
}
