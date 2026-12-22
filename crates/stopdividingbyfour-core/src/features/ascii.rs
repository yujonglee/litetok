use super::class::*;
use super::state::{is_space, FeatureState};
use fearless_simd::{dispatch, prelude::*, u8x16, u8x32, Level};
use stopdividingbyfour_text::{runs, script, Script};

/// The SIMD level to scan with. Without `std`, only wasm32 can ask for it, which it knows when
/// compiled; other targets use what they were compiled for.
fn level() -> Level {
    #[cfg(any(feature = "std", target_arch = "wasm32"))]
    return Level::new();
    #[cfg(not(any(feature = "std", target_arch = "wasm32")))]
    Level::baseline()
}

// The two-byte sequences `classify_latin1_utf8` accepts are all accented letters.
const _: () = {
    let mut cp = 0x0080u32;
    while cp <= 0x027F {
        assert!(matches!(script(cp), Script::Latin));
        cp += 1;
    }
};

/// One bit per byte. Bytes in no mask are punctuation, or part of an accented letter.
#[derive(Clone, Copy)]
struct BlockMasks {
    lower: u64,
    upper: u64,
    spaces: u64,
    newlines: u64,
    digits: u64,
}

impl BlockMasks {
    #[inline(always)]
    fn merge(self, hi: Self, shift: usize) -> Self {
        Self {
            lower: self.lower | (hi.lower << shift),
            upper: self.upper | (hi.upper << shift),
            spaces: self.spaces | (hi.spaces << shift),
            newlines: self.newlines | (hi.newlines << shift),
            digits: self.digits | (hi.digits << shift),
        }
    }

    #[inline(always)]
    fn mask(self, valid: u64) -> Self {
        Self {
            lower: self.lower & valid,
            upper: self.upper & valid,
            spaces: self.spaces & valid,
            newlines: self.newlines & valid,
            digits: self.digits & valid,
        }
    }
}

/// What the characters before a block leave open, kept in registers across blocks.
#[derive(Clone, Copy)]
struct ScanCarry {
    lower: bool,
    space: bool,
    punct: bool,
    digit: i32,
}

impl ScanCarry {
    #[inline(always)]
    fn from_state(state: &FeatureState) -> Self {
        Self {
            lower: state.prev == i32::from(LOWER),
            space: is_space(state.prev),
            punct: state.prev == i32::from(PUNCT),
            digit: state.digits,
        }
    }

