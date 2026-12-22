use stopdividingbyfour::{image_dimensions, ImageDetail, Model};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The start of a 1 by 1 PNG. The dimensions are in the header.
    let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89";

    let dimensions = image_dimensions(png)?;
    println!("{} {}", dimensions.width, dimensions.height);
    let model = Model::from_id("gpt-4o")?;
    println!("{}", model.count_image_bytes(png, ImageDetail::Auto)?);
    Ok(())
}
