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

/// Mistral applies the rank offset for special tokens after ordinary encoding.
/// Counts need only the active prefix of the vocabulary and the file's split pattern.
pub fn tekken(bytes: &[u8]) -> Result<CoreBPE, Error> {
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
    CoreBPE::new(ranks, Default::default(), &config.pattern)
        .map_err(|err| Error::Tekken(err.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
