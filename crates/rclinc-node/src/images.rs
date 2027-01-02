//! Fetches images, checks them, recognises those that a system has converted, and makes small
//! pictures of them.

use std::{collections::BTreeMap, sync::Arc};

use rclinc_client::{Response, THUMBNAIL_SIDE, Thumbnail};
use rclinc_core::{ContentHash, Engine, FetchError, Image, ImageData, ImageInfo};
use rclinc_image::Fingerprint;
use rclinc_net::Progress;
use tokio::{
    sync::{Semaphore, oneshot},
    task::{AbortHandle, JoinSet},
};

/// Images that are looked into at the same time. That goes on after a fetch was cancelled.
const MAX_CHECKS: usize = 2;

type Fetched = (Image, Fingerprint);

/// A request to another device.
struct Fetch {
    task: AbortHandle,
    hash: ContentHash,
    info: ImageInfo,
    progress: Progress,
}

pub(crate) struct Images {
    fetches: JoinSet<(u64, Result<Fetched, FetchError>)>,
    running: BTreeMap<u64, Fetch>,
    checks: Arc<Semaphore>,
    /// Fingerprints of the images on this device.
    fingerprints: BTreeMap<ContentHash, Fingerprint>,
    /// What other devices can fetch.
    offered: Vec<ContentHash>,
}

impl Default for Images {
    fn default() -> Self {
        Self {
            fetches: JoinSet::new(),
            running: BTreeMap::new(),
            checks: Arc::new(Semaphore::new(MAX_CHECKS)),
            fingerprints: BTreeMap::new(),
            offered: Vec::new(),
        }
    }
}

impl Images {
    /// Checks what `data` delivers. The answer comes from [`Images::fetched`]. `progress` tells how
    /// much of it is there.
    pub(crate) fn fetch(
        &mut self,
        id: u64,
        hash: ContentHash,
        info: ImageInfo,
        data: impl Future<Output = Result<ImageData, FetchError>> + Send + 'static,
        progress: Progress,
    ) {
        let checks = self.checks.clone();
        let work = async move {
            let data = data.await?;
            let interrupted = |_| FetchError::Interrupted;
            let permit = checks.acquire_owned().await.map_err(interrupted)?;
            let check = tokio::task::spawn_blocking(move || {
                let _permit = permit;
                check(data, hash, info)
            });
            check.await.map_err(|_| FetchError::Interrupted)?
        };
        let task = self.fetches.spawn(async move { (id, work.await) });
        let fetch = Fetch {
            task,
            hash,
            info,
            progress,
        };
        self.running.insert(id, fetch);
    }

    /// How much of an image has arrived.
    pub(crate) fn percent(&self, hash: ContentHash) -> u8 {
        let fetch = self.running.values().find(|fetch| fetch.hash == hash);
        fetch.map_or(0, |fetch| percent(fetch.progress.bytes(), fetch.info.bytes))
    }

    /// Answers with a small picture of `image`, without anybody waiting for it here.
    pub(crate) fn thumbnail(&self, image: &Image, sender: oneshot::Sender<Response>) {
        let checks = self.checks.clone();
        let data = image.data().clone();
        tokio::spawn(async move {
            let Ok(permit) = checks.acquire_owned().await else {
                return;
            };
            tokio::task::spawn_blocking(move || {
                let _permit = permit;
                let small = rclinc_image::thumbnail(data.as_bytes(), THUMBNAIL_SIDE);
                let _ = sender.send(Response::Thumbnail(small.ok().map(Thumbnail)));
            });
        });
    }

    pub(crate) fn cancel(&mut self, id: u64) {
        if let Some(fetch) = self.running.remove(&id) {
            fetch.task.abort();
        }
    }

    /// Waits for the next answer to a fetch that was not cancelled.
    pub(crate) async fn fetched(&mut self) -> (u64, Result<Image, FetchError>) {
        while let Some(fetch) = self.fetches.join_next().await {
            let Ok((id, result)) = fetch else {
                continue;
            };
            if self.running.remove(&id).is_none() {
                continue;
            }
            let image = result.map(|(image, fingerprint)| {
                self.fingerprints.insert(image.hash(), fingerprint);
                image
            });
            return (id, image);
        }
        std::future::pending().await
    }

    /// The image on this device that looks the same as a copied one. Systems convert images, and
    /// the same picture comes back with other bytes. If that made a new item, devices would send
    /// it back and forth forever.
    pub(crate) fn known(
        &mut self,
        image: Image,
        fingerprint: Fingerprint,
        engine: &Engine,
    ) -> Image {
        let looks_the_same = |other: &&Image| {
            other.info().width == image.info().width
                && other.info().height == image.info().height
                && self.fingerprints.get(&other.hash()) == Some(&fingerprint)
        };
        if let Some(known) = engine.stored_images().find(looks_the_same) {
            return known.clone();
        }
        self.fingerprints.insert(image.hash(), fingerprint);
        image
    }

    /// The images on this device if they have changed. Forgets everything about others.
    pub(crate) fn changed(&mut self, engine: &Engine) -> Option<BTreeMap<ContentHash, ImageData>> {
        let present: Vec<_> = engine.stored_images().map(Image::hash).collect();
        self.fingerprints.retain(|hash, _| present.contains(hash));
        if present == self.offered {
            return None;
        }
        self.offered = present;
        let images = engine.stored_images();
        let images = images.map(|image| (image.hash(), image.data().clone()));
        Some(images.collect())
    }
}

/// Rounded down, so it is only 100 at the end.
fn percent(arrived: u32, all: u32) -> u8 {
    let percent = (u64::from(arrived) * 100).checked_div(all.into());
    percent.map_or(0, |percent| u8::try_from(percent).unwrap_or(100).min(100))
}

/// Whether this is the image that an item describes. The size is looked at before anything is
/// unpacked.
fn check(data: ImageData, hash: ContentHash, info: ImageInfo) -> Result<Fetched, FetchError> {
    if ContentHash::of_bytes(data.as_bytes()) != hash {
        return Err(FetchError::Invalid("it has another hash"));
    }
    let invalid = |_| FetchError::Invalid("it is not a valid image");
    let expected = (info.width, info.height);
    let other_size = Err(FetchError::Invalid("it has another size than announced"));
    if rclinc_image::size(data.as_bytes()).map_err(invalid)? != expected {
        return other_size;
    }
    let checked = rclinc_image::check(data.as_bytes()).map_err(invalid)?;
    if (checked.width, checked.height) != expected {
        return other_size;
    }
    let image = Image::png(checked.width, checked.height, data);
    Ok((image, checked.fingerprint))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_is_a_whole_number_up_to_100() {
        for (arrived, all, expected) in [
            (0, 3, 0),
            (1, 3, 33),
            (999, 1000, 99),
            (u32::MAX, u32::MAX, 100),
            (5, 3, 100),
            (1, 0, 0),
        ] {
            assert_eq!(percent(arrived, all), expected, "{arrived} of {all}");
        }
    }
}
