//! Run patterns over a block's bit masks, one bit per character, lowest bit first.
//!
//! A feature picks a pattern and the character classes it applies to. The patterns hold what
//! was learned about counting them without a branch per run, so adding or dropping a feature
//! does not mean working that out again. Each takes a carry describing the characters before
//! the block, and each is tested against a bit-by-bit loop.

/// Members that begin a run. `carry` tells whether the character before the block is a member.
#[inline(always)]
pub(super) fn starts(members: u64, carry: bool) -> u64 {
    members & !((members << 1) | u64::from(carry))
}

/// Members directly after a character in `before`. `carry` tells whether the character
/// before the block is in `before`.
#[inline(always)]
pub(super) fn after(members: u64, before: u64, carry: bool) -> u64 {
    members & ((before << 1) | u64::from(carry))
}

/// Members that are eighth or later in their run. `carry` is how many members end the text
/// before the block, where seven stands for seven or more.
#[cfg(test)]
#[inline(always)]
pub(super) fn past_seventh(members: u64, carry: u32) -> u64 {
    debug_assert!(carry <= 7 && members >> 56 == 0);
    // Eight bits below the block stand for the members carried in.
    let carry_bits = (0xfefc_f8f0_e0c0_8000u64 >> (carry << 3)) & 0xff;
    let run = (members << 8) | carry_bits;
    let pairs = run & (run << 1);
    let fours = pairs & (pairs << 2);
    (fours & (fours << 4)) >> 8
}

/// Counts members that are eighth or later in their run, across up to 64 bits.
/// `carry` is how many members end the text before the block, where seven stands for seven or more.
#[inline(always)]
pub(super) fn past_seventh_count(members: u64, carry: u32) -> u32 {
    debug_assert!(carry <= 7);
    let pairs = members & (members << 1);
    let fours = pairs & (pairs << 2);
    let hi = (fours & (fours << 4)).count_ones();
    let leading = (!members).trailing_zeros().min(7);
    hi + leading.saturating_sub(7 - carry)
}

/// How many members end the first `n` bits.
#[inline(always)]
pub(super) fn ending(members: u64, n: usize) -> u32 {
    if n == 64 {
        members.leading_ones()
    } else if n <= 32 {
        ((members as u32) << (32 - n)).leading_ones()
    } else {
        (members << (64 - n)).leading_ones()
    }
}

/// Members that are 0, 3, 6, ... places into their run: the first of each group of three.
/// `carry` is how many members an unfinished group carries in, 0 to 2.
#[inline(always)]
pub(super) fn every_third(members: u64, carry: u32) -> u64 {
    debug_assert!(carry <= 2 && members >> 46 == 0);
    // Two bits below the block stand for the members carried in: 0 -> 0b00, 1 -> 0b10, 2 -> 0b11.
    let carry_bits = u64::from((carry << 1) - (carry >> 1));
    let run = (members << 2) | carry_bits;
    // Bit p of `span` is set when p and the `stride` places before it are all members, so a
    // group start `stride` places back implies one here. Doubling the stride reaches every
    // place in the block in four steps.
    let pairs = run & (run << 1);
    let mut span = pairs & (pairs << 2);
    let mut groups = starts(run, false);
    let mut stride = 3;
    while stride < 48 {
        groups |= (groups << stride) & span;
        span &= span << stride;
        stride *= 2;
    }
    groups >> 2
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks a pattern against a loop that walks the bits with the run length so far.
    fn check(n: usize, members: u64, carry: u32, pattern: u64, counts: impl Fn(u32) -> bool) {
        let mut run = carry;
        for p in 0..n {
            let member = members >> p & 1 == 1;
            let expected = member && counts(run);
            assert_eq!(
                pattern >> p & 1 == 1,
                expected,
                "bit {p} of {members:#b}, carry {carry}"
            );
            run = if member { run + 1 } else { 0 };
        }
        if n < 64 {
            assert_eq!(pattern >> n, 0);
        }
    }

    fn count_run(n: usize, members: u64, carry: u32, counts: impl Fn(u32) -> bool) -> u32 {
        let mut run = carry;
        let mut total = 0;
        for p in 0..n {
            let member = members >> p & 1 == 1;
            if member && counts(run) {
                total += 1;
            }
            run = if member { run + 1 } else { 0 };
        }
        total
    }

    fn masks(n: usize) -> impl Iterator<Item = u64> {
        let valid = u64::MAX >> (64 - n);
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let random = std::iter::repeat_with(move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            // Mix sparse, dense and long-run masks.
            match seed % 4 {
                0 => seed & (seed >> 20),
                1 => seed | (seed >> 20),
                2 => !(seed & (seed >> 9) & (seed >> 31)),
                _ => seed,
            }
        });
        [0, u64::MAX, 0x5555_5555_5555_5555, 0xdb6d_b6db_6db6_db6d]
            .into_iter()
            .chain(random.take(3000))
            .map(move |m| m & valid)
    }

    #[test]
    fn patterns_match_a_bit_loop() {
        for n in [1, 5, 16, 31, 32, 48, 64] {
            for members in masks(n) {
                for carry in 0..=7 {
                    check(
                        n,
                        members,
                        carry.min(1),
                        starts(members, carry >= 1),
                        |run| run == 0,
                    );
                    assert_eq!(
                        past_seventh_count(members, carry),
                        count_run(n, members, carry, |run| run >= 7),
                        "past_seventh_count n={n}, members={members:#x}, carry={carry}"
                    );
                    if n <= 56 {
                        check(n, members, carry, past_seventh(members, carry), |run| {
                            run >= 7
                        });
                    }
                    if n <= 46 {
                        check(
                            n,
                            members,
                            carry % 3,
                            every_third(members, carry % 3),
                            |run| run % 3 == 0,
                        );
                    }
                }
                let trailing = (0..n).rev().take_while(|p| members >> p & 1 == 1).count();
                assert_eq!(ending(members, n) as usize, trailing);
            }
        }
    }

    #[test]
    fn after_follows_the_other_class() {
        for n in [1, 5, 16, 31, 32, 48, 64] {
            let valid = u64::MAX >> (64 - n);
            for members in masks(n) {
                let before = members.rotate_left(7) & valid & !members;
                for carry in [false, true] {
                    let pattern = after(members, before, carry);
                    for p in 0..n {
                        let previous = if p == 0 {
                            carry
                        } else {
                            before >> (p - 1) & 1 == 1
                        };
                        assert_eq!(pattern >> p & 1 == 1, members >> p & 1 == 1 && previous);
                    }
                    if n < 64 {
                        assert_eq!(pattern >> n, 0);
                    }
                }
            }
        }
    }
}
