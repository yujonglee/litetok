use super::bits;
use super::class::*;
use super::run::{AFTERS, RUN_SETS};
use super::state::FeatureState;
use fearless_simd::{dispatch, prelude::*, u8x16, u8x32, Level};

/// The SIMD level to scan with. Without `std`, only wasm32 can ask for it, which it knows when
/// compiled; other targets use what they were compiled for.
fn level() -> Level {
    #[cfg(any(feature = "std", target_arch = "wasm32"))]
    return Level::new();
    #[cfg(not(any(feature = "std", target_arch = "wasm32")))]
    Level::baseline()
}

// Nibble LUT tags for the disjoint multi-byte and digit ASCII classes:
//   0x80: `[` `]` `{` `}` (hi in {5, 7}, lo in {0xB, 0xD})
//   0x40: `(` `)`         (hi = 2, lo in {8, 9})
//   0x20: `"` `'`         (hi = 2, lo in {2, 7})
//   0x10: `\n` `\r`       (hi = 0, lo in {0xA, 0xD})
//   0x08: `0`..=`9`       (hi = 3, lo in 0..=9)
// Because each ASCII byte matches at most one bit, adding 0x40 sets bit 7 iff the byte is any
// of the six brackets (0x40 + 0x40 = 0x80, 0x80 + 0x40 = 0xC0).
const BIT_BRACKET_SQ: u8 = 0x80;
const BIT_BRACKET_PAREN: u8 = 0x40;
const BIT_QUOTE: u8 = 0x20;
const BIT_NEWLINE: u8 = 0x10;
const BIT_DIGIT: u8 = 0x08;

const LUT_LO_16: [u8; 16] = [
    BIT_DIGIT,                     // 0x0: '0'
    BIT_DIGIT,                     // 0x1: '1'
    BIT_QUOTE | BIT_DIGIT,         // 0x2: '"', '2'
    BIT_DIGIT,                     // 0x3: '3'
    BIT_DIGIT,                     // 0x4: '4'
    BIT_DIGIT,                     // 0x5: '5'
    BIT_DIGIT,                     // 0x6: '6'
    BIT_QUOTE | BIT_DIGIT,         // 0x7: '\'', '7'
    BIT_BRACKET_PAREN | BIT_DIGIT, // 0x8: '(', '8'
    BIT_BRACKET_PAREN | BIT_DIGIT, // 0x9: ')', '9'
    BIT_NEWLINE,                   // 0xA: '\n'
    BIT_BRACKET_SQ,                // 0xB: '[', '{'
    0,                             // 0xC
    BIT_BRACKET_SQ | BIT_NEWLINE,  // 0xD: ']', '}', '\r'
    0,                             // 0xE
    0,                             // 0xF
];

const LUT_HI_16: [u8; 16] = [
    BIT_NEWLINE,                   // 0x00..0x0F
    0,                             // 0x10..0x1F
    BIT_BRACKET_PAREN | BIT_QUOTE, // 0x20..0x2F
    BIT_DIGIT,                     // 0x30..0x3F
    0,                             // 0x40..0x4F
    BIT_BRACKET_SQ,                // 0x50..0x5F
    0,                             // 0x60..0x6F
    BIT_BRACKET_SQ,                // 0x70..0x7F
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
];

const LUT_LO_32: [u8; 32] = {
    let mut out = [0u8; 32];
    let mut i = 0;
    while i < 16 {
        out[i] = LUT_LO_16[i];
        out[i + 16] = LUT_LO_16[i];
        i += 1;
    }
    out
};

const LUT_HI_32: [u8; 32] = {
    let mut out = [0u8; 32];
    let mut i = 0;
    while i < 16 {
        out[i] = LUT_HI_16[i];
        out[i + 16] = LUT_HI_16[i];
        i += 1;
    }
    out
};

