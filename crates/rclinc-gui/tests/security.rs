//! What can be checked about the security of the interface without a window. `window.rs` has
//! the part that needs one.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::{fs, path::Path, sync::Arc};

use rclinc_gui::{Screen, WINDOW, build, channel};
use rclinc_ui_model::View;
use serde_json::{Value, json};
use tauri::{
    WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder},
    webview::InvokeRequest,
};

fn file(path: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap()
}

fn config() -> Value {
    serde_json::from_str(&file("tauri.conf.json")).unwrap()
}

/// All files of the page: name and content.
fn page() -> Vec<(String, String)> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
    let files = fs::read_dir(directory).unwrap().map(|entry| {
        let entry = entry.unwrap();
        assert!(entry.file_type().unwrap().is_file(), "{entry:?}");
        let name = entry.file_name().into_string().unwrap();
        (name, fs::read_to_string(entry.path()).unwrap())
    });
    let files: Vec<_> = files.collect();
    let is_known = |name: &str| {
        [".html", ".css", ".js"]
            .iter()
            .any(|end| name.ends_with(end))
    };
    assert!(files.iter().all(|(name, _)| is_known(name)), "{files:?}");
    assert!(files.len() >= 3);
    files
}

/// The first word that must not be in `content`.
fn find<'a>(content: &str, words: &[&'a str]) -> Option<&'a str> {
    let content = content.to_lowercase();
    let mut words = words.iter();
    words
        .find(|word| content.contains(&word.to_lowercase()))
        .copied()
}

/// Whether there is an attribute such as `onclick="…"`.
fn has_event_attribute(content: &str) -> bool {
    content.split_whitespace().any(|word| {
        let name = word.split('=').next().unwrap_or_default();
        let name = name.trim_start_matches(|c: char| !c.is_ascii_alphabetic());
        word.contains('=') && name.starts_with("on") && name.len() > 2
    })
}

#[test]
fn invariant_s20_the_page_never_interprets_text() {
    const FORBIDDEN: [&str; 14] = [
        "innerHTML",
        "outerHTML",
        "insertAdjacentHTML",
        "setHTMLUnsafe",
        "document.write",
        "createContextualFragment",
        "DOMParser",
        "srcdoc",
        "eval(",
        "new Function",
        "javascript:",
        "import(",
        "http:",
        "https:",
    ];
    for (name, content) in page() {
        assert_eq!(find(&content, &FORBIDDEN), None, "in {name}");
        if name.ends_with(".html") {
            assert!(!has_event_attribute(&content), "in {name}");
            assert_eq!(find(&content, &["<style", " style="]), None, "in {name}");
            let scripts = content.matches("<script").count();
            assert_eq!(content.matches("<script src=\"").count(), scripts);
        }
    }
    // The checks see what they look for.
    assert!(has_event_attribute("<b onclick='x()'>") && !has_event_attribute("<b lang=en>"));
    assert_eq!(find("a.innerhtml = b", &FORBIDDEN), Some("innerHTML"));
}

#[test]
fn invariant_s20_the_policy_allows_nothing_but_our_own_files() {
    let security = &config()["app"]["security"];
    let expected = json!({
        "default-src": "'none'",
        "script-src": "'self'",
        "style-src": "'self'",
        "connect-src": "ipc: http://ipc.localhost",
        "base-uri": "'none'",
        "form-action": "'none'",
        "frame-ancestors": "'none'",
    });
    assert_eq!(security["csp"], expected);
    assert_eq!(security.get("devCsp"), None);
    assert_eq!(security.get("dangerousDisableAssetCspModification"), None);
}

#[test]
fn invariant_s21_the_page_keeps_nothing() {
    const FORBIDDEN: [&str; 7] = [
        "localStorage",
        "sessionStorage",
        "indexedDB",
        "cookie",
        "caches",
        "serviceWorker",
        "console.",
    ];
    for (name, content) in page() {
        assert_eq!(find(&content, &FORBIDDEN), None, "in {name}");
    }
    let windows = &config()["app"]["windows"];
    assert_eq!(windows.as_array().unwrap().len(), 1);
    assert_eq!(windows[0]["label"], WINDOW);
    assert_eq!(windows[0]["incognito"], true);
    assert_eq!(windows[0]["devtools"], false);
}

/// Everything the page can call.
const COMMANDS: [&str; 3] = ["next_view", "act", "report"];

#[test]
fn invariant_s22_the_page_can_only_call_the_listed_commands() {
    let files = Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities");
    assert_eq!(fs::read_dir(files).unwrap().count(), 1);
    let capability: Value = serde_json::from_str(&file("capabilities/main.json")).unwrap();
    let permissions = COMMANDS.map(|name| format!("allow-{}", name.replace('_', "-")));
    assert_eq!(capability["permissions"], json!(permissions));
    assert_eq!(capability["windows"], json!([WINDOW]));
    assert_eq!(capability.get("remote"), None);
    let used = &config()["app"]["security"]["capabilities"];
    assert_eq!(used, &json!(["main"]));
    let commands = COMMANDS.map(|name| format!("\"{name}\"")).join(", ");
    assert!(file("build.rs").contains(&format!("COMMANDS: &[&str] = &[{commands}];")));
}

#[test]
fn invariant_s22_no_plugin_offers_files_programs_or_the_network() {
    let lock = file("Cargo.lock");
    let names = lock
        .lines()
        .filter_map(|line| line.strip_prefix("name = \""));
    let plugins: Vec<_> = names
        .map(|name| name.trim_end_matches('"'))
        .filter(|name| name.starts_with("tauri-plugin-"))
        .collect();
    assert_eq!(plugins, [""; 0]);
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
    let view = View {
        page: "hello".to_owned(),
        ..View::default()
    };
    screen.show(view, false);
    let (inputs, _inbox) = channel();
    let app = build(mock_builder(), screen, inputs, None).unwrap();
    let window = WebviewWindowBuilder::new(&app, WINDOW, Default::default());
    let window = window.build().unwrap();

    let shown = call(&window, "next_view", json!({ "seen": 0 })).unwrap();
    assert_eq!(shown["view"]["page"], "hello");
    let done = json!({ "action": "Dismiss", "fields": {} });
    assert!(call(&window, "act", done).is_ok());
    let unknown = json!({ "action": { "Run": "something" }, "fields": {} });
    assert!(call(&window, "act", unknown).is_err());
    for command in [
        "plugin:event|listen",
        "plugin:window|close",
        "plugin:app|version",
        "plugin:path|resolve_directory",
        "plugin:webview|create_webview_window",
        "plugin:fs|read_file",
        "plugin:shell|execute",
        "something_else",
    ] {
        let refusal = call(&window, command, json!({})).unwrap_err();
        let refusal = refusal.to_string();
        let is_refused = refusal.contains("not allowed") || refusal.contains("not found");
        assert!(is_refused, "{command}: {refusal}");
    }
    let other = WebviewWindowBuilder::new(&app, "other", Default::default());
    let other = other.build().unwrap();
    assert!(call(&other, "next_view", json!({ "seen": 0 })).is_err());
}
