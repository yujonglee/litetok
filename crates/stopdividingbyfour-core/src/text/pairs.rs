//! Scores each pair of neighboring letters against a table, such as how unusual the pair is in
//! some language.

/// Table width: 29 symbols, rounded up so a masked symbol indexes without a bounds check.
const STRIDE: usize = 32;

const ACCENTED: u8 = 27;
const CONTINUATION: u8 = 28;

/// Linear-v1 scores every 0xE1 lead as accented Latin, including Georgian, Khmer,
/// Burmese, Ethiopic, Hangul Jamo and Greek Extended characters.
#[inline(always)]
const fn symbol(b: u8) -> u8 {
    let letter = (b | 0x20).wrapping_sub(b'a');
    if letter < 26 {
        letter + 1
    } else if b & 0xC0 == 0x80 {
        CONTINUATION
    } else if (b >= 0xC3 && b <= 0xC9) || b == 0xE1 {
        ACCENTED
    } else {
        0
    }
}

const BLOCK: usize = 64;

/// Scores indexed by previous and current byte symbols. ASCII letters of either case
/// map to 1–26, leads 0xC3–0xC9 and 0xE1 to 27, UTF-8 continuation bytes to 28 and
/// all other bytes to 0. Under linear-v1, even non-Latin 0xE1 leads score as accented
/// Latin after a space (0, 27) or a continuation byte (28, 27).
pub(crate) struct PairTable([[u8; STRIDE]; STRIDE]);

impl PairTable {
    /// # Panics
    ///
    /// If a pair without a letter or the start of one has a score. Scans skip those.
    pub(crate) const fn new(scores: [[u8; STRIDE]; STRIDE]) -> Self {
        let other = [0, CONTINUATION as usize];
        let mut i = 0;
        while i < 4 {
            assert!(scores[other[i / 2]][other[i % 2]] == 0);
            i += 1;
        }
        Self(scores)
    }
}

/// A running total. It depends only on bytes, so it is the same however text is split.
#[derive(Clone, Default)]
pub(crate) struct PairScore {
    last: u8,
    // A text of `i32::MAX` bytes can exceed 32 bits.
    sum: u64,
}

impl PairScore {
    /// Forgets the last byte, so the next text does not pair with it.
    pub(crate) fn end_text(&mut self) {
        self.last = 0;
    }

    /// The sum of the scores so far.
    pub(crate) fn total(&self) -> u64 {
        self.sum
    }

    pub(crate) fn append(&mut self, table: &PairTable, s: &[u8]) {
        let mut symbols = [0u8; BLOCK + 1];
        symbols[0] = self.last;
        let (blocks, rest) = s.as_chunks::<BLOCK>();
        for block in blocks {
            self.add_block(table, &mut symbols, block);
            symbols[0] = symbols[BLOCK];
        }
        for (i, &b) in rest.iter().enumerate() {
            symbols[i + 1] = symbol(b);
            self.sum += u64::from(table.0[symbols[i] as usize & 31][symbols[i + 1] as usize & 31]);
        }
        self.last = symbols[rest.len()];
    }

    #[inline(always)]
    fn add_block(&mut self, table: &PairTable, symbols: &mut [u8; BLOCK + 1], block: &[u8; BLOCK]) {
        // Compilers vectorize these two loops because their length is constant.
        for i in 0..BLOCK {
            symbols[i + 1] = symbol(block[i]);
        }
        let mut latin = 0u8;
        for &symbol in symbols.iter() {
            latin |= (symbol.wrapping_sub(1) < ACCENTED) as u8;
        }
        if latin == 0 {
            return;
        }
        // Build table indices eight pairs at a time, in 16-bit lanes.
        const LANES: u64 = 0x001f_001f_001f_001f;
        let load = |at: usize| u64::from_le_bytes(symbols[at..at + 8].try_into().unwrap());
        let table = table.0.as_flattened();
        let mut sum = 0u32;
        for i in (0..BLOCK).step_by(8) {
            let (before, after) = (load(i), load(i + 1));
            let even = ((before & LANES) << 5) | (after & LANES);
            let odd = ((before >> 8 & LANES) << 5) | (after >> 8 & LANES);
            for lane in [0, 16, 32, 48] {
                sum += u32::from(table[(even >> lane) as usize & 0x3ff]);
                sum += u32::from(table[(odd >> lane) as usize & 0x3ff]);
            }
        }
        self.sum += u64::from(sum);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::LazyLock;

    use rstest::rstest;

    use super::*;

    /// A different score for every pair that may have one.
    static TABLE: LazyLock<PairTable> = LazyLock::new(|| {
        let mut scores = [[0; STRIDE]; STRIDE];
        for (a, row) in scores.iter_mut().enumerate() {
            for (b, score) in row.iter_mut().enumerate() {
                if !([0, 28].contains(&a) && [0, 28].contains(&b)) {
                    *score = (a * 37 + b * 11) as u8;
                }
            }
        }
        PairTable::new(scores)
    });

    fn total(texts: &[&str]) -> u64 {
        let mut score = PairScore::default();
        for text in texts {
            score.append(&TABLE, text.as_bytes());
        }
        score.total()
    }

    #[rstest]
    fn blocks_match_a_pair_loop() {
        let text = "Le café déjà vu coûte 12 francs, señor. Привет, 東京! żółć ế ".repeat(6);
        let symbols: Vec<u8> = text.bytes().map(symbol).collect();
        for end in (0..text.len()).filter(|&i| text.is_char_boundary(i)) {
            let mut expected = 0;
            let mut last = 0;
            for &symbol in &symbols[..end] {
                expected += u64::from(TABLE.0[last as usize][symbol as usize]);
                last = symbol;
            }
            assert_eq!(total(&[&text[..end]]), expected, "length {end}");
        }
    }

    #[rstest]
    fn splits_do_not_change_the_total() {
        let text = "Le café déjà vu coûte 12 francs, señor. ".repeat(5);
        for at in (0..text.len()).filter(|&i| text.is_char_boundary(i)) {
            let (a, b) = text.split_at(at);
            assert_eq!(total(&[a, b]), total(&[&text]), "split at {at}");
        }
    }

    #[rstest]
    fn text_without_letter_symbols_scores_nothing() {
        assert_eq!(total(&["12 + 3 = 15; 東京 한국 Привет नमस्ते"]), 0);
    }

    #[rstest]
    fn case_is_ignored() {
        assert_eq!(total(&["The Weather"]), total(&["tHE wEATHER"]));
    }

    #[rstest]
    fn ended_texts_do_not_pair() {
        let mut score = PairScore::default();
        score.append(&TABLE, b"q");
        score.end_text();
        score.append(&TABLE, b"x");
        assert_eq!(score.total(), total(&["q"]) + total(&["x"]));
    }
}
