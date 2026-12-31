//! The daemon's side of the control channel. [`rclinc_client`] has the other one and
//! everything both have in common.

use std::{path::Path, time::Duration};

use rclinc_client::{Client, ClientError, Connection, MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES};
use rclinc_clipboard::platform::{self, ControlListener, ControlStream};
use rclinc_core::codec::encode_frame;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::{mpsc, oneshot},
    time::timeout,
};

pub use rclinc_client::{
    AboutReport, ClipboardReport, Diagnosis, GroupReport, HistoryReport, ImageReport, ImageState,
    LoggedEvent, NotifyReport, PairingReport, PathReport, PeerReport, RelayReport, Request,
    Response, StatusReport,
};

use crate::subscribers::{Queue, Subscribers};

/// A request waiting for the daemon to answer it.
pub(crate) type PendingRequest = (Request, oneshot::Sender<Response>);

/// Asks the daemon using `data_dir`. Returns `None` if none is running.
pub async fn request(data_dir: &Path, request: &Request) -> anyhow::Result<Option<Response>> {
    match Client::new(data_dir).request(request).await {
        Ok(response) => Ok(Some(response)),
        Err(ClientError::NotRunning) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Accepts connections and passes their requests to the daemon.
pub(crate) async fn serve(
    listener: ControlListener,
    requests: mpsc::Sender<PendingRequest>,
    subscribers: Subscribers,
) {
    loop {
        match listener.accept().await {
            Ok(stream) => {
                let (requests, subscribers) = (requests.clone(), subscribers.clone());
                tokio::spawn(async move {
                    if let Err(error) = answer(stream, requests, subscribers).await {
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
    stream: ControlStream,
    requests: mpsc::Sender<PendingRequest>,
    subscribers: Subscribers,
) -> anyhow::Result<()> {
    let request = async {
        let mut connection = Connection::accept(stream).await?;
        let request = connection.receive(MAX_REQUEST_BYTES).await?;
        anyhow::Ok((connection, request))
    };
    let (mut connection, request): (_, Request) =
        timeout(rclinc_client::TIMEOUT, request).await??;

    // From here on nothing is missed: the daemon compares with the state in which it finds
    // the request below.
    let mut queue = None;
    if let Request::Subscribe { notifies } = request {
        queue = subscribers.add(notifies);
        if queue.is_none() {
            let reason = "too many programs are watching the daemon already".to_owned();
            return respond(&mut connection, &Response::Failed(reason)).await;
        }
    }
    let patience = request.patience();
    let (sender, response) = oneshot::channel();
    requests.send((request, sender)).await?;
    let mut response = timeout(patience, response).await??;
    if let Some(queue) = &queue {
        let events = queue.events();
        response = Response::Subscribed { events };
    }
    respond(&mut connection, &response).await?;
    match queue {
        Some(queue) => announce(connection.into_stream(), queue).await,
        None => Ok(()),
    }
}

async fn respond(connection: &mut Connection, response: &Response) -> anyhow::Result<()> {
    let answer = connection.send(response, MAX_RESPONSE_BYTES);
    Ok(timeout(rclinc_client::TIMEOUT, answer).await??)
}

/// Passes on what the daemon announces, until the client leaves or is cut off.
async fn announce(stream: ControlStream, mut queue: Queue) -> anyhow::Result<()> {
    let (mut from_client, mut to_client) = tokio::io::split(stream);
    let mut cut_off = queue.cut_off();
    let write = async {
        while let Some(topic) = queue.next().await {
            to_client.write_all(&encode_frame(&topic, 16)?).await?;
            to_client.flush().await?;
        }
        anyhow::Ok(())
    };
    let result = tokio::select! {
        result = write => result,
        // Writing may be stuck for as long as the client does not read.
        _ = &mut cut_off => {
            tracing::warn!("a program that watches the daemon was too slow and was cut off");
            Ok(())
        }
        // It has nothing more to say, so it has left.
        _ = from_client.read_u8() => Ok(()),
    };
    // One that does not read must not get in the way of the others.
    platform::hang_up(from_client.unsplit(to_client));
    result
}
