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
    let mut cp = 0x0080u32;
    while cp <= 0x027F {
        assert!(feature_class_2byte(cp) == LATIN_OTHER);
        cp += 1;
    }
};

#[derive(Clone, Copy)]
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

impl BlockMasks {
    #[inline(always)]
    fn merge(self, hi: Self, shift: usize) -> Self {
        Self {
            lower: self.lower | (hi.lower << shift),
            upper: self.upper | (hi.upper << shift),
            spaces: self.spaces | (hi.spaces << shift),
            tabs: self.tabs | (hi.tabs << shift),
            newlines: self.newlines | (hi.newlines << shift),
            brackets: self.brackets | (hi.brackets << shift),
            quotes: self.quotes | (hi.quotes << shift),
            digits: self.digits | (hi.digits << shift),
            repeats: self.repeats | (hi.repeats << shift),
        }
    }

    #[inline(always)]
    fn mask(self, valid: u64) -> Self {
        Self {
            lower: self.lower & valid,
            upper: self.upper & valid,
            spaces: self.spaces & valid,
            tabs: self.tabs & valid,
            newlines: self.newlines & valid,
            brackets: self.brackets & valid,
            quotes: self.quotes & valid,
            digits: self.digits & valid,
            repeats: self.repeats & valid,
        }
    }
}

/// Cross-block run state carried in registers across consecutive ASCII SIMD blocks.
#[derive(Clone, Copy)]
struct ScanCarry {
    word: i32,
    space: i32,
    punct: i32,
    digit: i32,
    prev_lower: bool,
}

impl ScanCarry {
    #[inline(always)]
    fn from_state(state: &FeatureState) -> Self {
        Self {
            word: state.runs[0],
            space: state.runs[1],
            punct: state.runs[2],
            digit: state.runs[3],
            prev_lower: state.prev == i32::from(LOWER),
        }
    }

    #[inline(always)]
    fn write_back(self, state: &mut FeatureState, last: u8) {
        state.runs = [self.word, self.space, self.punct, self.digit];
        state.last = u32::from(last);
        state.prev = i32::from(ASCII_CLASS[(last & 127) as usize]);
    }
}

#[inline(always)]
fn has_non_ascii<S: Simd, V>(v: V) -> bool
where
    V: SimdInt<S, Element = u8, ByteVector = V>,
    V::Signed: SimdInt<S, Element = i8, ByteVector = V>,
{
    v.bitcast::<V::Signed>().simd_lt(0i8).any_true()
}

