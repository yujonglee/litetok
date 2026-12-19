//! The run features, as a table: which classes form a run, and which patterns of it are counted.
//!
//! The scalar scan and the block scan both read this table, so adding, dropping or changing a
//! run feature is an edit here (and its index and name in `class.rs`), not in either scan.

use super::class::*;

/// Classes `first..=last` whose neighboring characters form a run, and the count indices of
/// the patterns of that run that are features. A pattern left `None` is not computed.
pub(super) struct RunSet {
    pub first: u8,
    pub last: u8,
    /// Characters that begin a run.
    pub starts: Option<usize>,
    /// Characters that are eighth or later in their run.
    pub past_seventh: Option<usize>,
    /// Characters that are 0, 3, 6, ... places into their run: groups of up to three.
    pub every_third: Option<usize>,
}

impl RunSet {
    const fn new(first: u8, last: u8) -> Self {
        Self {
            first,
            last,
            starts: None,
            past_seventh: None,
            every_third: None,
        }
    }
}

pub(super) const NO_RUN: u8 = RUN_SETS.len() as u8;

/// Which [`RUN_SETS`] entry each class belongs to, or [`NO_RUN`] if none.
pub(super) const CLASS_RUN_SET: [u8; 32] = {
    let mut table = [NO_RUN; 32];
    let mut k = 0;
    while k < RUN_SETS.len() {
        let set = &RUN_SETS[k];
        let mut c = set.first as usize;
        while c <= set.last as usize {
            assert!(table[c] == NO_RUN, "RUN_SETS must be mutually disjoint");
            table[c] = k as u8;
            c += 1;
        }
        k += 1;
    }
    table
};

pub(super) const RUN_SETS: [RunSet; 4] = [
    RunSet {
        starts: Some(WORD_RUNS),
        past_seventh: Some(WORD_TAIL),
        ..RunSet::new(LOWER, LATIN_OTHER)
    },
    RunSet {
        starts: Some(SPACE_RUNS),
        ..RunSet::new(SPACES, NEWLINES)
    },
    RunSet {
        starts: Some(PUNCT_RUNS),
        ..RunSet::new(BRACKETS, PUNCT)
    },
    RunSet {
        every_third: Some(DIGIT_GROUPS as usize),
        ..RunSet::new(DIGIT_GROUPS, DIGIT_GROUPS)
    },
];

/// Counts the characters of `class` directly after a character of class `before`.
pub(super) struct After {
    pub index: usize,
    pub class: u8,
    pub before: u8,
}

pub(super) const AFTERS: [After; 1] = [After {
    index: CASE_CHANGES,
    class: UPPER,
    before: LOWER,
}];
