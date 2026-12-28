//! Only one graphical interface for each data directory.

use std::{
    fs::{self, File, TryLockError},
    io,
    path::Path,
    time::Duration,
};

use anyhow::Context;
use rclinc_clipboard::platform::{ControlListener, ControlStream, connect_control};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    time::{sleep, timeout},
};

/// How long the first one may take to answer.
const PATIENCE: Duration = Duration::from_secs(5);

/// How long it may take to end, which includes a background service of its own.
const PATIENCE_TO_END: Duration = Duration::from_secs(20);

/// The time between two attempts.
const PAUSE: Duration = Duration::from_millis(50);

/// The first byte of whoever wants the first one to end.
const QUIT: u8 = 1;

/// The first byte of whoever wants to compare versions, and of the answer. After it, each side
/// tells its own: the length in one byte, and the text.
const COMPARE: u8 = 2;

/// The answer to everything else.
const DONE: u8 = 1;

/// What came out of trying to be the first one.
#[derive(Debug)]
pub enum Instance {
    /// There is no other, or not any more.
    First(First),
    /// There is another of the same version, and it has been asked to show its window.
    Second,
    /// There is another of a different version, but it does not end. This is why.
    Blocked(anyhow::Error),
}

/// What somebody who starts another one wants from the first one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    /// To show its window.
    Open,
    /// To end.
    Quit,
}

/// Proof of being the only one, as long as it is kept.
#[derive(Debug)]
pub struct First {
    visitors: ControlListener,
    version: String,
    /// Released by the operating system when the process ends.
    _lock: File,
}

/// Becomes the first one that uses `directory`. If there is one of the same `version`, that is
/// asked to show its window instead. Any other version is asked to end, because whoever starts
/// this one after an update wants this one. An empty version is kept secret, as versions
/// before 0.1.1 did. The way to it is as private as the control channel
/// of the daemon.
pub async fn claim(directory: &Path, version: &str) -> anyhow::Result<Instance> {
    claim_within(directory, version, PATIENCE_TO_END).await
}

async fn claim_within(
    directory: &Path,
    version: &str,
    patience: Duration,
) -> anyhow::Result<Instance> {
    fs::create_dir_all(directory)
        .with_context(|| format!("cannot create the directory {}", directory.display()))?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(directory.join("lock"))
        .context("cannot open the lock file")?;
    let mut problem = None;
    loop {
        match lock.try_lock() {
            Ok(()) => break,
            Err(TryLockError::Error(error)) => {
                return Err(error).context("cannot lock the directory");
            }
            Err(TryLockError::WouldBlock) => {}
        }
        // It may have ended while it was talked to, so this is only looked at here.
        if let Some(problem) = problem {
            return Ok(Instance::Blocked(problem));
        }
        problem = match compare(directory, version).await {
            Ok(Some(other)) if other == version => return Ok(Instance::Second),
            Ok(_) => quit_within(directory, patience).await.err(),
            Err(error) => Some(error),
        };
    }
    let visitors = ControlListener::bind(directory).await;
    let visitors = visitors.context("cannot listen for a second start")?;
    Ok(Instance::First(First {
        visitors,
        version: version.to_owned(),
        _lock: lock,
    }))
}

/// Asks the one that uses `directory` to end, if there is one, and waits until it has.
pub async fn quit(directory: &Path) -> anyhow::Result<()> {
    quit_within(directory, PATIENCE_TO_END).await
}

async fn quit_within(directory: &Path, patience: Duration) -> anyhow::Result<()> {
    let lock = match File::options().write(true).open(directory.join("lock")) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        result => result.context("cannot open the lock file")?,
    };
    let is_free = || match lock.try_lock() {
        Ok(()) => Ok(true),
        Err(TryLockError::WouldBlock) => Ok(false),
        Err(TryLockError::Error(error)) => Err(error).context("cannot lock the directory"),
    };
    if is_free()? {
        return Ok(());
    }
    // The answer shows that it was noticed.
    let noticed = async |stream: &mut ControlStream| stream.read_u8().await.map(drop);
    talk(directory, QUIT, noticed).await?;
    let ended = timeout(patience, async {
        while !is_free()? {
            sleep(PAUSE).await;
        }
        Ok(())
    });
    ended.await.context("the open rclinc does not end")?
}

