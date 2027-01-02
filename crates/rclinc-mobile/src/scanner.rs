//! Finds a QR code in what the camera sees. The pictures never leave the memory.

/// A picture from the camera, one byte for the brightness of each dot.
#[derive(Clone, Copy)]
pub struct Picture<'a> {
    /// All rows one after the other.
    pub luma: &'a [u8],
    /// Dots in a row.
    pub width: usize,
    /// How many rows there are.
    pub height: usize,
    /// Bytes from the beginning of one row to the next one.
    pub stride: usize,
}

/// What the first QR code in the picture says, whoever it is from. Nothing if there is none, or
/// if it cannot be read yet.
pub fn read(picture: Picture<'_>) -> Option<String> {
    let Picture {
        luma,
        width,
        height,
        stride,
    } = picture;
    // A camera should not need this, but the numbers come from somewhere else.
    let needed = height.checked_sub(1)?.checked_mul(stride)?;
    let needed = needed.checked_add(width)?;
    if width == 0 || stride < width || luma.len() < needed {
        return None;
    }
    let mut picture = rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| {
        luma.get(y * stride + x).copied().unwrap_or(u8::MAX)
    });
    let grids = picture.detect_grids();
    let mut texts = grids.iter().filter_map(|grid| grid.decode().ok());
    texts.next().map(|(_, text)| text)
}

#[cfg(test)]
mod tests {
    use rclinc_core::{Invitation, PairingCode};
    use rclinc_ui_model::{Squares, samples::device};

    use super::*;

    fn invitation() -> String {
        let addresses = [
            "192.168.100.100:65535",
            "10.100.100.100:65535",
            "203.0.113.100:65535",
        ];
        let addresses = addresses.map(|it| it.parse().unwrap());
        let code = PairingCode::try_from(12_345).unwrap();
        Invitation::new(device(2), code, &addresses).to_string()
    }

    /// How a camera could see the code: turned, darker on one side, and with some noise.
    fn seen(text: &str, width: usize, height: usize, turned: f64, dots: f64) -> Vec<u8> {
        let squares = Squares::of(text).unwrap();
        let dark = squares.dark.as_bytes();
        let size = squares.size as f64;
        let (sin, cos) = turned.to_radians().sin_cos();
        let mut noise = 1u32;
        let mut picture = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let (x, y) = (
                    x as f64 - width as f64 / 2.0,
                    y as f64 - height as f64 / 2.0,
                );
                let across = (x * cos + y * sin) / dots + size / 2.0;
                let down = (y * cos - x * sin) / dots + size / 2.0;
                let inside = |at: f64| (0.0..size).contains(&at);
                let margin = |at: f64| (-4.0..size + 4.0).contains(&at);
                let base = if inside(across) && inside(down) {
                    match dark[down as usize * squares.size + across as usize] {
                        b'1' => 40.0,
                        _ => 200.0,
                    }
                } else if margin(across) && margin(down) {
                    200.0
                } else {
                    110.0
                };
                noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let shade = 1.0 - 0.3 * (x / width as f64 + 0.5);
                picture.push((base * shade + f64::from(noise >> 28)) as u8);
            }
        }
        picture
    }

    #[test]
    fn a_code_is_read_at_any_angle() {
        let text = invitation();
        let (width, height, stride) = (1280, 720, 1280);
        for turned in [0.0, 7.0, 45.0, 90.0, 180.0, 271.0] {
            let luma = seen(&text, width, height, turned, 9.0);
            let picture = Picture {
                luma: &luma,
                width,
                height,
                stride,
            };
            assert_eq!(read(picture).as_deref(), Some(&*text), "turned by {turned}");
        }
    }

    #[test]
    fn a_picture_without_a_code_says_nothing() {
        let picture = |luma, width, height, stride| Picture {
            luma,
            width,
            height,
            stride,
        };
        let empty = vec![128; 640 * 480];
        assert_eq!(read(picture(&empty, 640, 480, 640)), None);
        // Sizes that cannot be right.
        assert_eq!(read(picture(&empty, 640, 481, 640)), None);
        assert_eq!(read(picture(&empty, 640, 10, 600)), None);
        assert_eq!(read(picture(&[], 0, 0, 0)), None);
        assert_eq!(read(picture(&empty, 2, usize::MAX, usize::MAX)), None);
    }
}
