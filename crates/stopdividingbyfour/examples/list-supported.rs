use stopdividingbyfour::{request_models, AudioCounter, ImageCounter, TextTokenizer};

fn main() {
    let tokenizers: Vec<_> = TextTokenizer::all().map(TextTokenizer::name).collect();
    println!("{tokenizers:?}");
    println!("{}", request_models().len());
    println!(
        "{} {}",
        ImageCounter::all().len(),
        AudioCounter::all().len()
    );
}
