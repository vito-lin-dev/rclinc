//! Images as clipboard content: what travels with an item, and what is only fetched on demand.
//!
//! Nothing here looks at pixels. Whoever creates an [`Image`] has checked before that the bytes
//! are what the description says.

use std::{fmt, sync::Arc};

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{ContentHash, ItemError};

/// Largest image that is synchronised, in bytes of its PNG file.
pub const MAX_IMAGE_BYTES: usize = 16 * 1024 * 1024;

/// Most pixels an image may have. Enough for a screenshot of an 8K screen.
pub const MAX_IMAGE_PIXELS: u64 = 50_000_000;

/// Longest side an image may have, in pixels.
pub const MAX_IMAGE_SIDE: u32 = 16_384;

/// The bytes of an image file.
///
/// Clones share one block of memory, which is wiped when the last clone is dropped. `Debug` shows
/// only the length, so the content cannot reach a log by accident.
#[derive(Clone)]
pub struct ImageData(Arc<dyn AsRef<[u8]> + Send + Sync>);

impl PartialEq for ImageData {
    fn eq(&self, other: &Self) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}

impl Eq for ImageData {}

impl ImageData {
    /// Takes ownership of `bytes`.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(Arc::new(Zeroizing::new(bytes)))
    }

    /// Takes bytes in memory of another kind. It has to give the same bytes every time, and to
    /// wipe them when it is dropped.
    pub fn from_owner(bytes: impl AsRef<[u8]> + Send + Sync + 'static) -> Self {
        Self(Arc::new(bytes))
    }

    /// The bytes themselves. Do not log them.
    pub fn as_bytes(&self) -> &[u8] {
        (*self.0).as_ref()
    }

    /// Length in bytes.
    pub fn len(&self) -> usize {
        self.as_bytes().len()
    }

    /// Whether there are no bytes.
    pub fn is_empty(&self) -> bool {
        self.as_bytes().is_empty()
    }
}

impl fmt::Debug for ImageData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ImageData({} bytes)", self.len())
    }
}

/// How an image is stored while it travels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ImageFormat {
    /// The only one, see D79.
    Png,
}

/// What an item says about its image. The image itself is fetched separately.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ImageInfo {
    /// How the bytes are to be read.
    pub format: ImageFormat,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Length of the file.
    pub bytes: u32,
}

impl ImageInfo {
    /// Whether an image like this may become an item. The limits are part of the protocol: if
    /// devices had different ones, their histories would differ.
    pub fn check(&self) -> Result<(), ItemError> {
        if self.width == 0 || self.height == 0 || self.bytes == 0 {
            return Err(ItemError::EmptyImage);
        }
        let pixels = u64::from(self.width) * u64::from(self.height);
        let is_too_large = usize::try_from(self.bytes).map_or(true, |len| len > MAX_IMAGE_BYTES)
            || self.width.max(self.height) > MAX_IMAGE_SIDE
            || pixels > MAX_IMAGE_PIXELS;
        if is_too_large {
            Err(ItemError::TooLarge)
        } else {
            Ok(())
        }
    }
}

/// An image with everything an item needs to know about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    info: ImageInfo,
    hash: ContentHash,
    data: ImageData,
}

impl Image {
    /// Describes a PNG file that has been checked to have this size in pixels.
    pub fn png(width: u32, height: u32, data: ImageData) -> Self {
        Self {
            info: ImageInfo {
                format: ImageFormat::Png,
                width,
                height,
                // Far more than the limit, so it will be refused.
                bytes: u32::try_from(data.len()).unwrap_or(u32::MAX),
            },
            hash: ContentHash::of_bytes(data.as_bytes()),
            data,
        }
    }

    /// The description that travels with the item.
    pub fn info(&self) -> ImageInfo {
        self.info
    }

    /// Hash of the file.
    pub fn hash(&self) -> ContentHash {
        self.hash
    }

    /// The file.
    pub fn data(&self) -> &ImageData {
        &self.data
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(width: u32, height: u32, bytes: usize) -> ImageInfo {
        ImageInfo {
            format: ImageFormat::Png,
            width,
            height,
            bytes: u32::try_from(bytes).unwrap(),
        }
    }

    #[test]
    fn the_limits_are_those_of_the_protocol() {
        for (allowed, refused) in [
            (info(1, 1, MAX_IMAGE_BYTES), info(1, 1, MAX_IMAGE_BYTES + 1)),
            (info(MAX_IMAGE_SIDE, 1, 1), info(MAX_IMAGE_SIDE + 1, 1, 1)),
            (info(1, MAX_IMAGE_SIDE, 1), info(1, MAX_IMAGE_SIDE + 1, 1)),
            (info(10_000, 5_000, 1), info(10_000, 5_001, 1)),
            // An 8K screen.
            (info(7_680, 4_320, 1), info(u32::MAX, u32::MAX, 1)),
        ] {
            assert_eq!(allowed.check(), Ok(()), "{allowed:?}");
            assert_eq!(refused.check(), Err(ItemError::TooLarge), "{refused:?}");
        }
        for nothing in [info(0, 1, 1), info(1, 0, 1), info(1, 1, 0)] {
            assert_eq!(nothing.check(), Err(ItemError::EmptyImage));
        }
    }

    #[test]
    fn an_image_is_known_by_the_hash_of_its_file() {
        let image = Image::png(3, 2, ImageData::new(b"abc".to_vec()));
        assert_eq!(image.info(), info(3, 2, 3));
        assert_eq!(image.hash(), ContentHash::of("abc"));
    }

    #[test]
    fn debug_output_hides_the_bytes() {
        let bytes = b"RCLINC_TEST_MARKER_image".to_vec();
        let debug = format!("{:?}", Image::png(1, 1, ImageData::new(bytes)));
        assert!(debug.contains("24 bytes"), "{debug}");
        for shown in ["RCLINC", "82, 67", "52434c"] {
            assert!(!debug.contains(shown), "{debug}");
        }
    }
}
