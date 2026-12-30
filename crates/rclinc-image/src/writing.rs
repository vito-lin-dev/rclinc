//! Writes PNG files.

use std::io::{self, Write};

use png::{BitDepth, ColorType, Encoder, EncodingError};
use rclinc_core::{ImageData, ImageFormat, ImageInfo, MAX_IMAGE_BYTES};

use crate::ImageError;

/// Collects a file, but not more than may be synchronised.
struct Limited(Vec<u8>);

impl Write for Limited {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.0.len() + bytes.len() > MAX_IMAGE_BYTES {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl From<EncodingError> for ImageError {
    fn from(error: EncodingError) -> Self {
        match error {
            // The only thing that can go wrong in memory.
            EncodingError::IoError(_) | EncodingError::LimitsExceeded => Self::TooLarge,
            _ => Self::Damaged,
        }
    }
}

/// Makes a PNG file. `fill` writes the pixels of the row with the given number, counted from the
/// top: red, green, blue, and alpha if there is one.
pub fn encode(
    width: u32,
    height: u32,
    has_alpha: bool,
    mut fill: impl FnMut(u32, &mut [u8]) -> Result<(), ImageError>,
) -> Result<ImageData, ImageError> {
    let info = ImageInfo {
        format: ImageFormat::Png,
        width,
        height,
        bytes: 1,
    };
    info.check()?;
    let (color, depth) = if has_alpha {
        (ColorType::Rgba, 4)
    } else {
        (ColorType::Rgb, 3)
    };
    let mut file = Limited(Vec::new());
    let mut encoder = Encoder::new(&mut file, width, height);
    encoder.set_color(color);
    encoder.set_depth(BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    let mut stream = writer.stream_writer()?;
    let mut row = vec![0; width as usize * depth];
    for y in 0..height {
        fill(y, &mut row)?;
        stream.write_all(&row).map_err(|_| ImageError::TooLarge)?;
    }
    stream.finish()?;
    writer.finish()?;
    Ok(ImageData::new(file.0))
}
