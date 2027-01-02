//! Files of a device: key, state and settings. None of them ever contains
//! clipboard content.

use std::{
    fs::{self, File, TryLockError},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use anyhow::{Context, bail};
use rclinc_clipboard::platform;
use rclinc_core::{
    DeviceId, DeviceKey, DeviceName, Membership, PersistentState,
    codec::{HEADER_BYTES, decode_payload, encode_frame},
};
use thiserror::Error;
use zeroize::Zeroizing;

use crate::Config;

const KEY_FILE: &str = "identity.key";
const STATE_FILE: &str = "state";
const CONFIG_FILE: &str = "config.toml";
const LOCK_FILE: &str = "lock";

/// A key file that is no use without a [`KeyGuard`] starts with this. Any other has nothing but the
/// 32 bytes of the key.
const SEALED_MAGIC: &[u8] = b"rclinc-sealed-key-1\n";

/// Far above what any guard adds to a key.
const MAX_KEY_BYTES: u64 = 4096;

/// The state file starts with this, the number of its format and a line break.
const STATE_MAGIC: &str = "rclinc-state-";

/// The format this program writes.
const STATE_FORMAT: u32 = 3;

/// Older formats and what they lack at the end: 2 had no pause, and 1 no addresses
/// either. An empty map and an absent value are both written as a zero.
const OLD_FORMATS: [(u32, &[u8]); 2] = [(2, &[0]), (1, &[0, 0])];

/// Enough for the first line of a state file.
const MAX_FIRST_LINE: u64 = 32;

/// Far above what the largest permitted membership needs.
const MAX_STATE_BYTES: usize = 4 * 1024 * 1024;

/// So many copies of state files in one old format are kept.
const MAX_BACKUPS: u32 = 20;

/// Another node is using the data directory, in this process or in another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("another rclinc is already using this data directory")]
pub struct InUse;

/// Something of the system that keeps a secret which never leaves it. With one, the key of this
/// device never gets to the disk as it is, and a copy of the file is useless elsewhere.
pub trait KeyGuard: std::fmt::Debug + Send + Sync {
    /// Makes the key unreadable.
    fn seal(&self, key: &[u8]) -> anyhow::Result<Vec<u8>>;
    /// Gets it back. The error is a [`KeyLost`] if that will never be possible again.
    fn unseal(&self, sealed: &[u8]) -> anyhow::Result<Zeroizing<Vec<u8>>>;
}

/// The system no longer has what it needs to read the key. This device needs a new identity.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("the system can no longer read the key of this device: {0}")]
pub struct KeyLost(pub String);

/// The directory of one device, locked for exclusive use.
#[derive(Debug)]
pub struct DataDir {
    path: PathBuf,
    guard: Option<Arc<dyn KeyGuard>>,
    /// Released by the operating system when the process ends.
    _lock: File,
}

impl DataDir {
    /// Creates the directory if necessary and locks it.
    ///
    /// Refuses a directory whose state was written by a newer version or does not belong
    /// to the key, before changing anything in it.
    pub fn open(path: &Path) -> anyhow::Result<Result<Self, InUse>> {
        Self::open_checked(path, None, Self::check)
    }

    /// The same for a device whose key is protected by the system.
    pub fn open_guarded(
        path: &Path,
        guard: &Arc<dyn KeyGuard>,
    ) -> anyhow::Result<Result<Self, InUse>> {
        Self::open_checked(path, Some(guard.clone()), |directory| {
            refuse_newer_state(directory)?;
            check_identity(directory, Some(&**guard))
        })
    }

    /// The same without looking at key and state, to delete them.
    pub fn open_unchecked(path: &Path) -> anyhow::Result<Result<Self, InUse>> {
        Self::open_checked(path, None, |_| Ok(()))
    }

    fn open_checked(
        path: &Path,
        guard: Option<Arc<dyn KeyGuard>>,
        check: impl Fn(&Path) -> anyhow::Result<()>,
    ) -> anyhow::Result<Result<Self, InUse>> {
        check(path)?;
        fs::create_dir_all(path)
            .with_context(|| format!("cannot create the data directory {}", path.display()))?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path.join(LOCK_FILE))
            .context("cannot open the lock file")?;
        match lock.try_lock() {
            Ok(()) => {
                // Whoever had the lock before may have been newer.
                check(path)?;
                Ok(Ok(Self {
                    path: path.to_owned(),
                    guard,
                    _lock: lock,
                }))
            }
            Err(TryLockError::WouldBlock) => Ok(Err(InUse)),
            Err(TryLockError::Error(error)) => Err(error).context("cannot lock the data directory"),
        }
    }

    /// The same, but waits a moment if the directory is in use. A command that works
    /// without a daemon locks it only briefly, and so does a daemon that is ending.
    pub async fn open_patiently(path: &Path) -> anyhow::Result<Result<Self, InUse>> {
        patiently(|| Self::open(path)).await
    }

    /// Both at once.
    pub async fn open_guarded_patiently(
        path: &Path,
        guard: &Arc<dyn KeyGuard>,
    ) -> anyhow::Result<Result<Self, InUse>> {
        patiently(|| Self::open_guarded(path, guard)).await
    }

    /// Both at once.
    pub async fn open_unchecked_patiently(path: &Path) -> anyhow::Result<Result<Self, InUse>> {
        patiently(|| Self::open_unchecked(path)).await
    }

    /// Fails if a daemon would refuse the key and the state in `directory`. Changes nothing.
    pub fn check(directory: &Path) -> anyhow::Result<()> {
        refuse_newer_state(directory)?;
        Self::check_identity(directory)
    }

    /// Fails if key and state in `directory` do not belong to the same device (S23): the
    /// clock is in the state, and with the same key but another clock, timestamps could be
    /// used twice.
    ///
    /// A state without a group does not say whose it is, but then there are no timestamps
    /// either. Files that cannot be read are left to whoever needs their content.
    pub fn check_identity(directory: &Path) -> anyhow::Result<()> {
        check_identity(directory, None)
    }

    /// Everything that makes up the identity of the device in `directory`, in the order in
    /// which it has to be deleted: without the key, no daemon starts with the rest.
    pub fn identity_files(directory: &Path) -> std::io::Result<Vec<PathBuf>> {
        let mut files = vec![directory.join(KEY_FILE), directory.join(STATE_FILE)];
        // Also a link that leads nowhere has to go.
        files.retain(|path| path.symlink_metadata().is_ok());
        files.extend(backups(directory)?);
        Ok(files)
    }

    /// Id and name of the device in `directory`, as far as they can be found out.
    pub fn identity(directory: &Path) -> (Option<DeviceId>, Option<DeviceName>) {
        let key = read_key(directory, None).ok().flatten();
        let id = key.map(|key| key.id());
        let state = fs::read(directory.join(STATE_FILE)).ok();
        let state = state.and_then(|bytes| parse_state(&bytes).ok());
        let name = state.map(|(state, _)| state.name);
        (id, name.or_else(|| Some(DeviceName::default_for(&id?))))
    }

    /// Where the directory is.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Whether nobody else can use the key in `directory`, or nothing if there is none.
    pub fn key_is_private(directory: &Path) -> std::io::Result<Option<bool>> {
        match platform::is_private(&directory.join(KEY_FILE)) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            result => result.map(Some),
        }
    }

    /// Loads the key of this device, creating it on first use.
    pub fn load_or_create_key(&self) -> anyhow::Result<DeviceKey> {
        if let Some(key) = read_key(&self.path, self.guard.as_deref())? {
            return Ok(key);
        }
        let key = rclinc_net::generate_key();
        match &self.guard {
            None => self.write_atomically(KEY_FILE, key.to_bytes().as_ref())?,
            Some(guard) => {
                let sealed = guard.seal(key.to_bytes().as_ref())?;
                self.write_atomically(KEY_FILE, &[SEALED_MAGIC, &sealed].concat())?;
            }
        }
        Ok(key)
    }

    /// Loads the state, or starts with an empty one. A state in an older format is
    /// converted on disk, after a copy of the file has been stored next to it.
    pub fn load_state(&self, key: &DeviceKey) -> anyhow::Result<PersistentState> {
        let path = self.path.join(STATE_FILE);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Ok(PersistentState::new(DeviceName::default_for(&key.id())));
            }
            Err(error) => {
                return Err(error).with_context(|| format!("cannot read {}", path.display()));
            }
        };
        let (state, format) =
            parse_state(&bytes).with_context(|| format!("cannot use {}", path.display()))?;
        if format == STATE_FORMAT {
            return Ok(state);
        }
        let backup = self.back_up_state(format, &bytes)?;
        self.save_state(&state)?;
        tracing::info!(
            "converted the state from format {format} to {STATE_FORMAT}; the old file is {}",
            backup.display()
        );
        Ok(state)
    }

    /// Stores a copy of the state file and returns where. Copies with other content,
    /// from an earlier conversion, are left alone.
    fn back_up_state(&self, format: u32, content: &[u8]) -> anyhow::Result<PathBuf> {
        for number in 1..=MAX_BACKUPS {
            let mut name = format!("{STATE_FILE}.format-{format}.backup");
            if number > 1 {
                name = format!("{name}-{number}");
            }
            let path = self.path.join(&name);
            match fs::read(&path) {
                // The conversion was interrupted after this step.
                Ok(existing) if existing == content => return Ok(path),
                Ok(_) => {}
                Err(error) if error.kind() == ErrorKind::NotFound => {
                    self.write_atomically(&name, content)?;
                    return Ok(path);
                }
                Err(error) => {
                    return Err(error).with_context(|| format!("cannot read {}", path.display()));
                }
            }
        }
        bail!(
            "there are {MAX_BACKUPS} copies of old state files in {} already; remove those you \
             do not need",
            self.path.display()
        )
    }

    /// Replaces the stored state. Returns once it is on disk.
    pub fn save_state(&self, state: &PersistentState) -> anyhow::Result<()> {
        let frame = encode_frame(state, MAX_STATE_BYTES).context("cannot encode the state")?;
        let first_line = format!("{STATE_MAGIC}{STATE_FORMAT}\n");
        let content = [first_line.as_bytes(), &frame[HEADER_BYTES..]].concat();
        self.write_atomically(STATE_FILE, &content)
    }

    /// Loads the user's settings, or the defaults if there are none.
    pub fn load_config(&self) -> anyhow::Result<Config> {
        Self::read_config(&self.path)
    }

    /// The same without opening the directory.
    pub fn read_config(directory: &Path) -> anyhow::Result<Config> {
        let path = directory.join(CONFIG_FILE);
        match fs::read_to_string(&path) {
            Ok(text) => {
                Config::parse(&text).with_context(|| format!("mistake in {}", path.display()))
            }
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Config::default()),
            Err(error) => Err(error).with_context(|| format!("cannot read {}", path.display())),
        }
    }

    /// Writes a temporary file and renames it over the old one, and returns once
    /// both are on disk. From the moment it is created, nobody but the current user
    /// can access the temporary file, and renaming keeps it that way.
    fn write_atomically(&self, name: &str, content: &[u8]) -> anyhow::Result<()> {
        let write = || -> std::io::Result<()> {
            let builder = tempfile::Builder::new();
            let mut file = builder.make_in(&self.path, platform::create_private_file)?;
            file.write_all(content)?;
            file.as_file().sync_all()?;
            file.persist(self.path.join(name))?;
            platform::sync_directory(&self.path)
        };
        write().with_context(|| format!("cannot write {}", self.path.join(name).display()))
    }
}

