use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Deserialize;

use crate::{CoreBPE, Error};

#[derive(Deserialize)]
struct File {
    config: Config,
    vocab: Vec<Token>,
}

#[derive(Deserialize)]
struct Config {
    pattern: String,
    default_vocab_size: usize,
    default_num_special_tokens: usize,
}

#[derive(Deserialize)]
struct Token {
    rank: u32,
    token_bytes: String,
}

// Large 4 and Mistral 5 group numbers in threes starting at the right.
const RIGHT_GROUPS: &str = r"\p{N}{1,3}(?=(?:\p{N}{3})*(?!\p{N}))|\p{N}{1,2}";

pub struct Tekken {
    bpe: CoreBPE,
    number_runs: Option<regex::Regex>,
}

impl Tekken {
    pub fn encode_ordinary(&self, text: &str) -> Vec<u32> {
        let Some(numbers) = &self.number_runs else {
            return self.bpe.encode_ordinary(text);
        };
        // The original lookahead rescans the entire remaining number at each
        // group. Split once after its short leading group, then the bounded
        // pattern can consume triples left to right. Count Unicode numbers,
        // not bytes, and keep whitespace attached to the surrounding text.
        let mut tokens = Vec::new();
        let mut start = 0;
        for run in numbers.find_iter(text) {
            let digits = run.as_str();
            let leading = digits.chars().count() % 3;
            if leading != 0 {
                let split = run.start() + digits.char_indices().nth(leading).unwrap().0;
                tokens.extend(self.bpe.encode_ordinary(&text[start..split]));
                start = split;
            }
        }
        if start == 0 {
            return self.bpe.encode_ordinary(text);
        }
        tokens.extend(self.bpe.encode_ordinary(&text[start..]));
        tokens
    }

    pub fn count_ordinary(&self, text: &str) -> usize {
        self.encode_ordinary(text).len()
    }

    pub fn token_bytes(&self, token: u32) -> Option<Vec<u8>> {
        self.bpe.decode_bytes(&[token]).ok()
    }
}

/// Mistral applies the rank offset for special tokens after ordinary encoding.
/// Counts need only the active prefix of the vocabulary and the file's split pattern.
pub fn tekken(bytes: &[u8]) -> Result<Tekken, Error> {
    let File { config, vocab } = serde_json::from_slice(bytes)?;
    let size = config
        .default_vocab_size
        .checked_sub(config.default_num_special_tokens)
        .filter(|&n| (256..=vocab.len()).contains(&n))
        .ok_or_else(|| Error::Tekken("invalid vocabulary size".into()))?;
    let mut ranks = std::collections::HashMap::default();
    for (i, token) in vocab.into_iter().take(size).enumerate() {
        let bytes = STANDARD
            .decode(token.token_bytes)
            .map_err(|err| Error::Tekken(err.to_string()))?;
        if token.rank as usize != i
            || bytes.is_empty()
            || (i < 256 && bytes != [i as u8])
            || ranks.insert(bytes, token.rank).is_some()
        {
            return Err(Error::Tekken(format!("invalid token at rank {i}")));
        }
    }
    let number_runs = config
        .pattern
        .contains(RIGHT_GROUPS)
        .then(|| regex::Regex::new(r"\p{N}{4,}").expect("valid number pattern"));
    let pattern = config.pattern.replace(RIGHT_GROUPS, r"\p{N}{1,3}");
    let bpe = CoreBPE::new(ranks, Default::default(), &pattern)
        .map_err(|err| Error::Tekken(err.to_string()))?;
    Ok(Tekken { bpe, number_runs })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn triples_are_aligned_from_the_end_of_each_unicode_number() {
        let mut vocab: Vec<_> = (0..=255u8)
            .map(|byte| json!({"rank": byte, "token_bytes": STANDARD.encode([byte])}))
            .collect();
        for token in ["12", "123", "23", "234", "345", "456", "111", "١23", "١2"] {
            vocab.push(json!({"rank": vocab.len(), "token_bytes": STANDARD.encode(token)}));
        }
        let pattern = format!(r"{RIGHT_GROUPS}|[^\p{{N}}]+");
        let file = json!({
            "config": {"pattern": pattern, "default_vocab_size": vocab.len(), "default_num_special_tokens": 0},
            "vocab": vocab,
        });
        let tokenizer = tekken(&serde_json::to_vec(&file).unwrap()).unwrap();
        let ranks = vocab
            .iter()
            .map(|t| {
                (
                    STANDARD.decode(t["token_bytes"].as_str().unwrap()).unwrap(),
                    t["rank"].as_u64().unwrap() as u32,
                )
            })
            .collect();
        let reference = CoreBPE::new(ranks, Default::default(), &pattern).unwrap();
        let text = "a 1234 12345 123456\n١2345 1١23 1234!";
        assert_eq!(
            tokenizer.encode_ordinary(text),
            reference.encode_ordinary(text)
        );
        assert_eq!(tokenizer.count_ordinary(&"1".repeat(100_000)), 33_334);
    }

    #[test]
    fn ordinary_tokens_respect_split_pattern_and_special_token_reservation() {
        let mut vocab: Vec<_> = (0..=255u8)
            .map(|byte| json!({"rank": byte, "token_bytes": STANDARD.encode([byte])}))
            .collect();
        for token in ["ab", "a1", "cd"] {
            vocab.push(json!({"rank": vocab.len(), "token_bytes": STANDARD.encode(token)}));
        }
        let mut file = json!({
            "config": {"pattern": "[a-z]+|[^a-z]+", "default_vocab_size": 259, "default_num_special_tokens": 1},
            "vocab": vocab,
        });
        let bpe = tekken(&serde_json::to_vec(&file).unwrap()).unwrap();
        assert_eq!(bpe.count_ordinary("ab"), 1);
        assert_eq!(bpe.count_ordinary("a1"), 2);
        assert_eq!(bpe.count_ordinary("cd"), 2);
        assert_eq!(bpe.count_ordinary("é"), 2);

        file["vocab"][0]["rank"] = json!(1);
        assert!(matches!(
            tekken(&serde_json::to_vec(&file).unwrap()),
            Err(Error::Tekken(_))
        ));
    }
}
