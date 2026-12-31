//! Looks into images without ever holding one unpacked: a picture of 50 million pixels would take
//! 200 MB. Everything here reads and writes row by row.
//!
//! The limits are those of the protocol, see [`rclinc_core::ImageInfo::check`].
#![forbid(unsafe_code)]

mod buffer;
pub mod dib;
mod fingerprint;
mod reading;
mod thumbnail;
mod writing;

use thiserror::Error;

pub use buffer::{Buffer, settle};
pub use fingerprint::Fingerprint;
pub use reading::{Checked, Reader, Row, check, size, trim};
pub use thumbnail::thumbnail;
pub use writing::encode;

/// Why something is not an image that can be synchronised.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ImageError {
    /// More bytes, more pixels or a longer side than allowed.
    #[error("the image exceeds the limits")]
    TooLarge,
    /// The bytes do not make up a valid image.
    #[error("the image is damaged")]
    Damaged,
    /// The image is of a kind that is not supported.
    #[error("this kind of image is not supported")]
    Unsupported,
}
