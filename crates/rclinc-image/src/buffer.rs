//! Memory for large images.

use memmap2::MmapMut;
use rclinc_core::ImageData;
use zeroize::Zeroize;

/// From this size on, memory comes from the system and not from the allocator.
///
/// The usual allocator on Linux only gives large blocks back when they happen to be at the end of
/// what it has. Images come and go in several threads, and each may leave gaps of 16 MiB.
const LARGE: usize = 1024 * 1024;

/// Room for an image that arrives piece by piece. Whatever has been put into it is wiped at the
/// end, and large ones go back to the system at once.
pub struct Buffer {
    memory: Memory,
    used: usize,
}

enum Memory {
    Heap(Vec<u8>),
    /// Belongs to no file, so nothing of it gets to a disk.
    System(MmapMut),
}

impl Memory {
    fn bytes(&self) -> &[u8] {
        match self {
            Self::Heap(bytes) => bytes,
            Self::System(bytes) => bytes,
        }
    }

    fn bytes_mut(&mut self) -> &mut [u8] {
        match self {
            Self::Heap(bytes) => bytes,
            Self::System(bytes) => bytes,
        }
    }
}

impl Buffer {
    /// Makes room for `capacity` bytes. The caller has checked that this is not too much.
    pub fn new(capacity: usize) -> Self {
        let from_system = (capacity >= LARGE).then(|| MmapMut::map_anon(capacity).ok());
        let memory = match from_system.flatten() {
            Some(bytes) => Memory::System(bytes),
            None => Memory::Heap(vec![0; capacity]),
        };
        Self { memory, used: 0 }
    }

    /// Bytes that are in it so far.
    pub fn len(&self) -> usize {
        self.used
    }

    /// Whether there is nothing in it yet.
    pub fn is_empty(&self) -> bool {
        self.used == 0
    }

    /// Adds `bytes`, or nothing at all if there is not enough room.
    #[must_use]
    pub fn push(&mut self, bytes: &[u8]) -> bool {
        let room = self.memory.bytes_mut().get_mut(self.used..);
        let Some(room) = room.and_then(|room| room.get_mut(..bytes.len())) else {
            return false;
        };
        room.copy_from_slice(bytes);
        self.used += bytes.len();
        true
    }

    /// What is in it, without a copy.
    pub fn into_image(self) -> ImageData {
        ImageData::from_owner(self)
    }
}

impl AsRef<[u8]> for Buffer {
    fn as_ref(&self) -> &[u8] {
        self.memory.bytes().get(..self.used).unwrap_or_default()
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        // Nothing was ever written behind it, and touching that would need memory.
        if let Some(used) = self.memory.bytes_mut().get_mut(..self.used) {
            used.zeroize();
        }
    }
}

/// Moves a large image that a library has read into a block of its own to memory from the system,
/// as it may stay for a long time.
pub fn settle(data: ImageData) -> ImageData {
    if data.len() < LARGE {
        return data;
    }
    let mut buffer = Buffer::new(data.len());
    if buffer.push(data.as_bytes()) {
        buffer.into_image()
    } else {
        data
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_become_an_image() {
        for capacity in [6, LARGE - 1, LARGE, LARGE + 5] {
            let mut buffer = Buffer::new(capacity);
            let is_large = matches!(buffer.memory, Memory::System(_));
            assert_eq!(is_large, capacity >= LARGE);
            assert!(buffer.is_empty());
            assert!(buffer.push(b"abc") && buffer.push(b"") && buffer.push(b"def"));
            assert_eq!(buffer.len(), 6);
            // More than there is room for changes nothing.
            assert!(!buffer.push(&vec![1; capacity - 5]));
            assert_eq!(buffer.as_ref(), b"abcdef");
            assert_eq!(buffer.into_image(), ImageData::new(b"abcdef".to_vec()));
        }
        let mut buffer = Buffer::new(0);
        assert!(buffer.push(b"") && !buffer.push(b"a"));
        assert!(buffer.into_image().is_empty());
    }

    #[test]
    fn an_image_stays_the_same_when_it_moves() {
        for length in [0, 100, LARGE - 1, LARGE, 3 * LARGE + 1] {
            let bytes: Vec<_> = (0..length).map(|n| (n % 251) as u8).collect();
            let data = ImageData::new(bytes);
            assert_eq!(settle(data.clone()), data);
        }
    }
}
