//! Reads PNG files.

use std::io::Cursor;

use png::{ColorType, Decoder, DecodingError, Limits, Transformations};
use rclinc_core::{ImageFormat, ImageInfo, ItemError, MAX_IMAGE_BYTES};

use crate::{Fingerprint, ImageError};

/// Most memory for what a file says beside its pixels, such as its colours. The largest thing
/// needed is a row, which has at most 16384 pixels of 8 bytes.
const MAX_OVERHEAD: usize = 4 * 1024 * 1024;

/// What is known about an image after all of it has been read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checked {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Recognises the same pixels in another file.
    pub fingerprint: Fingerprint,
}

/// Pixels that follow each other in a file, in RGBA. In interlaced images, there is room for others
/// between them.
#[derive(Debug)]
pub struct Row<'a> {
    pixels: &'a [u8],
    y: u32,
    first: u32,
    step: u32,
}

impl Row<'_> {
    /// Number of the row in the image, counted from the top.
    pub fn y(&self) -> u32 {
        self.y
    }

    /// The pixels with their columns.
    pub fn pixels(&self) -> impl Iterator<Item = (u32, [u8; 4])> {
        let columns = (self.first..).step_by(self.step as usize);
        let (pixels, _) = self.pixels.as_chunks::<4>();
        columns.zip(pixels.iter().copied())
    }
}

/// Reads the rows of an image one after the other.
pub struct Reader<'a> {
    reader: png::Reader<Cursor<&'a [u8]>>,
    color: ColorType,
    rows: Box<dyn Iterator<Item = (u32, u32, u32)>>,
    /// The present row in RGBA.
    row: Vec<u8>,
    width: u32,
    height: u32,
}

impl std::fmt::Debug for Reader<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Reader({}x{})", self.width, self.height)
    }
}

impl From<DecodingError> for ImageError {
    fn from(error: DecodingError) -> Self {
        match error {
            DecodingError::LimitsExceeded => Self::TooLarge,
            _ => Self::Damaged,
        }
    }
}

impl From<ItemError> for ImageError {
    fn from(error: ItemError) -> Self {
        match error {
            ItemError::TooLarge => Self::TooLarge,
            _ => Self::Damaged,
        }
    }
}

/// Reads the beginning of a file and checks the limits.
/// The decoder with width and height.
type Opened<'a> = (Decoder<Cursor<&'a [u8]>>, u32, u32);

fn open(png: &[u8]) -> Result<Opened<'_>, ImageError> {
    if png.len() > MAX_IMAGE_BYTES {
        return Err(ImageError::TooLarge);
    }
    let limits = Limits {
        bytes: MAX_OVERHEAD,
    };
    let mut decoder = Decoder::new_with_limits(Cursor::new(png), limits);
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    decoder.set_transformations(Transformations::normalize_to_color8());
    let header = decoder.read_header_info()?;
    let (width, height) = (header.width, header.height);
    let info = ImageInfo {
        format: ImageFormat::Png,
        width,
        height,
        bytes: u32::try_from(png.len()).unwrap_or(u32::MAX),
    };
    info.check()?;
    Ok((decoder, width, height))
}

/// The file without what follows its last chunk. Memory from the clipboard can be larger than what
/// is in it.
pub fn trim(png: &[u8]) -> &[u8] {
    /// Length of the signature at the beginning.
    const SIGNATURE: usize = 8;
    /// Length of everything in a chunk but its data: length, name and checksum.
    const FRAME: usize = 12;
    let mut position = SIGNATURE;
    while let Some((length, rest)) = png.get(position..).and_then(<[u8]>::split_first_chunk) {
        let Ok(length) = usize::try_from(u32::from_be_bytes(*length)) else {
            break;
        };
        let end = position.saturating_add(length).saturating_add(FRAME);
        if rest.starts_with(b"IEND") {
            return png.get(..end).unwrap_or(png);
        }
        position = end;
    }
    png
}

/// Width and height according to the header, if they are within the limits. Says nothing about the
/// rest.
pub fn size(png: &[u8]) -> Result<(u32, u32), ImageError> {
    open(png).map(|(_, width, height)| (width, height))
}

/// Reads all of the image to see whether it is valid.
pub fn check(png: &[u8]) -> Result<Checked, ImageError> {
    let mut reader = Reader::new(png)?;
    let (width, height) = reader.size();
    let mut fingerprint = Fingerprint::new(width, height);
    while let Some(row) = reader.next_row()? {
        for (x, pixel) in row.pixels() {
            fingerprint.add(x, row.y(), pixel);
        }
    }
    Ok(Checked {
        width,
        height,
        fingerprint,
    })
}

impl<'a> Reader<'a> {
    /// Checks the header of a PNG file.
    pub fn new(png: &'a [u8]) -> Result<Self, ImageError> {
        let (decoder, width, height) = open(png)?;
        let reader = decoder.read_info()?;
        let rows: Box<dyn Iterator<Item = _>> = if reader.info().interlaced {
            Box::new(interlaced(width, height))
        } else {
            Box::new((0..height).map(|y| (y, 0, 1)))
        };
        Ok(Self {
            color: reader.output_color_type().0,
            reader,
            rows,
            row: Vec::new(),
            width,
            height,
        })
    }

    /// Width and height.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// The next row, or `None` after the last one, if the file is valid to its end.
    pub fn next_row(&mut self) -> Result<Option<Row<'_>>, ImageError> {
        let Some((y, first, step)) = self.rows.next() else {
            self.reader.finish()?;
            return Ok(None);
        };
        let row = self.reader.next_row()?.ok_or(ImageError::Damaged)?;
        self.row.clear();
        let row = row.data();
        match self.color {
            ColorType::Rgba => self.row.extend_from_slice(row),
            ColorType::Rgb => add(&mut self.row, row.as_chunks().0, |[r, g, b]| [r, g, b, 255]),
            ColorType::Grayscale => add(&mut self.row, row.as_chunks().0, |[l]| [l, l, l, 255]),
            ColorType::GrayscaleAlpha => {
                add(&mut self.row, row.as_chunks().0, |[l, a]| [l, l, l, a])
            }
            // The decoder replaces the numbers by the colours.
            ColorType::Indexed => return Err(ImageError::Unsupported),
        }
        Ok(Some(Row {
            pixels: &self.row,
            y,
            first,
            step,
        }))
    }
}

fn add<const N: usize>(rgba: &mut Vec<u8>, pixels: &[[u8; N]], convert: fn([u8; N]) -> [u8; 4]) {
    rgba.extend(pixels.iter().flat_map(|pixel| convert(*pixel)));
}

/// The rows of an interlaced image: number, first column, and distance of the columns. The seven
/// passes are those of the PNG specification; those without any pixel are left out.
fn interlaced(width: u32, height: u32) -> impl Iterator<Item = (u32, u32, u32)> {
    let passes = [
        (0, 8, 0, 8),
        (0, 8, 4, 8),
        (4, 8, 0, 4),
        (0, 4, 2, 4),
        (2, 4, 0, 2),
        (0, 2, 1, 2),
        (1, 2, 0, 1),
    ];
    let passes = passes.into_iter().filter(move |pass| pass.2 < width);
    passes.flat_map(move |(top, down, left, right)| {
        (top..height).step_by(down).map(move |y| (y, left, right))
    })
}
