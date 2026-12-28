//! `rclinc check-update`. The daemon never asks anybody for this (D73).

use anyhow::bail;
use rclinc_update::{Checker, DOWNLOADS, Problem, Version};

use crate::json;

/// Asks which version is the newest, and says how `own` compares to it.
pub(crate) async fn check(checker: &Checker, own: Version, json: bool) -> anyhow::Result<String> {
    let newest = match checker.newest().await {
        Ok(newest) => newest,
        Err(problem) => bail!("cannot look for a new version: {}", describe(problem)),
    };
    if json {
        return Ok(format!("{}\n", json::update(own, newest)));
    }
    let newest = match newest {
        Some(newest) if newest > own => format!("{newest}, newer than this one"),
        Some(newest) if newest < own => format!("{newest}, older than this one"),
        Some(newest) => format!("{newest}, the same as this one"),
        None => "has no version number that this program understands".to_owned(),
    };
    Ok(format!(
        "this       {own}\nnewest     {newest}\ndownload   {DOWNLOADS}\n"
    ))
}

fn describe(problem: Problem) -> &'static str {
    match problem {
        Problem::Offline => "GitHub cannot be reached",
        Problem::TooSlow => "GitHub does not answer",
        Problem::TooMany => {
            "GitHub has had too many requests from this network, so try again in an hour"
        }
        Problem::NoRelease => "GitHub knows of no released version",
        Problem::Strange => "the answer of GitHub is not as expected",
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use rclinc_update::fake::{FakeServer, answer, release};
    use serde_json::{Value, json};

    use super::*;

    const PATIENCE: Duration = Duration::from_secs(20);

    async fn told(answer: Vec<u8>, json: bool) -> anyhow::Result<String> {
        let server = FakeServer::start(answer).await.unwrap();
        let checker = Checker::at(&server.url(), PATIENCE);
        check(&checker, "0.1.1".parse().unwrap(), json).await
    }

    #[tokio::test]
    async fn both_versions_and_the_download_page_are_shown() {
        for (tag, words) in [
            ("v0.1.2", "0.1.2, newer than this one"),
            ("v0.1.1", "0.1.1, the same as this one"),
            ("v0.1.0", "0.1.0, older than this one"),
            (
                "v0.2.0-rc.1",
                "has no version number that this program understands",
            ),
        ] {
            let expected = format!(
                "this       0.1.1\nnewest     {words}\n\
                 download   https://github.com/vito-lin-dev/rclinc/releases/latest\n"
            );
            assert_eq!(told(release(tag), false).await.unwrap(), expected);
        }
    }

    #[tokio::test]
    async fn scripts_get_the_same() {
        for (tag, latest, is_newer) in [
            ("v0.1.2", json!("0.1.2"), true),
            ("v0.1.1", json!("0.1.1"), false),
            ("nonsense", Value::Null, false),
        ] {
            let text = told(release(tag), true).await.unwrap();
            assert_eq!(text.lines().count(), 1);
            let expected = json!({
                "schema": 1,
                "current": "0.1.1",
                "latest": latest,
                "update_available": is_newer,
                "download": "https://github.com/vito-lin-dev/rclinc/releases/latest",
            });
            assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), expected);
        }
    }

    #[tokio::test]
    async fn a_failure_says_why() {
        for (status, words) in [
            ("403 Forbidden", "too many requests"),
            ("429 Too Many Requests", "too many requests"),
            ("404 Not Found", "no released version"),
            ("200 OK", "not as expected"),
        ] {
            let error = told(answer(status, "EVIL"), true).await.unwrap_err();
            let text = format!("{error:#}");
            assert!(text.starts_with("cannot look for a new version: "));
            assert!(text.contains(words) && !text.contains("EVIL"), "{text}");
        }
        for (problem, words) in [
            (Problem::Offline, "cannot be reached"),
            (Problem::TooSlow, "does not answer"),
        ] {
            assert!(describe(problem).contains(words));
        }
    }

    #[tokio::test]
    async fn invariant_s24_nothing_else_of_the_answer_is_shown() {
        for json in [false, true] {
            for tag in ["v9.9.9", "https://evil.example/v9.9.9", "\u{1b}[31m"] {
                let text = told(release(tag), json).await.unwrap();
                assert!(!text.to_lowercase().contains("evil"), "{text}");
                assert!(!text.contains('\u{1b}'), "{text}");
            }
        }
    }

    /// D73: whoever reads the daemon's part finds no way to GitHub, and this file is only
    /// used by the command.
    #[test]
    fn only_the_command_asks_for_new_versions() {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
        let mut uses = Vec::new();
        for file in std::fs::read_dir(directory).unwrap() {
            let path = file.unwrap().path();
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let words = ["rclinc_update", "update::", "api.github.com", "reqwest"];
            if words.iter().any(|word| text.contains(word)) {
                uses.push(name);
            }
        }
        uses.sort_unstable();
        assert_eq!(uses, ["cli.rs", "json.rs", "update.rs"]);
        // Git may have written it with the line endings of Windows.
        let commands = include_str!("cli.rs").replace('\r', "");
        assert_eq!(commands.matches("update::check(").count(), 1);
        let (_, daemon) = commands.split_once("async fn run_daemon(").unwrap();
        let (daemon, _) = daemon.split_once("\n}\n").unwrap();
        assert!(!daemon.contains("update"));
    }
}
