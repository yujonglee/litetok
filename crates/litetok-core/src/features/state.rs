//! Incremental feature counts with the scalar scan.

use super::class::*;
use super::run::{ActiveRun, RUN_SETS};
use super::utf8::{decode_3byte, decode_non_ascii};
use super::FEATURE_COUNT;

/// Register-resident cursor carried across the scalar scan helpers.
struct ScalarCursor {
    prev: i32,
    last: u32,
    active: ActiveRun,
}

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
    #[inline]
    pub(super) fn append_scalar(&mut self, s: &[u8], stop: usize) -> usize {
        self.counts[BIAS as usize] |= !s.is_empty() as i32;
        let stop = stop.min(s.len());
        if stop == 0 {
            return 0;
        }
        let mut cursor = ScalarCursor {
            prev: self.prev,
            last: self.last,
            active: ActiveRun::from_state(self.prev, &self.runs),
        };

        let mut i = 0;
        while i < stop {
            let b = s[i];
            if b < 0x80 {
                i = self.consume_ascii_run(&s[..stop], i, &mut cursor);
            } else {
                if (0xE0..0xF0).contains(&b) && i + 2 < s.len() {
                    let next = self.consume_3byte_script_run(s, i, stop, &mut cursor);
                    if next > i {
                        i = next;
                        continue;
                    }
                }
                i = self.consume_single_non_ascii(s, i, b, &mut cursor);
            }
        }

        self.prev = cursor.prev;
        self.last = cursor.last;
        cursor.active.write_to(&mut self.runs);
        i
    }

    #[inline(always)]
    fn consume_ascii_run(&mut self, s: &[u8], mut i: usize, cursor: &mut ScalarCursor) -> usize {
        let stop = s.len();
        loop {
            let b = s[i];
            if b.wrapping_sub(b'a') < 26 {
                let start = i;
                let cp = b as u32;
                let mut rep = (cp == cursor.last) as i32;
                let mut last = cp;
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
                cursor.active.extend_word_by(k, &mut self.counts);
                cursor.last = last;
                cursor.prev = LOWER as i32;
                if i >= stop || s[i] >= 0x80 {
                    break;
                }
                continue;
            }
            if b == b' ' {
                self.counts[SPACES as usize] += 1;
                cursor.active.push_space(&mut self.counts);
                self.counts[REPEATS] += (cursor.last == b' ' as u32) as i32;
                cursor.last = b' ' as u32;
                cursor.prev = SPACES as i32;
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
                self.counts[CASE_CHANGES] += (cursor.prev == LOWER as i32) as i32;
                cursor.active.push_word(&mut self.counts);
            } else if kind <= NEWLINES {
                self.counts[kind as usize & 31] += 1;
                cursor.active.push_space(&mut self.counts);
            } else if kind <= PUNCT {
                self.counts[kind as usize & 31] += 1;
                cursor.active.push_punct(&mut self.counts);
            } else {
                cursor.active.push_digit(&mut self.counts);
            }
            self.counts[REPEATS] += (cp == cursor.last) as i32;
            cursor.last = cp;
            cursor.prev = kind as i32;
            i += 1;
            if i >= stop || s[i] >= 0x80 {
                break;
            }
        }
        i
    }

    #[inline(always)]
    fn consume_3byte_script_run(
        &mut self,
        s: &[u8],
        mut i: usize,
        stop: usize,
        cursor: &mut ScalarCursor,
    ) -> usize {
        let start = i;
        let limit = stop.min(s.len().saturating_sub(2));
        let mut prev = cursor.prev;
        let mut last = cursor.last;
        let mut rep = 0i32;
        let mut sruns = 0i32;
        while i < limit {
            let b = s[i];
            if !(0xE0..0xF0).contains(&b) {
                break;
            }
            let Some((cp, kind)) = decode_3byte(s, i, b) else {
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
            cursor.prev = prev;
            cursor.last = last;
            cursor.active.clear();
            self.counts[SCRIPT_RUNS] += sruns;
            self.counts[REPEATS] += rep;
        }
        i
    }

    #[inline(always)]
    fn consume_single_non_ascii(
        &mut self,
        s: &[u8],
        i: usize,
        b: u8,
        cursor: &mut ScalarCursor,
    ) -> usize {
        let (cp, size, kind) = decode_non_ascii(s, i, b);
        if kind == LATIN_OTHER {
            self.counts[LATIN_OTHER as usize] += 1;
            cursor.active.push_word(&mut self.counts);
        } else {
            self.counts[kind as usize & 31] += if kind == OTHER_BYTES { size as i32 } else { 1 };
            cursor.active.clear();
            self.counts[SCRIPT_RUNS] += (cursor.prev != kind as i32) as i32;
        }
        self.counts[REPEATS] += (cp == cursor.last) as i32;
        cursor.last = cp;
        cursor.prev = kind as i32;
        i + size
    }

    pub fn values(&self) -> [f32; FEATURE_COUNT] {
        core::array::from_fn(|i| self.counts[i] as f32)
    }
}
