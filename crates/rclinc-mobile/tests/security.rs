//! What can be checked about the security of the app for Android on any computer. The page itself
//! is that of `rclinc-gui`, whose tests look at it (S20).
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use rclinc_mobile_lib::{Test, WINDOW, build};
use rclinc_shell::{Screen, channel};
use rclinc_ui_model::View;
use serde_json::{Value, json};
use tauri::{
    WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder},
    webview::InvokeRequest,
};

const ANDROID: &str = "gen/android/app/src/main";

fn path(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

/// Git may give the files the line ends of Windows.
fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap().replace("\r\n", "\n")
}

fn file(name: &str) -> String {
    read(&path(name))
}

fn config(name: &str) -> Value {
    serde_json::from_str(&file(name)).unwrap()
}

/// The values of all attributes with this name.
fn values<'a>(text: &'a str, attribute: &str) -> Vec<&'a str> {
    let start = format!("{attribute}=\"");
    let parts = text.split(&start).skip(1);
    parts.map(|part| part.split('"').next().unwrap()).collect()
}

/// Our own code in Kotlin: path and content. What Tauri generates is not there.
fn kotlin() -> Vec<(PathBuf, String)> {
    fn collect(directory: &Path, files: &mut Vec<(PathBuf, String)>) {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if path.file_name().unwrap() != "generated" {
                    collect(&path, files);
                }
            } else if path.extension().is_some_and(|end| end == "kt") {
                let content = read(&path);
                files.push((path, content));
            }
        }
    }
    let mut files = Vec::new();
    collect(&path(ANDROID), &mut files);
    assert!(files.len() >= 4);
    files
}

#[test]
fn invariant_s20_the_policy_is_the_same_as_on_computers() {
    let (ours, theirs) = (
        config("tauri.conf.json"),
        config("../rclinc-gui/tauri.conf.json"),
    );
    assert_eq!(ours["app"]["security"], theirs["app"]["security"]);
    assert_eq!(ours["identifier"], theirs["identifier"]);
    assert_eq!(ours["build"]["frontendDist"], "../rclinc-gui/ui");
}

#[test]
fn invariant_s21_the_page_keeps_nothing() {
    let windows = &config("tauri.conf.json")["app"]["windows"];
    assert_eq!(windows.as_array().unwrap().len(), 1);
    assert_eq!(windows[0]["label"], WINDOW);
    assert_eq!(windows[0]["incognito"], true);
    assert_eq!(windows[0]["devtools"], false);
    let activity = kotlin()
        .into_iter()
        .find(|(path, _)| path.ends_with("MainActivity.kt"));
    let activity = activity.unwrap().1;
    for setting in [
        "domStorageEnabled = false",
        "cacheMode = WebSettings.LOAD_NO_CACHE",
    ] {
        assert!(activity.contains(setting), "{setting}");
    }
}

#[test]
fn invariant_s22_the_page_can_only_call_the_listed_commands() {
    const COMMANDS: [&str; 4] = ["next_view", "picture", "act", "report"];
    assert_eq!(fs::read_dir(path("capabilities")).unwrap().count(), 1);
    let capability = config("capabilities/main.json");
    let permissions = COMMANDS.map(|name| format!("allow-{}", name.replace('_', "-")));
    assert_eq!(capability["permissions"], json!(permissions));
    assert_eq!(capability["windows"], json!([WINDOW]));
    assert_eq!(capability.get("remote"), None);
    let commands = COMMANDS.map(|name| format!("\"{name}\"")).join(", ");
    assert!(file("build.rs").contains(&format!("COMMANDS: &[&str] = &[{commands}];")));
}

#[test]
fn invariant_s22_android_gives_the_page_nothing_else() {
    let mut all = String::new();
    for (path, content) in kotlin() {
        // That would be a second way from the page into the app.
        for forbidden in [
            "addJavascriptInterface",
            "@JavascriptInterface",
            "WebMessage",
        ] {
            assert!(!content.contains(forbidden), "{forbidden} in {path:?}");
        }
        all.push_str(&content);
    }
    for setting in [
        "allowFileAccess = false",
        "allowContentAccess = false",
        "setGeolocationEnabled(false)",
        "javaScriptCanOpenWindowsAutomatically = false",
    ] {
        assert!(all.contains(setting), "{setting}");
    }
}

/// Everything the app may do. Whoever adds something here has to say why in docs/ANDROID.md.
#[test]
fn the_manifest_asks_for_no_more_than_it_has_to() {
    let manifest = file(&format!("{ANDROID}/AndroidManifest.xml"));
    let permissions: Vec<_> = values(&manifest, "android:name")
        .into_iter()
        .filter_map(|name| name.strip_prefix("android.permission."))
        .collect();
    assert_eq!(
        permissions,
        [
            "INTERNET",
            "ACCESS_NETWORK_STATE",
            "CHANGE_WIFI_MULTICAST_STATE",
            "ACCESS_LOCAL_NETWORK",
            "CAMERA",
            "FOREGROUND_SERVICE",
            "FOREGROUND_SERVICE_CONNECTED_DEVICE",
            "POST_NOTIFICATIONS",
        ]
    );
    let reasons = file("../../docs/ANDROID.md");
    for permission in permissions {
        let row = format!("| `{permission}` |");
        assert!(reasons.contains(&row), "no reason for {permission}");
    }
    assert!(
        !manifest.contains("android:scheme"),
        "nothing opens the app with a link (D89)"
    );
    assert_eq!(values(&manifest, "android:usesCleartextTraffic"), ["false"]);
    assert_eq!(values(&manifest, "android:allowBackup"), ["false"]);
    assert!(!manifest.contains("FileProvider"));
}

