//! Incremental feature counts with the scalar scan.

use super::class::*;
use super::run::{AFTERS, RUN_SETS, SCRIPTS};
use super::utf8::decode_utf8;
use super::FEATURE_COUNT;

#[derive(Clone)]
pub(crate) struct FeatureState {
    // 32 slots so a masked character class indexes without a bounds check.
    pub(super) counts: [i32; 32],
    /// Class of the last character, or -1 before any text.
    pub(super) prev: i32,
    /// How many characters of each run set end the text so far.
    pub(super) runs: [i32; RUN_SETS.len()],
    pub(super) last: u32,
}

impl Default for FeatureState {
    fn default() -> Self {
        Self {
            counts: [0; 32],
            prev: -1,
            runs: [0; RUN_SETS.len()],
            last: u32::MAX,
        }
    }
}

impl FeatureState {
    pub fn append(&mut self, s: &[u8]) {
        #[cfg(any(
            target_feature = "neon",
            target_feature = "sse2",
            target_feature = "simd128"
        ))]
        if s.len() >= 12 {
            self.append_blocks(s);
            return;
        }
        self.append_scalar(s, s.len());
    }

    // Decode scalars starting before stop. Bytes beyond stop may complete a scalar.
    #[inline(always)]
    pub(super) fn append_scalar(&mut self, s: &[u8], stop: usize) -> usize {
        let (mut prev, mut runs, mut last) = (self.prev, self.runs, self.last);
        self.counts[BIAS as usize] |= !s.is_empty() as i32;
        let mut i = 0;
        while i < stop {
            let b = s[i];
            let (cp, size, kind) = if b < 0x80 {
                (b as u32, 1, ASCII_CLASS[b as usize])
            } else {
                let (cp, size) = decode_utf8(s, i);
                (cp, size, feature_class(cp))
            };
            self.counts[kind as usize & 31] += class_weight(kind, size);
            for (set, run) in RUN_SETS.iter().zip(&mut runs) {
                if !set.contains(kind) {
                    *run = 0;
                    continue;
                }
                if let Some(index) = set.starts {
                    self.counts[index] += (*run == 0) as i32;
                }
                if let Some(index) = set.past_seventh {
                    self.counts[index] += (*run >= 7) as i32;
                }
                if let Some(index) = set.every_third {
                    self.counts[index] += (*run % 3 == 0) as i32;
                }
                *run += 1;
            }
            for after in &AFTERS {
                self.counts[after.index] +=
                    (kind == after.class && prev == after.before as i32) as i32;
            }
            if (SCRIPTS.0..=SCRIPTS.1).contains(&kind) {
                self.counts[SCRIPT_RUNS] += (prev != kind as i32) as i32;
            }
            self.counts[REPEATS] += (cp == last) as i32;
            last = cp;
            prev = kind as i32;
            i += size;
        }
        (self.prev, self.runs, self.last) = (prev, runs, last);
        i
    }

    pub fn values(&self) -> [f32; FEATURE_COUNT] {
        core::array::from_fn(|i| self.counts[i] as f32)
    }
}
