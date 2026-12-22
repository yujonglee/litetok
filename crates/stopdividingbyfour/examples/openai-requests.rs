use stopdividingbyfour::providers::{estimate_chat_completions, estimate_responses, Error};

fn main() -> Result<(), Error> {
    let chat = estimate_chat_completions(
        r#"{
            "model": "gpt-4o",
            "messages": [{ "role": "user", "content": "What is a token?" }]
        }"#,
    )?;
    let response = estimate_responses(r#"{ "model": "gpt-4o", "input": "What is a token?" }"#)?;

    println!("{} {}", chat.total(), response.total());
    Ok(())
}
