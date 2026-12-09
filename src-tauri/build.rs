fn main() {
    tauri_build::build();
    // tauri-build gives only the app binary its Windows manifest. Without one
    // the bindings example loads comctl32 v5 and can't start
    // (STATUS_ENTRYPOINT_NOT_FOUND), so it gets Common Controls 6 too.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-examples=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-examples=/MANIFESTDEPENDENCY:type='win32' \
             name='Microsoft.Windows.Common-Controls' version='6.0.0.0' \
             processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
        );
    }
}
