use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../packages/sdk/api-client/src/rpc/commands.gen.ts");
    kemxtri_api::rpc::export_client(&path)
}
