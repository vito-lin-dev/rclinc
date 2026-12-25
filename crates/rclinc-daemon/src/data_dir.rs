//! Files of a device: key, state and settings. None of them ever contains
//! clipboard content.

use std::{
    fs::{self, File, TryLockError},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context, bail};
use rclinc_clipboard::platform;
use rclinc_core::{
    DeviceKey, DeviceName, PersistentState,
    codec::{HEADER_BYTES, decode_payload, encode_frame},
};
use zeroize::Zeroizing;

use crate::Config;

const KEY_FILE: &str = "identity.key";
const STATE_FILE: &str = "state";
const CONFIG_FILE: &str = "config.toml";
const LOCK_FILE: &str = "lock";

/// First bytes of the state file; the number is the format version.
const STATE_MAGIC: &[u8] = b"rclinc-state-3\n";

/// Older formats and what they lack at the end: 2 had no pause, and 1 no addresses
/// either. An empty map and an absent value are both written as a zero.
const OLD_STATES: [(&[u8], &[u8]); 2] =
    [(b"rclinc-state-2\n", &[0]), (b"rclinc-state-1\n", &[0, 0])];

/// Far above what the largest permitted membership needs.
const MAX_STATE_BYTES: usize = 4 * 1024 * 1024;

/// Another process is using the data directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InUse;

/// The directory of one device, locked for exclusive use.
#[derive(Debug)]
pub struct DataDir {
    path: PathBuf,
    /// Released by the operating system when the process ends.
    _lock: File,
}

impl DataDir {
    /// Creates the directory if necessary and locks it.
    pub fn open(path: &Path) -> anyhow::Result<Result<Self, InUse>> {
        fs::create_dir_all(path)
            .with_context(|| format!("cannot create the data directory {}", path.display()))?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path.join(LOCK_FILE))
            .context("cannot open the lock file")?;
        match lock.try_lock() {
            Ok(()) => Ok(Ok(Self {
                path: path.to_owned(),
                _lock: lock,
            })),
            Err(TryLockError::WouldBlock) => Ok(Err(InUse)),
            Err(TryLockError::Error(error)) => Err(error).context("cannot lock the data directory"),
        }
    }

    /// Where the directory is.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Loads the key of this device, creating it on first use.
    pub fn load_or_create_key(&self) -> anyhow::Result<DeviceKey> {
        let path = self.path.join(KEY_FILE);
        let mut bytes = Zeroizing::new([0u8; 32]);
        match File::open(&path) {
            Ok(mut file) => {
                let has_key_length = file.metadata()?.len() == 32;
                if !has_key_length || file.read_exact(bytes.as_mut()).is_err() {
                    bail!("{} is damaged", path.display());
                }
                Ok(DeviceKey::from_bytes(&bytes))
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {
                let key = rclinc_net::generate_key();
                self.write_atomically(KEY_FILE, key.to_bytes().as_ref())?;
                Ok(key)
            }
            Err(error) => Err(error).with_context(|| format!("cannot read {}", path.display())),
        }
    }

    /// Loads the state, or starts with an empty one.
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
        let old = OLD_STATES.iter().find_map(|(magic, missing)| {
            let payload = bytes.strip_prefix(*magic)?;
            Some([payload, missing].concat())
        });
        let state = match (bytes.strip_prefix(STATE_MAGIC), old) {
            (Some(payload), _) => decode_payload(payload),
            (None, Some(payload)) => decode_payload(&payload),
            (None, None) => bail!("{} has an unknown format", path.display()),
        };
        state.with_context(|| format!("{} is damaged", path.display()))
    }

    /// Replaces the stored state. Returns once it is on disk.
    pub fn save_state(&self, state: &PersistentState) -> anyhow::Result<()> {
        let frame = encode_frame(state, MAX_STATE_BYTES).context("cannot encode the state")?;
        let content = [STATE_MAGIC, &frame[HEADER_BYTES..]].concat();
        self.write_atomically(STATE_FILE, &content)
    }

    /// Loads the user's settings, or the defaults if there are none.
    pub fn load_config(&self) -> anyhow::Result<Config> {
        let path = self.path.join(CONFIG_FILE);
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

#[cfg(test)]
mod tests {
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
            b"rclinc-state-4\n",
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
