//! A function for every request.

use std::{
    io,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::Arc,
};

use rclinc_clipboard::platform::{ControlStream, connect_control};
use rclinc_core::{
    Command, DeviceId, DeviceName, Invitation, PairingCode, PeerAddr, Selection,
    codec::{FrameError, HEADER_BYTES, decode_payload, payload_length},
};
use thiserror::Error;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    time::timeout,
};

use crate::{
    connection::{Connection, ConnectionError, HELLO_BYTES, MAGIC},
    local::{LocalNode, Topics},
    protocol::{MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES, Request, Response, TIMEOUT, Topic},
    report::{
        Diagnosis, HistoryReport, JoinProblem, LoggedEvent, PairingReport, PeerReport,
        StatusReport, Thumbnail,
    },
};

/// More than any [`Topic`] needs.
const MAX_TOPIC_BYTES: usize = 16;

/// `Request::Stop` as a frame, the way every daemon expects it that knows no versions of the
/// control channel. It was the request with the number 11 in all of them.
const STOP_WITHOUT_VERSION: [u8; HEADER_BYTES + 1] = [0, 0, 0, 1, 11];

/// The same for versions 1 and 2, those of rclinc 0.1, where it has the number 12.
const STOP_VERSION_1_AND_2: [u8; HEADER_BYTES + 1] = [0, 0, 0, 1, 12];

