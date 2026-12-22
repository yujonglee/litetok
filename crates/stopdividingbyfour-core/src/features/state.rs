//! Incremental feature counts with the scalar scan.

use super::class::*;
use super::run::{ActiveRun, RUN_SETS};
use super::utf8::{decode_3byte, decode_non_ascii};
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
    /// Ends the current text, so runs do not continue into the next one.
    pub(crate) fn end_text(&mut self) {
        *self = Self {
            counts: self.counts,
            ..Self::default()
        };
    }

    pub fn append(&mut self, s: &[u8]) {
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

    // Decode scalars starting before stop. Bytes beyond stop may complete a scalar.
    #[inline]
    pub(super) fn append_scalar(&mut self, s: &[u8], stop: usize) -> usize {
        self.counts[BIAS as usize] |= !s.is_empty() as i32;
        if stop == 0 {
            return 0;
        }
        let mut prev = self.prev;
        let mut last = self.last;
        let mut active = ActiveRun::from_state(prev, &self.runs);

        let mut i = 0;
        while i < stop {
            let b = s[i];
            if b < 0x80 {
                loop {
                    let b = s[i];
                    if b.wrapping_sub(b'a') < 26 {
                        let start = i;
                        let cp = b as u32;
                        let mut rep = (cp == last) as i32;
                        last = cp;
                        i += 1;
                        while i < stop {
                            let c = s[i];
                            if c.wrapping_sub(b'a') >= 26 {
                                break;
                            }
                            let cp = c as u32;
                            rep += (cp == last) as i32;
                            last = cp;
                            i += 1;
                        }
                        let k = (i - start) as i32;
                        self.counts[LOWER as usize] += k;
                        self.counts[REPEATS] += rep;
                        active.extend_word_by(k, &mut self.counts);
                        prev = LOWER as i32;
                        if i >= stop || s[i] >= 0x80 {
                            break;
                        }
                        continue;
                    }
                    if b == b' ' {
                        self.counts[SPACES as usize] += 1;
                        active.push_space(&mut self.counts);
                        self.counts[REPEATS] += (last == b' ' as u32) as i32;
                        last = b' ' as u32;
                        prev = SPACES as i32;
                        i += 1;
                        if i >= stop || s[i] >= 0x80 {
                            break;
                        }
                        continue;
                    }
                    let kind = ASCII_CLASS[b as usize];
                    let cp = b as u32;
                    if kind == UPPER {
                        self.counts[UPPER as usize] += 1;
                        self.counts[CASE_CHANGES] += (prev == LOWER as i32) as i32;
                        active.push_word(&mut self.counts);
                    } else if kind <= NEWLINES {
                        self.counts[kind as usize & 31] += 1;
                        active.push_space(&mut self.counts);
                    } else if kind <= PUNCT {
                        self.counts[kind as usize & 31] += 1;
                        active.push_punct(&mut self.counts);
                    } else {
                        active.push_digit(&mut self.counts);
                    }
                    self.counts[REPEATS] += (cp == last) as i32;
                    last = cp;
                    prev = kind as i32;
                    i += 1;
                    if i >= stop || s[i] >= 0x80 {
                        break;
                    }
                }
            } else {
                let n = s.len();
                if (0xE0..0xF0).contains(&b) && i + 2 < n {
                    let start = i;
                    let mut rep = 0i32;
                    let mut sruns = 0i32;
                    while i < stop && i + 2 < n {
                        let b = s[i];
                        if !(0xE0..0xF0).contains(&b) {
                            break;
                        }
                        let Some((cp, kind)) = decode_3byte(b, s[i + 1], s[i + 2]) else {
                            break;
                        };
                        if kind == LATIN_OTHER {
                            break;
                        }
                        self.counts[kind as usize & 31] += if kind == OTHER_BYTES { 3 } else { 1 };
                        sruns += (prev != kind as i32) as i32;
                        rep += (cp == last) as i32;
                        last = cp;
                        prev = kind as i32;
                        i += 3;
                    }
                    if i > start {
                        active.clear();
                        self.counts[SCRIPT_RUNS] += sruns;
                        self.counts[REPEATS] += rep;
                        continue;
                    }
                }
                let (cp, size, kind) = decode_non_ascii(s, i, b);
                if kind == LATIN_OTHER {
                    self.counts[LATIN_OTHER as usize] += 1;
                    active.push_word(&mut self.counts);
                } else {
                    self.counts[kind as usize & 31] +=
                        if kind == OTHER_BYTES { size as i32 } else { 1 };
                    active.clear();
                    self.counts[SCRIPT_RUNS] += (prev != kind as i32) as i32;
                }
                self.counts[REPEATS] += (cp == last) as i32;
                last = cp;
                prev = kind as i32;
                i += size;
            }
        }

        self.prev = prev;
        self.last = last;
        active.write_to(&mut self.runs);
        i
    }

    pub fn values(&self) -> [f32; FEATURE_COUNT] {
        core::array::from_fn(|i| self.counts[i] as f32)
    }

    /// `(counts[0] as f32) * weights[0] + ...` in `f32`, summed left to right.
    #[inline]
    pub(crate) fn dot(&self, weights: &[f32; FEATURE_COUNT]) -> f32 {
        let mut acc = (self.counts[0] as f32) * weights[0];
        for (&c, &w) in self.counts[1..FEATURE_COUNT].iter().zip(&weights[1..]) {
            acc += (c as f32) * w;
        }
        acc
    }
}
