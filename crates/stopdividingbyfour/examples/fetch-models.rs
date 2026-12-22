use stopdividingbyfour::providers::{Estimator, Registry};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut builder = Estimator::builder();
    match Registry::fetch() {
        Ok(registry) => builder = builder.registry(registry),
        Err(error) => eprintln!("Using the built-in data: {error}"),
    }

    let estimator = builder.build()?;
    println!("{:?}", estimator.registry_version());
    Ok(())
}
