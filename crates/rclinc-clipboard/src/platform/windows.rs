//! Named pipe and termination on Windows.

use std::{io, path::Path};

use interprocess::{
    local_socket::{
        GenericFilePath, ListenerOptions, Name, ToFsName,
        tokio::{Listener, Stream, prelude::*},
    },
    os::windows::{local_socket::ListenerOptionsExt, security_descriptor::SecurityDescriptor},
};
use sha2::{Digest, Sha256};

/// A connection between command line and daemon.
pub type ControlStream = Stream;

/// Protected access list with a single entry: full access for the owner of the
/// pipe, which is the user running the daemon.
const OWNER_ONLY: &str = "D:P(A;;GA;;;OW)";

/// Accepts connections from the command line.
#[derive(Debug)]
pub struct ControlListener(Listener);

/// Pipes have no place in the file system, so the name is derived from the
/// data directory.
fn pipe_name(data_dir: &Path) -> io::Result<Name<'static>> {
    let directory = data_dir.canonicalize()?;
    let digest = Sha256::digest(directory.as_os_str().as_encoded_bytes());
    let suffix: String = digest.iter().take(16).map(|b| format!("{b:02x}")).collect();
    format!(r"\\.\pipe\rclinc-{suffix}").to_fs_name::<GenericFilePath>()
}

impl ControlListener {
    /// Starts listening. The caller must hold the lock on `data_dir`.
    pub fn bind(data_dir: &Path) -> io::Result<Self> {
        let access = widestring::U16CString::from_str(OWNER_ONLY)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
        ListenerOptions::new()
            .name(pipe_name(data_dir)?)
            .security_descriptor(SecurityDescriptor::deserialize(&access)?)
            .create_tokio()
            .map(Self)
    }

    /// Waits for the next connection.
    pub async fn accept(&self) -> io::Result<ControlStream> {
        self.0.accept().await
    }
}

/// Connects to the daemon using `data_dir`.
pub async fn connect_control(data_dir: &Path) -> io::Result<ControlStream> {
    Stream::connect(pipe_name(data_dir)?).await
}

/// Windows cannot flush directories; renaming is journalled by the file system.
pub fn sync_directory(_directory: &Path) -> io::Result<()> {
    Ok(())
}

/// Completes when the process is asked to end.
pub async fn terminated() -> io::Result<()> {
    tokio::signal::ctrl_c().await
}
