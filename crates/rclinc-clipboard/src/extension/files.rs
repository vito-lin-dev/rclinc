//! The copies of the extension on the disk.
//!
//! The order is that of `collectFromDatadirs` in `js/misc/fileUtils.js` of GNOME Shell 46: first
//! the directory of the user, then those of the system. The first copy of an extension counts.

use std::{
    env,
    ffi::OsString,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

use serde::Deserialize;

use super::Obstacle;
use crate::gnome::{EXTENSION_VERSION, extension_version};

pub(super) const UUID: &str = "rclinc@localhost";

/// Below a directory for data.
const EXTENSIONS: &str = "gnome-shell/extensions";

const METADATA: &str = "metadata.json";
const CODE: &str = "extension.js";

/// Everything a copy of the extension may consist of. Somebody may have copied the whole
/// directory of the source code. Without the first file, GNOME Shell ignores the rest.
const FILES: [&str; 4] = [METADATA, CODE, "README.md", "tests/extension.test.mjs"];
const SUBDIRECTORY: &str = "tests";

/// In every version of the extension, and in no other one.
const MARKS: [&str; 2] = ["org.gnome.Shell.Extensions.Rclinc", "org.rclinc.Daemon1"];

/// Far more than any of these files has.
const MAX_BYTES: u64 = 1024 * 1024;

/// Where GNOME Shell looks for extensions.
#[derive(Debug, Clone)]
pub(super) struct Places {
    pub(super) home: PathBuf,
    pub(super) user: PathBuf,
    /// The first one counts.
    pub(super) system: Vec<PathBuf>,
}

/// A copy of the extension.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Installed {
    pub(super) path: PathBuf,
    /// The version of its interface. The first ones had none.
    version: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Copies {
    pub(super) user: Option<Installed>,
    pub(super) system: Option<Installed>,
}

#[derive(Deserialize)]
struct Metadata {
    uuid: String,
    name: String,
}

impl Installed {
    /// Reads what is in the directory, as GNOME Shell would: links are followed.
    fn read(path: PathBuf) -> Option<Self> {
        let metadata: Metadata = serde_json::from_str(&read(&path.join(METADATA))?).ok()?;
        (metadata.uuid == UUID).then(|| Self {
            version: version(&path),
            path,
        })
    }

    pub(super) fn fits(&self) -> bool {
        self.version >= EXTENSION_VERSION
    }
}

fn version(directory: &Path) -> u32 {
    let code = read(&directory.join(CODE)).unwrap_or_default();
    extension_version(&code).unwrap_or(0)
}

fn read(path: &Path) -> Option<String> {
    let mut text = String::new();
    let file = File::open(path).ok()?;
    file.take(MAX_BYTES).read_to_string(&mut text).ok()?;
    Some(text)
}

impl Copies {
    /// The one that GNOME Shell takes at the next login.
    pub(super) fn used(&self) -> Option<&Installed> {
        self.user.as_ref().or(self.system.as_ref())
    }

    /// The copy of the user, if it is too old and keeps a newer one from being used.
    pub(super) fn covering(&self) -> Option<&Installed> {
        let (user, system) = (self.user.as_ref()?, self.system.as_ref()?);
        (!user.fits() && system.version > user.version).then_some(user)
    }
}

impl Places {
    #[cfg(target_os = "linux")]
    pub(super) fn of_session() -> Result<Self, String> {
        Self::new(|name| env::var_os(name)).ok_or_else(|| "HOME is not set".to_owned())
    }

    /// Follows the XDG Base Directory Specification, like GNOME Shell.
    fn new(variable: impl Fn(&str) -> Option<OsString>) -> Option<Self> {
        let path = |name| {
            let path = PathBuf::from(variable(name)?);
            path.is_absolute().then_some(path)
        };
        let home = path("HOME")?;
        let user = path("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"));
        let system = variable("XDG_DATA_DIRS").filter(|list| !list.is_empty());
        let system = system.unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        // An AppImage adds a directory of its own, which GNOME Shell does not know.
        let own = path("APPDIR");
        let is_common = |path: &PathBuf| {
            path.is_absolute() && own.as_ref().is_none_or(|own| !path.starts_with(own))
        };
        Some(Self {
            home,
            user,
            system: env::split_paths(&system).filter(is_common).collect(),
        })
    }

    /// Looks for copies. `known` is where GNOME Shell has found one, in case this program was
    /// started with other settings.
    pub(super) fn find(&self, known: Option<&Path>) -> Copies {
        let below = |directory: &Path| directory.join(EXTENSIONS).join(UUID);
        let own = below(&self.user);
        let elsewhere = known.filter(|known| **known != own).map(Path::to_owned);
        let mut system = self.system.iter().map(|it| below(it)).chain(elsewhere);
        Copies {
            system: system.find_map(Installed::read),
            user: Installed::read(own),
        }
    }

    /// Why a copy of the user must not be removed.
    pub(super) fn obstacle(&self, copy: &Path) -> Option<Obstacle> {
        let Ok(rest) = copy.strip_prefix(&self.home) else {
            return Some(Obstacle::Elsewhere);
        };
        let direct = self.home.canonicalize().map(|home| home.join(rest));
        match (direct, copy.canonicalize()) {
            (Ok(direct), Ok(real)) if direct == real => {}
            _ => return Some(Obstacle::Link),
        }
        match is_only_ours(copy) {
            Ok(true) => None,
            Ok(false) => Some(Obstacle::Foreign),
            Err(error) if error.kind() == io::ErrorKind::InvalidInput => Some(Obstacle::Link),
            Err(_) => Some(Obstacle::Foreign),
        }
    }

    /// See [`super::remove_old`].
    pub(super) fn remove_old(&self) -> Result<(), String> {
        let copies = self.find(None);
        let Some(Installed { path, .. }) = copies.covering() else {
            return Err("there is no old copy that is used instead of a new one".to_owned());
        };
        let fail = |reason: &dyn std::fmt::Display| format!("{}: {reason}", path.display());
        if let Some(obstacle) = self.obstacle(path) {
            return Err(fail(&obstacle));
        }
        remove(path).map_err(|error| fail(&error))
    }
}