/// Checks if the first `n` bytes (`V::LEN` or `V::LEN - 1` when a lead byte straddles the block
/// boundary) consist solely of ASCII and valid 2-byte `LATIN_OTHER` (`0xC2..=0xC9`, `0x80..=0xBF`)
/// sequences.
#[inline(always)]
fn classify_latin1_utf8<S: Simd, V>(v: V) -> Option<(usize, u64, u64)>
where
    V: SimdInt<S, Element = u8, ByteVector = V>,
    V::Signed: SimdInt<S, Element = i8, ByteVector = V>,
{
    let width = V::LEN;
    let non_ascii = v.bitcast::<V::Signed>().simd_lt(0i8).to_bitmask();
    let lead_raw = (v + 128u8.wrapping_sub(0xC2))
        .bitcast::<V::Signed>()
        .simd_lt(-128i8 + 8)
        .to_bitmask();
    let cont = v.bitcast::<V::Signed>().simd_lt(-64i8).to_bitmask();

    let last_bit = 1u64 << (width - 1);
    let (n, lead, non_ascii) = if lead_raw & last_bit != 0 {
        let valid = last_bit - 1;
        (width - 1, lead_raw & valid, non_ascii & valid)
    } else {
        (width, lead_raw, non_ascii)
    };

    if (lead << 1) == cont && (lead | cont) == non_ascii {
        Some((n, lead, cont))
    } else {
        None
    }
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

#[inline(always)]
fn accumulate_run(members: u64, valid: u64, n: usize, run: &mut i32) -> i32 {
    let carry = *run;
    let starts = bits::starts(members, carry != 0).count_ones() as i32;
    let end = bits::ending(members, n) as i32;
    *run = if members == valid { carry + end } else { end };
    starts
}

#[inline(always)]
fn accumulate_digit_chunk(digits: u64, width: usize, run: &mut i32) -> i32 {
    if digits == 0 {
        *run = 0;
        return 0;
    }
    let carry = *run;
    let valid = u64::MAX >> (64 - width);
    let groups = bits::every_third(digits, (carry as u32) % 3).count_ones() as i32;
    let end = bits::ending(digits, width) as i32;
    *run = if digits == valid { carry + end } else { end };
    groups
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
            if !has_non_ascii(first_lanes) {
                let mut carry = ScanCarry::from_state(self);
                let mut lanes0 = first_lanes;

                'ascii: {
                    // On 128-bit targets (wasm32, NEON), pack four 16-byte blocks into one 64-bit
                    // mask set to amortize popcnt/lzcnt/run updates across 64 bytes per iteration.
                    if width == 16 {
                        while rem.len() > 64 {
                            let lanes1 = V::from_slice(simd, &rem[17..33]);
                            let lanes2 = V::from_slice(simd, &rem[33..49]);
                            let lanes3 = V::from_slice(simd, &rem[49..65]);
                            if has_non_ascii(lanes1 | lanes2 | lanes3) {
                                break;
                            }
                            let m0 = classify_lanes(
                                lanes0,
                                V::from_slice(simd, &rem[0..16]),
                                lut_lo,
                                lut_hi,
                                mask_0f,
                            );
                            let m1 = classify_lanes(
                                lanes1,
                                V::from_slice(simd, &rem[16..32]),
                                lut_lo,
                                lut_hi,
                                mask_0f,
                            );
                            let m2 = classify_lanes(
                                lanes2,
                                V::from_slice(simd, &rem[32..48]),
                                lut_lo,
                                lut_hi,
                                mask_0f,
                            );
                            let m3 = classify_lanes(
                                lanes3,
                                V::from_slice(simd, &rem[48..64]),
                                lut_lo,
                                lut_hi,
                                mask_0f,
                            );
                            let combined = m0.merge(m1, 16).merge(m2.merge(m3, 16), 32);
                            self.accumulate_masks(combined, 64, &mut carry);
                            rem = &rem[64..];
                            if rem.len() <= 16 {
                                break 'ascii;
                            }
                            lanes0 = V::from_slice(simd, &rem[1..17]);
                            if has_non_ascii(lanes0) {
                                break 'ascii;
                            }
                        }
                    }

                    // Process two SIMD blocks per iteration (64 bytes on AVX2, 32-byte tail on 128-bit).
                    while rem.len() > pair_width {
                        let lanes1 = V::from_slice(simd, &rem[1 + width..1 + pair_width]);
                        if has_non_ascii(lanes1) {
                            break;
                        }
                        let prev0 = V::from_slice(simd, &rem[..width]);
                        let prev1 = V::from_slice(simd, &rem[width..pair_width]);
                        let m0 = classify_lanes(lanes0, prev0, lut_lo, lut_hi, mask_0f);
                        let m1 = classify_lanes(lanes1, prev1, lut_lo, lut_hi, mask_0f);
                        self.accumulate_masks(m0.merge(m1, width), pair_width, &mut carry);
                        rem = &rem[pair_width..];
                        if rem.len() <= width {
                            break 'ascii;
                        }
                        lanes0 = V::from_slice(simd, &rem[1..1 + width]);
                        if has_non_ascii(lanes0) {
                            break 'ascii;
                        }
                    }

                    // Consume one remaining full ASCII block if available.
                    if rem.len() > width {
                        let prev0 = V::from_slice(simd, &rem[..width]);
                        let m0 = classify_lanes(lanes0, prev0, lut_lo, lut_hi, mask_0f);
                        self.accumulate_masks(m0, width, &mut carry);
                        rem = &rem[width..];
                    }
                }

                carry.write_back(self, rem[0]);
                i = s.len() - (rem.len() - 1);
            } else {
                let consumed = self.scan_latin1::<S, V>(simd, rem);
                if consumed > 0 {
                    i += consumed;
                } else {
                    // Keep neighboring mixed blocks in one scalar run. The decoder can
                    // consume past the nominal end to finish a multibyte character.
                    let mut stop = i + width;
                    while let Some(next) = s.get(stop..stop + width) {
                        if !has_non_ascii(V::from_slice(simd, next)) {
                            break;
                        }
                        stop += width;
                    }
                    i += self.append_scalar(&s[i..], stop - i);
                }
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
            let mut carry = ScanCarry::from_state(self);
            let valid = u64::MAX >> (64 - rest.len());
            let m = classify_lanes(lanes, previous, lut_lo, lut_hi, mask_0f).mask(valid);
            self.accumulate_masks(m, rest.len(), &mut carry);
            carry.write_back(self, rest[rest.len() - 1]);
        } else {
            self.append_scalar(rest, rest.len());
        }
    }

    #[inline(always)]
    fn accumulate_masks(&mut self, m: BlockMasks, n: usize, carry: &mut ScanCarry) {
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
        let carry_word = carry.word;
        self.counts[WORD_RUNS] += accumulate_run(words, valid, n, &mut carry.word);
        self.counts[WORD_TAIL] += bits::past_seventh_count(words, carry_word.min(7) as u32) as i32;

        // Space runs (SPACES | TABS | NEWLINES).
        self.counts[SPACE_RUNS] += accumulate_run(whitespace, valid, n, &mut carry.space);

        // Punct runs (BRACKETS | QUOTES | PUNCT).
        self.counts[PUNCT_RUNS] += accumulate_run(punct_run, valid, n, &mut carry.punct);

        // Digit groups (DIGIT_GROUPS). `every_third` supports up to 46 bits, so split 64-bit
        // masks into two 32-bit halves.
        if m.digits != 0 {
            if n > 32 {
                let lo = m.digits & 0xffff_ffff;
                let hi = m.digits >> 32;
                self.counts[DIGIT_GROUPS as usize] +=
                    accumulate_digit_chunk(lo, 32, &mut carry.digit);
                self.counts[DIGIT_GROUPS as usize] +=
                    accumulate_digit_chunk(hi, n - 32, &mut carry.digit);
            } else {
                self.counts[DIGIT_GROUPS as usize] +=
                    accumulate_digit_chunk(m.digits, n, &mut carry.digit);
            }
        } else {
            carry.digit = 0;
        }

        // Case changes (UPPER after LOWER).
        self.counts[CASE_CHANGES] +=
            bits::after(m.upper, m.lower, carry.prev_lower).count_ones() as i32;
        carry.prev_lower = (m.lower >> (n - 1)) & 1 != 0;
    }

    /// Scans a contiguous run of blocks containing only ASCII and valid 2-byte `LATIN_OTHER`
    /// (`0xC2..=0xC9`, `0x80..=0xBF`) sequences. Kept out of line so the pure-ASCII loop keeps its
    /// exact register allocation and stack frame on both x86_64 and wasm32.
    #[inline(never)]
    fn scan_latin1<S: Simd, V>(&mut self, simd: S, mut rem: &[u8]) -> usize
    where
        V: SimdInt<S, Element = u8, ByteVector = V>,
        V::Signed: SimdInt<S, Element = i8, ByteVector = V>,
    {
        simd.vectorize(
            #[inline(always)]
            || {
                let width = V::LEN;
                let start_len = rem.len();
                let mut lanes = V::from_slice(simd, &rem[1..1 + width]);
                let Some((mut n, mut lead, mut cont)) = classify_latin1_utf8(lanes) else {
                    return 0;
                };

                let lut_lo = V::from_slice(simd, &LUT_LO_32[..width]);
                let lut_hi = V::from_slice(simd, &LUT_HI_32[..width]);
                let mask_0f = V::splat(simd, 0x0f);
                let mut carry = ScanCarry::from_state(self);
                let mut last_cp = self.last;

                loop {
                    let prev = V::from_slice(simd, &rem[..width]);
                    let mut m = classify_lanes(lanes, prev, lut_lo, lut_hi, mask_0f);
                    if n != width {
                        m = m.mask(u64::MAX >> (64 - n));
                    }
                    self.accumulate_latin1_masks(m, n, lead, cont, rem, &mut carry, &mut last_cp);
                    rem = &rem[n..];
                    if rem.len() <= width {
                        break;
                    }
                    lanes = V::from_slice(simd, &rem[1..1 + width]);
                    if !has_non_ascii(lanes) {
                        // Hand off multi-block ASCII runs to the 64-byte pure-ASCII loop,
                        // while absorbing isolated single ASCII blocks inside Latin-1 prose.
                        if rem.len() > width * 2
                            && !has_non_ascii(V::from_slice(simd, &rem[1 + width..1 + width * 2]))
                        {
                            break;
                        }
                        (n, lead, cont) = (width, 0, 0);
                        continue;
                    }
                    let Some(next) = classify_latin1_utf8(lanes) else {
                        break;
                    };
                    (n, lead, cont) = next;
                }

                self.runs = [carry.word, carry.space, carry.punct, carry.digit];
                self.last = last_cp;
                self.prev = if last_cp < 0x80 {
                    i32::from(ASCII_CLASS[last_cp as usize])
                } else {
                    i32::from(LATIN_OTHER)
                };
                start_len - rem.len()
            },
        )
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn accumulate_latin1_masks(
        &mut self,
        m: BlockMasks,
        n: usize,
        lead: u64,
        cont: u64,
        rem: &[u8],
        carry: &mut ScanCarry,
        last_cp: &mut u32,
    ) {
        let valid = u64::MAX >> (64 - n);
        let words_raw = m.lower | m.upper | lead | cont;
        let whitespace = m.spaces | m.tabs | m.newlines;
        let punct_run = valid ^ (words_raw | whitespace | m.digits);

        let br_cnt = m.brackets.count_ones() as i32;
        let q_cnt = m.quotes.count_ones() as i32;
        let latin_cnt = lead.count_ones() as i32;
        self.counts[LOWER as usize] += m.lower.count_ones() as i32;
        self.counts[UPPER as usize] += m.upper.count_ones() as i32;
        self.counts[LATIN_OTHER as usize] += latin_cnt;
        self.counts[SPACES as usize] += m.spaces.count_ones() as i32;
        self.counts[TABS as usize] += m.tabs.count_ones() as i32;
        self.counts[NEWLINES as usize] += m.newlines.count_ones() as i32;
        self.counts[BRACKETS as usize] += br_cnt;
        self.counts[QUOTES as usize] += q_cnt;
        self.counts[PUNCT as usize] += punct_run.count_ones() as i32 - br_cnt - q_cnt;

        let mut repeats = (m.repeats & !lead).count_ones() as i32;
        if lead & 1 != 0 {
            let cp0 = (u32::from(rem[1] - 0xC0) << 6) | u32::from(rem[2] ^ 0x80);
            repeats += (cp0 == *last_cp) as i32;
        }
        let mut adj = lead & (lead << 2);
        while adj != 0 {
            let k = adj.trailing_zeros() as usize;
            adj &= adj - 1;
            repeats += (rem[k - 1] == rem[k + 1] && rem[k] == rem[k + 2]) as i32;
        }
        self.counts[REPEATS] += repeats;

        // Word runs + tail (LOWER | UPPER | LATIN_OTHER).
        let carry_word = carry.word;
        self.counts[WORD_RUNS] += bits::starts(words_raw, carry_word != 0).count_ones() as i32;
        let mut w = words_raw;
        let mut c = cont;
        while c != 0 {
            let b = c & c.wrapping_neg();
            let lo = b - 1;
            w = (w & lo) | ((w >> 1) & !lo);
            c = (c ^ b) >> 1;
        }
        let n_chars = n - latin_cnt as usize;
        let valid_chars = u64::MAX >> (64 - n_chars);
        let end = bits::ending(w, n_chars) as i32;
        carry.word = if w == valid_chars {
            carry_word + end
        } else {
            end
        };
        self.counts[WORD_TAIL] += bits::past_seventh_count(w, carry_word.min(7) as u32) as i32;

        // Space runs (SPACES | TABS | NEWLINES).
        self.counts[SPACE_RUNS] += accumulate_run(whitespace, valid, n, &mut carry.space);

        // Punct runs (BRACKETS | QUOTES | PUNCT).
        self.counts[PUNCT_RUNS] += accumulate_run(punct_run, valid, n, &mut carry.punct);

        // Digit groups (DIGIT_GROUPS).
        if m.digits != 0 {
            self.counts[DIGIT_GROUPS as usize] +=
                accumulate_digit_chunk(m.digits, n, &mut carry.digit);
        } else {
            carry.digit = 0;
        }

        // Case changes (UPPER after LOWER).
        self.counts[CASE_CHANGES] +=
            bits::after(m.upper, m.lower, carry.prev_lower).count_ones() as i32;
        carry.prev_lower = (m.lower >> (n - 1)) & 1 != 0;

        *last_cp = if (cont >> (n - 1)) & 1 != 0 {
            (u32::from(rem[n - 1] - 0xC0) << 6) | u32::from(rem[n] ^ 0x80)
        } else {
            u32::from(rem[n])
        };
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

    #[test]
    fn latin1_edge_cases_match_scalar() {
        let level = level();
        let cases: &[&[u8]] = &[
            // Dense Latin-1 prose spanning multiple 16/32-byte blocks.
            "Le café déjà vu coûte 12345 francs, señor! Über naïve résumé avec unités et dates.\n"
                .repeat(4)
                .leak()
                .as_bytes(),
            // Repeated 2-byte characters, including across block boundaries (15, 16, 31, 32).
            "éééééééééééééééééééééééééééééééééééééééé".as_bytes(),
            "aaaaaaaaaaaaaaaééaaaaaaaaaaaaaaéébbbbbbbbbbbbbbéé".as_bytes(),
            // Long words mixing ASCII and Latin-1 (word_tail + carry across blocks).
            "développementrésuménaïvecoûteunités1234567890caféAéB".as_bytes(),
            // Straddling lead byte at byte 16 and byte 32, plus U+027F (0xC9 0xBF) boundary.
            "0123456789abcdefé0123456789abcdeé0123456789abcdef\u{027F}\u{0280}\u{02B0}end"
                .as_bytes(),
            // Invalid UTF-8 bytes adjacent to valid 2-byte Latin-1 sequences.
            &[
                b'a', 0xE9, 0xC3, 0xA9, b' ', 0xC3, b'x', 0x80, 0xC3, 0xA9, 0xC3, 0xA9, b' ', b'b',
                b'c', b'd', b'e', b'f', b'g', b'h', b'i', b'j', b'k', b'l', b'm', b'n', b'o', b'p',
                b'q', b'r', b's', b't', b'u', 0xC3, 0xA9, 0xC2, 0x80, 0xC9, 0xBF,
            ],
            // Block starting with a valid 2-byte char immediately after an invalid copy of its lead byte.
            &[
                0xC3, 0xC3, 0xA9, b'a', b'b', b'c', b'd', b'e', b'f', b'g', b'h', b'i', b'j', b'k',
                b'l', b'm', b'n', b'o', b'p', b'q', b'r', b's', b't', b'u', b'v', b'w', b'x', b'y',
                b'z', b'0', b'1', b'2', b'3', b'4', b'5', b'6', 0xC3, 0xA9,
            ],
        ];
        for &bytes in cases {
            let mut scalar = FeatureState::default();
            scalar.append_scalar(bytes, bytes.len());
            for width_16 in [true, false] {
                let mut simd_state = FeatureState::default();
                if width_16 {
                    dispatch!(level, simd => simd_state.scan::<_, u8x16<_>>(simd, bytes));
                } else {
                    dispatch!(level, simd => simd_state.scan::<_, u8x32<_>>(simd, bytes));
                }
                assert_eq!(
                    simd_state.values(),
                    scalar.values(),
                    "mismatch for width_16={width_16}, len={}",
                    bytes.len()
                );
            }
        }
    }
}
