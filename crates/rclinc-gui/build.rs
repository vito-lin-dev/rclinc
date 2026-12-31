use tauri_build::{AppManifest, Attributes, WindowsAttributes, try_build};

/// Everything the page can call (S22). Each needs a permission of its own in
/// `capabilities/main.json`.
const COMMANDS: &[&str] = &["next_view", "picture", "act", "report"];

fn main() {
    let mut attributes = Attributes::new().app_manifest(AppManifest::new().commands(COMMANDS));
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        // Tauri would only add the manifest to the program. Without it, the tests do not
        // even start, because they load an old version of a system library.
        attributes = attributes.windows_attributes(WindowsAttributes::new_without_app_manifest());
        let directory = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
        println!("cargo::rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo::rustc-link-arg=/MANIFESTINPUT:{directory}\\windows\\rclinc-gui.manifest");
        println!("cargo::rerun-if-changed=windows/rclinc-gui.manifest");
    }
    if let Err(error) = try_build(attributes) {
        println!("cargo::error={error:#}");
    }
}
