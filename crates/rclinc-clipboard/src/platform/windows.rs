//! Named pipe, private files and termination on Windows.

pub mod access;

use std::{
    fs::File,
    io,
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::Path,
    process::{Command, Stdio},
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
use windows_sys::Win32::{
    Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation},
    System::Threading::CREATE_NO_WINDOW,
};

use super::Firewall;
use crate::service::Manager;

use access::AccessList;
pub use access::create_private_file;

/// How long to wait for the pipe of a daemon that has just stopped.
const PATIENCE: Duration = Duration::from_secs(2);

/// What starts programs at login.
pub fn service_manager() -> io::Result<Manager> {
    Ok(Manager::RunKey)
}

/// Starts a program that goes on when this one has ended.
pub fn start_in_background(program: &Path, arguments: &[String]) -> io::Result<()> {
    // Otherwise the new program would also get our own output. Whoever reads that, for
    // example a script, would wait for its end as long as the new program runs.
    let own = [
        io::stdin().as_raw_handle(),
        io::stdout().as_raw_handle(),
        io::stderr().as_raw_handle(),
    ];
    for handle in own.into_iter().filter(|handle| !handle.is_null()) {
        // SAFETY: the standard handles stay open as long as the process runs, and the
        // call only changes a flag. A failure leaves everything as it was.
        unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) };
    }
    let mut command = Command::new(program);
    command.args(arguments).stdin(Stdio::null());
    command.stdout(Stdio::null()).stderr(Stdio::null());
    command.spawn().map(drop)
}

/// Whether no other person has access to a file.
pub fn is_private(path: &Path) -> io::Result<bool> {
    AccessList::of(&File::open(path)?)?.keeps_others_out()
}

/// Whether no other person can talk to the daemon that uses `data_dir`.
pub fn control_is_private(data_dir: &Path) -> io::Result<bool> {
    let pipe = File::options()
        .read(true)
        .write(true)
        .open(pipe_path(data_dir)?)?;
    AccessList::of(&pipe)?.keeps_others_out()
}

/// Windows needs administrator rights or its own tools to tell more.
pub fn firewall(_program: &Path) -> Firewall {
    Firewall::Unknown(String::new())
}

/// Nothing to do: `rclinc-background` opens the log for appending, and Windows then always
/// writes at the end.
pub fn rewind_stderr(_path: &Path) -> io::Result<()> {
    Ok(())
}

/// Keeps Windows from opening a window for a console program.
pub fn without_window(command: &mut Command) {
    command.creation_flags(CREATE_NO_WINDOW);
}

/// A connection between command line and daemon.
pub type ControlStream = Stream;

/// Ends a connection without waiting until the other side has read everything.
///
/// Otherwise the pipe is kept open until then, and so are all that are closed after it,
/// because one thread waits for them one after the other.
pub fn hang_up(stream: ControlStream) {
    let Stream::NamedPipe(pipe) = &stream;
    pipe.inner().assume_flushed();
}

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
    use super::*;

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
