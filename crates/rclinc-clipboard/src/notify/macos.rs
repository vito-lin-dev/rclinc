//! macOS lets programs without an app bundle show notifications through AppleScript.

use super::Notice;

/// The script. The texts are its arguments, as `man osascript` describes, so nothing in
/// them can be taken for a part of it.
const SCRIPT: [&str; 3] = [
    "on run argv",
    "display notification (item 2 of argv) with title \"rclinc\" subtitle (item 1 of argv)",
    "end run",
];

fn arguments(notice: &Notice) -> Vec<&str> {
    let lines = SCRIPT.iter().flat_map(|line| ["-e", line]);
    let texts = ["--", notice.title, &notice.body];
    lines.chain(texts).collect()
}

#[cfg(target_os = "macos")]
pub(super) fn send(notice: &Notice) -> Result<(), String> {
    let output = std::process::Command::new("/usr/bin/osascript")
        .args(arguments(notice))
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|error| format!("cannot run osascript: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let errors = String::from_utf8_lossy(&output.stderr);
    Err(format!("osascript failed: {}", errors.trim()))
}

#[cfg(test)]
mod tests {
    use super::{super::tests::notice, *};

    #[test]
    fn invariant_s19_names_are_only_arguments_of_the_script() {
        let notice = notice();
        let mut harmless = notice.clone();
        harmless.body = "laptop was added.".to_owned();
        let (attacked, usual) = (arguments(&notice), arguments(&harmless));
        // Nothing but the last argument differs, and that is the text itself.
        assert_eq!(attacked.len(), usual.len());
        assert_eq!(attacked[..attacked.len() - 1], usual[..usual.len() - 1]);
        assert_eq!(attacked.last(), Some(&notice.body.as_str()));
        // Everything before `--` is the script, which never changes.
        let end = attacked.iter().position(|text| *text == "--").unwrap();
        let script = ["-e", SCRIPT[0], "-e", SCRIPT[1], "-e", SCRIPT[2]];
        assert_eq!(attacked[..end], script);
    }

    /// What AppleScript makes of the arguments, without showing a notification.
    #[cfg(target_os = "macos")]
    #[test]
    fn invariant_s19_applescript_gets_the_texts_unchanged() {
        let notice = notice();
        let mut arguments = arguments(&notice);
        arguments[3] = "return (item 1 of argv) & \"|\" & (item 2 of argv)";
        let output = std::process::Command::new("/usr/bin/osascript")
            .args(arguments)
            .output()
            .unwrap();
        let printed = String::from_utf8(output.stdout).unwrap();
        let expected = format!("{}|{}\n", notice.title, notice.body);
        assert_eq!(printed, expected);
    }
}
