use stopdividingbyfour::providers::{estimate_messages, Error};

fn main() -> Result<(), Error> {
    let body = r#"{
        "model": "claude-sonnet-5-5",
        "max_tokens": 1024,
        "system": "Answer in one sentence.",
        "messages": [{ "role": "user", "content": "What is a token?" }]
    }"#;

    let estimate = estimate_messages(body)?;
    let overhead = estimate.tokens.overhead;
    println!("{} {overhead} {}", estimate.total(), estimate.calibrated);
    Ok(())
}