/// Whether there is nothing in a directory but files of the extension. A link is an error.
fn is_only_ours(directory: &Path) -> io::Result<bool> {
    let mut waiting = vec![PathBuf::new()];
    while let Some(below) = waiting.pop() {
        for entry in fs::read_dir(directory.join(&below))? {
            let entry = entry?;
            let path = below.join(entry.file_name());
            // Does not follow links.
            let kind = entry.file_type()?;
            if kind.is_symlink() {
                return Err(io::ErrorKind::InvalidInput.into());
            } else if kind.is_dir() && path == Path::new(SUBDIRECTORY) {
                waiting.push(path);
            } else if !(kind.is_file() && FILES.iter().any(|file| path == Path::new(file))) {
                return Ok(false);
            }
        }
    }
    let metadata = read(&directory.join(METADATA)).unwrap_or_default();
    let metadata: Metadata = serde_json::from_str(&metadata)?;
    let code = read(&directory.join(CODE)).unwrap_or_default();
    Ok(metadata.uuid == UUID
        && metadata.name == "rclinc"
        && MARKS.iter().all(|mark| code.contains(mark)))
}

/// Removes the files by their names and then the directory, which has to be empty by then. So
/// nothing disappears that [`is_only_ours`] has not seen.
fn remove(directory: &Path) -> io::Result<()> {
    let forgive = |result: io::Result<()>| match result {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    };
    for file in FILES {
        forgive(fs::remove_file(directory.join(file)))?;
    }
    forgive(fs::remove_dir(directory.join(SUBDIRECTORY)))?;
    fs::remove_dir(directory)
}

#[cfg(test)]
pub(super) mod tests {
    use std::os::unix::fs::symlink;

    use tempfile::TempDir;

    use super::*;

    /// A home directory and one of the system, which are gone after the test.
    pub(in crate::extension) struct Computer {
        root: TempDir,
        pub(in crate::extension) places: Places,
    }

    impl Computer {
        pub(in crate::extension) fn new() -> Self {
            let root = tempfile::tempdir().unwrap();
            let home = root.path().join("home");
            let places = Places {
                user: home.join(".local/share"),
                system: ["local", "share"].map(|it| root.path().join(it)).into(),
                home,
            };
            fs::create_dir(&places.home).unwrap();
            Self { root, places }
        }

        pub(in crate::extension) fn user(&self) -> PathBuf {
            self.places.user.join(EXTENSIONS).join(UUID)
        }

        pub(in crate::extension) fn system(&self) -> PathBuf {
            self.places.system[1].join(EXTENSIONS).join(UUID)
        }

        /// An old copy in the home directory, and a new one from a package.
        pub(in crate::extension) fn covered() -> Self {
            let computer = Self::new();
            install(&computer.user(), 1);
            install(&computer.system(), EXTENSION_VERSION);
            computer
        }
    }

