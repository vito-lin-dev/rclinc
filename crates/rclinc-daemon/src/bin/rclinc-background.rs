//! Starts the daemon at login on Windows, without a window. See `background.rs`.
#![forbid(unsafe_code)]
// Ignored on all other systems.
#![windows_subsystem = "windows"]

fn main() -> anyhow::Result<()> {
    rclinc_daemon::background::main()
}
