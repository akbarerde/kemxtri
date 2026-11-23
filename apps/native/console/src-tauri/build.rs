use std::path::Path;

fn main() {
    // Tauri embeds the Common Controls v6 manifest only in the app binary, so
    // `cargo test` executables fail to load with STATUS_ENTRYPOINT_NOT_FOUND
    // (TaskDialogIndirect). Disable Tauri's copy and embed the same manifest
    // in every binary this package links: the app and its test harnesses.
    let windows = tauri_build::WindowsAttributes::new_without_app_manifest();
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .expect("failed to run tauri-build");

    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("windows-app-manifest.xml");
        println!("cargo:rerun-if-changed={}", manifest.display());
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
    }
}
