//! Requests from the command line to a running daemon.
//!
//! Every connection carries one request and one response, framed like the
//! messages of the sync protocol.

use std::{io, net::SocketAddr, path::Path, time::Duration};

use anyhow::{Context, bail};
use rclinc_clipboard::platform::{ControlListener, ControlStream, connect_control};
use rclinc_core::{
    Command, DeviceId, DeviceName, PairingCode, PeerAddr,
    codec::{HEADER_BYTES, decode_payload, encode_frame, payload_length},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::{mpsc, oneshot},
    time::timeout,
};
use zeroize::Zeroizing;

pub use crate::{
    events::LoggedEvent,
    report::{
        ClipboardReport, Diagnosis, GroupReport, HistoryReport, NotifyReport, PairingReport,
        PathReport, PeerReport, RelayReport, StatusReport,
    },
};

/// Large enough for `push` with a text of the maximum size.
const MAX_REQUEST_BYTES: usize = 2 * 1024 * 1024;

/// Large enough for a full history of texts of the maximum size.
const MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;

/// How long either side may take for anything that needs no other device.
const TIMEOUT: Duration = Duration::from_secs(10);

/// What the command line can ask for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    /// The device id.
    Id,
    /// Where the device can be reached.
    Addresses,
    /// General state.
    Status,
    /// The member list.
    Peers,
    /// The history.
    History {
        /// Whether to include the texts.
        show: bool,
    },
    /// Recent events.
    Events,
    /// Change something.
    Command(Command),
    /// Get a pairing code to enter on a new device.
    PairStart,
    /// How the pairing started last is going.
    PairStatus,
    /// Make the pairing code void.
    PairStop,
    /// Enter a pairing code shown by a member.
    PairJoin {
        /// The code.
        code: PairingCode,
        /// The member; searched on the local network if absent.
        peer: Option<PeerAddr>,
        /// New name for this device, if it should change.
        name: Option<DeviceName>,
    },
    /// End the daemon.
    Stop,
    /// Everything `rclinc doctor` wants to know.
    Diagnose,
}

impl Request {
    /// How long the daemon may take to answer.
    fn patience(&self) -> Duration {
        match self {
            // Includes the search for the other device.
            Self::PairJoin { .. } => Duration::from_secs(60),
            _ => TIMEOUT,
        }
    }
}

/// What the daemon answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Response {
    /// Answer to [`Request::Id`].
    Id(DeviceId),
    /// Answer to [`Request::Addresses`].
    Addresses {
        /// The device id.
        device: DeviceId,
        /// Where it can be reached, as far as it knows.
        addresses: Vec<SocketAddr>,
    },
    /// Answer to [`Request::Status`].
    Status(Box<StatusReport>),
    /// Answer to [`Request::Peers`].
    Peers(Vec<PeerReport>),
    /// Answer to [`Request::History`].
    History(Vec<HistoryReport>),
    /// Answer to [`Request::Events`].
    Events(Vec<LoggedEvent>),
    /// Answer to [`Request::PairStart`].
    PairingCode(PairingCode),
    /// Answer to [`Request::PairStatus`].
    Pairing(PairingReport),
    /// Answer to [`Request::PairJoin`]: joining through this member.
    Paired(DeviceId),
    /// A text of the history is in the clipboard again.
    Copied {
        /// Its length in bytes.
        length: usize,
        /// First hex digits of its hash.
        hash: String,
    },
    /// Answer to [`Request::Diagnose`].
    Diagnosis(Box<Diagnosis>),
    /// The command was carried out.
    Done,
    /// The request failed for the given reason.
    Failed(String),
}

/// A request waiting for the daemon to answer it.
pub(crate) type PendingRequest = (Request, oneshot::Sender<Response>);

async fn write_frame<T: Serialize>(
    stream: &mut ControlStream,
    value: &T,
    limit: usize,
) -> anyhow::Result<()> {
    let frame = encode_frame(value, limit)?;
    stream.write_all(&frame).await?;
    stream.flush().await?;
    Ok(())
}

async fn read_frame<T: DeserializeOwned>(
    stream: &mut ControlStream,
    limit: usize,
) -> anyhow::Result<T> {
    let mut header = [0; HEADER_BYTES];
    stream.read_exact(&mut header).await?;
    let mut payload = Zeroizing::new(vec![0; payload_length(header, limit)?]);
    stream.read_exact(&mut payload).await?;
    Ok(decode_payload(&payload)?)
}

/// Asks the daemon using `data_dir`. Returns `None` if none is running.
pub async fn request(data_dir: &Path, request: &Request) -> anyhow::Result<Option<Response>> {
    let mut stream = match connect_control(data_dir).await {
        Ok(stream) => stream,
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) =>
        {
            return Ok(None);
        }
        Err(error) => return Err(error).context("cannot talk to the daemon"),
    };
    let exchange = async {
        write_frame(&mut stream, request, MAX_REQUEST_BYTES).await?;
        read_frame(&mut stream, MAX_RESPONSE_BYTES).await
    };
    match timeout(request.patience() + TIMEOUT, exchange).await {
        Ok(response) => response
            .context("the daemon did not answer properly")
            .map(Some),
        Err(_) => bail!("the daemon does not answer"),
    }
}

/// Accepts connections and passes their requests to the daemon.
pub(crate) async fn serve(listener: ControlListener, requests: mpsc::Sender<PendingRequest>) {
    loop {
        match listener.accept().await {
            Ok(stream) => {
                let requests = requests.clone();
                tokio::spawn(async move {
                    if let Err(error) = answer(stream, requests).await {
                        tracing::debug!("control connection: {error:#}");
                    }
                });
            }
            Err(error) => {
                tracing::warn!("cannot accept a control connection: {error}");
                // Errors such as too many open files do not go away at once.
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
    }
}

async fn answer(
    mut stream: ControlStream,
    requests: mpsc::Sender<PendingRequest>,
) -> anyhow::Result<()> {
    let request = read_frame(&mut stream, MAX_REQUEST_BYTES);
    let request: Request = timeout(TIMEOUT, request).await??;
    let patience = request.patience();
    let (sender, response) = oneshot::channel();
    requests.send((request, sender)).await?;
    let response = timeout(patience, response).await??;
    let answer = write_frame(&mut stream, &response, MAX_RESPONSE_BYTES);
    timeout(TIMEOUT, answer).await?
}
