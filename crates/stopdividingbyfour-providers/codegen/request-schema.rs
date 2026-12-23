//! Generate the shared input contract for the Python and JavaScript bindings.
use schemars::{generate::SchemaSettings, JsonSchema};
use std::{env, fs, path::PathBuf};
use stopdividingbyfour_providers::{ChatCompletions, Messages, Responses};

#[derive(JsonSchema)]
#[schemars(untagged)]
#[expect(
    dead_code,
    reason = "collect the three request definitions in one schema"
)]
enum Request {
    Messages(Messages),
    ChatCompletions(ChatCompletions),
    Responses(Responses),
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let schema = SchemaSettings::draft07()
        .into_generator()
        .into_root_schema_for::<Request>();
    let dir = PathBuf::from(env::args_os().nth(1).expect("output directory"));
    fs::create_dir_all(&dir)?;
    fs::write(
        dir.join("requests.json"),
        serde_json::to_string_pretty(&schema)?,
    )?;
    Ok(())
}
