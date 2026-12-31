//! One connection of the control channel, seen from either side.

use std::{io, path::Path};

use rclinc_clipboard::platform::{ControlStream, connect_control};
use rclinc_core::codec::{FrameError, HEADER_BYTES, decode_payload, encode_frame, payload_length};
use serde::{Serialize, de::DeserializeOwned};
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use zeroize::Zeroizing;

use crate::protocol::CONTROL_VERSION;

/// Both sides begin with this and their version. A daemon from before there were versions
/// takes it for the length of a request, finds that far too large and hangs up.
pub(crate) const MAGIC: [u8; 6] = *b"rclinc";

pub(crate) const HELLO_BYTES: usize = MAGIC.len() + 2;

/// Why a connection cannot be used.
#[derive(Debug, Error)]
pub enum ConnectionError {
    /// The other side speaks another version.
    #[error("{}", describe_versions(*.other))]
    Version {
        /// Which one. `None` if it does not say, as those before version 1.
        other: Option<u16>,
    },
    /// Reading or writing failed.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// What arrived is not a message.
    #[error(transparent)]
    Frame(#[from] FrameError),
}

fn describe_versions(other: Option<u16>) -> String {
    let (other, older) = match other {
        Some(other) => (
            format!("version {other} of the control channel"),
            other < CONTROL_VERSION,
        ),
        None => ("no version of the control channel".to_owned(), true),
    };
    let advice = match older {
        true => {
            "The daemon is older than this program: restart it, or update it if that does \
                 not help"
        }
        false => "This program is older than the daemon: update it",
    };
    format!("the daemon speaks {other}, and this program version {CONTROL_VERSION}. {advice}")
}

/// A connection on which both sides speak the same version.
#[derive(Debug)]
pub struct Connection(ControlStream);

impl Connection {
    /// Connects to the daemon that uses `data_dir`. The outer error means that there was no
    /// connection at all.
    pub async fn open(data_dir: &Path) -> io::Result<Result<Self, ConnectionError>> {
        let mut stream = connect_control(data_dir).await?;
        let versions = async {
            send_hello(&mut stream).await?;
            receive_hello(&mut stream).await
        };
        let other = match versions.await {
            Ok(other) => other,
            // It hangs up as soon as it has seen something it does not understand.
            Err(error) if is_end(&error) => None,
            Err(error) => return Ok(Err(error.into())),
        };
        Ok(match other {
            Some(CONTROL_VERSION) => Ok(Self(stream)),
            other => Err(ConnectionError::Version { other }),
        })
    }

    /// The side of the daemon.
    pub async fn accept(mut stream: ControlStream) -> Result<Self, ConnectionError> {
        let other = receive_hello(&mut stream).await?;
        if other.is_some() {
            // Also to one that speaks another version, so that it can tell its user.
            send_hello(&mut stream).await?;
        }
        match other {
            Some(CONTROL_VERSION) => Ok(Self(stream)),
            other => Err(ConnectionError::Version { other }),
        }
    }

    /// Sends a message of at most `limit` bytes.
    pub async fn send<T: Serialize>(
        &mut self,
        value: &T,
        limit: usize,
    ) -> Result<(), ConnectionError> {
        let frame = encode_frame(value, limit)?;
        self.0.write_all(&frame).await?;
        self.0.flush().await?;
        Ok(())
    }

    /// Receives a message of at most `limit` bytes.
    pub async fn receive<T: DeserializeOwned>(
        &mut self,
        limit: usize,
    ) -> Result<T, ConnectionError> {
        let mut header = [0; HEADER_BYTES];
        self.0.read_exact(&mut header).await?;
        let mut payload = Zeroizing::new(vec![0; payload_length(header, limit)?]);
        self.0.read_exact(&mut payload).await?;
        Ok(decode_payload(&payload)?)
    }

