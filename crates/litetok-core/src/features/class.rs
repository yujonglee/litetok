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

/// The class of a character. The ranges do not overlap.
pub(super) fn feature_class(cp: u32) -> u8 {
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
