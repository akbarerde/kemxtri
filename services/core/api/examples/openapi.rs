use std::{fs, path::Path};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../contracts/openapi/core.v1.json");
    fs::create_dir_all(output.parent().expect("snapshot directory"))?;
    let document = kemxtri_core_api::rest::openapi().to_pretty_json()?;
    fs::write(output, document + "\n")?;
    Ok(())
}