async fn patiently(
    open: impl Fn() -> anyhow::Result<Result<DataDir, InUse>>,
) -> anyhow::Result<Result<DataDir, InUse>> {
    for _ in 0..20 {
        if let Ok(data_dir) = open()? {
            return Ok(Ok(data_dir));
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    open()
}

/// See [`DataDir::check_identity`].
fn check_identity(directory: &Path, guard: Option<&dyn KeyGuard>) -> anyhow::Result<()> {
    const ADVICE: &str = "Nothing has been changed. Put back both files from the same \
                          backup, or run `rclinc reset` to start over with a new identity";
    let Ok(key) = read_key(directory, guard) else {
        return Ok(());
    };
    let device = key.map(|key| key.id());
    let includes = |bytes: &[u8]| {
        let records = parse_state(bytes).map(|(state, _)| state.records)?;
        let device = device.context("no key")?;
        let membership = match records.is_empty() {
            true => return Ok(None),
            false => Membership::adopt(records, &[])?,
        };
        anyhow::Ok(Some(membership.has_joined(&device)))
    };
    let path = directory.join(STATE_FILE);
    let state = match fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(_) => return Ok(()),
    };
    match (device, state) {
        (None, Some(_)) => bail!(
            "{} is there, but {KEY_FILE}, the key it belongs to, is missing. {ADVICE}",
            path.display()
        ),
        (Some(_), Some(bytes)) if matches!(includes(&bytes), Ok(Some(false))) => bail!(
            "{} belongs to another device than {KEY_FILE}: its group does not contain this \
             one. {ADVICE}",
            path.display()
        ),
        (Some(_), None) => {
            for backup in backups(directory).unwrap_or_default() {
                let bytes = fs::read(&backup).unwrap_or_default();
                let newer = split_state(&bytes).is_some_and(|it| it.0 > STATE_FORMAT);
                // Nobody here can tell whose a newer one is.
                if newer || matches!(includes(&bytes), Ok(Some(true))) {
                    bail!(
                        "{} is missing, but this device had one: {} is an old copy. It is \
                         too old to go on with. {ADVICE}",
                        path.display(),
                        backup.display()
                    );
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// The key in `directory`, if there is one.
fn read_key(directory: &Path, guard: Option<&dyn KeyGuard>) -> anyhow::Result<Option<DeviceKey>> {
    let path = directory.join(KEY_FILE);
    let file = match File::open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(error).with_context(|| format!("cannot read {}", path.display()));
        }
    };
    // Large enough from the start, so that no part of a key stays behind in memory.
    let mut content = Zeroizing::new(Vec::with_capacity(64));
    let read = file.take(MAX_KEY_BYTES).read_to_end(&mut content);
    read.with_context(|| format!("cannot read {}", path.display()))?;
    let key = match (content.strip_prefix(SEALED_MAGIC), guard) {
        (Some(sealed), Some(guard)) => guard.unseal(sealed)?,
        (Some(_), None) => bail!(
            "only the app that has written {} can read it",
            path.display()
        ),
        (None, None) => content,
        // It may have come from anywhere.
        (None, Some(_)) => bail!("{} is not protected", path.display()),
    };
    let Ok(key) = <[u8; 32]>::try_from(key.as_slice()).map(Zeroizing::new) else {
        bail!("{} is damaged", path.display());
    };
    Ok(Some(DeviceKey::from_bytes(&key)))
}

/// The copies of old state files in `directory`.
fn backups(directory: &Path) -> std::io::Result<Vec<PathBuf>> {
    let is_backup = |name: &str| {
        let rest = name.strip_prefix(STATE_FILE)?.strip_prefix(".format-")?;
        let (format, number) = rest.split_once(".backup")?;
        let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
        let number = number.is_empty() || number.strip_prefix('-').is_some_and(digits);
        Some(digits(format) && number)
    };
    let mut found = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name();
        if name.to_str().and_then(is_backup) == Some(true) {
            found.push(entry.path());
        }
    }
    found.sort();
    Ok(found)
}

/// Reads a state in any known format. Returns the number of the format as well.
fn parse_state(bytes: &[u8]) -> anyhow::Result<(PersistentState, u32)> {
    let Some((format, payload)) = split_state(bytes) else {
        bail!("it is not a state file of rclinc");
    };
    let missing: &[u8] = match OLD_FORMATS.iter().find(|(old, _)| *old == format) {
        _ if format == STATE_FORMAT => &[],
        Some((_, missing)) => missing,
        None => bail!("it has the unknown format {format}"),
    };
    let state = decode_payload(&[payload, missing].concat()).context("it is damaged")?;
    Ok((state, format))
}

/// Takes a state file apart: the number of its format and what comes after it.
fn split_state(bytes: &[u8]) -> Option<(u32, &[u8])> {
    let rest = bytes.strip_prefix(STATE_MAGIC.as_bytes())?;
    let end = rest.iter().position(|byte| *byte == b'\n')?;
    let (number, payload) = rest.split_at(end);
    if !number.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let number = std::str::from_utf8(number).ok()?;
    // A number that is too large is still a newer format.
    let format = match number.parse() {
        Ok(format) => format,
        Err(_) if number.is_empty() => return None,
        Err(_) => u32::MAX,
    };
    Some((format, payload.get(1..)?))
}

/// An error if the state in `directory` is in a format that came after ours.
fn refuse_newer_state(directory: &Path) -> anyhow::Result<()> {
    let path = directory.join(STATE_FILE);
    let mut start = Vec::new();
    match File::open(&path) {
        Ok(file) => {
            let read = file.take(MAX_FIRST_LINE).read_to_end(&mut start);
            read.with_context(|| format!("cannot read {}", path.display()))?;
        }
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(error).with_context(|| format!("cannot read {}", path.display()));
        }
    }
    match split_state(&start) {
        Some((format, _)) if format > STATE_FORMAT => bail!(
            "{} was written by a newer version of rclinc: it has format {format}, and this \
             version ({}) knows formats up to {STATE_FORMAT}. Install the newer version again. \
             Nothing has been changed",
            path.display(),
            env!("CARGO_PKG_VERSION"),
        ),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use rclinc_core::{DeviceId, Pause};

    use super::*;

    fn open(directory: &tempfile::TempDir) -> DataDir {
        DataDir::open(directory.path()).unwrap().unwrap()
    }

    #[test]
    fn key_and_state_survive_reopening() {
        let directory = tempfile::tempdir().unwrap();
        let data = open(&directory);
        let key = data.load_or_create_key().unwrap();
        let mut state = data.load_state(&key).unwrap();
        state.counter = 42;
        data.save_state(&state).unwrap();
        drop(data);

        let data = open(&directory);
        assert_eq!(data.load_or_create_key().unwrap().id(), key.id());
        assert_eq!(data.load_state(&key).unwrap(), state);
    }

    /// Hides a key the way children do.
    #[derive(Debug)]
    struct Backwards;

    impl KeyGuard for Backwards {
        fn seal(&self, key: &[u8]) -> anyhow::Result<Vec<u8>> {
            Ok(key.iter().rev().map(|byte| !byte).collect())
        }

        fn unseal(&self, sealed: &[u8]) -> anyhow::Result<Zeroizing<Vec<u8>>> {
            Ok(Zeroizing::new(self.seal(sealed)?))
        }
    }

    /// Has forgotten everything.
    #[derive(Debug)]
    struct Forgetful;

    impl KeyGuard for Forgetful {
        fn seal(&self, _key: &[u8]) -> anyhow::Result<Vec<u8>> {
            bail!("not now")
        }

        fn unseal(&self, _sealed: &[u8]) -> anyhow::Result<Zeroizing<Vec<u8>>> {
            Err(KeyLost("gone".to_owned()).into())
        }
    }

    #[test]
    fn invariant_s32_a_guarded_key_is_never_on_the_disk_as_it_is() {
        let directory = tempfile::tempdir().unwrap();
        let guard: Arc<dyn KeyGuard> = Arc::new(Backwards);
        let open = |guard| DataDir::open_guarded(directory.path(), guard);
        let data = open(&guard).unwrap().unwrap();
        let key = data.load_or_create_key().unwrap();
        let mut state = data.load_state(&key).unwrap();
        state.counter = 1;
        data.save_state(&state).unwrap();
        assert_eq!(data.load_or_create_key().unwrap().id(), key.id());
        drop(data);
        for (name, content) in files(directory.path(), "") {
            // Not even the beginning of it, in any file.
            let start = &key.to_bytes()[..8];
            let found = content.windows(start.len()).any(|part| part == start);
            assert!(!found, "in {name}");
        }
        let data = open(&guard).unwrap().unwrap();
        assert_eq!(data.load_or_create_key().unwrap().id(), key.id());
        drop(data);

        // Without the system that has made it, the file is useless, and nobody replaces it.
        let file = directory.path().join(KEY_FILE);
        let before = fs::read(&file).unwrap();
        let data = DataDir::open(directory.path()).unwrap().unwrap();
        let problem = data.load_or_create_key().unwrap_err().to_string();
        assert!(problem.contains("only the app"), "{problem}");
        drop(data);
        let lost = open(&(Arc::new(Forgetful) as _)).unwrap().unwrap();
        let problem = lost.load_or_create_key().unwrap_err();
        assert!(problem.downcast_ref::<KeyLost>().is_some(), "{problem}");
        drop(lost);
        assert_eq!(fs::read(&file).unwrap(), before);
    }

    #[test]
    fn invariant_s32_a_key_that_is_not_protected_is_not_used() {
        let directory = tempfile::tempdir().unwrap();
        drop(open(&directory).load_or_create_key().unwrap());
        let guard: Arc<dyn KeyGuard> = Arc::new(Backwards);
        let data = DataDir::open_guarded(directory.path(), &guard);
        let problem = data.unwrap().unwrap().load_or_create_key().unwrap_err();
        assert!(problem.to_string().contains("not protected"), "{problem}");
        // And one that cannot be protected is not written.
        let directory = tempfile::tempdir().unwrap();
        let guard: Arc<dyn KeyGuard> = Arc::new(Forgetful);
        let data = DataDir::open_guarded(directory.path(), &guard);
        assert!(data.unwrap().unwrap().load_or_create_key().is_err());
        assert!(!directory.path().join(KEY_FILE).exists());
    }

    #[test]
    fn states_of_older_formats_are_read_and_replaced() {
        let directory = tempfile::tempdir().unwrap();
        let data = open(&directory);
        let key = data.load_or_create_key().unwrap();
        let mut state = data.load_state(&key).unwrap();
        state.counter = 42;
        state.joining = Some(DeviceId::from_bytes([7; 32]));
        let path = directory.path().join(STATE_FILE);
        // Format 1 is the same without the last two fields.
        let frame = encode_frame(&state, MAX_STATE_BYTES).unwrap();
        let rest = frame[HEADER_BYTES..].strip_suffix(&[0, 0]).unwrap();
        fs::write(&path, [b"rclinc-state-1\n", rest].concat()).unwrap();
        assert_eq!(data.load_state(&key).unwrap(), state);

        // Format 2 lacks only the last one.
        let device = DeviceId::from_bytes([8; 32]);
        let address = "[2001:db8::7]:7420".parse().unwrap();
        state.addresses.insert(device, address);
        let frame = encode_frame(&state, MAX_STATE_BYTES).unwrap();
        let rest = frame[HEADER_BYTES..].strip_suffix(&[0]).unwrap();
        fs::write(&path, [b"rclinc-state-2\n", rest].concat()).unwrap();
        assert_eq!(data.load_state(&key).unwrap(), state);

        state.pause = Some(Pause { until: Some(7) });
        data.save_state(&state).unwrap();
        assert!(fs::read(&path).unwrap().starts_with(b"rclinc-state-3\n"));
        assert_eq!(data.load_state(&key).unwrap(), state);
    }

    /// Files whose name contains `part`, with their contents.
    fn files(directory: &Path, part: &str) -> BTreeMap<String, Vec<u8>> {
        let entries = fs::read_dir(directory).unwrap().map(Result::unwrap);
        entries
            .map(|entry| (entry.file_name().into_string().unwrap(), entry.path()))
            .filter(|(name, _)| name.contains(part))
            // Windows does not let anybody read a locked file.
            .map(|(name, path)| (name, fs::read(path).unwrap()))
            .collect()
    }

    #[test]
    fn a_newer_state_is_refused_and_nothing_is_changed() {
        for first_line in ["rclinc-state-4", "rclinc-state-40000000000"] {
            let directory = tempfile::tempdir().unwrap();
            let content = format!("{first_line}\nsomething new");
            fs::write(directory.path().join(STATE_FILE), &content).unwrap();
            let before = files(directory.path(), "");
            let error = format!("{:#}", DataDir::open(directory.path()).unwrap_err());
            assert!(error.contains("newer version of rclinc"), "{error}");
            assert_eq!(
                files(directory.path(), ""),
                before,
                "not even a lock or a key"
            );
        }
    }

    #[test]
    fn older_states_are_kept_when_they_are_converted() {
        let directory = tempfile::tempdir().unwrap();
        let data = open(&directory);
        let key = data.load_or_create_key().unwrap();
        let mut state = data.load_state(&key).unwrap();
        let path = directory.path().join(STATE_FILE);
        let mut old = |counter| {
            state.counter = counter;
            let frame = encode_frame(&state, MAX_STATE_BYTES).unwrap();
            let rest = frame[HEADER_BYTES..].strip_suffix(&[0]).unwrap();
            [b"rclinc-state-2\n", rest].concat()
        };
        let (first, second) = (old(1), old(2));
        let backups = || Vec::from_iter(files(directory.path(), "backup"));
        let backup = |name: &str, content: &Vec<u8>| (name.to_owned(), content.clone());

        fs::write(&path, &first).unwrap();
        assert_eq!(data.load_state(&key).unwrap().counter, 1);
        assert_eq!(backups(), [backup("state.format-2.backup", &first)]);
        assert!(fs::read(&path).unwrap().starts_with(b"rclinc-state-3\n"));

        // As if the computer had been switched off right after the copy was made.
        fs::write(&path, &first).unwrap();
        assert_eq!(data.load_state(&key).unwrap().counter, 1);
        assert_eq!(backups().len(), 1);

        // Somebody went back to the old version, used it and upgraded again.
        fs::write(&path, &second).unwrap();
        assert_eq!(data.load_state(&key).unwrap().counter, 2);
        let expected = [
            backup("state.format-2.backup", &first),
            backup("state.format-2.backup-2", &second),
        ];
        assert_eq!(backups(), expected);
    }

    #[test]
    fn a_state_that_cannot_be_copied_is_not_converted() {
        let directory = tempfile::tempdir().unwrap();
        let data = open(&directory);
        let key = data.load_or_create_key().unwrap();
        let state = data.load_state(&key).unwrap();
        let frame = encode_frame(&state, MAX_STATE_BYTES).unwrap();
        let rest = frame[HEADER_BYTES..].strip_suffix(&[0]).unwrap();
        let old = [b"rclinc-state-2\n", rest].concat();
        let path = directory.path().join(STATE_FILE);
        fs::write(&path, &old).unwrap();
        // Something else is in the way.
        fs::create_dir(directory.path().join("state.format-2.backup")).unwrap();
        assert!(data.load_state(&key).is_err());
        assert_eq!(fs::read(&path).unwrap(), old);
    }

    #[test]
    fn a_directory_is_used_by_one_process_at_a_time() {
        let directory = tempfile::tempdir().unwrap();
        let data = open(&directory);
        assert_eq!(DataDir::open(directory.path()).unwrap().err(), Some(InUse));
        drop(data);
        assert!(DataDir::open(directory.path()).unwrap().is_ok());
    }

    #[test]
    fn damaged_files_are_reported_instead_of_replaced() {
        let directory = tempfile::tempdir().unwrap();
        let data = open(&directory);
        let key = data.load_or_create_key().unwrap();
        let contents = [
            &b""[..],
            b"something else",
            b"rclinc-state-1\n\xff\xff",
            b"rclinc-state-2\n\xff\xff",
            b"rclinc-state-3\n\xff\xff",
            b"rclinc-state-0\n",
            b"rclinc-state-\n",
            b"rclinc-state-+3\n",
        ];
        for content in contents {
            fs::write(directory.path().join(STATE_FILE), content).unwrap();
            assert!(data.load_state(&key).is_err());
        }
        for length in [31, 33] {
            fs::write(directory.path().join(KEY_FILE), vec![0xab; length]).unwrap();
            let error = format!("{:?}", data.load_or_create_key().unwrap_err());
            assert!(!error.contains("171") && !error.contains("abab"), "{error}");
        }
    }
}
