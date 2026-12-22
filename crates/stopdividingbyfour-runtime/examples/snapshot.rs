//! Emit the build-validated portable catalog for the registry publisher.
fn main() {
    println!(
        "{}",
        include_str!(concat!(env!("OUT_DIR"), "/snapshot.json"))
    );
}
