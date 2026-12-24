//! Length prefixed frames, shared by the sync and the pairing protocol.
//!
//! A frame is a big-endian `u32` length followed by that many bytes of
//! postcard data. The length is checked before anything is read or allocated.

use serde::{Serialize, de::DeserializeOwned};
use thiserror::Error;
use zeroize::Zeroizing;

/// Size of the length prefix.
pub const HEADER_BYTES: usize = 4;

/// Largest payload of a sync protocol frame.
pub const MAX_FRAME_BYTES: usize = 2 * 1024 * 1024;

/// Why a frame could not be written or read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FrameError {
    /// The payload is larger than the limit in force.
    #[error("frame exceeds the size limit")]
    TooLarge,
    /// The bytes are not a valid message.
    #[error("frame is not a valid message")]
    Malformed,
    /// A list in the message has more entries than allowed.
    #[error("message carries too many entries")]
    TooManyEntries,
}

/// Encodes `value` as one frame. The buffer has its final size from the start,
/// so no partial copies of clipboard text are left behind by reallocation.
pub fn encode_frame<T: Serialize>(
    value: &T,
    limit: usize,
) -> Result<Zeroizing<Vec<u8>>, FrameError> {
    let size = postcard::experimental::serialized_size(value).map_err(|_| FrameError::Malformed)?;
    if size > limit {
        return Err(FrameError::TooLarge);
    }
    let header = u32::try_from(size).map_err(|_| FrameError::TooLarge)?;
    let mut frame = Zeroizing::new(vec![0; HEADER_BYTES + size]);
    let (head, payload) = frame.split_at_mut(HEADER_BYTES);
    head.copy_from_slice(&header.to_be_bytes());
    postcard::to_slice(value, payload).map_err(|_| FrameError::Malformed)?;
    Ok(frame)
}

/// Reads the payload length from a frame header and refuses it if it exceeds
/// `limit`. Call this before allocating the payload buffer.
pub fn payload_length(header: [u8; HEADER_BYTES], limit: usize) -> Result<usize, FrameError> {
    let length = usize::try_from(u32::from_be_bytes(header)).map_err(|_| FrameError::TooLarge)?;
    if length > limit {
        return Err(FrameError::TooLarge);
    }
    Ok(length)
}

/// Decodes a payload, refusing trailing bytes. Never panics.
pub fn decode_payload<T: DeserializeOwned>(payload: &[u8]) -> Result<T, FrameError> {
    match postcard::take_from_bytes(payload) {
        Ok((value, [])) => Ok(value),
        _ => Err(FrameError::Malformed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invariant_s6_oversized_lengths_are_refused_from_the_header_alone() {
        let header = |length: usize| u32::try_from(length).unwrap().to_be_bytes();
        let check = |length| payload_length(header(length), MAX_FRAME_BYTES);
        assert_eq!(check(MAX_FRAME_BYTES), Ok(MAX_FRAME_BYTES));
        assert_eq!(check(MAX_FRAME_BYTES + 1), Err(FrameError::TooLarge));
        assert_eq!(
            payload_length([0xff; 4], MAX_FRAME_BYTES),
            Err(FrameError::TooLarge)
        );
    }

    #[test]
    fn oversized_values_are_not_encoded() {
        assert!(encode_frame(&"abc", 4).is_ok());
        assert_eq!(encode_frame(&"abcd", 4), Err(FrameError::TooLarge));
    }

    #[test]
    fn trailing_bytes_are_malformed() {
        assert_eq!(decode_payload::<u8>(&[1]), Ok(1));
        assert_eq!(decode_payload::<u8>(&[1, 2]), Err(FrameError::Malformed));
        assert_eq!(decode_payload::<u8>(&[]), Err(FrameError::Malformed));
    }
}
