use stopdividingbyfour::{Error, TextTokenizer};

fn main() -> Result<(), Error> {
    let by_name = TextTokenizer::from_name("o200k_base")?;
    let by_model = TextTokenizer::from_model("gpt-4o")?;

    println!("{}", by_name.count_estimate("Hello, world!"));
    println!("{}", by_model.name());
    Ok(())
}
