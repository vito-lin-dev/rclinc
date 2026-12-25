//! What `rclinc-background` does: run the daemon without a window, and start it again
//! after a failure. Only Windows needs it; launchd and systemd do both themselves.

use std::{
    env,
    fs::File,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::Duration,
};

use anyhow::Context;
use rclinc_clipboard::{platform, service::LOG_FILE};

use crate::service;

/// The same time as in the settings for systemd.
const PAUSE: Duration = Duration::from_secs(10);

/// Runs the daemon for the data directory given as the only argument, until it ends
/// regularly or the service has been removed.
pub fn main() -> anyhow::Result<()> {
    let data_dir = env::args_os().nth(1).map(PathBuf::from);
    let data_dir = data_dir.context("usage: rclinc-background <data directory>")?;
    let own = env::current_exe().context("cannot find this program")?;
    let program = own.with_file_name(format!("rclinc{}", env::consts::EXE_SUFFIX));
    while !run_daemon(&program, &data_dir)?
        && service::is_installed(&service::describe(&data_dir, program.clone())?)?
    {
        thread::sleep(PAUSE);
    }
    Ok(())
}

/// Returns whether the daemon ended regularly.
fn run_daemon(program: &Path, data_dir: &Path) -> anyhow::Result<bool> {
    let log = data_dir.join(LOG_FILE);
    let log = File::options().create(true).append(true).open(log)?;
    let mut command = Command::new(program);
    command.arg("--data-dir").arg(data_dir).arg("daemon");
    command.stdin(Stdio::null()).stdout(Stdio::null());
    platform::without_window(command.stderr(log));
    Ok(command.status()?.success())
}
