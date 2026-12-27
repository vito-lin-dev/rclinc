//! Only one graphical interface for each data directory.

use std::{
    fs::{self, File, TryLockError},
    io,
    path::Path,
    time::Duration,
};

use anyhow::Context;
use rclinc_clipboard::platform::{ControlListener, connect_control};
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

/// What came out of trying to be the first one.
#[derive(Debug)]
pub enum Instance {
    /// There was no other.
    First(First),
    /// There is another, and it has been asked to show its window.
    Second,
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
    /// Released by the operating system when the process ends.
    _lock: File,
}

/// Becomes the first one that uses `directory`, or asks that one to show its window. The way
/// to it is as private as the control channel of the daemon.
pub async fn claim(directory: &Path) -> anyhow::Result<Instance> {
    fs::create_dir_all(directory)
        .with_context(|| format!("cannot create the directory {}", directory.display()))?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(directory.join("lock"))
        .context("cannot open the lock file")?;
    match lock.try_lock() {
        Ok(()) => {
            let visitors = ControlListener::bind(directory).await;
            let visitors = visitors.context("cannot listen for a second start")?;
            Ok(Instance::First(First {
                visitors,
                _lock: lock,
            }))
        }
        Err(TryLockError::WouldBlock) => {
            visit(directory, Wish::Open).await?;
            Ok(Instance::Second)
        }
        Err(TryLockError::Error(error)) => Err(error).context("cannot lock the directory"),
    }
}

/// Asks the one that uses `directory` to end, if there is one, and waits until it has.
pub async fn quit(directory: &Path) -> anyhow::Result<()> {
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
    visit(directory, Wish::Quit).await?;
    let ended = timeout(PATIENCE_TO_END, async {
        while !is_free()? {
            sleep(PAUSE).await;
        }
        Ok(())
    });
    ended.await.context("the open rclinc does not end")?
}

/// Tells the first one what is wanted. The answer shows that it was noticed.
async fn visit(directory: &Path, wish: Wish) -> anyhow::Result<()> {
    let talk = async {
        let mut stream = loop {
            match connect_control(directory).await {
                Ok(stream) => break stream,
                // It has the lock, but does not listen yet.
                Err(_) => sleep(PAUSE).await,
            }
        };
        stream.write_u8(u8::from(wish == Wish::Quit)).await?;
        stream.flush().await?;
        stream.read_u8().await.map(drop)
    };
    let result = timeout(PATIENCE, talk).await;
    let result = result.context("the rclinc that is open already does not answer")?;
    result.context("cannot talk to the rclinc that is open already")
}

impl First {
    /// Waits until somebody tries to start another one.
    pub async fn next_visit(&self) -> io::Result<Wish> {
        let mut stream = self.visitors.accept().await?;
        // Whoever says nothing or has left again gets the harmless one.
        let wish = match timeout(Duration::from_secs(1), stream.read_u8()).await {
            Ok(Ok(1)) => Wish::Quit,
            _ => Wish::Open,
        };
        let _ = stream.write_all(&[1]).await;
        let _ = stream.flush().await;
        Ok(wish)
    }
}