/// Neither backups nor the transfer to a new phone contain anything of this app.
#[test]
fn invariant_s32_nothing_is_part_of_a_backup() {
    let manifest = file(&format!("{ANDROID}/AndroidManifest.xml"));
    assert_eq!(values(&manifest, "android:allowBackup"), ["false"]);
    assert_eq!(values(&manifest, "android:fullBackupContent"), ["false"]);
    assert_eq!(
        values(&manifest, "android:dataExtractionRules"),
        ["@xml/backup"]
    );
    let rules = file(&format!("{ANDROID}/res/xml/backup.xml"));
    assert!(!rules.contains("<include"));
    for part in ["<cloud-backup", "<device-transfer"] {
        let (_, rest) = rules.split_once(part).unwrap();
        let end = part.replace('<', "</");
        let rules = rest.split_once(&end).unwrap().0;
        for domain in ["root", "file", "database", "sharedpref", "external"] {
            let excluded = format!("<exclude domain=\"{domain}\"");
            assert!(rules.contains(&excluded), "{domain} in {part}");
        }
    }
    let kotlin = kotlin();
    let app = kotlin
        .iter()
        .find(|(path, _)| path.ends_with("RclincApp.kt"));
    assert!(
        app.unwrap()
            .1
            .contains("File(noBackupFilesDir, \"rclinc\")")
    );
}

#[test]
fn invariant_s33_the_system_takes_no_pictures_of_the_window() {
    let mut windows = 0;
    for (path, content) in kotlin() {
        // Whoever opens another window has to protect it as well.
        let is_activity = content.contains("Activity() {");
        // What is built on another window of ours gets that from there.
        let is_covered = content.contains(": ResultActivity() {");
        for is_window in [is_activity && !is_covered, content.contains("Dialog(")] {
            if is_window {
                windows += 1;
                let protects = content.contains("addFlags(WindowManager.LayoutParams.FLAG_SECURE)");
                assert!(protects, "{path:?}");
            }
        }
        assert!(!content.contains("clearFlags"), "{path:?}");
    }
    assert_eq!(windows, 3);
}

fn call(window: &WebviewWindow<MockRuntime>, command: &str, body: Value) -> Result<Value, Value> {
    let url = if cfg!(windows) {
        "http://tauri.localhost"
    } else {
        "tauri://localhost"
    };
    let request = InvokeRequest {
        cmd: command.to_owned(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: url.parse().unwrap(),
        body: InvokeBody::Json(body),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.to_owned(),
    };
    get_ipc_response(window, request).map(|body| body.deserialize().unwrap())
}

#[test]
fn invariant_s22_tauri_refuses_everything_else() {
    let screen = Arc::new(Screen::default());
    screen.show(View::default(), false);
    let (inputs, _inbox) = channel();
    let app = build(mock_builder(), screen, inputs, Test::None).unwrap();
    let window = WebviewWindowBuilder::new(&app, WINDOW, Default::default());
    let window = window.build().unwrap();
    assert!(call(&window, "next_view", json!({ "seen": 0 })).is_ok());
    for command in [
        "plugin:event|listen",
        "plugin:app|version",
        "plugin:app|exit",
        "plugin:path|resolve_directory",
        "something_else",
    ] {
        let refusal = call(&window, command, json!({})).unwrap_err().to_string();
        let is_refused = refusal.contains("not allowed") || refusal.contains("not found");
        assert!(is_refused, "{command}: {refusal}");
    }
}

/// Other apps and the system reach nothing but the window and the three ways to send. That is also
/// checked with the finished APK, in scripts/check-android.sh.
#[test]
fn invariant_s35_only_what_has_to_be_is_open_to_others() {
    let manifest = file(&format!("{ANDROID}/AndroidManifest.xml"));
    let mut open = Vec::new();
    for kind in ["activity", "service", "receiver", "provider"] {
        for part in manifest.split(&format!("<{kind}\n")).skip(1) {
            let head = part.split('>').next().unwrap();
            if head.contains("tools:node=\"remove\"") {
                continue;
            }
            let name = values(head, "android:name")[0];
            match values(head, "android:exported")[..] {
                ["true"] => open.push((name, head.to_owned())),
                ["false"] => {}
                _ => panic!("{name} does not say whether others may use it"),
            }
        }
    }
    let names: Vec<_> = open.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, [".MainActivity", ".SendActivity", ".SendTile"]);
    // Only the system may bind to the tile.
    let permission = "android:permission=\"android.permission.BIND_QUICK_SETTINGS_TILE\"";
    assert!(open[2].1.contains(permission));
    // What others can open gives nothing back, and only our own window reads the clipboard.
    for (path, code) in kotlin() {
        assert!(!code.contains("setResult"), "{path:?}");
        let reads = code.contains("clipboard.read()") || code.contains("primaryClip\n");
        let may_read = ["Clipboard.kt", "ClipActivity.kt", "Phone.kt"];
        let name = path.file_name().unwrap().to_str().unwrap();
        assert!(!reads || may_read.contains(&name), "{path:?}");
    }
}

/// As on computers, the only page that the app opens is the one with the newest release.
#[test]
fn only_the_page_with_the_downloads_opens_in_a_browser() {
    let mut pages = Vec::new();
    for (_, code) in kotlin() {
        let parts = code.split('"').map(str::to_owned);
        pages.extend(parts.filter(|part| part.starts_with("http")));
    }
    assert_eq!(pages, [rclinc_update::DOWNLOADS]);
}
