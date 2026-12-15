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
    fn scan<S: Simd, V: SimdInt<S, Element = u8>>(&mut self, simd: S, s: &[u8]) {
        let width = V::LEN;
        // Consume one scalar so each vector can load its preceding byte.
        let mut i = self.append_scalar(s, s.len().min(1));
        while s.len() - i >= width {
            let end = i + width;
            let lanes = V::from_slice(simd, &s[i..end]);
            if lanes.simd_lt(128u8).all_true() {
                let previous = V::from_slice(simd, &s[i - 1..end - 1]);
                self.append_ascii::<S, V>(lanes, previous, width, s[end - 1]);
                i = end;
            } else {
                // Keep neighboring mixed blocks in one scalar run. The decoder can
                // consume past the nominal end to finish a multibyte character.
                let mut stop = end;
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
        if rest.len() >= MIN_PARTIAL && i > 0 && rest.is_ascii() {
            let mut padded = [0u8; 2 * MAX_WIDTH];
            padded[0] = s[i - 1];
            padded[1..=rest.len()].copy_from_slice(rest);
            let lanes = V::from_slice(simd, &padded[1..=width]);
            let previous = V::from_slice(simd, &padded[..width]);
            self.append_ascii::<S, V>(lanes, previous, rest.len(), rest[rest.len() - 1]);
        } else {
            self.append_scalar(rest, rest.len());
        }
    }

    /// Counts the first `n` lanes of an ASCII block. `previous` holds the byte before each lane.
    ///
    /// Nothing here names a feature: the classes come from [`ASCII_RANGES`] and the counted
    /// patterns from the run table, so this follows the scalar scan when either changes.
    #[inline(always)]
    fn append_ascii<S: Simd, V: SimdInt<S, Element = u8>>(
        &mut self,
        v: V,
        previous: V,
        n: usize,
        last: u8,
    ) {
        let mut block = Block {
            valid: u64::MAX >> (64 - n),
            classes: [0; 32],
            n,
        };
        // A loop over a table is not reliably unrolled, and an iteration that is not folded to
        // its constants costs several times the whole block. Each step is a const-generic
        // call instead, so every table entry compiles to straight-line code and a slot
        // beyond the table's end to nothing.
        macro_rules! each {
            ($step:ident: $($slot:literal)*) => { $(self.$step::<S, V, $slot>(v, &mut block);)* };
        }
        each!(ascii_class: 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31);
        let claimed = block.classes.iter().fold(0, |all, class| all | class);
        block.classes[ASCII_REST] = block.valid ^ claimed;
        self.counts[ASCII_REST] += block.count(ASCII_REST);
        each!(run_set: 0 1 2 3 4 5 6 7);
        each!(after: 0 1 2 3 4 5 6 7);
        self.counts[REPEATS] +=
            (v.simd_eq(previous).to_bitmask() & block.valid).count_ones() as i32;
        self.last = u32::from(last);
        self.prev = i32::from(ASCII_CLASS[last as usize]);
    }

    /// Finds and counts the lanes of class `C`, unless it has no ASCII byte or is the rest.
    #[inline(always)]
    fn ascii_class<S: Simd, V: SimdInt<S, Element = u8>, const C: usize>(
        &mut self,
        v: V,
        block: &mut Block,
    ) {
        let AsciiRanges { ranges, len } = ASCII_RANGES[C];
        if len == 0 || C == ASCII_REST {
            return;
        }
        let range = |(start, len): (u8, u8)| {
            if len == 1 {
                v.simd_eq(start)
            } else {
                (v - start).simd_lt(len)
            }
        };
        let mut lanes = range(ranges[0]);
        let mut r = 1;
        while r < len {
            lanes |= range(ranges[r]);
            r += 1;
        }
        block.classes[C] = lanes.to_bitmask() & block.valid;
        self.counts[C] += block.count(C);
    }

    /// Counts the patterns of run set `K`, if the table has one.
    #[inline(always)]
    fn run_set<S: Simd, V: SimdInt<S, Element = u8>, const K: usize>(
        &mut self,
        _: V,
        block: &mut Block,
    ) {
        let Some(set) = RUN_SETS.get(K) else { return };
        let mut members = 0;
        let mut class = set.first as usize;
        while class <= set.last as usize {
            members |= block.classes[class];
            class += 1;
        }
        let carry = self.runs[K];
        // Most blocks lack some set, digits above all.
        if members == 0 {
            self.runs[K] = 0;
            return;
        }
        let count = |bits: u64| bits.count_ones() as i32;
        if let Some(index) = set.starts {
            self.counts[index] += count(bits::starts(members, carry != 0));
        }
        if let Some(index) = set.past_seventh {
            self.counts[index] += count(bits::past_seventh(members, carry.min(7) as u32));
        }
        if let Some(index) = set.every_third {
            self.counts[index] += count(bits::every_third(members, (carry % 3) as u32));
        }
        // A block of members alone continues the run it started in.
        let ending = bits::ending(members, block.n) as i32;
        self.runs[K] = if members == block.valid {
            carry + ending
        } else {
            ending
        };
    }

    /// Counts pair feature `A`, if the table has one.
    #[inline(always)]
    fn after<S: Simd, V: SimdInt<S, Element = u8>, const A: usize>(
        &mut self,
        _: V,
        block: &mut Block,
    ) {
        let Some(after) = AFTERS.get(A) else { return };
        let (members, before) = (
            block.classes[after.class as usize],
            block.classes[after.before as usize],
        );
        let carry = self.prev == after.before as i32;
        self.counts[after.index] += bits::after(members, before, carry).count_ones() as i32;
    }
}

/// The ASCII bytes of one class, as `(first byte, length)` ranges.
#[derive(Clone, Copy)]
struct AsciiRanges {
    ranges: [(u8, u8); AsciiRanges::MAX],
    len: usize,
}

impl AsciiRanges {
    const MAX: usize = 16;
}

/// The ranges of every class, by class, read off [`ASCII_CLASS`] so the block scan compares
/// for exactly the bytes the scalar scan looks up.
const ASCII_RANGES: [AsciiRanges; 32] = {
    let mut table = [AsciiRanges {
        ranges: [(0, 0); AsciiRanges::MAX],
        len: 0,
    }; 32];
    let mut b = 0;
    while b < 128 {
        let class = ASCII_CLASS[b] as usize;
        let mut end = b;
        while end < 128 && ASCII_CLASS[end] as usize == class {
            end += 1;
        }
        let entry = &mut table[class];
        entry.ranges[entry.len] = (b as u8, (end - b) as u8);
        entry.len += 1;
        b = end;
    }
    table
};

/// The ASCII class with the most ranges. The block scan takes it as the bytes no other class
/// claims instead of comparing for it.
const ASCII_REST: usize = {
    let (mut rest, mut c) = (0, 0);
    while c < 32 {
        if ASCII_RANGES[c].len > ASCII_RANGES[rest].len {
            rest = c;
        }
        c += 1;
    }
    rest
};

/// One ASCII block as bit masks, lowest bit first.
struct Block {
    /// The lanes that hold text.
    valid: u64,
    /// The lanes of each class.
    classes: [u64; 32],
    /// How many lanes hold text.
    n: usize,
}

impl Block {
    /// What the lanes of `class` add to its count.
    #[inline(always)]
    fn count(&self, class: usize) -> i32 {
        self.classes[class].count_ones() as i32 * class_weight(class as u8, 1)
    }
}

const _: () = assert!(
    RUN_SETS.len() <= 8 && AFTERS.len() <= 8,
    "add slots to the calls in append_ascii"
);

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