// Verify at compile time that the SIMD classification and run/after tables match `class.rs`
// and `run.rs` for every ASCII byte.
const _: () = {
    let mut b = 0usize;
    while b < 128 {
        let byte = b as u8;
        let is_lower = (byte.wrapping_add(128 - b'a') as i8) < (-128i8 + 26);
        let is_upper = (byte.wrapping_add(128 - b'A') as i8) < (-128i8 + 26);
        let is_space = byte == b' ';
        let is_tab = byte == b'\t';
        let cls = LUT_LO_16[(byte & 0x0f) as usize] & LUT_HI_16[(byte >> 4) as usize];
        let is_bracket = (cls.wrapping_add(0x40) as i8) < 0;
        let is_quote = cls == BIT_QUOTE;
        let is_newline = cls == BIT_NEWLINE;
        let is_digit = cls == BIT_DIGIT;
        let hits = is_lower as u8
            + is_upper as u8
            + is_space as u8
            + is_tab as u8
            + is_bracket as u8
            + is_quote as u8
            + is_newline as u8
            + is_digit as u8;
        assert!(hits <= 1, "overlapping ASCII SIMD class");
        let simd_class = if is_lower {
            LOWER
        } else if is_upper {
            UPPER
        } else if is_space {
            SPACES
        } else if is_tab {
            TABS
        } else if is_bracket {
            BRACKETS
        } else if is_quote {
            QUOTES
        } else if is_newline {
            NEWLINES
        } else if is_digit {
            DIGIT_GROUPS
        } else {
            PUNCT
        };
        assert!(simd_class == ASCII_CLASS[b], "ASCII SIMD class mismatch");
        b += 1;
    }
    assert!(class_weight(LOWER, 1) == 1);
    assert!(class_weight(UPPER, 1) == 1);
    assert!(class_weight(SPACES, 1) == 1);
    assert!(class_weight(TABS, 1) == 1);
    assert!(class_weight(NEWLINES, 1) == 1);
    assert!(class_weight(BRACKETS, 1) == 1);
    assert!(class_weight(QUOTES, 1) == 1);
    assert!(class_weight(PUNCT, 1) == 1);
    assert!(class_weight(DIGIT_GROUPS, 1) == 0);
    assert!(RUN_SETS.len() == 4);
    assert!(RUN_SETS[0].first == LOWER && RUN_SETS[0].last == LATIN_OTHER);
    assert!(matches!(RUN_SETS[0].starts, Some(WORD_RUNS)));
    assert!(matches!(RUN_SETS[0].past_seventh, Some(WORD_TAIL)));
    assert!(RUN_SETS[0].every_third.is_none());
    assert!(RUN_SETS[1].first == SPACES && RUN_SETS[1].last == NEWLINES);
    assert!(matches!(RUN_SETS[1].starts, Some(SPACE_RUNS)));
    assert!(RUN_SETS[1].past_seventh.is_none() && RUN_SETS[1].every_third.is_none());
    assert!(RUN_SETS[2].first == BRACKETS && RUN_SETS[2].last == PUNCT);
    assert!(matches!(RUN_SETS[2].starts, Some(PUNCT_RUNS)));
    assert!(RUN_SETS[2].past_seventh.is_none() && RUN_SETS[2].every_third.is_none());
    assert!(RUN_SETS[3].first == DIGIT_GROUPS && RUN_SETS[3].last == DIGIT_GROUPS);
    assert!(RUN_SETS[3].starts.is_none() && RUN_SETS[3].past_seventh.is_none());
    assert!(matches!(RUN_SETS[3].every_third, Some(x) if x == DIGIT_GROUPS as usize));
    assert!(AFTERS.len() == 1);
    assert!(
        AFTERS[0].index == CASE_CHANGES && AFTERS[0].class == UPPER && AFTERS[0].before == LOWER
    );
};

struct BlockMasks {
    lower: u64,
    upper: u64,
    spaces: u64,
    tabs: u64,
    newlines: u64,
    brackets: u64,
    quotes: u64,
    digits: u64,
    repeats: u64,
}

