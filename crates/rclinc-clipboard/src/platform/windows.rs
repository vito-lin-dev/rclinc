//! Named pipe, private files and termination on Windows.

pub mod access;

use std::{
    io,
    path::Path,
    time::{Duration, Instant},
};

use interprocess::{
    local_socket::{
        GenericFilePath, ListenerOptions, Name, ToFsName,
        tokio::{Listener, Stream, prelude::*},
    },
    os::windows::local_socket::ListenerOptionsExt,
};
use sha2::{Digest, Sha256};

pub use access::create_private_file;

/// How long to wait for the pipe of a daemon that has just stopped.
const PATIENCE: Duration = Duration::from_secs(2);

/// A connection between command line and daemon.
pub type ControlStream = Stream;

/// Accepts connections from the command line.
#[derive(Debug)]
pub struct ControlListener(Listener);

/// Pipes have no place in the file system, so the name is derived from the
/// data directory.
fn pipe_path(data_dir: &Path) -> io::Result<String> {
    let directory = data_dir.canonicalize()?;
    let digest = Sha256::digest(directory.as_os_str().as_encoded_bytes());
    let suffix: String = digest.iter().take(16).map(|b| format!("{b:02x}")).collect();
    Ok(format!(r"\\.\pipe\rclinc-{suffix}"))
}

fn pipe_name(data_dir: &Path) -> io::Result<Name<'static>> {
    pipe_path(data_dir)?.to_fs_name::<GenericFilePath>()
}

impl ControlListener {
    /// Starts listening. The caller must hold the lock on `data_dir`.
    ///
    /// Windows refuses access as long as the name is in use. That can be the last
    /// connection of the previous daemon, which exists until both sides have closed it.
    /// If it is somebody else, this fails after a moment.
    pub async fn bind(data_dir: &Path) -> io::Result<Self> {
        let started = Instant::now();
        loop {
            match Self::bind_now(data_dir) {
                Err(error)
                    if error.kind() == io::ErrorKind::PermissionDenied
                        && started.elapsed() < PATIENCE => {}
                result => return result,
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    fn bind_now(data_dir: &Path) -> io::Result<Self> {
        ListenerOptions::new()
            .name(pipe_name(data_dir)?)
            .security_descriptor(access::current_user_only()?)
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

#[cfg(test)]
mod tests {
    use std::fs::File;

    use super::*;
    use access::AccessList;

    #[tokio::test]
    async fn invariant_s11_control_pipe_is_private() {
        let data_dir = tempfile::tempdir().unwrap();
        let listener = ControlListener::bind(data_dir.path()).await.unwrap();
        let accept = tokio::spawn(async move { listener.accept().await.map(|_| listener) });
        let pipe = File::options()
            .read(true)
            .write(true)
            .open(pipe_path(data_dir.path()).unwrap())
            .unwrap();
        let list = AccessList::of(&pipe).unwrap();
        println!("{list:?}");
        assert!(list.is_private().unwrap(), "{list:?}");

        // Every further connection uses a new instance of the pipe.
        let _listener = accept.await.unwrap().unwrap();
        let next = File::options()
            .read(true)
            .open(pipe_path(data_dir.path()).unwrap())
            .unwrap();
        assert_eq!(AccessList::of(&next).unwrap(), list);
    }

    #[tokio::test]
    async fn the_own_user_can_connect_and_nobody_can_take_the_name() {
        let data_dir = tempfile::tempdir().unwrap();
        assert!(connect_control(data_dir.path()).await.is_err());
        let listener = ControlListener::bind(data_dir.path()).await.unwrap();
        assert!(ControlListener::bind(data_dir.path()).await.is_err());
        let (accepted, connected) =
            tokio::join!(listener.accept(), connect_control(data_dir.path()));
        assert!(accepted.is_ok() && connected.is_ok());
    }

    #[tokio::test]
    async fn a_connection_to_the_previous_daemon_delays_the_next_one_only_briefly() {
        let data_dir = tempfile::tempdir().unwrap();
        let listener = ControlListener::bind(data_dir.path()).await.unwrap();
        let connection = tokio::join!(listener.accept(), connect_control(data_dir.path()));
        drop(listener);
        assert!(ControlListener::bind_now(data_dir.path()).is_err());
        // The second future runs once the first one had to wait.
        let (bound, ()) = tokio::join!(ControlListener::bind(data_dir.path()), async {
            drop(connection)
        });
        assert!(bound.is_ok());
    }
}
