use tauri_build::{AppManifest, Attributes, WindowsAttributes, try_build};

/// Everything the page can call (S22). Each needs a permission of its own in
/// `capabilities/main.json`.
const COMMANDS: &[&str] = &["next_view", "picture", "act", "report"];

fn main() {
    let mut attributes = Attributes::new().app_manifest(AppManifest::new().commands(COMMANDS));
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        // Only for the tests, see `build.rs` of `rclinc-gui`.
        attributes = attributes.windows_attributes(WindowsAttributes::new_without_app_manifest());
        let directory = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
        println!("cargo::rustc-link-arg=/MANIFEST:EMBED");
        println!(
            "cargo::rustc-link-arg=/MANIFESTINPUT:{directory}\\..\\rclinc-gui\\windows\\rclinc-gui.manifest"
        );
    }
    if let Err(error) = try_build(attributes) {
        println!("cargo::error={error:#}");
    }
}
