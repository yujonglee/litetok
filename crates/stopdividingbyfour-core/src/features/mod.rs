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

    use super::{class, features, FeatureState, FEATURE_COUNT, FEATURE_NAMES};

    #[rstest]
    fn linear_v1_feature_order() {
        let names = "bias lower newlines case_changes space_runs punct_runs digit_groups \
                     pair_surprise latin_other han hiragana katakana hangul cyrillic arabic \
                     emoji greek hebrew devanagari bengali tamil thai other_bytes";
        assert_eq!(
            FEATURE_NAMES.as_slice(),
            names.split_whitespace().collect::<Vec<_>>(),
            "Snapshots store weights by position. Changing feature order or meaning requires \
             a new contract ID instead of linear-v1."
        );
    }

    #[rstest]
    fn scan_diagram_example() {
        // ScanDiagram.tsx repeats these rounded values and pattern indices. Update them together.
        let values = features("Hello, 世界 2026!".as_bytes());
        let nonzero: Vec<_> = FEATURE_NAMES
            .into_iter()
            .zip(values.map(|value| value.round() as i32))
            .filter(|&(_, value)| value != 0)
            .collect();
        assert_eq!(
            nonzero,
            [
                ("bias", 1),
                ("lower", 4),
                ("space_runs", 2),
                ("punct_runs", 2),
                ("digit_groups", 2),
                ("pair_surprise", 21),
                ("han", 2),
            ]
        );
        let patterns = [
            class::CASE_CHANGES,
            class::SPACE_RUNS,
            class::PUNCT_RUNS,
            class::DIGIT_GROUPS as usize,
            class::PAIR_SURPRISE,
        ];
        assert_eq!(patterns, [3, 4, 5, 6, 7]);
    }

    #[rstest]
    fn linear_v1_scores_georgian_leads_as_accented_latin() {
        // Both Georgian letters start with 0xE1, after a space and a continuation respectively.
        let values = features(" აბ".as_bytes());
        assert_eq!(values[class::PAIR_SURPRISE], (195.0 + 118.0) / 16.0);
    }

    #[rstest]
    fn linear_v1_scores_truncated_utf8_by_byte() {
        // Decoding falls back to two Latin bytes. Pair scoring still sees the accented lead.
        let values = features(b"\xe1\x80");
        assert_eq!(values[class::LATIN_OTHER as usize], 2.0);
        assert_eq!(values[class::PAIR_SURPRISE], 195.0 / 16.0);
    }

    #[rstest]
    fn other_latin_languages_surprise_more_than_english() {
        let surprise = |text: &str| features(text.as_bytes())[class::PAIR_SURPRISE];
        let english = surprise("the weather has been changing");
        let polish = surprise("szczegóły są już wystarczające");
        assert!(polish > 1.3 * english);
    }

    #[rstest]
    fn skipped_groups_can_change_negative_zero_to_positive_zero() {
        let mut state = FeatureState::default();
        state.append(b"a");
        let mut weights = [-0.0; FEATURE_COUNT];
        assert_eq!(state.dot(&weights).to_bits(), (-0.0f32).to_bits());
        for i in [class::HAN, class::THAI] {
            weights[i as usize] = 0.0;
            assert_eq!(state.dot(&weights).to_bits(), 0.0f32.to_bits());
            weights[i as usize] = -0.0;
        }
    }

    #[rstest]
    fn sparse_dot_matches_ordered_dense_sum() {
        let mut state = FeatureState::default();
        for bytes in [
            b"".as_slice(),
            b"ABC",
            b"requestId:  123456, destination: ",
            "東京 서울 λ हिन्दी".as_bytes(),
            b"\xff",
            "العربية 🐾".as_bytes(),
        ] {
            state.append(bytes);
            let values = state.values();
            for bias in [0.0, -0.0, -1.0, 1.0] {
                for stride in 1..=FEATURE_COUNT {
                    let weights = std::array::from_fn(|i| {
                        if i == 0 {
                            bias
                        } else if i % stride == 0 {
                            i as f32 / 7.0 - 1.5
                        } else {
                            -0.0
                        }
                    });
                    let mut dense = values[0] * weights[0];
                    for i in 1..FEATURE_COUNT {
                        dense += values[i] * weights[i];
                    }
                    assert_eq!(state.dot(&weights).to_bits(), dense.to_bits());
                }
            }
        }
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
            // Only the scalar scan counts helper classes (UPPER, SPACES, PUNCT) past
            // FEATURE_COUNT. Pair scores live outside counts in PairScore.
            assert_eq!(
                state.counts[..FEATURE_COUNT],
                reference.counts[..FEATURE_COUNT],
                "input {bytes:?}"
            );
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
            "ไ", "ế", "世", "あ", "カ", "ع", "ব", "த", "ა",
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
