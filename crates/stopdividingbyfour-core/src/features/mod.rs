//! Run and script counts: the linear model's per-text inputs.

#[cfg(any(
    target_feature = "neon",
    target_feature = "sse2",
    target_feature = "simd128"
))]
mod ascii;
mod class;
mod pair_table;
mod state;

pub use class::FEATURE_NAMES;
pub(crate) use state::FeatureState;

/// How many features a text has, and how many weights a model has.
pub const FEATURE_COUNT: usize = 23;

/// The 23 features: bias, lowercase letters, newlines, lower-to-upper changes, space and
/// punctuation runs, digit groups of up to three, how unusual each pair of neighboring letters is
/// in English, and one count per script. Scripts from Greek on are counted in UTF-8 bytes.
pub fn features(s: &[u8]) -> [f32; FEATURE_COUNT] {
    let mut state = FeatureState::default();
    state.append(s);
    state.values()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::state::FeatureState;

    #[rstest]
    fn feature_names_are_distinct() {
        let mut names = super::FEATURE_NAMES.to_vec();
        assert!(names.iter().all(|n| !n.is_empty()));
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), super::FEATURE_COUNT);
    }

    #[rstest]
    fn other_latin_languages_surprise_more_than_english() {
        let surprise = |text: &str| super::features(text.as_bytes())[super::class::PAIR_SURPRISE];
        let english = surprise("the weather has been changing");
        let polish = surprise("szczegóły są już wystarczające");
        assert!(polish > 1.3 * english);
    }

    #[rstest]
    fn block_features_match_scalar_across_appends() {
        exercise_appends(FeatureState::append);
    }

    pub(super) fn exercise_appends(append: impl Fn(&mut FeatureState, &[u8])) {
        let mut state = FeatureState::default();
        let mut reference = FeatureState::default();
        let mut check = |bytes: &[u8]| {
            append(&mut state, bytes);
            reference.append_scalar(bytes, bytes.len());
            // Letter pairs are counted outside both scans.
            let counts = |s: &FeatureState| s.counts[..super::class::PAIR_SURPRISE].to_vec();
            assert_eq!(counts(&state), counts(&reference), "input {bytes:?}");
            assert_eq!(state.prev, reference.prev);
            assert_eq!(state.digits, reference.digits);
        };
        let mut seed = 1u32;
        for length in 0..96 {
            for byte in 0..=127 {
                let mut input = vec![byte; length];
                check(&input);
                for b in &mut input {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    *b = (seed >> 24) as u8 & if length % 2 == 0 { 127 } else { 255 };
                }
                check(&input);
            }
        }
        // Runs of every class at every length and split point: digit groups, long words and
        // other scripts crossing blocks, partial blocks and appends.
        let pieces = [
            "7", "a", "B", " ", "\n", ".", "(", "é", "한", "я", "🐾", "aa", "12", "λ", "ש", "ह",
            "ไ", "ế",
        ];
        for _ in 0..4000 {
            let mut input = String::new();
            let mut next = || {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                (seed >> 16) as usize
            };
            for _ in 0..next() % 12 {
                let piece = pieces[next() % pieces.len()];
                let repeat = 1 + next() % if next() % 4 == 0 { 40 } else { 5 };
                input.push_str(&piece.repeat(repeat));
            }
            let bytes = input.as_bytes();
            let split = next() % (bytes.len() + 1);
            check(&bytes[..split]);
            check(&bytes[split..]);
        }
        for alignment in 0..32 {
            let mut input = vec![b'a'; alignment];
            input.extend_from_slice("🐾東京ßя한".repeat(6).as_bytes());
            input.extend_from_slice(b"AAaaaAA112223334444abbc\xff\xc2");
            input.extend_from_slice(&[b'9'; 45]);
            check(&input);
        }
    }
}