/// Exchanges versions with the first one. Those before 0.1.1 do not tell theirs.
async fn compare(directory: &Path, version: &str) -> anyhow::Result<Option<String>> {
    let exchange = async |stream: &mut ControlStream| {
        if stream.read_u8().await? != COMPARE {
            return Ok(None);
        }
        let other = receive(stream).await?;
        send(stream, version).await?;
        // The first one closes the connection when it has read that.
        let _ = stream.read_u8().await;
        Ok(Some(other))
    };
    talk(directory, COMPARE, exchange).await
}

/// Connects to the first one, says `first`, and leaves the rest to `go_on`.
async fn talk<T>(
    directory: &Path,
    first: u8,
    go_on: impl AsyncFnOnce(&mut ControlStream) -> io::Result<T>,
) -> anyhow::Result<T> {
    let talk = async {
        let mut stream = loop {
            match connect_control(directory).await {
                Ok(stream) => break stream,
                // It has the lock, but does not listen yet.
                Err(_) => sleep(PAUSE).await,
            }
        };
        stream.write_u8(first).await?;
        stream.flush().await?;
        go_on(&mut stream).await
    };
    let result = timeout(PATIENCE, talk).await;
    let result = result.context("the rclinc that is open already does not answer")?;
    result.context("cannot talk to the rclinc that is open already")
}

async fn send(stream: &mut ControlStream, version: &str) -> io::Result<()> {
    let length = u8::try_from(version.len()).map_err(io::Error::other)?;
    stream.write_u8(length).await?;
    stream.write_all(version.as_bytes()).await?;
    stream.flush().await
}

async fn receive(stream: &mut ControlStream) -> io::Result<String> {
    let mut version = vec![0; stream.read_u8().await?.into()];
    stream.read_exact(&mut version).await?;
    String::from_utf8(version).map_err(io::Error::other)
}

impl First {
    /// Waits until somebody tries to start another one and wants something from this one.
    pub async fn next_visit(&self) -> io::Result<Wish> {
        loop {
            let mut stream = self.visitors.accept().await?;
            let wish = timeout(Duration::from_secs(1), self.answer(&mut stream)).await;
            // Whoever says nothing or has left again gets the harmless one.
            if let Some(wish) = wish
                .unwrap_or(Ok(Some(Wish::Open)))
                .unwrap_or(Some(Wish::Open))
            {
                return Ok(wish);
            }
        }
    }

    /// Without a wish if the other one is of a different version. It decides what comes next.
    async fn answer(&self, stream: &mut ControlStream) -> io::Result<Option<Wish>> {
        let wish = match stream.read_u8().await? {
            COMPARE if !self.version.is_empty() => {
                stream.write_u8(COMPARE).await?;
                send(stream, &self.version).await?;
                let other = receive(stream).await?;
                return Ok((other == self.version).then_some(Wish::Open));
            }
            QUIT => Wish::Quit,
            _ => Wish::Open,
        };
        // Whoever has left again does not have to know.
        let _ = stream.write_u8(DONE).await;
        let _ = stream.flush().await;
        Ok(Some(wish))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It answers, but goes on running.
    #[tokio::test]
    async fn whoever_does_not_end_blocks_another_version() {
        let directory = tempfile::tempdir().unwrap();
        let own = directory.path();
        let Instance::First(first) = claim(own, "0.1.1 (aaaaaaa)").await.unwrap() else {
            panic!("somebody else is there");
        };
        let stubborn = async {
            let wish = first.next_visit().await.unwrap();
            assert_eq!(wish, Wish::Quit);
            std::future::pending::<()>().await;
        };
        let second = claim_within(own, "0.1.1 (bbbbbbb)", Duration::from_millis(200));
        tokio::select! {
            () = stubborn => {}
            second = second => match second.unwrap() {
                Instance::Blocked(problem) => {
                    assert!(problem.to_string().contains("does not end"), "{problem}");
                }
                other => panic!("{other:?}"),
            },
        }
    }
}