#[inline(always)]
fn classify_lanes<S: Simd, V>(v: V, previous: V, lut_lo: V, lut_hi: V, mask_0f: V) -> BlockMasks
where
    V: SimdInt<S, Element = u8, ByteVector = V>,
    V::Signed: SimdInt<S, Element = i8, ByteVector = V>,
{
    let lower = (v + (128 - b'a'))
        .bitcast::<V::Signed>()
        .simd_lt(-128i8 + 26)
        .to_bitmask();
    let upper = (v + (128 - b'A'))
        .bitcast::<V::Signed>()
        .simd_lt(-128i8 + 26)
        .to_bitmask();

    let spaces = v.simd_eq(b' ').to_bitmask();
    let tabs = v.simd_eq(b'\t').to_bitmask();

    let lo = v & mask_0f;
    let hi = v >> 4;
    let cls = lut_lo.swizzle_dyn_within_blocks(lo) & lut_hi.swizzle_dyn_within_blocks(hi);

    let brackets = (cls + 0x40)
        .bitcast::<V::Signed>()
        .simd_lt(0i8)
        .to_bitmask();
    let quotes = cls.simd_eq(BIT_QUOTE).to_bitmask();
    let newlines = cls.simd_eq(BIT_NEWLINE).to_bitmask();
    let digits = cls.simd_eq(BIT_DIGIT).to_bitmask();
    let repeats = v.simd_eq(previous).to_bitmask();

    BlockMasks {
        lower,
        upper,
        spaces,
        tabs,
        newlines,
        brackets,
        quotes,
        digits,
        repeats,
    }
}

impl FeatureState {
    pub(super) fn append_blocks(&mut self, s: &[u8]) {
        dispatch!(level(), simd => self.scan_native(simd, s));
    }

    #[inline(always)]
    fn scan_native<S: Simd>(&mut self, simd: S, s: &[u8]) {
        // The bit masks below reserve eight extra bits for the previous word.
        if S::u8s::LEN >= 32 {
            self.scan::<S, u8x32<S>>(simd, s);
        } else {
            self.scan::<S, u8x16<S>>(simd, s);
        }
    }