    /// The connection itself, for whoever has to read and write at the same time.
    pub fn into_stream(self) -> ControlStream {
        self.0
    }
}

fn is_end(error: &io::Error) -> bool {
    use io::ErrorKind::{BrokenPipe, ConnectionAborted, ConnectionReset, UnexpectedEof};
    matches!(
        error.kind(),
        BrokenPipe | ConnectionAborted | ConnectionReset | UnexpectedEof
    )
}

async fn send_hello(stream: &mut ControlStream) -> io::Result<()> {
    let mut hello = [0; HELLO_BYTES];
    let (magic, version) = hello.split_at_mut(MAGIC.len());
    magic.copy_from_slice(&MAGIC);
    version.copy_from_slice(&CONTROL_VERSION.to_be_bytes());
    stream.write_all(&hello).await?;
    stream.flush().await
}

/// Returns `None` if the other side begins with something else.
async fn receive_hello(stream: &mut ControlStream) -> io::Result<Option<u16>> {
    let mut magic = [0; MAGIC.len()];
    stream.read_exact(&mut magic).await?;
    if magic != MAGIC {
        return Ok(None);
    }
    stream.read_u16().await.map(Some)
}

#[cfg(test)]
mod tests {
    use rclinc_clipboard::platform::ControlListener;

    use super::*;

    /// What a client says about a daemon that answers its first bytes with `answer`.
    async fn meet(answer: &[u8]) -> String {
        let directory = tempfile::tempdir().unwrap();
        let listener = ControlListener::bind(directory.path()).await.unwrap();
        let daemon = async {
            let mut stream = listener.accept().await.unwrap();
            let mut hello = [0; HELLO_BYTES];
            stream.read_exact(&mut hello).await.unwrap();
            assert_eq!(hello, *b"rclinc\0\x03");
            stream.write_all(answer).await.unwrap();
            stream.flush().await.unwrap();
        };
        let (connection, ()) = tokio::join!(Connection::open(directory.path()), daemon);
        connection.unwrap().unwrap_err().to_string()
    }

    #[tokio::test]
    async fn another_version_is_named_with_what_to_update() {
        let newer = meet(b"rclinc\0\x09").await;
        assert!(newer.contains("speaks version 9 of the control channel, and this program"));
        assert!(newer.ends_with("This program is older than the daemon: update it"));
        for older in [
            &b""[..],
            b"rclinc\0\x01",
            b"rclinc\0\x02",
            b"something else",
        ] {
            let older = meet(older).await;
            assert!(
                older.contains("The daemon is older than this program"),
                "{older}"
            );
        }
    }

    /// Their request to stop has the number 12, and nothing else can stop a daemon on Windows.
    #[tokio::test]
    async fn daemons_of_both_older_versions_can_be_stopped() {
        for version in [1, 2] {
            let directory = tempfile::tempdir().unwrap();
            let listener = ControlListener::bind(directory.path()).await.unwrap();
            let daemon = async {
                let mut stream = listener.accept().await.unwrap();
                let mut hello = [0; HELLO_BYTES];
                stream.read_exact(&mut hello).await.unwrap();
                assert_eq!(hello, [b'r', b'c', b'l', b'i', b'n', b'c', 0, version]);
                stream.write_all(&hello).await.unwrap();
                stream.flush().await.unwrap();
                let mut request = [0; 5];
                stream.read_exact(&mut request).await.unwrap();
                assert_eq!(request, [0, 0, 0, 1, 12]);
            };
            let client = crate::Client::new(directory.path());
            let (stopped, ()) = tokio::join!(client.stop_older(Some(version.into())), daemon);
            stopped.unwrap();
        }
    }

    #[tokio::test]
    async fn a_daemon_tells_its_version_to_every_client_that_has_one() {
        for (hello, answer) in [
            (&b"rclinc\0\x09"[..], Some(&b"rclinc\0\x03"[..])),
            // The length of a request, from a client that knows no versions.
            (b"\0\0\0\x01\x02\0\0\0", None),
        ] {
            let directory = tempfile::tempdir().unwrap();
            let listener = ControlListener::bind(directory.path()).await.unwrap();
            let daemon = async {
                let stream = listener.accept().await.unwrap();
                Connection::accept(stream).await.unwrap_err()
            };
            let client = async {
                let mut stream = connect_control(directory.path()).await.unwrap();
                stream.write_all(hello).await.unwrap();
                stream.flush().await.unwrap();
                let mut received = [0; HELLO_BYTES];
                let result = stream.read_exact(&mut received).await;
                result.ok().map(|_| received)
            };
            let (error, received) = tokio::join!(daemon, client);
            assert!(matches!(error, ConnectionError::Version { .. }));
            assert_eq!(received.as_ref().map(|it| &it[..]), answer);
        }
    }
}
