use stopdividingbyfour::request_model;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let model = request_model("claude-sonnet-5-5").ok_or("unknown model")?;
    println!("{}", model.try_estimate_bytes(b"What is a token?")?);
    Ok(())
}
