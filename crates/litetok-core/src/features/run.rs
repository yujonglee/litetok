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

/// Identifies which [`RUN_SETS`] entry (if any) a character class belongs to.
///
/// Discriminants `0..RUN_SETS.len()` index directly into [`RUN_SETS`] and `FeatureState::runs`;
/// [`RunKind::None`] represents classes outside every run set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum RunKind {
    Word = 0,
    Space = 1,
    Punct = 2,
    Digit = 3,
    None = 4,
}

impl RunKind {
    #[inline(always)]
    pub(super) const fn as_index(self) -> Option<usize> {
        let idx = self as usize;
        if idx < RUN_SETS.len() {
            Some(idx)
        } else {
            None
        }
    }
}

const RUN_KINDS: [RunKind; RUN_SETS.len()] = [
    RunKind::Word,
    RunKind::Space,
    RunKind::Punct,
    RunKind::Digit,
];

/// Which [`RUN_SETS`] entry each class belongs to, or [`RunKind::None`] if none.
pub(super) const CLASS_RUN_SET: [RunKind; 32] = {
    let mut table = [RunKind::None; 32];
    let mut k = 0;
    while k < RUN_SETS.len() {
        let set = &RUN_SETS[k];
        let mut c = set.first as usize;
        while c <= set.last as usize {
            assert!(
                matches!(table[c], RunKind::None),
                "RUN_SETS must be mutually disjoint"
            );
            table[c] = RUN_KINDS[k];
            c += 1;
        }
        k += 1;
    }
    table
};

/// Tracks the single active run (if any) during scalar scanning.
///
/// Because [`RUN_SETS`] are mutually disjoint (verified at compile time by [`CLASS_RUN_SET`]),
/// at most one run length in `FeatureState::runs` is non-zero at any time.
#[derive(Clone, Copy)]
pub(super) struct ActiveRun {
    kind: RunKind,
    len: i32,
}

impl ActiveRun {
    #[inline(always)]
    pub(super) fn from_state(prev: i32, runs: &[i32; RUN_SETS.len()]) -> Self {
        let kind = if prev < 0 {
            RunKind::None
        } else {
            CLASS_RUN_SET[prev as usize & 31]
        };
        let len = match kind.as_index() {
            Some(idx) => runs[idx],
            None => 0,
        };
        Self { kind, len }
    }

    #[inline(always)]
    pub(super) fn write_to(self, runs: &mut [i32; RUN_SETS.len()]) {
        *runs = [0; RUN_SETS.len()];
        if let Some(idx) = self.kind.as_index() {
            runs[idx] = self.len;
        }
    }

    #[inline(always)]
    pub(super) fn clear(&mut self) {
        self.kind = RunKind::None;
    }

    #[inline(always)]
    pub(super) fn extend_word_by(&mut self, k: i32, counts: &mut [i32; 32]) {
        let run = if self.kind == RunKind::Word {
            self.len
        } else {
            counts[WORD_RUNS] += 1;
            self.kind = RunKind::Word;
            0
        };
        let new_run = run + k;
        counts[WORD_TAIL] += (new_run - run.max(7)).max(0);
        self.len = new_run;
    }

    #[inline(always)]
    pub(super) fn push_word(&mut self, counts: &mut [i32; 32]) {
        let same = self.kind == RunKind::Word;
        let run = if same { self.len } else { 0 };
        counts[WORD_RUNS] += (!same) as i32;
        counts[WORD_TAIL] += (run >= 7) as i32;
        self.kind = RunKind::Word;
        self.len = run + 1;
    }

    #[inline(always)]
    pub(super) fn push_space(&mut self, counts: &mut [i32; 32]) {
        self.push_start_only(RunKind::Space, SPACE_RUNS, counts);
    }

    #[inline(always)]
    pub(super) fn push_punct(&mut self, counts: &mut [i32; 32]) {
        self.push_start_only(RunKind::Punct, PUNCT_RUNS, counts);
    }

    #[inline(always)]
    fn push_start_only(&mut self, kind: RunKind, starts_idx: usize, counts: &mut [i32; 32]) {
        let same = self.kind == kind;
        counts[starts_idx] += (!same) as i32;
        self.len = if same { self.len + 1 } else { 1 };
        self.kind = kind;
    }

    #[inline(always)]
    pub(super) fn push_digit(&mut self, counts: &mut [i32; 32]) {
        let same = self.kind == RunKind::Digit;
        let run = if same { self.len } else { 0 };
        counts[DIGIT_GROUPS as usize] += (run as u32).is_multiple_of(3) as i32;
        self.kind = RunKind::Digit;
        self.len = run + 1;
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

// Verify at compile time that `RunKind` and `ActiveRun`'s specialized helpers match `RUN_SETS`.
const _: () = {
    assert!(RUN_SETS.len() == RunKind::None as usize);
    let word = &RUN_SETS[RunKind::Word as usize];
    assert!(word.first == LOWER && word.last == LATIN_OTHER);
    assert!(matches!(word.starts, Some(WORD_RUNS)));
    assert!(matches!(word.past_seventh, Some(WORD_TAIL)));
    assert!(word.every_third.is_none());

    let space = &RUN_SETS[RunKind::Space as usize];
    assert!(space.first == SPACES && space.last == NEWLINES);
    assert!(matches!(space.starts, Some(SPACE_RUNS)));
    assert!(space.past_seventh.is_none() && space.every_third.is_none());

    let punct = &RUN_SETS[RunKind::Punct as usize];
    assert!(punct.first == BRACKETS && punct.last == PUNCT);
    assert!(matches!(punct.starts, Some(PUNCT_RUNS)));
    assert!(punct.past_seventh.is_none() && punct.every_third.is_none());

    let digit = &RUN_SETS[RunKind::Digit as usize];
    assert!(digit.first == DIGIT_GROUPS && digit.last == DIGIT_GROUPS);
    assert!(digit.starts.is_none() && digit.past_seventh.is_none());
    assert!(matches!(digit.every_third, Some(x) if x == DIGIT_GROUPS as usize));
};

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
