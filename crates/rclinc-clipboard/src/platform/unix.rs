//! Unix domain socket and termination signals.

use std::{
    fs::{self, DirBuilder, File, Permissions},
    io::{self, Seek, SeekFrom},
    os::{
        fd::AsFd,
        unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use tokio::{
    net::{UnixListener, UnixStream},
    signal::unix::{SignalKind, signal},
};

use super::Firewall;
use crate::service::Manager;

/// What starts programs at login.
pub fn service_manager() -> io::Result<Manager> {
    if !cfg!(target_os = "macos") {
        return Ok(Manager::Systemd);
    }
    let output = Command::new("id").arg("-u").output()?;
    let user = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_digit()) {
        return Err(io::Error::other("`id -u` did not print a number"));
    }
    Ok(Manager::Launchd { user })
}

/// Only Windows has a registry.
pub fn registry_value(_key: &str, _name: &str) -> io::Result<Option<String>> {
    Ok(None)
}

/// Starts a program that goes on when this one has ended.
pub fn start_in_background(program: &Path, arguments: &[String]) -> io::Result<()> {
    let mut command = Command::new(program);
    command.args(arguments).stdin(Stdio::null());
    command.stdout(Stdio::null()).stderr(Stdio::null());
    command.spawn().map(drop)
}

/// Whether nobody but its owner has access to a file.
pub fn is_private(path: &Path) -> io::Result<bool> {
    Ok(fs::metadata(path)?.permissions().mode() & 0o077 == 0)
}

/// Whether nobody but the owner can talk to the daemon that uses `data_dir`.
pub fn control_is_private(data_dir: &Path) -> io::Result<bool> {
    let path = socket_path(data_dir);
    Ok(is_private(&path)? && is_private(&data_dir.join("run"))?)
}

/// Asks macOS about its firewall, without changing anything. See `man socketfilterfw`.
pub fn firewall(program: &Path) -> Firewall {
    if !cfg!(target_os = "macos") {
        return Firewall::Unknown(String::new());
    }
    let ask = |command: &mut Command| {
        let output = command.stdin(Stdio::null()).output().ok()?;
        Some(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };
    let tool = "/usr/libexec/ApplicationFirewall/socketfilterfw";
    let state = ask(Command::new(tool).arg("--getglobalstate")).unwrap_or_default();
    if state.contains("State = 0") {
        return Firewall::Off;
    }
    let own = ask(Command::new(tool).arg("--getappblocked").arg(program));
    let lines = [state, own.unwrap_or_default()].join(" ");
    let words: Vec<_> = lines.split_whitespace().collect();
    Firewall::Unknown(words.join(" "))
}

/// After the file at `path` has been emptied: lets standard error continue at its beginning
/// if it leads there. Whoever opened it may not have done so for appending, and `man
/// launchd.plist` does not say. Otherwise there would be a gap of zeros.
pub fn rewind_stderr(path: &Path) -> io::Result<()> {
    let mut stderr = File::from(io::stderr().as_fd().try_clone_to_owned()?);
    let (ours, file) = (stderr.metadata()?, fs::metadata(path)?);
    if (ours.dev(), ours.ino()) == (file.dev(), file.ino()) {
        stderr.seek(SeekFrom::Start(0))?;
    }
    Ok(())
}

/// Only Windows opens windows for programs without one.
pub fn without_window(_command: &mut Command) {}

/// A connection between command line and daemon.
pub type ControlStream = UnixStream;

/// Ends a connection without waiting until the other side has read everything.
pub fn hang_up(stream: ControlStream) {
    drop(stream);
}

/// Accepts connections from the command line.
#[derive(Debug)]
pub struct ControlListener {
    listener: UnixListener,
    path: PathBuf,
}

fn socket_path(data_dir: &Path) -> PathBuf {
    data_dir.join("run").join("control.sock")
}

impl ControlListener {
    /// Starts listening. The caller must hold the lock on `data_dir`, because
    /// a socket left behind by a crashed daemon is replaced.
    ///
    /// The socket is created inside a directory that has been private from the
    /// start, so nobody else can connect before its own mode is set.
    pub async fn bind(data_dir: &Path) -> io::Result<Self> {
        let path = socket_path(data_dir);
        let directory = data_dir.join("run");
        match DirBuilder::new().mode(0o700).create(&directory) {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
            _ => fs::set_permissions(&directory, Permissions::from_mode(0o700))?,
        }
        match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let listener = UnixListener::bind(&path)?;
        fs::set_permissions(&path, Permissions::from_mode(0o600))?;
        Ok(Self { listener, path })
    }

    /// Waits for the next connection.
    pub async fn accept(&self) -> io::Result<ControlStream> {
        self.listener.accept().await.map(|(stream, _)| stream)
    }
}

impl Drop for ControlListener {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Connects to the daemon using `data_dir`.
pub async fn connect_control(data_dir: &Path) -> io::Result<ControlStream> {
    UnixStream::connect(socket_path(data_dir)).await
}

/// Creates a file that only the current user can access, from the moment it exists.
/// Fails if it exists already.
pub fn create_private_file(path: &Path) -> io::Result<File> {
    let mut options = File::options();
    options.read(true).write(true).create_new(true).mode(0o600);
    options.open(path)
}

/// Makes sure that files renamed inside `directory` keep their new names even
/// if the power fails right afterwards.
pub fn sync_directory(directory: &Path) -> io::Result<()> {
    fs::File::open(directory)?.sync_all()
}

/// Completes when the process is asked to end.
pub async fn terminated() -> io::Result<()> {
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    tokio::select! {
        _ = terminate.recv() => {}
        _ = interrupt.recv() => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[tokio::test]
    async fn invariant_s11_control_socket_is_private() {
        let data_dir = tempfile::tempdir().unwrap();
        // A directory that is too open, as an older version might have left.
        fs::create_dir(data_dir.path().join("run")).unwrap();
        let listener = ControlListener::bind(data_dir.path()).await.unwrap();
        let path = socket_path(data_dir.path());
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(path.parent().unwrap()), 0o700);
        drop(listener);
        assert!(!path.exists());
    }

    #[test]
    fn a_directory_can_be_synced() {
        let directory = tempfile::tempdir().unwrap();
        sync_directory(directory.path()).unwrap();
        assert!(sync_directory(&directory.path().join("missing")).is_err());
    }

    #[tokio::test]
    async fn a_socket_left_behind_is_replaced() {
        let data_dir = tempfile::tempdir().unwrap();
        fs::create_dir(data_dir.path().join("run")).unwrap();
        drop(std::os::unix::net::UnixListener::bind(socket_path(data_dir.path())).unwrap());
        assert!(connect_control(data_dir.path()).await.is_err());
        let _listener = ControlListener::bind(data_dir.path()).await.unwrap();
        assert!(connect_control(data_dir.path()).await.is_ok());
    }
}
