//! Character classes and the feature indices they share.

// Feature indices. Character classes come first so a class doubles as its count's index.
pub(super) const BIAS: u8 = 0;
pub(super) const LOWER: u8 = 1;
pub(super) const UPPER: u8 = 2;
pub(super) const LATIN_OTHER: u8 = 3;
pub(super) const SPACES: u8 = 4;
pub(super) const TABS: u8 = 5;
pub(super) const NEWLINES: u8 = 6;
pub(super) const BRACKETS: u8 = 7;
pub(super) const QUOTES: u8 = 8;
pub(super) const PUNCT: u8 = 9;
pub(super) const HAN: u8 = 10;
pub(super) const HIRAGANA: u8 = 11;
pub(super) const KATAKANA: u8 = 12;
pub(super) const HANGUL: u8 = 13;
pub(super) const CYRILLIC: u8 = 14;
pub(super) const ARABIC: u8 = 15;
pub(super) const EMOJI: u8 = 16;
pub(super) const OTHER_BYTES: u8 = 17;
pub(super) const WORD_RUNS: usize = 18;
pub(super) const WORD_TAIL: usize = 19;
pub(super) const CASE_CHANGES: usize = 20;
pub(super) const SPACE_RUNS: usize = 21;
pub(super) const PUNCT_RUNS: usize = 22;
pub(super) const REPEATS: usize = 23;
pub(super) const SCRIPT_RUNS: usize = 24;
pub(super) const DIGIT_GROUPS: u8 = 25;

/// Each feature's name at its index, as model data spells it. Assigned by index so a renumbered
/// feature keeps its name; the build rejects model data whose names differ.
pub const FEATURE_NAMES: [&str; super::FEATURE_COUNT] = {
    let mut names = [""; super::FEATURE_COUNT];
    names[BIAS as usize] = "bias";
    names[LOWER as usize] = "lower";
    names[UPPER as usize] = "upper";
    names[LATIN_OTHER as usize] = "latin_other";
    names[SPACES as usize] = "spaces";
    names[TABS as usize] = "tabs";
    names[NEWLINES as usize] = "newlines";
    names[BRACKETS as usize] = "brackets";
    names[QUOTES as usize] = "quotes";
    names[PUNCT as usize] = "punct";
    names[HAN as usize] = "han";
    names[HIRAGANA as usize] = "hiragana";
    names[KATAKANA as usize] = "katakana";
    names[HANGUL as usize] = "hangul";
    names[CYRILLIC as usize] = "cyrillic";
    names[ARABIC as usize] = "arabic";
    names[EMOJI as usize] = "emoji";
    names[OTHER_BYTES as usize] = "other_bytes";
    names[WORD_RUNS] = "word_runs";
    names[WORD_TAIL] = "word_tail";
    names[CASE_CHANGES] = "case_changes";
    names[SPACE_RUNS] = "space_runs";
    names[PUNCT_RUNS] = "punct_runs";
    names[REPEATS] = "repeats";
    names[SCRIPT_RUNS] = "script_runs";
    names[DIGIT_GROUPS as usize] = "digit_groups";
    names
};

/// Class of every ASCII byte, so ASCII text skips decoding and range checks.
pub(super) const ASCII_CLASS: [u8; 128] = {
    let mut t = [PUNCT; 128];
    let mut c = 0;
    while c < 128 {
        let b = c as u8;
        t[c] = match b {
            b'a'..=b'z' => LOWER,
            b'A'..=b'Z' => UPPER,
            b'0'..=b'9' => DIGIT_GROUPS,
            b' ' => SPACES,
            b'\t' => TABS,
            b'\n' | b'\r' => NEWLINES,
            b'{' | b'}' | b'[' | b']' | b'(' | b')' => BRACKETS,
            b'"' | b'\'' => QUOTES,
            _ => PUNCT,
        };
        c += 1;
    }
    t
};

/// What one character of a class adds to the class's own count.
#[inline(always)]
pub(super) const fn class_weight(class: u8, size: usize) -> i32 {
    match class {
        // Digits are counted in groups, by the run table.
        DIGIT_GROUPS => 0,
        // A script without its own class is counted in UTF-8 bytes.
        OTHER_BYTES => size as i32,
        _ => 1,
    }
}

const BMP_SPLIT: u8 = u8::MAX;

