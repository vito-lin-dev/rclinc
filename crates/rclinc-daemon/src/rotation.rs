//! Keeps the log of a daemon that runs for months from filling the disk (D67).
//!
//! The service opens the log and passes it to the daemon as its standard error, so that
//! nothing is lost if the daemon cannot start or crashes. The daemon therefore does not
//! replace the file but empties it, after copying it.

use std::{
    ffi::OsString,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    panic,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use rclinc_clipboard::platform;

/// How long the log may get.
const LIMIT: u64 = 5 * 1024 * 1024;

/// For whoever is told where the log is.
pub(crate) const EXPLANATION: &str = "up to 5 MiB, and as much in daemon.log.1";

/// Standard error of a daemon, which goes to its log file if a service has started it.
#[derive(Clone)]
pub(crate) struct LogFile {
    rotation: Arc<Mutex<Rotation>>,
    /// What each new file starts with.
    heading: Option<&'static str>,
}

impl LogFile {
    pub(crate) fn new(path: PathBuf, heading: Option<&'static str>) -> Self {
        // Another thread could be writing about its panic between copying and emptying.
        let usual = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            let _alone = io::stderr().lock();
            usual(info);
        }));
        let log = Self {
            rotation: Arc::new(Mutex::new(Rotation::new(path, LIMIT))),
            heading,
        };
        // Whatever a daemon that cannot start writes does not pass through here.
        let _ = log.make_room(&mut io::stderr().lock(), 0);
        log
    }

    fn make_room(&self, stderr: &mut io::StderrLock<'_>, bytes: usize) -> io::Result<()> {
        let rotation = self.rotation.lock();
        let mut rotation = rotation.unwrap_or_else(PoisonError::into_inner);
        if rotation.make_room(bytes as u64)
            && let Some(heading) = self.heading
        {
            writeln!(stderr, "{heading}")?;
        }
        Ok(())
    }
}

impl Write for LogFile {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut stderr = io::stderr().lock();
        self.make_room(&mut stderr, bytes.len())?;
        stderr.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        io::stderr().flush()
    }
}

/// Decides when the log is full, and empties it.
struct Rotation {
    path: PathBuf,
    limit: u64,
    /// The length that is too much. More than `limit` after a failure, so that not every
    /// message leads to another attempt.
    too_long: u64,
}

impl Rotation {
    fn new(path: PathBuf, limit: u64) -> Self {
        Self {
            path,
            limit,
            too_long: limit,
        }
    }

    /// Makes sure that there is room for so many bytes. Returns whether the log is empty now
    /// and was not before.
    fn make_room(&mut self, bytes: u64) -> bool {
        // Without a service there is no such file.
        let length = fs::metadata(&self.path).map_or(0, |metadata| metadata.len());
        if length == 0 || length.saturating_add(bytes) <= self.too_long {
            return false;
        }
        let done = rotate(&self.path, self.limit).is_ok();
        self.too_long = match done {
            true => self.limit,
            false => length.saturating_add(self.limit),
        };
        done
    }
}

/// Moves the last `limit` bytes of the log to the old one, which is replaced. The log of a
/// version that knew no limit may be much longer.
fn rotate(path: &Path, limit: u64) -> io::Result<()> {
    let mut old = OsString::from(path);
    old.push(".1");
    let old = PathBuf::from(old);
    match fs::remove_file(&old) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    if let Err(error) = copy_end(path, &old, limit) {
        let _ = fs::remove_file(&old);
        return Err(error);
    }
    File::options().write(true).open(path)?.set_len(0)?;
    platform::rewind_stderr(path)
}

/// Copies the last `limit` bytes to a new file with the same permissions.
fn copy_end(path: &Path, new: &Path, limit: u64) -> io::Result<()> {
    let mut log = File::open(path)?;
    let metadata = log.metadata()?;
    let mut copy = File::create_new(new)?;
    copy.set_permissions(metadata.permissions())?;
    log.seek(SeekFrom::Start(metadata.len().saturating_sub(limit)))?;
    io::copy(&mut log.take(limit), &mut copy)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_log_starts_over_and_only_one_old_one_is_kept() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("daemon.log");
        let old = directory.path().join("daemon.log.1");
        let mut rotation = Rotation::new(path.clone(), 10);
        assert!(!rotation.make_room(100), "there is no log");
        // As the service opens it.
        let mut log = File::options().create(true).append(true).open(&path);
        let log = log.as_mut().unwrap();
        let mut write = |text: &str| {
            let emptied = rotation.make_room(text.len() as u64);
            log.write_all(text.as_bytes()).unwrap();
            emptied
        };
        assert!(!write("first"));
        assert!(!write("-half"), "exactly full");
        assert!(!old.exists());
        assert!(write("second"));
        assert_eq!(fs::read_to_string(&path).unwrap(), "second");
        assert_eq!(fs::read_to_string(&old).unwrap(), "first-half");
        assert!(write("third"));
        assert_eq!(fs::read_to_string(&path).unwrap(), "third");
        assert_eq!(fs::read_to_string(&old).unwrap(), "second");
        // A message that is too long on its own is still written.
        assert!(write("a rather long message"));
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 2);
    }

    #[test]
    fn only_the_end_of_a_log_from_before_the_limit_is_kept() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("daemon.log");
        fs::write(&path, "written by an older version").unwrap();
        assert!(Rotation::new(path.clone(), 10).make_room(0));
        assert_eq!(fs::read_to_string(&path).unwrap(), "");
        let old = directory.path().join("daemon.log.1");
        assert_eq!(fs::read_to_string(&old).unwrap(), "er version");
        let permissions = |path| fs::metadata(path).unwrap().permissions();
        assert_eq!(permissions(&old), permissions(&path));
    }

    #[test]
    fn a_log_that_cannot_be_copied_is_kept() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("daemon.log");
        fs::write(&path, "0123456789").unwrap();
        // Something else is in the way.
        let old = directory.path().join("daemon.log.1");
        fs::create_dir(&old).unwrap();
        let mut rotation = Rotation::new(path.clone(), 10);
        assert!(!rotation.make_room(1));
        assert_eq!(fs::read_to_string(&path).unwrap(), "0123456789");
        fs::remove_dir(&old).unwrap();
        assert!(!rotation.make_room(1), "not with every message");
        assert!(rotation.make_room(11));
        assert!(!rotation.make_room(1));
        assert_eq!(fs::read_to_string(&old).unwrap(), "0123456789");
    }
}
