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

    #[inline(always)]
    pub fn contains(&self, class: u8) -> bool {
        self.first <= class && class <= self.last
    }
}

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

/// Classes `first..=last` are other scripts: a character of one begins a script run unless
/// the character before it has the same class.
pub(super) const SCRIPTS: (u8, u8) = (HAN, OTHER_BYTES);