/// Class of every 32-code-point BMP block `(cp >> 5)` for `0x0800..=0xFFFF` when the whole block
/// shares one class, or [`BMP_SPLIT`] for the three blocks that straddle a class boundary.
const BMP_CLASS_32: [u8; 2048] = {
    let mut t = [OTHER_BYTES; 2048];
    let mut i;
    // 0x1100..=0x11FF: HANGUL
    i = 0x1100 >> 5;
    while i <= (0x11FF >> 5) {
        t[i] = HANGUL;
        i += 1;
    }
    // 0x1E00..=0x1EFF: LATIN_OTHER
    i = 0x1E00 >> 5;
    while i <= (0x1EFF >> 5) {
        t[i] = LATIN_OTHER;
        i += 1;
    }
    // 0x2600..=0x27BF: EMOJI
    i = 0x2600 >> 5;
    while i <= (0x27BF >> 5) {
        t[i] = EMOJI;
        i += 1;
    }
    // 0x2DE0..=0x2DFF: CYRILLIC
    t[0x2DE0 >> 5] = CYRILLIC;
    // 0x3040..=0x309F: HIRAGANA
    i = 0x3040 >> 5;
    while i <= (0x309F >> 5) {
        t[i] = HIRAGANA;
        i += 1;
    }
    // 0x30A0..=0x30FF: KATAKANA
    i = 0x30A0 >> 5;
    while i <= (0x30FF >> 5) {
        t[i] = KATAKANA;
        i += 1;
    }
    // 0x3130..=0x318F: HANGUL (straddles 0x3120..=0x313F and 0x3180..=0x319F)
    t[0x3120 >> 5] = BMP_SPLIT;
    t[0x3140 >> 5] = HANGUL;
    t[0x3160 >> 5] = HANGUL;
    t[0x3180 >> 5] = BMP_SPLIT;
    // 0x3400..=0x4DBF: HAN
    i = 0x3400 >> 5;
    while i <= (0x4DBF >> 5) {
        t[i] = HAN;
        i += 1;
    }
    // 0x4E00..=0x9FFF: HAN
    i = 0x4E00 >> 5;
    while i <= (0x9FFF >> 5) {
        t[i] = HAN;
        i += 1;
    }
    // 0xA640..=0xA69F: CYRILLIC
    i = 0xA640 >> 5;
    while i <= (0xA69F >> 5) {
        t[i] = CYRILLIC;
        i += 1;
    }
    // 0xA960..=0xA97F: HANGUL
    t[0xA960 >> 5] = HANGUL;
    // 0xAC00..=0xD7FF: HANGUL
    i = 0xAC00 >> 5;
    while i <= (0xD7FF >> 5) {
        t[i] = HANGUL;
        i += 1;
    }
    // 0xF900..=0xFAFF: HAN
    i = 0xF900 >> 5;
    while i <= (0xFAFF >> 5) {
        t[i] = HAN;
        i += 1;
    }
    // 0xFF66..=0xFF9F: KATAKANA (straddles 0xFF60..=0xFF7F)
    t[0xFF60 >> 5] = BMP_SPLIT;
    t[0xFF80 >> 5] = KATAKANA;
    t
};

/// Class of a valid 2-byte UTF-8 scalar value (`0x0080..=0x07FF`).
#[inline(always)]
pub(super) fn feature_class_2byte(cp: u32) -> u8 {
    if cp <= 0x02AF {
        LATIN_OTHER
    } else if cp < 0x0400 {
        OTHER_BYTES
    } else if cp <= 0x052F {
        CYRILLIC
    } else if (0x0600..=0x06FF).contains(&cp) {
        ARABIC
    } else {
        OTHER_BYTES
    }
}

/// Class of a valid 3-byte UTF-8 scalar value (`0x0800..=0xFFFF`).
#[inline(always)]
pub(super) fn feature_class_3byte(cp: u32) -> u8 {
    let c = BMP_CLASS_32[(cp >> 5) as usize & 2047];
    if c != BMP_SPLIT {
        return c;
    }
    feature_class_bmp_split(cp)
}

#[cold]
#[inline(never)]
fn feature_class_bmp_split(cp: u32) -> u8 {
    if (0x3130..=0x318F).contains(&cp) {
        HANGUL
    } else if (0xFF66..=0xFF9F).contains(&cp) {
        KATAKANA
    } else {
        OTHER_BYTES
    }
}

/// Class of a valid 4-byte UTF-8 scalar value (`0x10000..=0x10FFFF`).
#[inline(always)]
pub(super) fn feature_class_4byte(cp: u32) -> u8 {
    if (0x1F300..=0x1FAFF).contains(&cp) || (0x1F1E6..=0x1F1FF).contains(&cp) {
        EMOJI
    } else if (0x20000..=0x2EBEF).contains(&cp) && !(0x2A6E0..=0x2A6FF).contains(&cp) {
        HAN
    } else {
        OTHER_BYTES
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference_feature_class(cp: u32) -> u8 {
        match cp {
            0..0x80 => ASCII_CLASS[cp as usize],
            0x0080..=0x02AF | 0x1E00..=0x1EFF => LATIN_OTHER,
            0x0400..=0x052F | 0x2DE0..=0x2DFF | 0xA640..=0xA69F => CYRILLIC,
            0x0600..=0x06FF => ARABIC,
            0x1100..=0x11FF | 0x3130..=0x318F | 0xA960..=0xA97F | 0xAC00..=0xD7FF => HANGUL,
            0x2600..=0x27BF | 0x1F1E6..=0x1F1FF | 0x1F300..=0x1FAFF => EMOJI,
            0x3040..=0x309F => HIRAGANA,
            0x30A0..=0x30FF | 0xFF66..=0xFF9F => KATAKANA,
            0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0x20000..=0x2A6DF
            | 0x2A700..=0x2EBEF => HAN,
            _ => OTHER_BYTES,
        }
    }

    #[test]
    fn fast_feature_classes_match_reference() {
        for cp in 0x0080..=0x07FF {
            assert_eq!(
                feature_class_2byte(cp),
                reference_feature_class(cp),
                "2-byte cp=0x{cp:X}"
            );
        }
        for cp in 0x0800..=0xFFFF {
            assert_eq!(
                feature_class_3byte(cp),
                reference_feature_class(cp),
                "3-byte cp=0x{cp:X}"
            );
        }
        for cp in 0x10000..=0x10FFFF {
            assert_eq!(
                feature_class_4byte(cp),
                reference_feature_class(cp),
                "4-byte cp=0x{cp:X}"
            );
        }
    }
}
