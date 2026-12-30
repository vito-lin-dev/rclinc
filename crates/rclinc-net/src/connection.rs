//! Carries messages over one established connection.

use std::{sync::Arc, time::Duration};

use iroh::endpoint::{ApplicationClose, Connection, ConnectionError, RecvStream, SendStream, Side};
use rclinc_core::{
    ByeReason, DeviceId, Message,
    codec::{FrameError, HEADER_BYTES, MAX_FRAME_BYTES, payload_length},
    v2,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    time::timeout,
};
use tokio_stream::StreamExt;
use zeroize::Zeroizing;

use crate::{
    gate::{Gate, close_code},
    images,
    network::NetEvent,
    path::PeerPath,
    registry::{Outgoing, Registration, Registry},
};

/// How long the dialing side may take to open the stream.
const STREAM_TIMEOUT: Duration = Duration::from_secs(10);

/// How long to wait for the other side to read our goodbye.
const GOODBYE_TIMEOUT: Duration = Duration::from_secs(2);

/// How a connection ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    /// The other side refused it because it has another one with this device.
    Duplicate,
    /// Anything else.
    Other,
}

impl End {
    /// Closes the connection, unless the other side did so before.
    fn close(connection: &Connection, code: u32, reason: &str) -> Self {
        // Closing replaces the reason given by the other side.
        let end =
            match connection.close_reason() {
                Some(ConnectionError::ApplicationClosed(ApplicationClose {
                    error_code, ..
                })) if error_code == close_code::DUPLICATE.into() => Self::Duplicate,
                _ => Self::Other,
            };
        connection.close(code.into(), reason.as_bytes());
        end
    }
}

/// A message in either version of the protocol. The versions only differ in what a frame says.
trait Wire: Sized {
    fn decode(payload: &[u8]) -> Result<Self, FrameError>;
    fn is_bye(&self) -> bool;
    fn event(self, from: DeviceId) -> NetEvent;
}

impl Wire for Message {
    fn decode(payload: &[u8]) -> Result<Self, FrameError> {
        Self::from_payload(payload)
    }

    fn is_bye(&self) -> bool {
        matches!(self, Self::Bye { .. })
    }

    fn event(self, from: DeviceId) -> NetEvent {
        NetEvent::Message(from, self)
    }
}

impl Wire for v2::Message {
    fn decode(payload: &[u8]) -> Result<Self, FrameError> {
        Self::from_payload(payload)
    }

    fn is_bye(&self) -> bool {
        matches!(self, Self::Bye { .. })
    }

    fn event(self, from: DeviceId) -> NetEvent {
        NetEvent::MessageV2(from, self)
    }
}

/// Runs a sync connection until it ends, whichever side dialed it.
pub(crate) async fn run(registry: Arc<Registry>, gate: Gate, connection: Connection) -> End {
    let peer = DeviceId::from_bytes(*connection.remote_id().as_bytes());
    let side = connection.side();
    // Second membership check, in case the list changed since the handshake.
    if !gate.allows(&peer, side) {
        return End::close(&connection, close_code::NOT_MEMBER, "not a member");
    }
    let streams = timeout(STREAM_TIMEOUT, async {
        match side {
            Side::Client => connection.open_bi().await,
            Side::Server => connection.accept_bi().await,
        }
    });
    let Ok(Ok((send, receive))) = streams.await else {
        return End::close(&connection, close_code::PROTOCOL_ERROR, "no stream");
    };
    // Messages do not wait for images on other streams.
    let _ = send.set_priority(1);
    let dialer = match side {
        Side::Client => registry.local(),
        Side::Server => peer,
    };
    let registered = registry.register(peer, dialer, Some(connection.clone()));
    let Some(mut registration) = registered.await else {
        return End::close(&connection, close_code::DUPLICATE, "duplicate");
    };

    let id = registration.id();
    let read = async {
        if connection.alpn() == v2::SYNC_ALPN {
            tokio::select! {
                code = read_messages::<v2::Message>(&registry, id, peer, receive) => code,
                () = images::serve(&connection, &registry.offer) => close_code::DONE,
                () = report_path(&registry, id, peer, &connection) => close_code::DONE,
            }
        } else {
            read_messages::<Message>(&registry, id, peer, receive).await
        }
    };
    let code = tokio::select! {
        code = read => code,
        code = write_messages(&mut registration, send, &connection) => code,
    };
    let end = End::close(&connection, code, "");
    registry.unregister(registration).await;
    end
}

/// Reports how data travels, now and whenever that changes. Never returns, because others notice
/// the end of the connection.
async fn report_path(
    registry: &Registry,
    registration: u64,
    peer: DeviceId,
    connection: &Connection,
) {
    let mut reported = None;
    let mut changes = std::pin::pin!(connection.paths_stream());
    while changes.next().await.is_some() {
        let kind = PeerPath::of(connection).map(|path| path.kind);
        if let Some(kind) = kind.filter(|kind| Some(*kind) != reported) {
            reported = Some(kind);
            let event = NetEvent::PathChanged(peer, kind);
            registry.emit(registration, peer, event).await;
        }
    }
    std::future::pending().await
}

