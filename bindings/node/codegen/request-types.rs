//! build-types.js runs this exporter to recover the input bodies behind the addon's JSON strings.
use specta::{ts, DefOpts, Type, TypeDefs};
use stopdividingbyfour::providers::{ChatCompletions, Messages, Responses};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut types = TypeDefs::default();
    for body in [
        Messages::reference,
        ChatCompletions::reference,
        Responses::reference,
    ] {
        body(
            DefOpts {
                type_map: &mut types,
                parent_inline: false,
            },
            &[],
        )?;
    }
    let mut definitions: Vec<_> = types.values().flatten().collect();
    definitions.sort_by_key(|ty| ty.name);
    for ty in definitions {
        if ty.name != "object" {
            println!("{}", ts::export_datatype(&Default::default(), ty)?);
        }
    }
    Ok(())
}
