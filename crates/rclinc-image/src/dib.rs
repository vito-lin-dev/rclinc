//! The bitmaps of the Windows clipboard, `CF_DIB` and `CF_DIBV5`: a header, sometimes masks or
//! colours, and the pixels. All numbers are little-endian. The layout is described at
//! <https://learn.microsoft.com/windows/win32/gdi/bitmap-structures>.

use rclinc_core::{ImageData, ImageFormat, ImageInfo};

use crate::{ImageError, Reader, encode};

/// Length of `BITMAPINFOHEADER`, the shortest header that is supported.
const INFO_HEADER: usize = 40;
/// Length of `BITMAPV4HEADER`, the first documented one with a mask for alpha.
const V4_HEADER: usize = 108;
/// Length of `BITMAPV5HEADER`.
const V5_HEADER: usize = 124;

const BI_RGB: u32 = 0;
const BI_BITFIELDS: u32 = 3;
const LCS_SRGB: u32 = 0x7352_4742;
const LCS_GM_IMAGES: u32 = 4;

/// Where a colour is in a pixel of 16 or 32 bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Mask {
    shift: u32,
    /// The largest value.
    max: u32,
}

impl Mask {
    fn new(bits: u32) -> Self {
        let shift = bits.trailing_zeros() % 32;
        let max = bits >> shift;
        Self { shift, max }
    }

    fn read(self, pixel: u32) -> u8 {
        if self.max == 0 {
            return 0;
        }
        let value = u64::from(pixel >> self.shift & self.max);
        let max = u64::from(self.max);
        // Fits, because the value is not larger than its maximum.
        u8::try_from((value * 255 + max / 2) / max).unwrap_or(u8::MAX)
    }
}

/// How the pixels are to be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pixels {
    /// Numbers of colours in a table, with 1, 4 or 8 bits.
    Table(u32),
    /// Blue, green, red.
    Bgr,
    /// Blue, green, red, and a byte that means nothing.
    Bgrx,
    /// Red, green, blue and alpha at any place in 16 or 32 bits.
    Masks { bytes: usize, masks: [Mask; 4] },
}

/// A bitmap whose header has been read.
#[derive(Debug)]
pub struct Bitmap<'a> {
    width: u32,
    height: u32,
    is_bottom_up: bool,
    pixels: Pixels,
    colors: &'a [u8],
    rows: &'a [u8],
    row_length: usize,
}

fn number(bytes: &[u8], position: usize) -> Result<u32, ImageError> {
    let bytes = bytes.get(position..).and_then(|rest| rest.first_chunk());
    bytes
        .map(|bytes| u32::from_le_bytes(*bytes))
        .ok_or(ImageError::Damaged)
}

/// Bytes of a row, which always end at a multiple of four.
fn row_length(width: u32, bits: u32) -> usize {
    // Neither factor is large enough to overflow: the width was checked before.
    (width as usize * bits as usize).div_ceil(32) * 4
}

impl<'a> Bitmap<'a> {
    /// Reads the header and checks the limits. Bytes after the bitmap are ignored, because memory
    /// from the clipboard can be larger than what is in it.
    pub fn new(dib: &'a [u8]) -> Result<Self, ImageError> {
        let header = usize::try_from(number(dib, 0)?).map_err(|_| ImageError::Damaged)?;
        if !(INFO_HEADER..=V5_HEADER).contains(&header) {
            return Err(ImageError::Unsupported);
        }
        if dib.len() < header {
            return Err(ImageError::Damaged);
        }
        let width = number(dib, 4)?.cast_signed();
        let height = number(dib, 8)?.cast_signed();
        let width = u32::try_from(width).map_err(|_| ImageError::Damaged)?;
        let info = ImageInfo {
            format: ImageFormat::Png,
            width,
            height: height.unsigned_abs(),
            bytes: 1,
        };
        info.check()?;
        let bits = number(dib, 12)? >> 16;
        let compression = number(dib, 16)?;

        let mut position = header;
        let mut alpha = 0;
        let masks = if compression == BI_BITFIELDS {
            if header == INFO_HEADER {
                // They follow the header, and later headers have them at the same place.
                position += 12;
            }
            if header >= V4_HEADER {
                alpha = number(dib, 52)?;
            }
            Some([number(dib, 40)?, number(dib, 44)?, number(dib, 48)?])
        } else {
            None
        };
        let pixels = match (bits, compression, masks) {
            (1 | 4 | 8, BI_RGB, _) => Pixels::Table(bits),
            (24, BI_RGB, _) => Pixels::Bgr,
            (32, BI_RGB, _) => Pixels::Bgrx,
            // Five bits each.
            (16, BI_RGB, _) => Pixels::Masks {
                bytes: 2,
                masks: [0x7c00, 0x03e0, 0x001f, 0].map(Mask::new),
            },
            (16 | 32, BI_BITFIELDS, Some([red, green, blue])) => Pixels::Masks {
                bytes: if bits == 16 { 2 } else { 4 },
                masks: [red, green, blue, alpha].map(Mask::new),
            },
            _ => return Err(ImageError::Unsupported),
        };

        // Other bitmaps may have a table as well, as a hint for old screens.
        let used = usize::try_from(number(dib, 32)?).map_err(|_| ImageError::Damaged)?;
        let colors = match pixels {
            Pixels::Table(bits) if used == 0 => 1 << bits,
            Pixels::Table(_) if used > 256 => return Err(ImageError::Damaged),
            _ => used,
        };
        let colors = colors.checked_mul(4).ok_or(ImageError::Damaged)?;
        let end = position.checked_add(colors).ok_or(ImageError::Damaged)?;
        let row_length = row_length(width, bits);
        let length = row_length * info.height as usize;
        Ok(Self {
            width,
            height: info.height,
            is_bottom_up: height > 0,
            pixels,
            colors: dib.get(position..end).ok_or(ImageError::Damaged)?,
            rows: dib
                .get(end..)
                .and_then(|rest| rest.get(..length))
                .ok_or(ImageError::Damaged)?,
            row_length,
        })
    }

