//! `rclinc reset`: gives this device a new identity.
//!
//! Key and state only make sense together, and a running daemon writes the state again.
//! So the order matters: first the daemon ends, then the key goes, then the rest. If this
//! is interrupted, no daemon starts with what is left (S23), and `reset` can be repeated.

use std::{
    fmt::Write as _,
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, bail};
use rclinc_clipboard::platform;
use rclinc_core::{DeviceId, DeviceName};

use crate::{
    DataDir,
    service::{self, Running},
};

/// What has to be typed to go on.
pub(crate) const CONFIRMATION: &str = "reset";

/// What there is to do.
pub(crate) struct Reset {
    data_dir: PathBuf,
    id: Option<DeviceId>,
    name: Option<DeviceName>,
    /// In the order in which they are deleted.
    files: Vec<PathBuf>,
    /// The service that runs the daemon.
    service: Option<Running>,
}

impl Reset {
    /// Looks at the device in `data_dir`. Returns nothing if there is none. `is_default`
    /// tells whether a daemon uses this directory unless it is told otherwise.
    pub(crate) async fn plan(data_dir: &Path, is_default: bool) -> anyhow::Result<Option<Self>> {
        let files = match DataDir::identity_files(data_dir) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            files => files.with_context(|| format!("cannot read {}", data_dir.display()))?,
        };
        if files.is_empty() {
            return Ok(None);
        }
        let (id, name) = DataDir::identity(data_dir);
        Ok(Some(Self {
            data_dir: data_dir.to_owned(),
            id,
            name,
            files,
            service: service::running(data_dir, is_default).await?,
        }))
    }

    /// What will be deleted and what that means.
    pub(crate) fn describe(&self) -> String {
        let id = match self.id {
            Some(id) => id.to_string(),
            None => "not known, because its key is missing".to_owned(),
        };
        let name = self.name.as_ref();
        let name = name.map_or_else(String::new, |name| format!(" ({name})"));
        format!(
            "device     {id}{name}\n\
             data       {}\n\n\
             This deletes {}. The settings and the log stay.\n\
             The device gets a new id. It leaves its group and has to be paired again.\n",
            self.data_dir.display(),
            names(&self.files).join(", ")
        )
    }

    /// The steps, for people.
    pub(crate) fn steps(&self) -> anyhow::Result<String> {
        let mut text = String::new();
        if let Some(service) = &self.service {
            text.push_str(&service::show(&service.stop_steps()));
        }
        text.push_str("ask the daemon to stop, if one is still running\n");
        text.push_str("wait until it has ended\n");
        for file in &self.files {
            writeln!(text, "remove {}", file.display())?;
        }
        if let Some(service) = &self.service {
            text.push_str(&service::show(&service.start_steps()?));
        }
        Ok(text)
    }

    /// Does it. Waits up to `patience` for the daemon to end. Returns what to tell the user.
    pub(crate) async fn carry_out(&self, patience: Duration) -> anyhow::Result<String> {
        // Before anything is done, because it is needed at the end.
        if let Some(service) = &self.service {
            service.start_steps()?;
        }
        let lock = match self.stop(patience).await {
            Ok(lock) => lock,
            Err(error) => {
                let error = error.context("nothing has been deleted");
                return Err(match self.start().await {
                    Ok(_) => error,
                    Err(_) => error.context("the service has been stopped"),
                });
            }
        };
        // The daemon may have saved its first state since the plan was made.
        let files = DataDir::identity_files(&self.data_dir)
            .with_context(|| format!("cannot read {}", self.data_dir.display()));
        let remove = |path: &Path| {
            fs::remove_file(path)?;
            platform::sync_directory(&self.data_dir)
        };
        let deleted = files.and_then(|files| delete(&files, remove));
        if let (Err(_), Some(_)) = (&deleted, &self.service) {
            return deleted.map(|()| String::new()).context(
                "the service has been stopped; it starts again when `rclinc reset` is complete",
            );
        }
        deleted?;
        drop(lock);
        let running = self.start().await.context(
            "the identity has been deleted, but the service does not start again; try \
             `rclinc service install --replace`",
        )?;
        Ok(self.farewell(running))
    }

    /// Ends the daemon and makes sure that no other one starts.
    async fn stop(&self, patience: Duration) -> anyhow::Result<DataDir> {
        if let Some(service) = &self.service {
            service.stop().await?;
        }
        service::stop_daemon(&self.data_dir, patience).await?;
        match DataDir::open_unchecked_patiently(&self.data_dir).await? {
            Ok(lock) => Ok(lock),
            Err(_) => bail!("the data directory is still in use; is the daemon stuck?"),
        }
    }

    /// Starts the service again if there was one. Returns whether there was.
    async fn start(&self) -> anyhow::Result<bool> {
        match &self.service {
            Some(service) => service.start().await.map(|()| true),
            None => Ok(false),
        }
    }

    fn farewell(&self, running: bool) -> String {
        let old = match self.id {
            Some(id) => format!(
                "The old id was {id}.\nUnless it has been revoked already, run this on another \
                 member:\n\n    rclinc revoke {id}\n"
            ),
            None => "The old id is not known here. `rclinc peers` on another member shows it; \
                     revoke it\nthere with `rclinc revoke <ID>`.\n"
                .to_owned(),
        };
        let start = match running {
            true => "The daemon is running again.",
            false => "No daemon is running. Start it with `rclinc daemon`.",
        };
        format!(
            "This device has no identity any more and gets a new one with the next start.\n\
             {start}\n\n{old}\n\
             To join the group again, run `rclinc pair start` on a member, then here:\n\n    \
             rclinc pair join <code> --name <name>\n"
        )
    }
}

