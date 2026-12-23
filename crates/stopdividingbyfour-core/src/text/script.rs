//! Which script a character belongs to.

/// A script, or a group of characters that text treats like one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Script {
    Latin = 0,
    Han,
    Hiragana,
    Katakana,
    Hangul,
    Cyrillic,
    Arabic,
    Emoji,
    Greek,
    Hebrew,
    Devanagari,
    Bengali,
    Tamil,
    Thai,
    Other,
}

/// The script of any Unicode scalar value. Unassigned scripts, and ASCII other than letters, are
/// [`Script::Other`].
#[inline(always)]
pub(crate) const fn script(cp: u32) -> Script {
    match cp {
        0x41..=0x5A | 0x61..=0x7A => Script::Latin,
        0x0080..=0x02AF | 0x1E00..=0x1EFF => Script::Latin,
        0x0370..=0x03FF | 0x1F00..=0x1FFF => Script::Greek,
        0x0400..=0x052F | 0x2DE0..=0x2DFF | 0xA640..=0xA69F => Script::Cyrillic,
        0x0600..=0x06FF => Script::Arabic,
        0x0590..=0x05FF => Script::Hebrew,
        0x0900..=0x097F => Script::Devanagari,
        0x0980..=0x09FF => Script::Bengali,
        0x0B80..=0x0BFF => Script::Tamil,
        0x0E00..=0x0E7F => Script::Thai,
        0x1100..=0x11FF | 0x3130..=0x318F | 0xA960..=0xA97F | 0xAC00..=0xD7FF => Script::Hangul,
        0x2600..=0x27BF | 0x1F1E6..=0x1F1FF | 0x1F300..=0x1FAFF => Script::Emoji,
        0x3040..=0x309F => Script::Hiragana,
        0x30A0..=0x30FF | 0xFF66..=0xFF9F => Script::Katakana,
        0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        | 0xF900..=0xFAFF
        | 0x20000..=0x2A6DF
        | 0x2A700..=0x2EBEF => Script::Han,
        _ => Script::Other,
    }
}

/// Script of every 32-code-point BMP block `(cp >> 5)`, or `None` for a block with several.
/// Generated from [`script`] at compile time, so the two cannot drift.
static BMP_BLOCKS: [Option<Script>; 2048] = {
    let mut t = [None; 2048];
    let mut block = 0;
    while block < 2048 {
        let base = (block as u32) << 5;
        let first = script(base);
        let mut offset = 1;
        while offset < 32 && script(base + offset) as u8 == first as u8 {
            offset += 1;
        }
        if offset == 32 {
            t[block] = Some(first);
        }
        block += 1;
    }
    t
};

/// [`script`] of a character from `0x0800..=0xFFFF`, usually with one lookup.
#[inline(always)]
pub(crate) fn script_3byte(cp: u32) -> Script {
    match BMP_BLOCKS[(cp >> 5) as usize & 2047] {
        Some(script) => script,
        None => split_block(cp),
    }
}

#[cold]
#[inline(never)]
fn split_block(cp: u32) -> Script {
    script(cp)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    fn lookup_matches_ranges() {
        for cp in 0x0800..=0xFFFF {
            assert_eq!(script_3byte(cp), script(cp), "cp=0x{cp:X}");
        }
    }

    #[rstest]
    #[case('a', Script::Latin)]
    #[case('1', Script::Other)]
    #[case('ế', Script::Latin)]
    #[case('世', Script::Han)]
    #[case('の', Script::Hiragana)]
    #[case('ﾊ', Script::Katakana)]
    #[case('한', Script::Hangul)]
    #[case('я', Script::Cyrillic)]
    #[case('پ', Script::Arabic)]
    #[case('λ', Script::Greek)]
    #[case('ש', Script::Hebrew)]
    #[case('ह', Script::Devanagari)]
    #[case('ব', Script::Bengali)]
    #[case('த', Script::Tamil)]
    #[case('ไ', Script::Thai)]
    #[case('🐾', Script::Emoji)]
    #[case('አ', Script::Other)]
    fn scripts_are_told_apart(#[case] c: char, #[case] expected: Script) {
        assert_eq!(script(u32::from(c)), expected);
    }
}