    /// Width and height.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn row(&self, y: u32) -> &[u8] {
        let row = if self.is_bottom_up {
            self.height - 1 - y
        } else {
            y
        };
        let start = row as usize * self.row_length;
        &self.rows[start..start + self.row_length]
    }

    fn pixel(&self, row: &[u8], x: usize) -> [u8; 4] {
        match self.pixels {
            Pixels::Table(bits) => {
                let bits = bits as usize;
                let place = x * bits;
                let shift = 8 - bits - place % 8;
                let color = usize::from(row[place / 8]) >> shift & ((1 << bits) - 1);
                // A number without a colour is black, as Windows shows it.
                let color = self.colors.get(color * 4..color * 4 + 3);
                color.map_or([0, 0, 0, 255], |bgr| [bgr[2], bgr[1], bgr[0], 255])
            }
            Pixels::Bgr => [row[x * 3 + 2], row[x * 3 + 1], row[x * 3], 255],
            Pixels::Bgrx => [row[x * 4 + 2], row[x * 4 + 1], row[x * 4], 255],
            Pixels::Masks { bytes, masks } => {
                let pixel = &row[x * bytes..(x + 1) * bytes];
                let pixel = pixel.iter().rev();
                let pixel = pixel.fold(0, |pixel, byte| pixel << 8 | u32::from(*byte));
                let [red, green, blue, alpha] = masks;
                let alpha = if alpha.max == 0 {
                    255
                } else {
                    alpha.read(pixel)
                };
                [red.read(pixel), green.read(pixel), blue.read(pixel), alpha]
            }
        }
    }

    /// Whether any pixel says that it can be seen. Some programs announce alpha and leave it at
    /// zero, although they do not mean an invisible picture.
    fn uses_alpha(&self) -> bool {
        let Pixels::Masks { masks, .. } = self.pixels else {
            return false;
        };
        masks[3].max != 0
            && (0..self.height).any(|y| {
                let row = self.row(y);
                (0..self.width as usize).any(|x| self.pixel(row, x)[3] != 0)
            })
    }

    /// Converts the bitmap to a PNG file.
    pub fn to_png(&self) -> Result<ImageData, ImageError> {
        let has_alpha = self.uses_alpha();
        encode(self.width, self.height, has_alpha, |y, png| {
            let row = self.row(y);
            if has_alpha {
                for (x, pixel) in png.as_chunks_mut().0.iter_mut().enumerate() {
                    *pixel = self.pixel(row, x);
                }
            } else {
                for (x, pixel) in png.as_chunks_mut().0.iter_mut().enumerate() {
                    let [red, green, blue, _] = self.pixel(row, x);
                    *pixel = [red, green, blue];
                }
            }
            Ok(())
        })
    }
}

/// Number of bytes that [`write_v5`] fills for an image of this size.
pub fn v5_length(width: u32, height: u32) -> usize {
    V5_HEADER + row_length(width, 32) * height as usize
}

/// Converts a PNG file to a `CF_DIBV5` bitmap in `dib`, which has to be [`v5_length`] long and
/// full of zeros. It is written in place, because it is too large to have it twice.
pub fn write_v5(png: &[u8], dib: &mut [u8]) -> Result<(), ImageError> {
    let mut reader = Reader::new(png)?;
    let (width, height) = reader.size();
    if dib.len() != v5_length(width, height) {
        return Err(ImageError::Damaged);
    }
    let (header, rows) = dib.split_at_mut(V5_HEADER);
    let numbers = [
        (0, 124),
        (4, width),
        // Positive, so the last row comes first. That is what every program understands.
        (8, height),
        // One plane, 32 bits.
        (12, 32 << 16 | 1),
        (16, BI_BITFIELDS),
        // The length of the rows, which cannot be longer than a header can say.
        (20, u32::try_from(rows.len()).unwrap_or_default()),
        (40, 0x00ff_0000),
        (44, 0x0000_ff00),
        (48, 0x0000_00ff),
        (52, 0xff00_0000),
        (56, LCS_SRGB),
        (108, LCS_GM_IMAGES),
    ];
    for (position, number) in numbers {
        header[position..position + 4].copy_from_slice(&u32::to_le_bytes(number));
    }
    let row_length = row_length(width, 32);
    while let Some(row) = reader.next_row()? {
        let start = (height - 1 - row.y()) as usize * row_length;
        let bitmap = &mut rows[start..start + row_length];
        for (x, [red, green, blue, alpha]) in row.pixels() {
            let x = x as usize * 4;
            bitmap[x..x + 4].copy_from_slice(&[blue, green, red, alpha]);
        }
    }
    Ok(())
}
