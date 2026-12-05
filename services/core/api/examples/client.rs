use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../packages/api-client/src/commands.gen.ts");
    kemxtri_core_api::rpc::export_client(&path)
}
