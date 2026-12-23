//! Incremental feature counts with the scalar scan.

use super::class::*;
use super::pair_table::ENGLISH_PAIRS;
use super::FEATURE_COUNT;
use crate::text::{decode_3byte, decode_non_ascii, pairs::PairScore};

#[derive(Clone)]
pub(crate) struct FeatureState {
    // 32 slots so a masked character class indexes without a bounds check.
    pub(super) counts: [i32; 32],
    /// Class of the last character, or -1 before any text.
    pub(super) prev: i32,
    /// How many digits end the text so far.
    pub(super) digits: i32,
    pub(super) pairs: PairScore,
}

impl Default for FeatureState {
    fn default() -> Self {
        Self {
            counts: [0; 32],
            prev: -1,
            digits: 0,
            pairs: PairScore::default(),
        }
    }
}

/// Whether a class is part of a whitespace run.
#[inline(always)]
pub(super) const fn is_space(class: i32) -> bool {
    class == SPACES as i32 || class == NEWLINES as i32
}

impl FeatureState {
    /// Ends the current text, so runs do not continue into the next one.
    pub(crate) fn end_text(&mut self) {
        self.prev = -1;
        self.digits = 0;
        self.pairs.end_text();
    }

    pub fn append(&mut self, s: &[u8]) {
        self.pairs.append(&ENGLISH_PAIRS, s);
        #[cfg(any(
            target_feature = "neon",
            target_feature = "sse2",
            target_feature = "simd128"
        ))]
        if s.len() >= 32 {
            self.append_blocks(s);
            return;
        }
        self.append_scalar(s, s.len());
    }

    /// Counts everything but letter pairs. Decodes scalars starting before `stop`; bytes beyond
    /// it may complete a scalar.
    #[inline]
    pub(super) fn append_scalar(&mut self, s: &[u8], stop: usize) -> usize {
        self.counts[BIAS as usize] |= !s.is_empty() as i32;
        let mut prev = self.prev;
        let mut digits = self.digits;
        let mut i = 0;
        while i < stop {
            let b = s[i];
            if b < 0x80 {
                let kind = ASCII_CLASS[b as usize];
                if kind == DIGIT_GROUPS {
                    self.counts[DIGIT_GROUPS as usize] += (digits as u32).is_multiple_of(3) as i32;
                    digits += 1;
                } else {
                    self.counts[kind as usize & 31] += 1;
                    digits = 0;
                    match kind {
                        UPPER => {
                            self.counts[CASE_CHANGES] += (prev == i32::from(LOWER)) as i32;
                        }
                        SPACES | NEWLINES => {
                            self.counts[SPACE_RUNS] += !is_space(prev) as i32;
                        }
                        PUNCT => {
                            self.counts[PUNCT_RUNS] += (prev != i32::from(PUNCT)) as i32;
                        }
                        _ => {}
                    }
                }
                prev = i32::from(kind);
                i += 1;
                continue;
            }
            digits = 0;
            // Most text outside Latin, Greek, Cyrillic, Hebrew and Arabic is 3-byte characters.
            let n = s.len();
            while i < stop && i + 2 < n && (0xE0..0xF0).contains(&s[i]) {
                let Some((_, script)) = decode_3byte(s[i], s[i + 1], s[i + 2]) else {
                    break;
                };
                let kind = script_class(script);
                self.add_non_ascii(kind, 3);
                prev = i32::from(kind);
                i += 3;
            }
            if i < stop && s[i] >= 0x80 {
                let (_, size, script) = decode_non_ascii(s, i, s[i]);
                let kind = script_class(script);
                self.add_non_ascii(kind, size as i32);
                prev = i32::from(kind);
                i += size;
            }
        }
        self.prev = prev;
        self.digits = digits;
        i
    }

    #[inline(always)]
    fn add_non_ascii(&mut self, kind: u8, size: i32) {
        if counts_bytes(kind) {
            self.counts[kind as usize & 31] += size;
            if kind != OTHER_BYTES {
                self.counts[OTHER_BYTES as usize] += size;
            }
        } else {
            self.counts[kind as usize & 31] += 1;
        }
    }

    #[inline]
    fn value(&self, i: usize) -> f32 {
        if i == PAIR_SURPRISE {
            self.pairs.total() as f32 / 16.0
        } else {
            self.counts[i] as f32
        }
    }

    pub fn values(&self) -> [f32; FEATURE_COUNT] {
        core::array::from_fn(|i| self.value(i))
    }

    /// `values()[0] * weights[0] + ...` in `f32`, summed left to right.
    #[inline]
    pub(crate) fn dot(&self, weights: &[f32; FEATURE_COUNT]) -> f32 {
        let mut acc = self.value(0) * weights[0];
        for (i, &weight) in weights.iter().enumerate().take(HAN as usize).skip(1) {
            acc += self.value(i) * weight;
        }
        // Check whole script groups instead of branching on each term. A skipped
        // +0 can turn -0 into +0, so always evaluate both groups for a negative zero.
        let keep_zeros = acc.to_bits() == (-0.0f32).to_bits();
        const SCRIPTS: core::ops::Range<usize> = HAN as usize..EMOJI as usize;
        if keep_zeros || self.counts[SCRIPTS] != [0; 6] {
            for i in SCRIPTS {
                acc += self.counts[i] as f32 * weights[i];
            }
        }
        // The current single-user model has zero weights for this entire group.
        const ADJUSTMENTS: core::ops::Range<usize> = EMOJI as usize..OTHER_BYTES as usize;
        if keep_zeros || (self.counts[ADJUSTMENTS] != [0; 7] && weights[ADJUSTMENTS] != [0.0; 7]) {
            for i in ADJUSTMENTS {
                acc += self.counts[i] as f32 * weights[i];
            }
        }
        acc + self.value(OTHER_BYTES as usize) * weights[OTHER_BYTES as usize]
    }
}
