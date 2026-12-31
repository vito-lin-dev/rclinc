//! Small pictures of large ones.

use rclinc_core::ImageData;

use crate::{ImageError, Reader, encode};

/// What the pixels add up to that become one. Colours count as much as they can be seen.
#[derive(Debug, Clone, Copy, Default)]
struct Sum {
    colors: [u64; 3],
    alpha: u64,
    count: u64,
}

impl Sum {
    fn add(&mut self, [r, g, b, a]: [u8; 4]) {
        let alpha = u64::from(a);
        for (sum, color) in self.colors.iter_mut().zip([r, g, b]) {
            *sum += u64::from(color) * alpha;
        }
        self.alpha += alpha;
        self.count += 1;
    }

    fn average(&self) -> [u8; 4] {
        let divide = |sum: u64, by: u64| {
            let rounded = (sum + by / 2).checked_div(by).unwrap_or(0);
            u8::try_from(rounded).unwrap_or(u8::MAX)
        };
        let [r, g, b] = self.colors.map(|color| divide(color, self.alpha));
        [r, g, b, divide(self.alpha, self.count)]
    }
}

/// Makes a new image whose longer side has at most `side` pixels. Nothing of the file but its
/// pixels is in it. Smaller images keep their size.
pub fn thumbnail(png: &[u8], side: u32) -> Result<ImageData, ImageError> {
    let mut reader = Reader::new(png)?;
    let (width, height) = reader.size();
    let longest = width.max(height).max(side.max(1));
    let shrink = |length: u32| {
        let small = u64::from(length) * u64::from(side.max(1)) / u64::from(longest);
        u32::try_from(small).unwrap_or(length).max(1)
    };
    let (small_width, small_height) = (shrink(width), shrink(height));
    let mut sums = vec![Sum::default(); small_width as usize * small_height as usize];
    // Never beyond the end, because the position is less than the length.
    let place = |position: u32, small: u32, length: u32| {
        (u64::from(position) * u64::from(small) / u64::from(length)) as usize
    };
    while let Some(row) = reader.next_row()? {
        let start = place(row.y(), small_height, height) * small_width as usize;
        for (x, pixel) in row.pixels() {
            sums[start + place(x, small_width, width)].add(pixel);
        }
    }
    encode(small_width, small_height, true, |y, row| {
        let start = y as usize * small_width as usize;
        for (pixel, sum) in row.as_chunks_mut::<4>().0.iter_mut().zip(&sums[start..]) {
            *pixel = sum.average();
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{check, size};

    fn plain(width: u32, height: u32, color: [u8; 4]) -> ImageData {
        encode(width, height, true, |_, row| {
            row.as_chunks_mut::<4>().0.fill(color);
            Ok(())
        })
        .unwrap()
    }

    fn pixels(png: &ImageData) -> Vec<[u8; 4]> {
        let mut reader = Reader::new(png.as_bytes()).unwrap();
        let mut pixels = Vec::new();
        while let Some(row) = reader.next_row().unwrap() {
            pixels.extend(row.pixels().map(|(_, pixel)| pixel));
        }
        pixels
    }

    #[test]
    fn the_longer_side_fits_and_the_shape_stays() {
        for (from, to) in [
            ((512, 256), (256, 128)),
            ((100, 1000), (25, 256)),
            ((257, 1), (256, 1)),
            ((5000, 2), (256, 1)),
            ((256, 256), (256, 256)),
            ((3, 7), (3, 7)),
        ] {
            let small = thumbnail(plain(from.0, from.1, [1, 2, 3, 255]).as_bytes(), 256);
            let small = small.unwrap();
            assert_eq!(size(small.as_bytes()), Ok(to), "{from:?}");
            assert!(pixels(&small).iter().all(|pixel| *pixel == [1, 2, 3, 255]));
        }
    }

    #[test]
    fn several_pixels_become_their_average() {
        // Black and white columns, and a row below that cannot be seen.
        let png = encode(4, 2, true, |y, row| {
            for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let color = if x % 2 == 0 { 0 } else { 255 };
                *pixel = if y == 0 {
                    [color, color, color, 255]
                } else {
                    [9, 9, 9, 0]
                };
            }
            Ok(())
        });
        let small = thumbnail(png.unwrap().as_bytes(), 2).unwrap();
        assert_eq!(pixels(&small), [[128, 128, 128, 128]; 2]);
        // What cannot be seen at all has no colour.
        let nothing = thumbnail(plain(4, 4, [200, 1, 1, 0]).as_bytes(), 1).unwrap();
        assert_eq!(pixels(&nothing), [[0; 4]]);
    }

    #[test]
    fn a_small_image_keeps_its_pixels() {
        let png = encode(9, 5, false, |y, row| {
            row.iter_mut()
                .enumerate()
                .for_each(|(x, byte)| *byte = (x as u8 + 1) * (y as u8 + 1));
            Ok(())
        })
        .unwrap();
        let small = thumbnail(png.as_bytes(), 256).unwrap();
        assert_ne!(small, png, "it is a new file");
        let fingerprint = |png: &ImageData| check(png.as_bytes()).unwrap().fingerprint;
        assert_eq!(fingerprint(&small), fingerprint(&png));
    }

    #[test]
    fn there_is_none_of_what_is_no_image() {
        let png = plain(300, 300, [1, 2, 3, 255]);
        let half = &png.as_bytes()[..png.len() / 2];
        assert_eq!(thumbnail(half, 256), Err(ImageError::Damaged));
        assert_eq!(thumbnail(b"no image", 256), Err(ImageError::Damaged));
    }
}
