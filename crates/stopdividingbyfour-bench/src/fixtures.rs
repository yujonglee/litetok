//! Deterministic inputs shared by the native runner and Criterion targets.

pub(crate) fn clip(text: &str, limit: usize) -> &str {
    let mut end = limit.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// Generates the same mixed-text prompt for a given index and UTF-8 byte limit.
pub fn synthetic(id: usize, limit: usize) -> String {
    use std::fmt::Write;
    const PIECES: &[&str] = &[
        "Retrieve the matching documents and summarize the response.",
        "SELECT account_id, sum(amount) FROM payments GROUP BY account_id;",
        "서울의 오늘 날씨는 어떤가요? 東京の気温を確認してください。",
        "fn bucket(value: u64) -> u64 { value.rotate_left(7) ^ 0xff }",
        r#"{"role":"user","content":"Show the pending requests."}"#,
        "Assurez-vous que le résumé conserve les unités et les dates.",
        "🚲 → 🚉 08:45 / station 17 / platform B",
        "GET /v1/search?q=latency&limit=20 HTTP/1.1",
    ];
    let mut state = (id as u64).wrapping_add(1);
    let mut text = format!("{id:x} ");
    while text.len() < limit {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        let piece = PIECES[(state >> 32) as usize % PIECES.len()];
        writeln!(text, "{piece} {:08x}", state as u32).unwrap();
    }
    text.truncate(clip(&text, limit).len());
    text
}

/// Repeat a text shape up to a UTF-8 byte limit.
pub fn repeated(sample: &str, limit: usize) -> String {
    let mut text = sample.repeat(limit.div_ceil(sample.len()));
    text.truncate(clip(&text, limit).len());
    text
}

/// A pre-serialized append-only conversation. The first request includes the
/// 8 KiB system prefix and the first turn. Each turn adds up to 1 KiB of text.
pub struct Conversation {
    text: String,
    ends: Vec<usize>,
}

impl Conversation {
    pub fn new(turns: usize) -> Self {
        let mut text = synthetic(0, 8192);
        let mut ends = Vec::with_capacity(turns);
        for turn in 1..=turns {
            text.push_str(&synthetic(turn, 1024));
            ends.push(text.len());
        }
        Self { text, ends }
    }

    pub fn requests(&self) -> impl Iterator<Item = (&str, &str)> {
        let mut start = 0;
        self.ends.iter().map(move |&end| {
            let suffix = &self.text[start..end];
            start = end;
            (&self.text[..end], suffix)
        })
    }
}

#[cfg(test)]
mod tests {
    use rstest::{fixture, rstest};

    use super::*;

    #[fixture]
    fn sample_conversation() -> Conversation {
        Conversation::new(8)
    }

    #[rstest]
    fn suffixes_reconstruct_the_full_conversation(sample_conversation: Conversation) {
        let mut history = String::new();
        for (request, suffix) in sample_conversation.requests() {
            history.push_str(suffix);
            assert_eq!(history, request);
        }
        assert!(history.starts_with(&synthetic(0, 8192)));
    }
}