    /// Puts the extension of this repository there, as if it had another version.
    pub(in crate::extension) fn install(directory: &Path, version: u32) {
        let code = include_str!("../../../../gnome-extension/extension.js");
        let current = format!("value=\"{EXTENSION_VERSION}\"");
        assert!(code.contains(&current));
        fs::create_dir_all(directory).unwrap();
        let code = code.replace(&current, &format!("value=\"{version}\""));
        fs::write(directory.join(CODE), code).unwrap();
        let metadata = include_str!("../../../../gnome-extension/metadata.json");
        fs::write(directory.join(METADATA), metadata).unwrap();
    }

    /// Everything below a directory, with what is in the files.
    pub(in crate::extension) fn everything(directory: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
        let mut found = Vec::new();
        let mut waiting = vec![directory.to_owned()];
        while let Some(directory) = waiting.pop() {
            for entry in fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() && !path.is_symlink() {
                    waiting.push(path.clone());
                }
                found.push((path.clone(), fs::read(path).ok()));
            }
        }
        found.sort();
        found
    }

    /// Nothing may be removed, and the reason is this one.
    fn expect_refusal(computer: &Computer, obstacle: Obstacle) {
        let before = everything(computer.root.path());
        assert_eq!(
            computer.places.obstacle(&computer.user()),
            Some(obstacle),
            "{obstacle:?}"
        );
        let reason = computer.places.remove_old().unwrap_err();
        assert!(reason.contains(&obstacle.to_string()), "{reason}");
        assert_eq!(everything(computer.root.path()), before);
    }

    #[test]
    fn the_directories_are_those_of_gnome() {
        let places = |variables: &[(&str, &str)]| {
            Places::new(|name| {
                let found = variables.iter().find(|(key, _)| *key == name);
                found.map(|(_, value)| value.into())
            })
        };
        let usual = places(&[("HOME", "/home/a")]).unwrap();
        assert_eq!(usual.user, Path::new("/home/a/.local/share"));
        let system = ["/usr/local/share", "/usr/share"].map(PathBuf::from);
        assert_eq!(usual.system, system);
        let other = places(&[
            ("HOME", "/home/a"),
            ("XDG_DATA_HOME", "/home/a/data"),
            ("APPDIR", "/tmp/.mount_x"),
            (
                "XDG_DATA_DIRS",
                "/tmp/.mount_x/usr/share:relative:/snap:/usr/share",
            ),
        ]);
        let other = other.unwrap();
        assert_eq!(other.user, Path::new("/home/a/data"));
        assert_eq!(other.system, ["/snap", "/usr/share"].map(PathBuf::from));
        assert!(places(&[]).is_none());
        let relative = places(&[("HOME", "/home/a"), ("XDG_DATA_HOME", "data")]);
        assert_eq!(relative.unwrap().user, usual.user);
    }

    #[test]
    fn a_copy_in_the_home_directory_counts_first() {
        let computer = Computer::covered();
        let copies = computer.places.find(None);
        assert_eq!(copies.used().unwrap().path, computer.user());
        assert_eq!(copies.covering().unwrap().path, computer.user());
        // It does no harm if it fits as well.
        install(&computer.user(), EXTENSION_VERSION);
        assert_eq!(computer.places.find(None).covering(), None);
        // And without a new one, it is better than nothing.
        install(&computer.user(), 1);
        fs::remove_dir_all(computer.system()).unwrap();
        let copies = computer.places.find(None);
        assert_eq!(copies.covering(), None);
        assert!(!copies.used().unwrap().fits());
    }

    /// Then GNOME Shell ignores it, and so it covers nothing.
    #[test]
    fn a_directory_without_valid_metadata_is_no_copy() {
        for metadata in [
            "",
            "{}",
            "{\"uuid\": \"other@localhost\", \"name\": \"rclinc\"}",
        ] {
            let computer = Computer::covered();
            fs::write(computer.user().join(METADATA), metadata).unwrap();
            let copies = computer.places.find(None);
            assert_eq!(copies.user, None);
            assert_eq!(copies.used().unwrap().path, computer.system());
            let before = everything(computer.root.path());
            computer.places.remove_old().unwrap_err();
            assert_eq!(everything(computer.root.path()), before);
        }
    }

    #[test]
    fn a_copy_that_only_gnome_knows_counts_as_well() {
        let computer = Computer::new();
        let known = computer.root.path().join("elsewhere");
        install(&known, EXTENSION_VERSION);
        assert_eq!(computer.places.find(None), Copies::default());
        let copies = computer.places.find(Some(&known));
        assert_eq!(copies.used().unwrap().path, known);
    }

    #[test]
    fn the_old_copy_is_removed_and_nothing_else() {
        let computer = Computer::covered();
        let neighbour = computer.user().with_file_name("other@localhost");
        fs::create_dir(&neighbour).unwrap();
        fs::write(neighbour.join("extension.js"), "other").unwrap();
        // As if somebody had copied the whole directory of the source code.
        fs::create_dir(computer.user().join(SUBDIRECTORY)).unwrap();
        for file in &FILES[2..] {
            fs::write(computer.user().join(file), "text").unwrap();
        }
        let old = computer.user();
        let mut expected = everything(computer.root.path());
        expected.retain(|(path, _)| !path.starts_with(&old));

        assert_eq!(computer.places.obstacle(&old), None);
        computer.places.remove_old().unwrap();
        assert_eq!(everything(computer.root.path()), expected);
        let used = computer.places.find(None).used().unwrap().path.clone();
        assert_eq!(used, computer.system());
        // There is nothing left to remove.
        computer.places.remove_old().unwrap_err();
        assert_eq!(everything(computer.root.path()), expected);
    }

    #[test]
    fn a_copy_that_covers_nothing_stays() {
        for versions in [(1, None), (1, Some(1)), (2, Some(2)), (3, Some(2))] {
            let computer = Computer::new();
            install(&computer.user(), versions.0);
            if let Some(version) = versions.1 {
                install(&computer.system(), version);
            }
            let before = everything(computer.root.path());
            computer.places.remove_old().unwrap_err();
            assert_eq!(everything(computer.root.path()), before, "{versions:?}");
        }
    }

    #[test]
    fn links_are_not_followed_and_not_removed() {
        // The directory itself, as developers do it.
        let computer = Computer::covered();
        let source = computer.places.home.join("source");
        fs::rename(computer.user(), &source).unwrap();
        symlink(&source, computer.user()).unwrap();
        expect_refusal(&computer, Obstacle::Link);

        // One above it.
        let computer = Computer::covered();
        let real = computer.places.home.join("dotfiles");
        fs::rename(&computer.places.user, &real).unwrap();
        symlink(&real, &computer.places.user).unwrap();
        expect_refusal(&computer, Obstacle::Link);

        // A file in it.
        let computer = Computer::covered();
        let code = computer.places.home.join("extension.js");
        fs::rename(computer.user().join(CODE), &code).unwrap();
        symlink(&code, computer.user().join(CODE)).unwrap();
        expect_refusal(&computer, Obstacle::Link);

        // The home directory may be one, as on some systems.
        let mut computer = Computer::covered();
        let link = computer.root.path().join("link");
        symlink(&computer.places.home, &link).unwrap();
        computer.places.user = link.join(".local/share");
        computer.places.home = link;
        computer.places.remove_old().unwrap();
    }

    #[test]
    fn only_a_copy_in_the_home_directory_is_removed() {
        let mut computer = Computer::covered();
        let outside = computer.root.path().join("data");
        fs::rename(&computer.places.user, &outside).unwrap();
        computer.places.user = outside;
        expect_refusal(&computer, Obstacle::Elsewhere);
        // That of the system is never looked at, whatever happens to be older.
        let system = computer.places.obstacle(&computer.system());
        assert_eq!(system, Some(Obstacle::Elsewhere));
    }

    #[test]
    fn a_directory_with_anything_else_stays() {
        let name = |computer: &Computer| {
            let metadata = format!("{{\"uuid\": \"{UUID}\", \"name\": \"my own\"}}");
            fs::write(computer.user().join(METADATA), metadata).unwrap();
        };
        let code = |computer: &Computer| {
            fs::write(computer.user().join(CODE), "export default class {}").unwrap();
        };
        let notes = |computer: &Computer| {
            fs::write(computer.user().join("notes.txt"), "mine").unwrap();
        };
        let directory = |computer: &Computer| {
            fs::create_dir(computer.user().join("schemas")).unwrap();
        };
        let hidden = |computer: &Computer| {
            fs::create_dir(computer.user().join(SUBDIRECTORY)).unwrap();
            fs::write(computer.user().join("tests/.notes"), "mine").unwrap();
        };
        let changes: [&dyn Fn(&Computer); 5] = [&name, &code, &notes, &directory, &hidden];
        for change in changes {
            let computer = Computer::covered();
            change(&computer);
            expect_refusal(&computer, Obstacle::Foreign);
        }
    }
}