/// Forwards incoming messages until the connection ends or misbehaves.
async fn read_messages<M: Wire>(
    registry: &Registry,
    registration: u64,
    peer: DeviceId,
    mut stream: RecvStream,
) -> u32 {
    loop {
        let message = match read_message::<M>(&mut stream).await {
            Ok(Some(message)) => message,
            Ok(None) => return close_code::DONE,
            Err(problem) => {
                let event = NetEvent::ProtocolViolation(peer, problem);
                registry.emit(registration, peer, event).await;
                return close_code::PROTOCOL_ERROR;
            }
        };
        let is_bye = message.is_bye();
        if !registry.emit(registration, peer, message.event(peer)).await {
            return close_code::DUPLICATE;
        }
        if is_bye {
            return close_code::DONE;
        }
    }
}

/// Reads one message. `Ok(None)` means the connection is gone. The length is
/// checked before a buffer is allocated.
async fn read_message<M: Wire>(stream: &mut (impl AsyncRead + Unpin)) -> Result<Option<M>, String> {
    let mut header = [0; HEADER_BYTES];
    if stream.read_exact(&mut header).await.is_err() {
        return Ok(None);
    }
    let length = payload_length(header, MAX_FRAME_BYTES).map_err(|error| error.to_string())?;
    let mut payload = Zeroizing::new(vec![0; length]);
    if stream.read_exact(&mut payload).await.is_err() {
        return Ok(None);
    }
    M::decode(&payload)
        .map(Some)
        .map_err(|error| error.to_string())
}

/// Sends queued messages until told to close, replaced or disconnected.
async fn write_messages(
    registration: &mut Registration,
    mut stream: SendStream,
    connection: &Connection,
) -> u32 {
    let is_second = connection.alpn() == v2::SYNC_ALPN;
    while let Some(work) = registration.queue.recv().await {
        let (frame, goodbye) = match work {
            Outgoing::Message(message) if !is_second => (message.to_frame(), None),
            Outgoing::MessageV2(message) if is_second => (message.to_frame(), None),
            Outgoing::Message(_) | Outgoing::MessageV2(_) => {
                tracing::error!("dropped a message in the wrong version of the protocol");
                continue;
            }
            Outgoing::Close(reason) if is_second => {
                (v2::Message::Bye { reason }.to_frame(), Some(reason))
            }
            Outgoing::Close(reason) => (Message::Bye { reason }.to_frame(), Some(reason)),
        };
        let frame = match frame {
            Ok(frame) => frame,
            Err(error) => {
                tracing::error!(%error, "cannot encode a message");
                return close_code::DONE;
            }
        };
        if stream.write_all(&frame).await.is_err() {
            return close_code::DONE;
        }
        if let Some(reason) = goodbye {
            // Closing right away would discard what the other side has not
            // read yet, so let it read the goodbye and close first.
            let _ = stream.finish();
            let _ = timeout(GOODBYE_TIMEOUT, connection.closed()).await;
            return if reason == ByeReason::NotMember {
                close_code::NOT_MEMBER
            } else {
                close_code::DONE
            };
        }
    }
    close_code::DUPLICATE
}

#[cfg(test)]
mod tests {
    use std::{
        io,
        pin::Pin,
        task::{Context, Poll},
    };

    use tokio::io::ReadBuf;

    use super::*;

    /// Hands out `data` and notes how much room each read offered.
    struct Observed {
        data: Vec<u8>,
        rooms: Vec<usize>,
    }

    impl AsyncRead for Observed {
        fn poll_read(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
            buffer: &mut ReadBuf<'_>,
        ) -> Poll<io::Result<()>> {
            self.rooms.push(buffer.remaining());
            let count = buffer.remaining().min(self.data.len());
            buffer.put_slice(&self.data[..count]);
            self.data.drain(..count);
            Poll::Ready(Ok(()))
        }
    }

    /// Reads a message of which only the header arrives.
    async fn read_header(length: usize) -> (Result<Option<Message>, String>, Vec<usize>) {
        let mut stream = Observed {
            data: u32::try_from(length).unwrap().to_be_bytes().to_vec(),
            rooms: Vec::new(),
        };
        let result = read_message(&mut stream).await;
        (result, stream.rooms)
    }

    #[tokio::test]
    async fn invariant_s6_no_buffer_is_made_for_an_oversized_length() {
        // The largest valid length shows that a buffer would be noticed.
        let (result, rooms) = read_header(MAX_FRAME_BYTES).await;
        assert_eq!(result, Ok(None), "the connection ended");
        assert_eq!(rooms, [HEADER_BYTES, MAX_FRAME_BYTES]);

        let (result, rooms) = read_header(MAX_FRAME_BYTES + 1).await;
        assert!(result.is_err());
        assert_eq!(rooms, [HEADER_BYTES], "nothing was read after the header");
    }
}