fn names(files: &[PathBuf]) -> Vec<String> {
    let names = files.iter().filter_map(|path| path.file_name());
    names
        .map(|name| name.to_string_lossy().into_owned())
        .collect()
}

/// Deletes the files in this order. `remove` deletes one of them for good.
fn delete(files: &[PathBuf], remove: impl Fn(&Path) -> io::Result<()>) -> anyhow::Result<()> {
    for (done, file) in files.iter().enumerate() {
        if let Err(error) = remove(file) {
            let deleted = match names(&files[..done]) {
                names if names.is_empty() => "nothing".to_owned(),
                names => names.join(", "),
            };
            return Err(error).with_context(|| {
                format!(
                    "cannot delete {}; deleted so far: {deleted}. Run `rclinc reset` again to \
                     complete this",
                    file.display()
                )
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use rclinc_clipboard::platform::ControlListener;

    use super::*;
    use rclinc_node::{Requests, Subscribers};

    use crate::control::{self, Request, Response};

    /// A device that has been in use, without a daemon.
    fn device() -> (tempfile::TempDir, DeviceId) {
        let directory = tempfile::tempdir().unwrap();
        let data_dir = DataDir::open(directory.path()).unwrap().unwrap();
        let key = data_dir.load_or_create_key().unwrap();
        let state = data_dir.load_state(&key).unwrap();
        data_dir.save_state(&state).unwrap();
        for name in [
            "state.format-2.backup-2",
            "state.format-1.backup",
            "state.txt",
        ] {
            fs::write(directory.path().join(name), "old").unwrap();
        }
        fs::write(directory.path().join("config.toml"), "# mine").unwrap();
        (directory, key.id())
    }

    /// Without looking for a service, which would be that of whoever runs the tests.
    fn plan(directory: &Path) -> Reset {
        let (id, name) = DataDir::identity(directory);
        Reset {
            data_dir: directory.to_owned(),
            id,
            name,
            files: DataDir::identity_files(directory).unwrap(),
            service: None,
        }
    }

    fn content(directory: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let files = fs::read_dir(directory).unwrap();
        let files = files.map(|entry| entry.unwrap().path());
        let mut files: Vec<_> = files
            .filter(|path| path.is_file())
            .map(|path| (path.clone(), fs::read(path).unwrap()))
            .collect();
        files.sort();
        files
    }

    #[tokio::test]
    async fn key_state_and_copies_go_and_the_rest_stays() {
        let (directory, id) = device();
        let reset = plan(directory.path());
        let all = "identity.key, state, state.format-1.backup, state.format-2.backup-2";
        assert!(reset.describe().contains(&format!("deletes {all}. ")));
        assert!(reset.describe().contains(&id.to_string()));
        let steps = reset.steps().unwrap();
        let ends = steps.find("wait until it has ended").unwrap();
        assert!(ends < steps.find("remove ").unwrap(), "{steps}");

        let text = reset.carry_out(Duration::from_secs(5)).await.unwrap();
        assert!(text.contains(&format!("rclinc revoke {id}\n")), "{text}");
        assert!(text.contains("Start it with `rclinc daemon`"), "{text}");
        let left: Vec<_> = content(directory.path())
            .into_iter()
            .map(|it| it.0)
            .collect();
        let left = names(&left);
        assert_eq!(left, ["config.toml", "lock", "state.txt"]);
        assert!(
            Reset::plan(directory.path(), false)
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn files_that_appear_before_the_daemon_ends_go_as_well() {
        let directory = tempfile::tempdir().unwrap();
        let data_dir = DataDir::open(directory.path()).unwrap().unwrap();
        let key = data_dir.load_or_create_key().unwrap();
        let reset = plan(directory.path());
        // The daemon saves its first state while the user is still being asked.
        let state = data_dir.load_state(&key).unwrap();
        data_dir.save_state(&state).unwrap();
        drop(data_dir);
        reset.carry_out(Duration::from_secs(1)).await.unwrap();
        assert!(!directory.path().join("identity.key").exists());
        assert!(!directory.path().join("state").exists());
    }

    #[tokio::test]
    async fn nothing_is_deleted_while_the_daemon_does_not_end() {
        let (directory, _) = device();
        let reset = plan(directory.path());
        let before = content(directory.path());

        // It agrees to stop, but does not.
        let listener = ControlListener::bind(directory.path()).await.unwrap();
        let (sender, mut requests) = tokio::sync::mpsc::channel(4);
        let server = tokio::spawn(control::serve(
            listener,
            Requests::new(sender, Subscribers::default()),
        ));
        let answers = tokio::spawn(async move {
            while let Some((request, answer)) = requests.recv().await {
                let _ = answer.send(match request {
                    Request::Id => Response::Id(DeviceId::from_bytes([1; 32])),
                    _ => Response::Done,
                });
            }
        });
        let error = reset.carry_out(Duration::from_millis(300)).await;
        let error = format!("{:#}", error.unwrap_err());
        assert!(error.starts_with("nothing has been deleted: the daemon does not stop"));
        assert_eq!(content(directory.path()), before);
        server.abort();
        answers.abort();
        let _ = tokio::join!(server, answers);

        // It cannot be reached, but still uses the directory.
        let daemon = DataDir::open_unchecked(directory.path()).unwrap().unwrap();
        let error = reset.carry_out(Duration::from_millis(300)).await;
        assert!(format!("{:#}", error.unwrap_err()).contains("still in use"));
        drop(daemon);
        assert_eq!(content(directory.path()), before);
    }

    #[test]
    fn an_interrupted_reset_tells_what_is_gone() {
        let files = ["identity.key", "state", "state.format-1.backup"];
        let files = files.map(|name| Path::new("/data").join(name));
        let removed = RefCell::new(Vec::new());
        let remove = |fails: &'static str| {
            let removed = &removed;
            move |path: &Path| {
                if path.ends_with(fails) {
                    return Err(io::Error::other("no"));
                }
                removed.borrow_mut().push(path.to_owned());
                Ok(())
            }
        };
        let error = delete(&files, remove("state.format-1.backup")).unwrap_err();
        let error = format!("{error:#}");
        assert!(
            error.contains("deleted so far: identity.key, state."),
            "{error}"
        );
        assert!(error.contains("Run `rclinc reset` again"), "{error}");
        assert_eq!(removed.take(), files[..2]);
        let error = format!("{:#}", delete(&files, remove("identity.key")).unwrap_err());
        assert!(error.contains("deleted so far: nothing."), "{error}");
        assert!(
            removed.take().is_empty(),
            "the state stays while the key is there"
        );
    }
}
