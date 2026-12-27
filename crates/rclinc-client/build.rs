//! Finds out which commit this is built from, because all builds before a release have the same
//! version. Without git, or in a copy that is no repository, the commit is unknown. That is
//! never an error.

use std::{env, path::Path, process::Command};

const UNKNOWN: &str = "unknown";

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let (version, commit) = match commit() {
        Some(commit) => (format!("{version} ({commit})"), commit),
        None => (version, UNKNOWN.to_owned()),
    };
    println!("cargo::rustc-env=RCLINC_VERSION={version}");
    println!("cargo::rustc-env=RCLINC_COMMIT={commit}");
}

/// The first seven digits, as GitHub shows them.
fn commit() -> Option<String> {
    let own = env::var_os("CARGO_MANIFEST_DIR")?;
    let root = Path::new(&own).ancestors().nth(2)?;
    let git = |arguments: &[&str]| {
        let mut command = Command::new("git");
        let output = command.current_dir(root).args(arguments).output().ok()?;
        let text = String::from_utf8(output.stdout).ok()?;
        output.status.success().then(|| text.trim().to_owned())
    };
    // An unpacked archive may lie in the repository of something else.
    let repository = git(&["rev-parse", "--show-toplevel"])?;
    if Path::new(&repository).canonicalize().ok()? != root.canonicalize().ok()? {
        return None;
    }
    // Both change with every commit and with every change of the branch, if they exist.
    for file in ["HEAD", "logs/HEAD"] {
        let path = root.join(git(&["rev-parse", "--git-path", file])?);
        if path.exists() {
            println!("cargo::rerun-if-changed={}", path.display());
        }
    }
    let commit = git(&["rev-parse", "HEAD"])?;
    let is_commit = commit.bytes().all(|digit| digit.is_ascii_hexdigit());
    commit.get(..7).filter(|_| is_commit).map(str::to_owned)
}
