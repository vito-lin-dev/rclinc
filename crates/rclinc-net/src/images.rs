//! Images travel on streams of their own, beside the one for messages, one image on each.
//!
//! Whoever wants an image opens a stream and sends its hash. The answer is a byte, 0 if the image
//! follows and 1 if it is not there, and then its length as four bytes, big-endian, and its bytes.

use std::{
    collections::BTreeMap,
    sync::{
        Arc, PoisonError, RwLock,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use bytes::Bytes;
use iroh::endpoint::{Connection, RecvStream, SendStream};
use rclinc_core::{ContentHash, FetchError, ImageData};
use tokio::{task::JoinSet, time::timeout};
use zeroize::Zeroizing;

/// Streams that the other side may have open at the same time, with the one for messages.
pub(crate) const MAX_STREAMS: u32 = 4;

/// Images that are sent to one device at the same time. No device needs more: it fetches the
/// newest one, and one that the user has chosen.
const MAX_AT_ONCE: usize = 2;

/// How long to wait for the next piece of an image.
const PATIENCE: Duration = Duration::from_secs(15);

/// How long an image may take as a whole. The largest one needs about 28 KiB a second.
const LIMIT: Duration = Duration::from_secs(600);

/// Size of a piece.
const PIECE: usize = 64 * 1024;

const IS_THERE: u8 = 0;
const NOT_THERE: u8 = 1;

/// The images on this device, for every device that may connect.
#[derive(Debug, Clone, Default)]
pub(crate) struct Offer(Arc<RwLock<BTreeMap<ContentHash, ImageData>>>);

impl Offer {
    pub(crate) fn set(&self, images: BTreeMap<ContentHash, ImageData>) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = images;
    }

    fn get(&self, hash: ContentHash) -> Option<ImageData> {
        let images = self.0.read().unwrap_or_else(PoisonError::into_inner);
        images.get(&hash).cloned()
    }
}

/// How much of an image has arrived. Clones tell the same.
#[derive(Debug, Clone, Default)]
pub struct Progress(Arc<AtomicU32>);

impl Progress {
    /// Bytes so far.
    pub fn bytes(&self) -> u32 {
        self.0.load(Ordering::Relaxed)
    }

    fn set(&self, bytes: usize) {
        let bytes = u32::try_from(bytes).unwrap_or(u32::MAX);
        self.0.store(bytes, Ordering::Relaxed);
    }
}

/// Lets the network library send an image without a copy of its own, which nobody would wipe.
struct Shared(ImageData);

impl AsRef<[u8]> for Shared {
    fn as_ref(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

/// Sends images to the other side for as long as the connection lasts. Never returns, because
/// others notice the end of the connection.
pub(crate) async fn serve(connection: &Connection, offer: &Offer) {
    let mut answers = JoinSet::new();
    loop {
        tokio::select! {
            stream = connection.accept_bi(), if answers.len() < MAX_AT_ONCE => match stream {
                Ok((send, receive)) => {
                    answers.spawn(answer(offer.clone(), send, receive));
                }
                Err(_) => std::future::pending().await,
            },
            Some(_) = answers.join_next() => {}
        }
    }
}

async fn answer(offer: Offer, mut send: SendStream, mut receive: RecvStream) {
    let mut hash = [0; 32];
    if !matches!(
        timeout(PATIENCE, receive.read_exact(&mut hash)).await,
        Ok(Ok(()))
    ) {
        return give_up(&mut send);
    }
    let image = offer.get(ContentHash::from_bytes(hash));
    let length = image.as_ref().map(|image| u32::try_from(image.len()));
    let (Some(image), Some(Ok(length))) = (image, length) else {
        let _ = send.write_all(&[NOT_THERE]).await;
        return;
    };
    let mut rest = Bytes::from_owner(Shared(image));
    let mut header = vec![IS_THERE];
    header.extend(length.to_be_bytes());
    let mut piece = Bytes::from(header);
    loop {
        // Waits as long as the other side does not read.
        if !matches!(timeout(PATIENCE, send.write_chunk(piece)).await, Ok(Ok(()))) {
            return give_up(&mut send);
        }
        if rest.is_empty() {
            return;
        }
        piece = rest.split_to(rest.len().min(PIECE));
    }
}

/// Ends a stream in a way that does not look like the end of an image.
fn give_up(send: &mut SendStream) {
    let _ = send.reset(0_u32.into());
}

/// Fetches an image that has to have this length. Nothing is left of it if the future is dropped.
pub(crate) async fn fetch(
    connection: Connection,
    hash: ContentHash,
    length: u32,
    progress: Progress,
) -> Result<ImageData, FetchError> {
    let image = receive(connection, hash, length, &progress, PATIENCE);
    let image = timeout(LIMIT, image).await;
    image.unwrap_or(Err(FetchError::TimedOut))
}

async fn receive(
    connection: Connection,
    hash: ContentHash,
    length: u32,
    progress: &Progress,
    patience: Duration,
) -> Result<ImageData, FetchError> {
    let streams = timeout(patience, connection.open_bi()).await;
    let (mut send, mut receive) = streams
        .map_err(|_| FetchError::TimedOut)?
        .map_err(|_| FetchError::Interrupted)?;
    let request = send.write_all(hash.as_bytes()).await;
    request.map_err(|_| FetchError::Interrupted)?;
    let _ = send.finish();

    let mut status = [0; 1];
    read(&mut receive, &mut status, patience).await?;
    match status {
        [IS_THERE] => {}
        [NOT_THERE] => return Err(FetchError::NotThere),
        _ => return Err(FetchError::Invalid("the answer makes no sense")),
    }
    let mut announced = [0; 4];
    read(&mut receive, &mut announced, patience).await?;
    if u32::from_be_bytes(announced) != length {
        return Err(FetchError::Invalid("it has another length than announced"));
    }
    // The limits were checked with the item, and the length is the one from there.
    let length = usize::try_from(length).map_err(|_| FetchError::Interrupted)?;
    let mut image = Zeroizing::new(Vec::with_capacity(length));
    loop {
        let piece = timeout(patience, receive.read_chunk(PIECE)).await;
        let piece = piece
            .map_err(|_| FetchError::TimedOut)?
            .map_err(|_| FetchError::Interrupted)?;
        match piece {
            Some(piece) if image.len() + piece.len() <= length => {
                image.extend_from_slice(&piece);
                progress.set(image.len());
            }
            None if image.len() == length => return Ok(ImageData::new(std::mem::take(&mut image))),
            _ => return Err(FetchError::Invalid("it has another length than announced")),
        }
    }
}

async fn read(
    stream: &mut RecvStream,
    bytes: &mut [u8],
    patience: Duration,
) -> Result<(), FetchError> {
    let result = timeout(patience, stream.read_exact(bytes)).await;
    result
        .map_err(|_| FetchError::TimedOut)?
        .map_err(|_| FetchError::Interrupted)
}

#[cfg(test)]
mod tests {
    use iroh::{Endpoint, endpoint::presets};

    use super::*;

    const ALPN: &[u8] = b"images";
    const TEST_PATIENCE: Duration = Duration::from_secs(20);

    async fn endpoint() -> Endpoint {
        let builder = Endpoint::builder(presets::Minimal).alpns(vec![ALPN.to_vec()]);
        let builder = builder.clear_ip_transports().bind_addr("127.0.0.1:0");
        builder.unwrap().bind().await.unwrap()
    }

    /// Two ends of a connection. The endpoints have to stay alive.
    async fn connected() -> ([Endpoint; 2], Connection, Connection) {
        let (a, b) = tokio::join!(endpoint(), endpoint());
        let address = b.addr();
        let (here, there) = tokio::join!(a.connect(address, ALPN), async {
            b.accept().await.unwrap().await
        });
        ([a, b], here.unwrap(), there.unwrap())
    }

    fn data(length: usize) -> ImageData {
        let bytes = (0..length).map(|n| (n % 251) as u8);
        ImageData::new(bytes.collect())
    }

    /// Fetches an image of three bytes from a device that sends this instead of an answer, and
    /// then ends the stream or falls silent.
    async fn answered(answer: &[u8], ends: bool) -> Result<ImageData, FetchError> {
        let (_endpoints, here, there) = connected().await;
        let progress = Progress::default();
        let patience = Duration::from_millis(if ends { 20_000 } else { 300 });
        let hash = ContentHash::of_bytes(&[1, 2, 3]);
        let other = async {
            let (mut send, mut receive) = there.accept_bi().await.unwrap();
            let request = receive.read_to_end(100).await.unwrap();
            assert_eq!(request, hash.as_bytes());
            let _ = send.write_all(answer).await;
            if ends {
                let _ = send.finish();
            }
            std::future::pending::<()>().await;
        };
        tokio::select! {
            result = receive(here, hash, 3, &progress, patience) => result,
            () = other => unreachable!("it waits forever"),
        }
    }

    #[tokio::test]
    async fn invariant_s27_only_a_complete_answer_counts() {
        let good = answered(&[0, 0, 0, 0, 3, 1, 2, 3], true).await;
        assert_eq!(good.unwrap().as_bytes(), [1, 2, 3]);
        assert_eq!(answered(&[1], true).await, Err(FetchError::NotThere));

        let is_invalid = |result| matches!(result, Err(FetchError::Invalid(_)));
        let wrong: [&[u8]; 6] = [
            &[2, 0, 0, 0, 3, 1, 2, 3],
            // Another length than the item says, whether it is true or not.
            &[0, 0, 0, 0, 2, 1, 2],
            &[0, 0, 0, 0, 4, 1, 2, 3, 4],
            &[0, 255, 255, 255, 255, 1, 2, 3],
            // Less and more than announced.
            &[0, 0, 0, 0, 3, 1, 2],
            &[0, 0, 0, 0, 3, 1, 2, 3, 4],
        ];
        for answer in wrong {
            assert!(is_invalid(answered(answer, true).await), "{answer:?}");
        }
        for answer in [&[] as &[u8], &[0], &[0, 0, 0]] {
            let result = answered(answer, true).await;
            assert_eq!(result, Err(FetchError::Interrupted), "{answer:?}");
        }
        // It stops in between.
        for answer in [&[] as &[u8], &[0, 0], &[0, 0, 0, 0, 3, 1, 2]] {
            let result = answered(answer, false).await;
            assert_eq!(result, Err(FetchError::TimedOut), "{answer:?}");
        }
    }

    #[tokio::test]
    async fn an_interrupted_transfer_leaves_nothing_behind() {
        let progress = Progress::default();
        let (_endpoints, here, there) = connected().await;
        let hash = ContentHash::of_bytes(&[1, 2, 3]);
        let other = async {
            let (mut send, _receive) = there.accept_bi().await.unwrap();
            send.write_all(&[0, 0, 0, 0, 3, 1]).await.unwrap();
            there.close(0_u32.into(), b"");
        };
        let (result, ()) = tokio::join!(receive(here, hash, 3, &progress, TEST_PATIENCE), other);
        assert_eq!(result, Err(FetchError::Interrupted));
        assert!(progress.bytes() < 3);
    }

    #[tokio::test]
    async fn images_are_served_as_long_as_they_are_offered() {
        let progress = Progress::default();
        let (_endpoints, here, there) = connected().await;
        let offer = Offer::default();
        let image = data(3 * PIECE + 5);
        let hash = ContentHash::of_bytes(image.as_bytes());
        let length = u32::try_from(image.len()).unwrap();
        offer.set(BTreeMap::from([(hash, image.clone())]));
        let work = async {
            let get = || fetch(here.clone(), hash, length, progress.clone());
            // More than one after the other are possible, and some at the same time.
            for _ in 0..5 {
                let (a, b, c) = tokio::join!(get(), get(), get());
                for result in [a, b, c] {
                    assert_eq!(result.as_ref(), Ok(&image));
                }
            }
            // Fetches that are given up do not take the places of others.
            for _ in 0..20 {
                let _ = timeout(Duration::from_millis(1), get()).await;
            }
            assert_eq!(get().await.as_ref(), Ok(&image));
            assert_eq!(progress.bytes(), length);
            offer.set(BTreeMap::new());
            assert_eq!(get().await, Err(FetchError::NotThere));
        };
        tokio::select! {
            result = timeout(TEST_PATIENCE, work) => result.unwrap(),
            () = serve(&there, &offer) => unreachable!("it goes on forever"),
        }
    }
}
