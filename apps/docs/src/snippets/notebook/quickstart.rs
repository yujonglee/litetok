use stopdividingbyfour::TextTokenizer;

let tokenizer = TextTokenizer::from_name("o200k_base")?;
let n = tokenizer.count_estimate("Hello, world!");
