use stopdividingbyfour::{Error, TextTokenizer};

fn main() -> Result<(), Error> {
    let mut conversation = TextTokenizer::from_name("o200k_base")?.prefix();
    conversation.append("You are a helpful assistant.\n");
    conversation.append("What is a token?\n");

    let mut draft = conversation.clone();
    draft.append("A token is a piece of text.\n");

    println!("{} {}", conversation.estimate(), draft.estimate());
    Ok(())
}