    // Inline the loop into the target-feature function selected by dispatch.
    #[inline(always)]
    fn scan<S: Simd, V>(&mut self, simd: S, s: &[u8])
    where
        V: SimdInt<S, Element = u8, ByteVector = V>,
        V::Signed: SimdInt<S, Element = i8, ByteVector = V>,
    {
        let width = V::LEN;
        let pair_width = width * 2;
        // Consume one scalar so each vector can load its preceding byte.
        let mut i = self.append_scalar(s, s.len().min(1));
        if i == 0 {
            return;
        }
        let lut_lo = V::from_slice(simd, &LUT_LO_32[..width]);
        let lut_hi = V::from_slice(simd, &LUT_HI_32[..width]);
        let mask_0f = V::splat(simd, 0x0f);
        while s.len() - i >= width {
            let mut rem = &s[i - 1..];
            let first_lanes = V::from_slice(simd, &rem[1..1 + width]);
            if !first_lanes.bitcast::<V::Signed>().simd_lt(0i8).any_true() {
                let mut r_word = self.runs[0];
                let mut r_space = self.runs[1];
                let mut r_punct = self.runs[2];
                let mut r_digit = self.runs[3];
                let mut prev_lower = self.prev == i32::from(LOWER);
                let mut lanes0 = first_lanes;
                // Process two SIMD blocks per iteration (64 bytes on AVX2, 32 bytes on 128-bit)
                // to pack masks into full u64 registers and halve popcnt/lzcnt/run updates.
                while rem.len() > pair_width {
                    let lanes1 = V::from_slice(simd, &rem[1 + width..1 + pair_width]);
                    if lanes1.bitcast::<V::Signed>().simd_lt(0i8).any_true() {
                        break;
                    }
                    let prev0 = V::from_slice(simd, &rem[..width]);
                    let prev1 = V::from_slice(simd, &rem[width..pair_width]);
                    let m0 = classify_lanes(lanes0, prev0, lut_lo, lut_hi, mask_0f);
                    let m1 = classify_lanes(lanes1, prev1, lut_lo, lut_hi, mask_0f);
                    let combined = BlockMasks {
                        lower: m0.lower | (m1.lower << width),
                        upper: m0.upper | (m1.upper << width),
                        spaces: m0.spaces | (m1.spaces << width),
                        tabs: m0.tabs | (m1.tabs << width),
                        newlines: m0.newlines | (m1.newlines << width),
                        brackets: m0.brackets | (m1.brackets << width),
                        quotes: m0.quotes | (m1.quotes << width),
                        digits: m0.digits | (m1.digits << width),
                        repeats: m0.repeats | (m1.repeats << width),
                    };
                    self.accumulate_pair(
                        combined,
                        m0.digits,
                        m1.digits,
                        width,
                        &mut r_word,
                        &mut r_space,
                        &mut r_punct,
                        &mut r_digit,
                        &mut prev_lower,
                    );
                    rem = &rem[pair_width..];
                    if rem.len() <= width {
                        break;
                    }
                    lanes0 = V::from_slice(simd, &rem[1..1 + width]);
                    if lanes0.bitcast::<V::Signed>().simd_lt(0i8).any_true() {
                        break;
                    }
                }
                // Consume one remaining full ASCII block if available.
                if rem.len() > width && !lanes0.bitcast::<V::Signed>().simd_lt(0i8).any_true() {
                    let prev0 = V::from_slice(simd, &rem[..width]);
                    let m0 = classify_lanes(lanes0, prev0, lut_lo, lut_hi, mask_0f);
                    self.accumulate_single(
                        m0,
                        width,
                        &mut r_word,
                        &mut r_space,
                        &mut r_punct,
                        &mut r_digit,
                        &mut prev_lower,
                    );
                    rem = &rem[width..];
                }
                self.runs = [r_word, r_space, r_punct, r_digit];
                let last = rem[0];
                self.last = u32::from(last);
                self.prev = i32::from(ASCII_CLASS[(last & 127) as usize]);
                i = s.len() - (rem.len() - 1);
            } else {
                // Keep neighboring mixed blocks in one scalar run. The decoder can
                // consume past the nominal end to finish a multibyte character.
                let mut stop = i + width;
                while let Some(next) = s.get(stop..stop + width) {
                    if next.is_ascii() {
                        break;
                    }
                    stop += width;
                }
                i += self.append_scalar(&s[i..], stop - i);
            }
        }
        // The last partial block, padded with zeros that the lane count masks off.
        let rest = &s[i..];
        if rest.len() >= MIN_PARTIAL && rest.is_ascii() {
            let mut padded = [0u8; 2 * MAX_WIDTH];
            padded[0] = s[i - 1];
            padded[1..=rest.len()].copy_from_slice(rest);
            let lanes = V::from_slice(simd, &padded[1..=width]);
            let previous = V::from_slice(simd, &padded[..width]);
            let mut r_word = self.runs[0];
            let mut r_space = self.runs[1];
            let mut r_punct = self.runs[2];
            let mut r_digit = self.runs[3];
            let mut prev_lower = self.prev == i32::from(LOWER);
            let m = classify_lanes(lanes, previous, lut_lo, lut_hi, mask_0f);
            self.accumulate_single(
                m,
                rest.len(),
                &mut r_word,
                &mut r_space,
                &mut r_punct,
                &mut r_digit,
                &mut prev_lower,
            );
            self.runs = [r_word, r_space, r_punct, r_digit];
            let last = rest[rest.len() - 1];
            self.last = u32::from(last);
            self.prev = i32::from(ASCII_CLASS[(last & 127) as usize]);
        } else {
            self.append_scalar(rest, rest.len());
        }
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn accumulate_pair(
        &mut self,
        m: BlockMasks,
        digits0: u64,
        digits1: u64,
        width: usize,
        r_word: &mut i32,
        r_space: &mut i32,
        r_punct: &mut i32,
        r_digit: &mut i32,
        prev_lower: &mut bool,
    ) {
        let n = width * 2;
        let valid = u64::MAX >> (64 - n);
        let words = m.lower | m.upper;
        let whitespace = m.spaces | m.tabs | m.newlines;
        let punct_run = valid ^ (words | whitespace | m.digits);

        let br_cnt = m.brackets.count_ones() as i32;
        let q_cnt = m.quotes.count_ones() as i32;
        self.counts[LOWER as usize] += m.lower.count_ones() as i32;
        self.counts[UPPER as usize] += m.upper.count_ones() as i32;
        self.counts[SPACES as usize] += m.spaces.count_ones() as i32;
        self.counts[TABS as usize] += m.tabs.count_ones() as i32;
        self.counts[NEWLINES as usize] += m.newlines.count_ones() as i32;
        self.counts[BRACKETS as usize] += br_cnt;
        self.counts[QUOTES as usize] += q_cnt;
        self.counts[PUNCT as usize] += punct_run.count_ones() as i32 - br_cnt - q_cnt;
        self.counts[REPEATS] += m.repeats.count_ones() as i32;

        // Word runs + tail (LOWER | UPPER).
        let carry_word = *r_word;
        self.counts[WORD_RUNS] += bits::starts(words, carry_word != 0).count_ones() as i32;
        self.counts[WORD_TAIL] += bits::past_seventh_count(words, carry_word.min(7) as u32) as i32;
        let end_word = bits::ending(words, n) as i32;
        *r_word = if words == valid {
            carry_word + end_word
        } else {
            end_word
        };

        // Space runs (SPACES | TABS | NEWLINES).
        let carry_space = *r_space;
        self.counts[SPACE_RUNS] += bits::starts(whitespace, carry_space != 0).count_ones() as i32;
        let end_space = bits::ending(whitespace, n) as i32;
        *r_space = if whitespace == valid {
            carry_space + end_space
        } else {
            end_space
        };

        // Punct runs (BRACKETS | QUOTES | PUNCT).
        let carry_punct = *r_punct;
        self.counts[PUNCT_RUNS] += bits::starts(punct_run, carry_punct != 0).count_ones() as i32;
        let end_punct = bits::ending(punct_run, n) as i32;
        *r_punct = if punct_run == valid {
            carry_punct + end_punct
        } else {
            end_punct
        };

        // Digit groups (DIGIT_GROUPS).
        if m.digits != 0 {
            let half_valid = u64::MAX >> (64 - width);
            let mut carry_digit = *r_digit;
            if digits0 != 0 {
                self.counts[DIGIT_GROUPS as usize] +=
                    bits::every_third(digits0, (carry_digit as u32) % 3).count_ones() as i32;
                let end_d0 = bits::ending(digits0, width) as i32;
                carry_digit = if digits0 == half_valid {
                    carry_digit + end_d0
                } else {
                    end_d0
                };
            } else {
                carry_digit = 0;
            }
            if digits1 != 0 {
                self.counts[DIGIT_GROUPS as usize] +=
                    bits::every_third(digits1, (carry_digit as u32) % 3).count_ones() as i32;
                let end_d1 = bits::ending(digits1, width) as i32;
                *r_digit = if digits1 == half_valid {
                    carry_digit + end_d1
                } else {
                    end_d1
                };
            } else {
                *r_digit = 0;
            }
        } else {
            *r_digit = 0;
        }

        // Case changes (UPPER after LOWER).
        self.counts[CASE_CHANGES] += bits::after(m.upper, m.lower, *prev_lower).count_ones() as i32;
        *prev_lower = (m.lower >> (n - 1)) & 1 != 0;
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn accumulate_single(
        &mut self,
        m: BlockMasks,
        n: usize,
        r_word: &mut i32,
        r_space: &mut i32,
        r_punct: &mut i32,
        r_digit: &mut i32,
        prev_lower: &mut bool,
    ) {
        let valid = u64::MAX >> (64 - n);
        let lower = m.lower & valid;
        let upper = m.upper & valid;
        let spaces = m.spaces & valid;
        let tabs = m.tabs & valid;
        let newlines = m.newlines & valid;
        let brackets = m.brackets & valid;
        let quotes = m.quotes & valid;
        let digits = m.digits & valid;
        let repeats = m.repeats & valid;

        let words = lower | upper;
        let whitespace = spaces | tabs | newlines;
        let punct_run = valid ^ (words | whitespace | digits);

        let br_cnt = brackets.count_ones() as i32;
        let q_cnt = quotes.count_ones() as i32;
        self.counts[LOWER as usize] += lower.count_ones() as i32;
        self.counts[UPPER as usize] += upper.count_ones() as i32;
        self.counts[SPACES as usize] += spaces.count_ones() as i32;
        self.counts[TABS as usize] += tabs.count_ones() as i32;
        self.counts[NEWLINES as usize] += newlines.count_ones() as i32;
        self.counts[BRACKETS as usize] += br_cnt;
        self.counts[QUOTES as usize] += q_cnt;
        self.counts[PUNCT as usize] += punct_run.count_ones() as i32 - br_cnt - q_cnt;
        self.counts[REPEATS] += repeats.count_ones() as i32;

        let carry_word = *r_word;
        self.counts[WORD_RUNS] += bits::starts(words, carry_word != 0).count_ones() as i32;
        self.counts[WORD_TAIL] += bits::past_seventh_count(words, carry_word.min(7) as u32) as i32;
        let end_word = bits::ending(words, n) as i32;
        *r_word = if words == valid {
            carry_word + end_word
        } else {
            end_word
        };

        let carry_space = *r_space;
        self.counts[SPACE_RUNS] += bits::starts(whitespace, carry_space != 0).count_ones() as i32;
        let end_space = bits::ending(whitespace, n) as i32;
        *r_space = if whitespace == valid {
            carry_space + end_space
        } else {
            end_space
        };

        let carry_punct = *r_punct;
        self.counts[PUNCT_RUNS] += bits::starts(punct_run, carry_punct != 0).count_ones() as i32;
        let end_punct = bits::ending(punct_run, n) as i32;
        *r_punct = if punct_run == valid {
            carry_punct + end_punct
        } else {
            end_punct
        };

        if digits != 0 {
            let carry_digit = *r_digit;
            self.counts[DIGIT_GROUPS as usize] +=
                bits::every_third(digits, (carry_digit as u32) % 3).count_ones() as i32;
            let end_digit = bits::ending(digits, n) as i32;
            *r_digit = if digits == valid {
                carry_digit + end_digit
            } else {
                end_digit
            };
        } else {
            *r_digit = 0;
        }

        self.counts[CASE_CHANGES] += bits::after(upper, lower, *prev_lower).count_ones() as i32;
        *prev_lower = (lower >> (n - 1)) & 1 != 0;
    }
}

/// The widest block, in bytes.
const MAX_WIDTH: usize = 32;
/// A shorter ASCII tail is cheaper to scan byte by byte.
const MIN_PARTIAL: usize = 8;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_widths_match_scalar() {
        let level = level();
        super::super::tests::exercise_appends(
            |state, bytes| dispatch!(level, simd => state.scan::<_, u8x16<_>>(simd, bytes)),
        );
        super::super::tests::exercise_appends(
            |state, bytes| dispatch!(level, simd => state.scan::<_, u8x32<_>>(simd, bytes)),
        );
    }
}
