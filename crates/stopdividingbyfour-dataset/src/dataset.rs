use std::collections::{BTreeMap, BTreeSet, HashSet};

use sha2::{Digest, Sha256};

use crate::{Error, Result};

/// The splits a snapshot may use.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub splits: &'static [&'static str],
}

pub struct Row {
    pub text: String,
    pub domain: String,
    /// The document's index within its split and domain. Samples of one document share it.
    pub doc: usize,
}

impl Row {
    pub fn raw(&self) -> &[u8] {
        self.text.as_bytes()
    }
}

pub struct Dataset {
    pub(crate) layout: Layout,
    pub(crate) sets: BTreeMap<&'static str, Vec<Row>>,
    pub(crate) seen: HashSet<String>,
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

    /// The names of every group: the distinct `domain` values across all splits.
    pub fn groups(&self) -> BTreeSet<&str> {
        self.sets
            .values()
            .flatten()
            .map(|row| row.domain.as_str())
            .collect()
    }

    /// One group's rows in one split. Panics if `split` is not in the layout.
    pub fn group<'a>(&'a self, name: &'a str, split: &str) -> impl Iterator<Item = &'a Row> {
        self.split(split).iter().filter(move |r| r.domain == name)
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

    /// Fails on the first group without samples in one of `splits`.
    /// Panics if one of them is not in the layout.
    pub fn require_group_splits(&self, splits: &[&'static str]) -> Result<()> {
        for group in self.groups() {
            for &split in splits {
                if self.group(group, split).next().is_none() {
                    return Err(Error::EmptyGroupSplit {
                        group: group.to_owned(),
                        split,
                    });
                }
            }
        }
        Ok(())
    }
}

/// Whitespace-collapsed, lowercased text: two samples with the same key are duplicates.
pub(crate) fn key(text: &str) -> String {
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

/// A stable document number for an item outside the snapshot, derived from its name.
pub fn tag_hash(name: &str) -> usize {
    let digest = sha256_hex(name.as_bytes());
    u32::from_str_radix(&digest[..8], 16).unwrap() as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_hash_is_stable() {
        assert_eq!(tag_hash("prose"), 2_391_590_311);
    }
}
