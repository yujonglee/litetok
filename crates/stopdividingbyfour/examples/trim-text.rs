use stopdividingbyfour::{Error, TextTokenizer};

fn newest_that_fit<'a>(
    tokenizer: TextTokenizer,
    messages: &'a [&'a str],
    limit: usize,
) -> &'a [&'a str] {
    let mut used = 0;
    let mut start = messages.len();
    for message in messages.iter().rev() {
        used += tokenizer.count_estimate(*message);
        if used > limit {
            break;
        }
        start -= 1;
    }
    &messages[start..]
}

fn main() -> Result<(), Error> {
    let tokenizer = TextTokenizer::from_name("o200k_base")?;
    let messages = ["A long introduction.", "Hello!", "Hi there."];
    println!("{:?}", newest_that_fit(tokenizer, &messages, 8));
    Ok(())
}
