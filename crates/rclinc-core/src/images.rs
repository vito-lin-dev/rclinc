//! Which images are on this device, and which it still wants from others.
//!
//! The history only has descriptions, and is the same everywhere. What is kept here concerns
//! nobody else (D82).

use std::collections::BTreeSet;

use thiserror::Error;

use crate::{ContentHash, DeviceId, Image, ImageInfo};

/// Most bytes of images that a device keeps.
pub const MAX_STORED_BYTES: usize = 64 * 1024 * 1024;

/// Largest image, in bytes, that is fetched over a relay without being asked for. Public relays
/// limit how much passes through.
pub const MAX_RELAYED_BYTES: u32 = 2 * 1024 * 1024;

/// Images on this device, the one that came last at the end.
#[derive(Debug, Default)]
pub(crate) struct Store(Vec<Image>);

impl Store {
    pub(crate) fn get(&self, hash: ContentHash) -> Option<&Image> {
        self.0.iter().find(|image| image.hash() == hash)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &Image> {
        self.0.iter()
    }

    /// Keeps `image`, and forgets the oldest ones if there is no room.
    pub(crate) fn insert(&mut self, image: Image) {
        self.0.retain(|other| other.hash() != image.hash());
        self.0.push(image);
        let mut size: usize = self.0.iter().map(|image| image.data().len()).sum();
        while size > MAX_STORED_BYTES && self.0.len() > 1 {
            size -= self.0.remove(0).data().len();
        }
    }

    pub(crate) fn retain(&mut self, keep: impl Fn(ContentHash) -> bool) {
        self.0.retain(|image| keep(image.hash()));
    }
}

/// Where the image of an item is, seen from this device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageState {
    /// On this device.
    Here,
    /// On its way from another device.
    Fetching,
    /// A connected device should have it.
    Available,
    /// No connected device has it.
    Unavailable,
}

/// Why an image did not come.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FetchError {
    /// The device does not have it any more.
    #[error("it does not have the image any more")]
    NotThere,
    /// The connection ended, or the device stopped sending.
    #[error("the transfer was interrupted")]
    Interrupted,
    /// Nothing came for a while.
    #[error("it took too long")]
    TimedOut,
    /// What came is not what the item describes. Says what is wrong.
    #[error("{0}")]
    Invalid(&'static str),
}

/// A request to another device that has not been answered yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Request {
    /// Tells it apart from an earlier one for the same image.
    pub(crate) id: u64,
    pub(crate) from: DeviceId,
}

/// An image that is not here but should be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Wanted {
    pub(crate) hash: ContentHash,
    pub(crate) info: ImageInfo,
    /// The user has asked for it. Otherwise it was the newest item when it came.
    pub(crate) is_chosen: bool,
    pub(crate) request: Option<Request>,
    /// Devices that could not help, as long as they stay connected.
    pub(crate) failed: BTreeSet<DeviceId>,
    /// Whether the user has been told that nobody could.
    pub(crate) is_reported: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImageData, MAX_IMAGE_BYTES};

    fn image(n: u8, bytes: usize) -> Image {
        Image::png(u32::from(n), 1, ImageData::new(vec![n; bytes]))
    }

    fn widths(store: &Store) -> Vec<u32> {
        store.iter().map(|image| image.info().width).collect()
    }

    #[test]
    fn the_oldest_images_make_room_for_new_ones() {
        let mut store = Store::default();
        for n in 1..=4 {
            store.insert(image(n, MAX_IMAGE_BYTES));
        }
        assert_eq!(widths(&store), [1, 2, 3, 4], "exactly the limit");
        store.insert(image(5, 1));
        assert_eq!(widths(&store), [2, 3, 4, 5]);
        // One that comes again counts once and is the newest.
        store.insert(image(2, MAX_IMAGE_BYTES));
        assert_eq!(widths(&store), [3, 4, 5, 2]);
        assert!(store.get(image(5, 1).hash()).is_some());
        assert!(store.get(image(1, MAX_IMAGE_BYTES).hash()).is_none());

        let kept = image(5, 1).hash();
        store.retain(|hash| hash == kept);
        assert_eq!(widths(&store), [5]);
    }
}
