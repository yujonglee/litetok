use stopdividingbyfour::{providers::Estimator, CustomModel};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut model = CustomModel::new("claude-next", "claude-sonnet-5-5")?;
    model.framing.reply = 7;
    model.framing.tools.present = 310;

    let estimator = Estimator::builder().model(model).build()?;
    let estimate = estimator.estimate_messages(
        r#"{
            "model": "claude-next",
            "messages": [{ "role": "user", "content": "What is a token?" }]
        }"#,
    )?;
    println!("{}", estimate.total());
    Ok(())
}