/// Why there is no answer.
#[derive(Debug, Error)]
pub enum ClientError {
    /// There is no daemon.
    #[error("the daemon is not running")]
    NotRunning,
    /// The daemon speaks another version of the control channel. See
    /// [`ConnectionError::Version`].
    #[error(transparent)]
    Version(ConnectionError),
    /// There may be a daemon, but there is no connection to it.
    #[error("cannot talk to the daemon")]
    Unreachable(#[source] io::Error),
    /// The connection broke, or what arrived makes no sense.
    #[error("the daemon did not answer properly")]
    Broken(#[source] ConnectionError),
    /// It takes too long.
    #[error("the daemon does not answer")]
    Timeout,
    /// The daemon refused the request or could not carry it out, for this reason.
    #[error("{0}")]
    Refused(String),
    /// The answer belongs to another request.
    #[error("the daemon gave an unexpected answer")]
    Unexpected,
}

impl From<ConnectionError> for ClientError {
    fn from(error: ConnectionError) -> Self {
        match error {
            ConnectionError::Version { .. } => Self::Version(error),
            error => Self::Broken(error),
        }
    }
}

/// Asks the daemon that uses a certain data directory, or a node in this process. Every request
/// to a daemon uses a connection of its own, so it does not matter if the daemon has been
/// restarted in between.
#[derive(Debug, Clone)]
pub struct Client {
    data_dir: PathBuf,
    /// Without one, the request goes to whoever listens in the data directory.
    local: Option<Arc<dyn LocalNode>>,
}

/// Declares functions that only unwrap the answer.
macro_rules! requests {
    ($($(#[$doc:meta])* $name:ident($($argument:ident: $type:ty),*) = $request:expr,
        $pattern:pat => $value:expr, $result:ty;)*) => {
        impl Client {
            $($(#[$doc])*
            pub async fn $name(&self, $($argument: $type),*) -> Result<$result, ClientError> {
                match self.request(&$request).await? {
                    $pattern => Ok($value),
                    Response::Failed(reason) => Err(ClientError::Refused(reason)),
                    #[allow(unreachable_patterns)] // only if every answer is fine
                    _ => Err(ClientError::Unexpected),
                }
            })*
        }
    };
}

requests! {
    /// The id of this device.
    id() = Request::Id, Response::Id(id) => id, DeviceId;
    /// Where this device can be reached, as far as it knows.
    addresses() = Request::Addresses,
        Response::Addresses { addresses, .. } => addresses, Vec<SocketAddr>;
    /// The general state.
    status() = Request::Status, Response::Status(status) => *status, StatusReport;
    /// All members, including this device.
    peers() = Request::Peers, Response::Peers(peers) => peers, Vec<PeerReport>;
    /// The history, newest first, with its texts only if `show` is set.
    history(show: bool) = Request::History { show },
        Response::History(entries) => entries, Vec<HistoryReport>;
    /// The recent events, oldest first.
    events() = Request::Events, Response::Events(events) => events, Vec<LoggedEvent>;
    /// Changes something. For [`Command::Copy`], see [`Client::copy`].
    execute(command: Command) = Request::Command(command), Response::Done => (), ();
    /// A small picture of an image in the history, if there is an image and it is on this device.
    thumbnail(selection: Selection) = Request::Thumbnail(selection),
        Response::Thumbnail(thumbnail) => thumbnail, Option<Thumbnail>;
    /// Lets one new device in with the returned code.
    pair_start() = Request::PairStart, Response::PairingCode(code) => code, PairingCode;
    /// How that is going.
    pair_status() = Request::PairStatus, Response::Pairing(report) => report, PairingReport;
    /// Makes the code void.
    pair_stop() = Request::PairStop, Response::Done => (), ();
    /// Enters a code that a member shows. Without `peer`, looks for the member on the local
    /// network. Returns the member that let this device in.
    pair_join(code: PairingCode, peer: Option<PeerAddr>, name: Option<DeviceName>) =
        Request::PairJoin { code, peer, name }, Response::Paired(member) => member, DeviceId;
    /// Joins through the member that has shown this as a QR code, after the user has agreed.
    accept(invitation: Invitation, name: Option<DeviceName>) =
        Request::Accept { invitation, name }, Response::Paired(member) => member, DeviceId;
    /// Why the last [`Client::pair_join`] has failed.
    join_problem() = Request::JoinProblem,
        Response::JoinProblem(problem) => problem, Option<JoinProblem>;
    /// Lets the daemon show notifications from this event on, because the client cannot.
    take_over_notices(event: u64) = Request::TakeOverNotices { event }, Response::Done => (), ();
    /// Ends the daemon.
    stop() = Request::Stop, Response::Done => (), ();
    /// What is needed to find out why something does not work.
    diagnose() = Request::Diagnose, Response::Diagnosis(diagnosis) => *diagnosis, Diagnosis;
}

/// What has become of a [`Client::copy`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copied {
    /// The length in bytes.
    pub length: usize,
    /// The beginning of the hash.
    pub hash: String,
    /// It is an image that first has to come from another device.
    pub is_fetched: bool,
}

impl Client {
    /// Puts something from the history into the clipboard again.
    pub async fn copy(&self, selection: Selection) -> Result<Copied, ClientError> {
        let request = Request::Command(Command::Copy(selection));
        let (length, hash, is_fetched) = match self.request(&request).await? {
            Response::Copied { length, hash } => (length, hash, false),
            Response::Fetching { length, hash } => (length, hash, true),
            Response::Failed(reason) => return Err(ClientError::Refused(reason)),
            _ => return Err(ClientError::Unexpected),
        };
        Ok(Copied {
            length,
            hash,
            is_fetched,
        })
    }

    /// For the daemon that uses `data_dir`, whether it is running or not.
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
            local: None,
        }
    }

    /// For a node that runs in this process and uses `data_dir`. Nothing leaves the process.
    pub fn in_process(data_dir: impl Into<PathBuf>, node: Arc<dyn LocalNode>) -> Self {
        Self {
            data_dir: data_dir.into(),
            local: Some(node),
        }
    }

    /// Where the daemon has its files.
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Sends any request. [`Response::Failed`] is an answer like any other here.
    pub async fn request(&self, request: &Request) -> Result<Response, ClientError> {
        let exchange = self.exchange(request);
        let result = timeout(request.patience() + TIMEOUT, exchange).await;
        result
            .map_err(|_| ClientError::Timeout)?
            .map(|(response, _)| response)
    }

    /// Asks to be told when something changes. Whatever has changed before this returns is
    /// not announced, so ask for the state afterwards. With `notifies`, the client shows
    /// notifications about all events from [`Subscription::events`] on, and the daemon shows
    /// none.
    pub async fn subscribe(&self, notifies: bool) -> Result<Subscription, ClientError> {
        let request = Request::Subscribe { notifies };
        let exchange = self.exchange(&request);
        let result = timeout(TIMEOUT, exchange).await;
        match result.map_err(|_| ClientError::Timeout)?? {
            (Response::Subscribed { events }, Origin::Local(Some(topics))) => Ok(Subscription {
                events,
                source: Source::Local(topics),
            }),
            (Response::Subscribed { events }, Origin::Daemon(connection)) => Ok(Subscription {
                events,
                source: Source::Daemon {
                    stream: connection.into_stream(),
                    received: Vec::new(),
                },
            }),
            (Response::Failed(reason), _) => Err(ClientError::Refused(reason)),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Ends an older daemon, which [`Client::stop`] cannot. `other` is the version that
    /// [`ConnectionError::Version`] names. Does nothing for one that is not older.
    pub async fn stop_older(&self, other: Option<u16>) -> io::Result<()> {
        if self.local.is_some() {
            return Ok(());
        }
        let stop = match other {
            None => STOP_WITHOUT_VERSION,
            Some(1 | 2) => STOP_VERSION_1_AND_2,
            Some(_) => return Ok(()),
        };
        let exchange = async {
            let mut stream = connect_control(&self.data_dir).await?;
            if let Some(version) = other {
                stream.write_all(&MAGIC).await?;
                stream.write_all(&version.to_be_bytes()).await?;
                stream.flush().await?;
                stream.read_exact(&mut [0; HELLO_BYTES]).await?;
            }
            stream.write_all(&stop).await?;
            stream.flush().await?;
            // It hangs up once it has answered. What it says does not matter.
            stream.read_to_end(&mut Vec::new()).await.map(drop)
        };
        timeout(TIMEOUT, exchange).await?
    }

    async fn exchange(&self, request: &Request) -> Result<(Response, Origin), ClientError> {
        if let Some(node) = &self.local {
            let (response, topics) = node.ask(request.clone()).await?;
            return Ok((response, Origin::Local(topics)));
        }
        let mut connection = match Connection::open(&self.data_dir).await {
            Ok(connection) => connection?,
            Err(error) => {
                return Err(match error.kind() {
                    io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused => {
                        ClientError::NotRunning
                    }
                    _ => ClientError::Unreachable(error),
                });
            }
        };
        connection.send(request, MAX_REQUEST_BYTES).await?;
        let response = connection.receive(MAX_RESPONSE_BYTES).await?;
        Ok((response, Origin::Daemon(connection)))
    }
}

/// Where an answer came from, and where more may come from.
enum Origin {
    Daemon(Connection),
    Local(Option<Box<dyn Topics>>),
}

/// Tells what has changed. Dropping it ends that.
#[derive(Debug)]
pub struct Subscription {
    events: u64,
    source: Source,
}

#[derive(Debug)]
enum Source {
    Daemon {
        stream: ControlStream,
        /// Bytes that have arrived but do not make a whole message yet.
        received: Vec<u8>,
    },
    Local(Box<dyn Topics>),
}

impl Subscription {
    /// How many events there had been before.
    pub fn events(&self) -> u64 {
        self.events
    }

    /// Waits for the next change. Nothing is lost if this is cancelled.
    ///
    /// An error means that there will be no more, because the daemon has ended or this side
    /// was too slow. Then subscribe again and ask for the state.
    pub async fn next(&mut self) -> Result<Topic, ClientError> {
        let (stream, received) = match &mut self.source {
            Source::Daemon { stream, received } => (stream, received),
            Source::Local(topics) => return topics.next().await.ok_or_else(ended),
        };
        loop {
            if let Some(topic) = take(received).map_err(ConnectionError::from)? {
                return Ok(topic);
            }
            let mut chunk = [0; 64];
            match stream.read(&mut chunk).await {
                Ok(0) => return Err(ended()),
                Ok(length) => received.extend(&chunk[..length]),
                Err(error) => return Err(ConnectionError::from(error).into()),
            }
        }
    }
}

fn ended() -> ClientError {
    ConnectionError::from(io::Error::from(io::ErrorKind::UnexpectedEof)).into()
}

/// Takes a message out of what has arrived.
fn take(received: &mut Vec<u8>) -> Result<Option<Topic>, FrameError> {
    let Some((header, rest)) = received.split_first_chunk::<HEADER_BYTES>() else {
        return Ok(None);
    };
    let length = payload_length(*header, MAX_TOPIC_BYTES)?;
    let Some(payload) = rest.get(..length) else {
        return Ok(None);
    };
    let topic = decode_payload(payload)?;
    received.drain(..HEADER_BYTES + length);
    Ok(Some(topic))
}
