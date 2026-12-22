//! Character classes and the feature indices they share.

use stopdividingbyfour_text::Script;

// Feature indices. A character class that is a feature doubles as its count's index.
pub(super) const BIAS: u8 = 0;
pub(super) const LOWER: u8 = 1;
pub(super) const NEWLINES: u8 = 2;
pub(super) const CASE_CHANGES: usize = 3;
pub(super) const SPACE_RUNS: usize = 4;
pub(super) const PUNCT_RUNS: usize = 5;
pub(super) const DIGIT_GROUPS: u8 = 6;
pub(super) const PAIR_SURPRISE: usize = 7;
// Scripts, in the order of `Script`.
pub(super) const LATIN_OTHER: u8 = script_class(Script::Latin);
pub(super) const HAN: u8 = script_class(Script::Han);
pub(super) const HIRAGANA: u8 = script_class(Script::Hiragana);
pub(super) const KATAKANA: u8 = script_class(Script::Katakana);
pub(super) const HANGUL: u8 = script_class(Script::Hangul);
pub(super) const CYRILLIC: u8 = script_class(Script::Cyrillic);
pub(super) const ARABIC: u8 = script_class(Script::Arabic);
pub(super) const EMOJI: u8 = script_class(Script::Emoji);
pub(super) const GREEK: u8 = script_class(Script::Greek);
pub(super) const HEBREW: u8 = script_class(Script::Hebrew);
pub(super) const DEVANAGARI: u8 = script_class(Script::Devanagari);
pub(super) const BENGALI: u8 = script_class(Script::Bengali);
pub(super) const TAMIL: u8 = script_class(Script::Tamil);
pub(super) const THAI: u8 = script_class(Script::Thai);
pub(super) const OTHER_BYTES: u8 = script_class(Script::Other);
// Classes that only shape runs and case changes. Their counts are not features.
pub(super) const UPPER: u8 = 23;
pub(super) const SPACES: u8 = 24;
pub(super) const PUNCT: u8 = 25;

/// Class of a character outside ASCII.
#[inline(always)]
pub(super) const fn script_class(script: Script) -> u8 {
    PAIR_SURPRISE as u8 + 1 + script as u8
}

/// Each feature's name at its index, as model data spells it. Assigned by index so a renumbered
/// feature keeps its name; the build rejects model data whose names differ.
pub const FEATURE_NAMES: [&str; super::FEATURE_COUNT] = {
    let mut names = [""; super::FEATURE_COUNT];
    names[BIAS as usize] = "bias";
    names[LOWER as usize] = "lower";
    names[NEWLINES as usize] = "newlines";
    names[CASE_CHANGES] = "case_changes";
    names[SPACE_RUNS] = "space_runs";
    names[PUNCT_RUNS] = "punct_runs";
    names[DIGIT_GROUPS as usize] = "digit_groups";
    names[PAIR_SURPRISE] = "pair_surprise";
    names[LATIN_OTHER as usize] = "latin_other";
    names[HAN as usize] = "han";
    names[HIRAGANA as usize] = "hiragana";
    names[KATAKANA as usize] = "katakana";
    names[HANGUL as usize] = "hangul";
    names[CYRILLIC as usize] = "cyrillic";
    names[ARABIC as usize] = "arabic";
    names[EMOJI as usize] = "emoji";
    names[GREEK as usize] = "greek";
    names[HEBREW as usize] = "hebrew";
    names[DEVANAGARI as usize] = "devanagari";
    names[BENGALI as usize] = "bengali";
    names[TAMIL as usize] = "tamil";
    names[THAI as usize] = "thai";
    names[OTHER_BYTES as usize] = "other_bytes";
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
            b' ' | b'\t' => SPACES,
            b'\n' | b'\r' => NEWLINES,
            _ => PUNCT,
        };
        c += 1;
    }
    t
};

/// Whether a class is counted in UTF-8 bytes. Each such script also adds to `OTHER_BYTES`, so
/// a model trained without a script still counts it like the other unfamiliar ones.
#[inline(always)]
pub(super) const fn counts_bytes(class: u8) -> bool {
    class >= GREEK && class <= OTHER_BYTES
}
