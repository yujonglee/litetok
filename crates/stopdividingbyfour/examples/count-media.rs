use stopdividingbyfour::{AudioCounter, ImageCounter, ImageDetail};

fn main() -> Result<(), stopdividingbyfour::Error> {
    let image = ImageCounter::from_model("gpt-4o")?;
    println!("{}", image.count_dims(1024, 768, ImageDetail::Auto)?);
    println!("{}", image.count_dims(1024, 768, ImageDetail::Low)?);

    let audio = AudioCounter::from_name("openai-audio-10tps")?;
    println!("{}", audio.count_ms(30_000));
    Ok(())
}
