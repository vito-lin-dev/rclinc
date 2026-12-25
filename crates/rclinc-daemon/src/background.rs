//! What `rclinc-background` does: run the daemon without a window, and start it again
//! after a failure. Only Windows needs it; launchd and systemd do both themselves.

use std::{
    env,
    fs::File,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

use anyhow::Context;
use rclinc_clipboard::{platform, service::LOG_FILE};

use crate::service;

/// How often to look during the pause after a failure whether it is still needed, once a
/// second. Together they are the same time as in the settings for systemd.
const LOOKS: u32 = 10;

/// Runs the daemon for the data directory given as the only argument, until it ends
/// regularly or this launcher is no longer needed.
pub fn main() -> anyhow::Result<()> {
    let data_dir = env::args_os().nth(1).map(PathBuf::from);
    let data_dir = data_dir.context("usage: rclinc-background <data directory>")?;
    let own = env::current_exe().context("cannot find this program")?;
    let program = own.with_file_name(format!("rclinc{}", env::consts::EXE_SUFFIX));
    // Not needed after the service was removed, nor when another daemon is running, for
    // example that of a new launcher after `service install --replace`.
    let is_needed =
        async || service::exists(&data_dir) != Some(false) && !service::is_running(&data_dir).await;
    let run = || run_daemon(&program, &data_dir);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(supervise(run, is_needed))
}

async fn supervise(
    mut run: impl FnMut() -> anyhow::Result<bool>,
    is_needed: impl AsyncFn() -> bool,
) -> anyhow::Result<()> {
    while !run()? {
        for _ in 0..LOOKS {
            tokio::time::sleep(Duration::from_secs(1)).await;
            if !is_needed().await {
                return Ok(());
            }
        }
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

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use tokio::time::Instant;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_failed_daemon_starts_again_only_while_it_is_needed() {
        let (start, runs) = (Instant::now(), Cell::new(0));
        let run = |succeeds_at| {
            let runs = &runs;
            move || {
                runs.set(runs.get() + 1);
                anyhow::Ok(runs.get() == succeeds_at)
            }
        };
        supervise(run(3), async || true).await.unwrap();
        assert_eq!((runs.get(), start.elapsed()), (3, Duration::from_secs(20)));

        // Removed during the pause: it must not start the daemon once more.
        let start = Instant::now();
        runs.set(0);
        let is_needed = async || start.elapsed() < Duration::from_secs(4);
        supervise(run(9), is_needed).await.unwrap();
        assert_eq!((runs.get(), start.elapsed()), (1, Duration::from_secs(4)));
    }
}
