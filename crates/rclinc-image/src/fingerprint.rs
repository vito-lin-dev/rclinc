//! Recognises the same pixels in another file.

/// Says whether two images look the same, however their files were made. Programs and systems
/// convert images on the way through the clipboard, and the same pixels then make up another file.
///
/// Only meant to recognise what this device wrote itself. It never leaves the device, and somebody
/// who wants to can find two images with the same fingerprint.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fingerprint([u64; 2]);

/// It says nothing about the picture, but there is no reason to show it either.
impl std::fmt::Debug for Fingerprint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Fingerprint")
    }
}

impl Fingerprint {
    pub(crate) fn new(width: u32, height: u32) -> Self {
        let size = u64::from(width) << 32 | u64::from(height);
        Self([mix(size), mix(!size)])
    }

    /// Adds a pixel. The order does not matter, as interlaced images come in a strange one.
    pub(crate) fn add(&mut self, x: u32, y: u32, [r, g, b, a]: [u8; 4]) {
        // The colour of what cannot be seen is often lost.
        let pixel = if a == 0 { [0; 4] } else { [r, g, b, a] };
        let place = u64::from(y) << 32 | u64::from(x);
        let mixed = mix(mix(place) ^ u64::from(u32::from_be_bytes(pixel)));
        self.0[0] = self.0[0].wrapping_add(mixed);
        self.0[1] = self.0[1].wrapping_add(mix(mixed ^ 0x9e37_79b9_7f4a_7c15));
    }
}

/// The end of splitmix64: every bit of the result depends on every bit of the number.
fn mix(mut number: u64) -> u64 {
    number = (number ^ number >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    number = (number ^ number >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
    number ^ number >> 31
}
