//! Incremental feature counts with the scalar scan.

use super::class::*;
use super::run::{CLASS_RUN_SET, NO_RUN, RUN_SETS};
use super::utf8::decode_non_ascii;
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
    #[inline]
    pub(super) fn append_scalar(&mut self, s: &[u8], stop: usize) -> usize {
        self.counts[BIAS as usize] |= !s.is_empty() as i32;
        if stop == 0 {
            return 0;
        }
        let mut prev = self.prev;
        let mut last = self.last;
        let mut active_set = if prev < 0 {
            NO_RUN
        } else {
            CLASS_RUN_SET[prev as usize & 31]
        };
        let mut active_run = if (active_set as usize) < RUN_SETS.len() {
            self.runs[active_set as usize]
        } else {
            0
        };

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
                        let run = if active_set == 0 {
                            active_run
                        } else {
                            self.counts[WORD_RUNS] += 1;
                            active_set = 0;
                            0
                        };
                        let new_run = run + k;
                        self.counts[WORD_TAIL] += (new_run - run.max(7)).max(0);
                        active_run = new_run;
                        prev = LOWER as i32;
                        if i >= stop || s[i] >= 0x80 {
                            break;
                        }
                        continue;
                    }
                    if b == b' ' {
                        self.counts[SPACES as usize] += 1;
                        let same = active_set == 1;
                        self.counts[SPACE_RUNS] += (!same) as i32;
                        active_run = if same { active_run + 1 } else { 1 };
                        active_set = 1;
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
                        let same = active_set == 0;
                        let run = if same { active_run } else { 0 };
                        self.counts[WORD_RUNS] += (!same) as i32;
                        self.counts[WORD_TAIL] += (run >= 7) as i32;
                        active_set = 0;
                        active_run = run + 1;
                    } else if kind <= NEWLINES {
                        self.counts[kind as usize & 31] += 1;
                        let same = active_set == 1;
                        self.counts[SPACE_RUNS] += (!same) as i32;
                        active_run = if same { active_run + 1 } else { 1 };
                        active_set = 1;
                    } else if kind <= PUNCT {
                        self.counts[kind as usize & 31] += 1;
                        let same = active_set == 2;
                        self.counts[PUNCT_RUNS] += (!same) as i32;
                        active_run = if same { active_run + 1 } else { 1 };
                        active_set = 2;
                    } else {
                        let same = active_set == 3;
                        let run = if same { active_run } else { 0 };
                        self.counts[DIGIT_GROUPS as usize] += (run as u32).is_multiple_of(3) as i32;
                        active_set = 3;
                        active_run = run + 1;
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
                        let c1 = s[i + 1] ^ 0x80;
                        let c2 = s[i + 2] ^ 0x80;
                        if (c1 | c2) >= 0x40 {
                            break;
                        }
                        let cp = (((b & 0x0F) as u32) << 12) | ((c1 as u32) << 6) | (c2 as u32);
                        if cp < 0x800 || (cp & 0xF800) == 0xD800 {
                            break;
                        }
                        let kind = feature_class_3byte(cp);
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
                        active_set = NO_RUN;
                        self.counts[SCRIPT_RUNS] += sruns;
                        self.counts[REPEATS] += rep;
                        continue;
                    }
                }
                let (cp, size, kind) = decode_non_ascii(s, i, b);
                if kind == LATIN_OTHER {
                    self.counts[LATIN_OTHER as usize] += 1;
                    let same = active_set == 0;
                    let run = if same { active_run } else { 0 };
                    self.counts[WORD_RUNS] += (!same) as i32;
                    self.counts[WORD_TAIL] += (run >= 7) as i32;
                    active_set = 0;
                    active_run = run + 1;
                } else {
                    self.counts[kind as usize & 31] +=
                        if kind == OTHER_BYTES { size as i32 } else { 1 };
                    active_set = NO_RUN;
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
        self.runs = [0; RUN_SETS.len()];
        if (active_set as usize) < RUN_SETS.len() {
            self.runs[active_set as usize] = active_run;
        }
        i
    }

    pub fn values(&self) -> [f32; FEATURE_COUNT] {
        core::array::from_fn(|i| self.counts[i] as f32)
    }
}
