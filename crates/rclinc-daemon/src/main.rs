//! The `rclinc` executable.
#![forbid(unsafe_code)]

fn main() -> anyhow::Result<()> {
    rclinc_daemon::cli::main()
}
