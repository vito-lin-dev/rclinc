//! Only one graphical interface for each data directory.

use std::{
    fs::{self, File, TryLockError},
    io,
    path::Path,
    time::Duration,
};

use anyhow::{Context, bail};
use rclinc_clipboard::platform::{ControlListener, connect_control};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    time::timeout,
};

/// How long the first one may take to answer.
const PATIENCE: Duration = Duration::from_secs(5);

/// What came out of trying to be the first one.
#[derive(Debug)]
pub enum Instance {
    /// There was no other.
    First(First),
    /// There is another, and it has been asked to show its window.
    Second,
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
            match timeout(PATIENCE, visit(directory)).await {
                Ok(result) => result.context("cannot talk to the rclinc that is open already")?,
                Err(_) => bail!("the rclinc that is open already does not answer"),
            }
            Ok(Instance::Second)
        }
        Err(TryLockError::Error(error)) => Err(error).context("cannot lock the directory"),
    }
}

/// Connecting is all there is to say. The answer shows that it was noticed.
async fn visit(directory: &Path) -> io::Result<()> {
    let mut stream = loop {
        match connect_control(directory).await {
            Ok(stream) => break stream,
            // It has the lock, but does not listen yet.
            Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
        }
    };
    stream.read_u8().await.map(drop)
}

impl First {
    /// Waits until somebody tries to start another one.
    pub async fn next_visit(&self) -> io::Result<()> {
        let mut stream = self.visitors.accept().await?;
        // Whoever has left again wanted the same.
        let _ = stream.write_all(&[1]).await;
        let _ = stream.flush().await;
        Ok(())
    }
}