    /// `last` is the last byte scanned, which ends an accented letter unless it is ASCII.
    #[inline(always)]
    fn write_back(self, state: &mut FeatureState, last: u8) {
        state.digits = self.digit;
        state.prev = i32::from(if last < 0x80 {
            ASCII_CLASS[last as usize]
        } else {
            LATIN_OTHER
        });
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
fn classify_lanes<S: Simd, V>(v: V) -> BlockMasks
where
    V: SimdInt<S, Element = u8, ByteVector = V>,
    V::Signed: SimdInt<S, Element = i8, ByteVector = V>,
{
    // Shifting a range to start at -128 leaves one signed comparison.
    let range = |first: u8, len: i8| {
        (v + 128u8.wrapping_sub(first))
            .bitcast::<V::Signed>()
            .simd_lt(-128i8 + len)
            .to_bitmask()
    };
    BlockMasks {
        lower: range(b'a', 26),
        upper: range(b'A', 26),
        spaces: (v.simd_eq(b' ') | v.simd_eq(b'\t')).to_bitmask(),
        newlines: (v.simd_eq(b'\n') | v.simd_eq(b'\r')).to_bitmask(),
        digits: range(b'0', 10),
    }
}

#[inline(always)]
fn accumulate_digit_chunk(digits: u64, width: usize, run: &mut i32) -> i32 {
    if digits == 0 {
        *run = 0;
        return 0;
    }
    let carry = *run;
    let valid = u64::MAX >> (64 - width);
    let groups = runs::every_third(digits, (carry as u32) % 3).count_ones() as i32;
    let end = runs::ending(digits, width) as i32;
    *run = if digits == valid { carry + end } else { end };
    groups
}

impl FeatureState {
    pub(super) fn append_blocks(&mut self, s: &[u8]) {
        dispatch!(level(), simd => self.scan_native(simd, s));
    }

    #[inline(always)]
    fn scan_native<S: Simd>(&mut self, simd: S, s: &[u8]) {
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
        self.counts[BIAS as usize] |= !s.is_empty() as i32;
        let load = |at: usize| V::from_slice(simd, &s[at..at + width]);
        let mut i = 0;
        while s.len() - i >= width {
            if !has_non_ascii(load(i)) {
                let mut carry = ScanCarry::from_state(self);
                // Fill one 64-bit mask per iteration to spread the cost of the bit counts.
                while s.len() - i >= 64 {
                    let block = &s[i..i + 64];
                    let lanes = |k: usize| V::from_slice(simd, &block[k * width..(k + 1) * width]);
                    let masks = if width == 32 {
                        let (a, b) = (lanes(0), lanes(1));
                        if has_non_ascii(a | b) {
                            break;
                        }
                        classify_lanes(a).merge(classify_lanes(b), 32)
                    } else {
                        let (a, b, c, d) = (lanes(0), lanes(1), lanes(2), lanes(3));
                        if has_non_ascii(a | b | c | d) {
                            break;
                        }
                        let lo = classify_lanes(a).merge(classify_lanes(b), 16);
                        lo.merge(classify_lanes(c).merge(classify_lanes(d), 16), 32)
                    };
                    self.accumulate_masks(masks, 64, 0, 0, &mut carry);
                    i += 64;
                }
                while s.len() - i >= width {
                    let lanes = load(i);
                    if has_non_ascii(lanes) {
                        break;
                    }
                    self.accumulate_masks(classify_lanes(lanes), width, 0, 0, &mut carry);
                    i += width;
                    if s.len() - i >= 64 {
                        break;
                    }
                }
                carry.write_back(self, s[i - 1]);
            } else {
                let consumed = self.scan_latin1::<S, V>(simd, &s[i..]);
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
            let mut padded = [0u8; MAX_WIDTH];
            padded[..rest.len()].copy_from_slice(rest);
            let mut carry = ScanCarry::from_state(self);
            let masks = classify_lanes(V::from_slice(simd, &padded[..width]))
                .mask(u64::MAX >> (64 - rest.len()));
            self.accumulate_masks(masks, rest.len(), 0, 0, &mut carry);
            carry.write_back(self, rest[rest.len() - 1]);
        } else {
            self.append_scalar(rest, rest.len());
        }
    }

    /// Adds the first `n` bytes of a block. `lead` and `cont` mark its accented letters.
    #[inline(always)]
    fn accumulate_masks(
        &mut self,
        m: BlockMasks,
        n: usize,
        lead: u64,
        cont: u64,
        carry: &mut ScanCarry,
    ) {
        let valid = u64::MAX >> (64 - n);
        let ends = |members: u64| (members >> (n - 1)) & 1 != 0;
        let space = m.spaces | m.newlines;
        let punct = valid ^ (m.lower | m.upper | lead | cont | space | m.digits);

        self.counts[LOWER as usize] += m.lower.count_ones() as i32;
        self.counts[LATIN_OTHER as usize] += lead.count_ones() as i32;
        self.counts[NEWLINES as usize] += m.newlines.count_ones() as i32;
        self.counts[SPACE_RUNS] += runs::starts(space, carry.space).count_ones() as i32;
        self.counts[PUNCT_RUNS] += runs::starts(punct, carry.punct).count_ones() as i32;
        self.counts[CASE_CHANGES] += runs::after(m.upper, m.lower, carry.lower).count_ones() as i32;

        // `every_third` supports up to 46 bits, so split 64-bit masks into two halves.
        if m.digits == 0 {
            carry.digit = 0;
        } else if n > 32 {
            self.counts[DIGIT_GROUPS as usize] +=
                accumulate_digit_chunk(m.digits & 0xffff_ffff, 32, &mut carry.digit)
                    + accumulate_digit_chunk(m.digits >> 32, n - 32, &mut carry.digit);
        } else {
            self.counts[DIGIT_GROUPS as usize] +=
                accumulate_digit_chunk(m.digits, n, &mut carry.digit);
        }

        carry.lower = ends(m.lower);
        carry.space = ends(space);
        carry.punct = ends(punct);
    }

    /// Scans blocks containing only ASCII and the two-byte accented letters that
    /// [`classify_latin1_utf8`] accepts. Returns how many bytes it consumed. Kept out of line so
    /// the pure-ASCII loop keeps its registers.
    #[inline(never)]
    fn scan_latin1<S: Simd, V>(&mut self, simd: S, s: &[u8]) -> usize
    where
        V: SimdInt<S, Element = u8, ByteVector = V>,
        V::Signed: SimdInt<S, Element = i8, ByteVector = V>,
    {
        simd.vectorize(
            #[inline(always)]
            || {
                let width = V::LEN;
                let mut carry = ScanCarry::from_state(self);
                let mut i = 0;
                while s.len() - i >= width {
                    let lanes = V::from_slice(simd, &s[i..i + width]);
                    // Leave runs of ASCII blocks to the caller, but absorb single ones.
                    if !has_non_ascii(lanes)
                        && s.get(i + width..i + 2 * width)
                            .is_some_and(|next| !has_non_ascii(V::from_slice(simd, next)))
                    {
                        break;
                    }
                    let Some((n, lead, cont)) = classify_latin1_utf8(lanes) else {
                        break;
                    };
                    let masks = classify_lanes(lanes).mask(u64::MAX >> (64 - n));
                    self.accumulate_masks(masks, n, lead, cont, &mut carry);
                    i += n;
                }
                if i > 0 {
                    carry.write_back(self, s[i - 1]);
                }
                i
            },
        )
    }
}

/// The widest block, in bytes.
const MAX_WIDTH: usize = 32;
/// A shorter ASCII tail is cheaper to scan byte by byte.
const MIN_PARTIAL: usize = 8;

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::u8x16(true)]
    #[case::u8x32(false)]
    fn width_matches_scalar(#[case] width_16: bool) {
        let level = level();
        if width_16 {
            super::super::tests::exercise_appends(
                |state, bytes| dispatch!(level, simd => state.scan::<_, u8x16<_>>(simd, bytes)),
            );
        } else {
            super::super::tests::exercise_appends(
                |state, bytes| dispatch!(level, simd => state.scan::<_, u8x32<_>>(simd, bytes)),
            );
        }
    }

    #[rstest]
    #[case::dense_latin1(
        "Le café déjà vu coûte 12345 francs, señor! Über naïve résumé avec unités et dates.\n"
            .repeat(4)
            .into_bytes()
    )]
    #[case::repeated_2byte("éééééééééééééééééééééééééééééééééééééééé".as_bytes().to_vec())]
    #[case::block_boundary_2byte(
        "aaaaaaaaaaaaaaaééaaaaaaaaaaaaaaéébbbbbbbbbbbbbbéé"
            .as_bytes()
            .to_vec()
    )]
    #[case::long_mixed_word(
        "développementrésuménaïvecoûteunités1234567890caféAéB"
            .as_bytes()
            .to_vec()
    )]
    #[case::straddling_lead_and_boundary(
        "0123456789abcdefé0123456789abcdeé0123456789abcdef\u{027F}\u{0280}\u{02B0}end"
            .as_bytes()
            .to_vec()
    )]
    #[case::invalid_adjacent_to_latin1(vec![
        b'a', 0xE9, 0xC3, 0xA9, b' ', 0xC3, b'x', 0x80, 0xC3, 0xA9, 0xC3, 0xA9, b' ', b'b',
        b'c', b'd', b'e', b'f', b'g', b'h', b'i', b'j', b'k', b'l', b'm', b'n', b'o', b'p',
        b'q', b'r', b's', b't', b'u', 0xC3, 0xA9, 0xC2, 0x80, 0xC9, 0xBF,
    ])]
    #[case::valid_after_invalid_lead(vec![
        0xC3, 0xC3, 0xA9, b'a', b'b', b'c', b'd', b'e', b'f', b'g', b'h', b'i', b'j', b'k',
        b'l', b'm', b'n', b'o', b'p', b'q', b'r', b's', b't', b'u', b'v', b'w', b'x', b'y',
        b'z', b'0', b'1', b'2', b'3', b'4', b'5', b'6', 0xC3, 0xA9,
    ])]
    fn latin1_edge_cases_match_scalar(
        #[case] bytes: Vec<u8>,
        #[values(true, false)] width_16: bool,
    ) {
        let level = level();
        let mut scalar = FeatureState::default();
        scalar.append_scalar(&bytes, bytes.len());
        let mut simd_state = FeatureState::default();
        if width_16 {
            dispatch!(level, simd => simd_state.scan::<_, u8x16<_>>(simd, &bytes));
        } else {
            dispatch!(level, simd => simd_state.scan::<_, u8x32<_>>(simd, &bytes));
        }
        assert_eq!(
            simd_state.values(),
            scalar.values(),
            "mismatch for width_16={width_16}, len={}",
            bytes.len()
        );
    }
}
