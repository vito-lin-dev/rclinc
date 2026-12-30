//! PNG files and Windows bitmaps, made here and damaged in many ways.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::time::{Duration, Instant};

use png::{BitDepth, ColorType};
use proptest::prelude::*;
use rclinc_core::{ImageData, MAX_IMAGE_BYTES};
use rclinc_image::{
    ImageError, Reader, check,
    dib::{self, Bitmap},
    encode, size,
};

/// Rows of RGBA pixels, from top to bottom.
type Picture = Vec<Vec<[u8; 4]>>;

/// A picture in which no two pixels are the same.
fn picture(width: u8, height: u8, has_alpha: bool) -> Picture {
    let pixel = |x: u8, y: u8| {
        let alpha = if has_alpha { 255 - x * 3 - y } else { 255 };
        [x * 5, y * 7, x ^ y, alpha]
    };
    let row = |y| (0..width).map(|x| pixel(x, y)).collect();
    (0..height).map(row).collect()
}

fn write(picture: &Picture, has_alpha: bool) -> ImageData {
    let (width, height) = (picture[0].len(), picture.len());
    encode(
        width.try_into().unwrap(),
        height.try_into().unwrap(),
        has_alpha,
        |y, row| {
            let pixels = picture[y as usize].iter();
            let depth = if has_alpha { 4 } else { 3 };
            let bytes = pixels.flat_map(|pixel| pixel[..depth].to_vec());
            row.copy_from_slice(&bytes.collect::<Vec<_>>());
            Ok(())
        },
    )
    .unwrap()
}

fn read(png: &[u8]) -> Picture {
    let mut reader = Reader::new(png).unwrap();
    let (width, height) = reader.size();
    let mut picture = vec![vec![[1, 2, 3, 4]; width as usize]; height as usize];
    while let Some(row) = reader.next_row().unwrap() {
        for (x, pixel) in row.pixels() {
            picture[row.y() as usize][x as usize] = pixel;
        }
    }
    picture
}

/// Any PNG file, with the bytes of its rows given.
fn png(color: ColorType, depth: BitDepth, size: (u32, u32), rows: &[u8]) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, size.0, size.1);
    encoder.set_color(color);
    encoder.set_depth(depth);
    if color == ColorType::Indexed {
        encoder.set_palette(vec![9, 8, 7, 100, 110, 120]);
        encoder.set_trns(vec![40]);
    }
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(rows).unwrap();
    writer.finish().unwrap();
    file
}

fn chunk(name: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut crc = !0_u32;
    for byte in name.iter().chain(data) {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                crc >> 1 ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    let length = u32::try_from(data.len()).unwrap().to_be_bytes();
    [&length[..], name, data, &(!crc).to_be_bytes()].concat()
}

const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The parts of a file by hand: header, compressed rows, end.
fn assemble(width: u32, height: u32, depth_color_interlace: [u8; 3], data: &[u8]) -> Vec<u8> {
    let [depth, color, interlace] = depth_color_interlace;
    let mut header = [width.to_be_bytes(), height.to_be_bytes()].concat();
    header.extend([depth, color, 0, 0, interlace]);
    let parts = [
        SIGNATURE,
        &chunk(b"IHDR", &header),
        &chunk(b"IDAT", data),
        &chunk(b"IEND", &[]),
    ];
    parts.concat()
}

/// Bytes as a zlib stream without compression.
fn stored(bytes: &[u8]) -> Vec<u8> {
    let mut stream = vec![0x78, 0x01];
    let blocks = bytes.chunks(65_535);
    let last = blocks.len() - 1;
    for (n, block) in blocks.enumerate() {
        let length = u16::try_from(block.len()).unwrap();
        stream.push(u8::from(n == last));
        stream.extend(length.to_le_bytes());
        stream.extend((!length).to_le_bytes());
        stream.extend(block);
    }
    let (mut a, mut b) = (1_u32, 0_u32);
    for byte in bytes {
        a = (a + u32::from(*byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    stream.extend((b << 16 | a).to_be_bytes());
    stream
}

#[test]
fn a_picture_survives_the_round_trip() {
    for has_alpha in [false, true] {
        let picture = picture(13, 9, has_alpha);
        let png = write(&picture, has_alpha);
        assert_eq!(size(png.as_bytes()), Ok((13, 9)));
        assert_eq!(read(png.as_bytes()), picture);
        let checked = check(png.as_bytes()).unwrap();
        assert_eq!((checked.width, checked.height), (13, 9));
    }
}

#[test]
fn every_color_type_is_read() {
    let gray = png(ColorType::Grayscale, BitDepth::Eight, (2, 1), &[10, 200]);
    assert_eq!(read(&gray), [[[10, 10, 10, 255], [200, 200, 200, 255]]]);
    let bits = png(ColorType::Grayscale, BitDepth::One, (2, 1), &[0b0100_0000]);
    assert_eq!(read(&bits), [[[0, 0, 0, 255], [255, 255, 255, 255]]]);
    let gray = png(
        ColorType::GrayscaleAlpha,
        BitDepth::Eight,
        (1, 2),
        &[5, 6, 7, 8],
    );
    assert_eq!(read(&gray), [[[5, 5, 5, 6]], [[7, 7, 7, 8]]]);
    let table = png(ColorType::Indexed, BitDepth::Eight, (2, 1), &[0, 1]);
    assert_eq!(read(&table), [[[9, 8, 7, 40], [100, 110, 120, 255]]]);
    let wide = png(
        ColorType::Rgb,
        BitDepth::Sixteen,
        (1, 1),
        &[1, 2, 3, 4, 5, 6],
    );
    assert_eq!(read(&wide), [[[1, 3, 5, 255]]]);
}

/// Rows without filters, in the order of the seven passes.
fn interlaced(picture: &Picture) -> Vec<u8> {
    const PASSES: [[usize; 4]; 7] = [
        [0, 8, 0, 8],
        [0, 8, 4, 8],
        [4, 8, 0, 4],
        [0, 4, 2, 4],
        [2, 4, 0, 2],
        [0, 2, 1, 2],
        [1, 2, 0, 1],
    ];
    let mut bytes = Vec::new();
    for [top, down, left, right] in PASSES {
        for row in picture.iter().skip(top).step_by(down) {
            let pixels: Vec<_> = row.iter().skip(left).step_by(right).collect();
            if !pixels.is_empty() {
                bytes.push(0);
                bytes.extend(pixels.into_iter().flatten());
            }
        }
    }
    let size = (picture[0].len(), picture.len());
    let [width, height] = [size.0, size.1].map(|it| u32::try_from(it).unwrap());
    assemble(width, height, [8, 6, 1], &stored(&bytes))
}

#[test]
fn interlaced_images_have_the_same_pixels_and_fingerprint() {
    for (width, height) in [(1, 1), (3, 2), (5, 1), (1, 5), (8, 8), (21, 19)] {
        let picture = picture(width, height, true);
        let png = interlaced(&picture);
        assert_eq!(read(&png), picture, "{width}x{height}");
        let usual = check(write(&picture, true).as_bytes()).unwrap();
        assert_eq!(check(&png), Ok(usual), "{width}x{height}");
    }
}

#[test]
fn a_fingerprint_belongs_to_the_pixels() {
    let fingerprint = |picture: &Picture, has_alpha| {
        let png = write(picture, has_alpha);
        check(png.as_bytes()).unwrap().fingerprint
    };
    let original = picture(20, 10, false);
    let expected = fingerprint(&original, false);
    // Another file with the same pixels.
    assert_eq!(fingerprint(&original, true), expected);

    let mut changed = original.clone();
    changed[9][19][2] ^= 1;
    assert_ne!(fingerprint(&changed, false), expected);
    let mut moved = original.clone();
    moved[0].swap(3, 4);
    assert_ne!(fingerprint(&moved, false), expected);
    // The same pixels in another shape.
    let bytes: Vec<_> = original.concat();
    let turned: Picture = bytes.chunks(10).map(<[_]>::to_vec).collect();
    assert_ne!(fingerprint(&turned, false), expected);

    // Nobody can see the colour of something invisible.
    let mut invisible = original.clone();
    invisible[1][1][3] = 0;
    let expected = fingerprint(&invisible, true);
    invisible[1][1] = [0; 4];
    assert_eq!(fingerprint(&invisible, true), expected);
}

#[test]
fn invariant_s27_the_limits_hold_before_anything_is_unpacked() {
    let started = Instant::now();
    for (width, height) in [
        (16_385, 1),
        (1, 16_385),
        (10_000, 5_001),
        (u32::MAX >> 1, u32::MAX >> 1),
    ] {
        let png = assemble(width, height, [8, 6, 0], &stored(&[0; 100]));
        assert_eq!(size(&png), Err(ImageError::TooLarge), "{width}x{height}");
        assert_eq!(check(&png), Err(ImageError::TooLarge), "{width}x{height}");
    }
    assert_eq!(
        check(&vec![0; MAX_IMAGE_BYTES + 1]),
        Err(ImageError::TooLarge)
    );
    let none = assemble(0, 1, [8, 6, 0], &stored(&[0; 100]));
    assert_eq!(check(&none), Err(ImageError::Damaged));
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn invariant_s27_what_is_no_image_is_refused() {
    let good = write(&picture(30, 20, true), true);
    let good = good.as_bytes();
    let damaged = Err(ImageError::Damaged);
    assert_eq!(check(&[]), damaged);
    assert_eq!(check(b"GIF89a, or something else"), damaged);
    assert_eq!(check(&[0xff; 1000]), damaged);
    for length in 0..good.len() {
        assert!(check(&good[..length]).is_err(), "cut after {length} bytes");
    }
    // A header that promises more than there is.
    let short = assemble(30, 20, [8, 6, 0], &stored(&[0; 100]));
    assert_eq!(check(&short), damaged);
    assert_eq!(size(&short), Ok((30, 20)));
}

/// A few bytes can become gigabytes. Only as many as the image has are unpacked.
#[test]
fn invariant_s27_a_bomb_does_not_go_off() {
    // Nothing but zeros after the only pixel, which take up a thousandth compressed.
    let mut zeros = Vec::new();
    let mut encoder = png::Encoder::new(&mut zeros, 16_000, 3_000);
    encoder.set_color(ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    let mut stream = writer.stream_writer().unwrap();
    for _ in 0..3_000 {
        std::io::Write::write_all(&mut stream, &[0; 64_000]).unwrap();
    }
    stream.finish().unwrap();
    writer.finish().unwrap();
    let mut data = Vec::new();
    let mut position = SIGNATURE.len();
    while position < zeros.len() {
        let length = u32::from_be_bytes(zeros[position..position + 4].try_into().unwrap());
        let length = usize::try_from(length).unwrap();
        if &zeros[position + 4..position + 8] == b"IDAT" {
            data.extend(&zeros[position + 8..position + 8 + length]);
        }
        position += length + 12;
    }
    let bomb = assemble(1, 1, [8, 6, 0], &data);
    let started = Instant::now();
    let _ = check(&bomb);
    let tiny = started.elapsed();
    assert!(tiny < Duration::from_secs(5), "{tiny:?}");
}

#[test]
fn what_follows_a_file_is_cut_off() {
    let file = write(&picture(5, 4, true), true);
    let file = file.as_bytes();
    let longer = [file, &[0; 100]].concat();
    assert_eq!(rclinc_image::trim(&longer), file);
    // Nothing is found in anything else.
    for other in [file, &file[..file.len() - 1], &file[..20], &[], &[255; 50]] {
        assert_eq!(rclinc_image::trim(other), other);
    }
}

#[test]
fn a_file_that_grows_too_large_is_given_up() {
    let mut state = 1_u32;
    let mut rows = 0;
    // Noise cannot be compressed.
    let result = encode(4096, 4096, true, |_, row| {
        rows += 1;
        for byte in row {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *byte = state.to_be_bytes()[0];
        }
        Ok(())
    });
    assert_eq!(result, Err(ImageError::TooLarge));
    assert!(rows < 2048, "{rows} of 4096 rows");
    let row = |_: u32, _: &mut [u8]| Ok(());
    assert_eq!(encode(16_385, 1, true, row), Err(ImageError::TooLarge));
}

/// The beginning of a bitmap: header with its length, size, bits, compression and colours.
fn header(length: usize, size: (i32, i32), bits: u16, compression: u32, colors: u32) -> Vec<u8> {
    let mut header = vec![0; length];
    let mut put = |position: usize, bytes: &[u8]| {
        header[position..position + bytes.len()].copy_from_slice(bytes);
    };
    put(0, &u32::try_from(length).unwrap().to_le_bytes());
    put(4, &size.0.to_le_bytes());
    put(8, &size.1.to_le_bytes());
    put(12, &[1, 0]);
    put(14, &bits.to_le_bytes());
    put(16, &compression.to_le_bytes());
    put(32, &colors.to_le_bytes());
    header
}

fn converted(dib: &[u8]) -> Picture {
    read(Bitmap::new(dib).unwrap().to_png().unwrap().as_bytes())
}

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const WHITE: [u8; 4] = [255; 4];

#[test]
fn bitmaps_with_24_bits_come_in_both_directions() {
    // Two pixels take six bytes, and rows end at a multiple of four.
    let top = [0, 0, 255, 0, 255, 0, 9, 9];
    let bottom = [255, 0, 0, 255, 255, 255, 9, 9];
    let expected = [[RED, GREEN], [BLUE, WHITE]];
    let bottom_up = [&header(40, (2, 2), 24, 0, 0)[..], &bottom, &top].concat();
    assert_eq!(converted(&bottom_up), expected);
    let top_down = [&header(40, (2, -2), 24, 0, 0)[..], &top, &bottom].concat();
    assert_eq!(converted(&top_down), expected);
    // Memory of the clipboard may be larger than what is in it.
    assert_eq!(converted(&[&top_down[..], &[7; 50]].concat()), expected);
}

#[test]
fn bitmaps_with_32_bits_may_have_alpha() {
    let pixels = [0, 0, 255, 128, 0, 255, 0, 255];
    // Without masks, the fourth byte means nothing.
    let plain = [&header(40, (2, 1), 32, 0, 0)[..], &pixels].concat();
    assert_eq!(converted(&plain), [[RED, GREEN]]);

    let masks = |alpha: u32| {
        let masks = [0x00ff_0000, 0x0000_ff00, 0x0000_00ff, alpha];
        masks.map(u32::to_le_bytes).concat()
    };
    // The old header is followed by three masks, the new one has four in it.
    let old = [&header(40, (2, 1), 32, 3, 0)[..], &masks(0)[..12], &pixels].concat();
    assert_eq!(converted(&old), [[RED, GREEN]]);
    let mut new = header(124, (2, 1), 32, 3, 0);
    new[40..56].copy_from_slice(&masks(0xff00_0000));
    let new = [&new[..], &pixels].concat();
    assert_eq!(converted(&new), [[[255, 0, 0, 128], GREEN]]);

    // Alpha that is zero everywhere was not meant.
    let mut unused = new;
    for pixel in [127, 131] {
        unused[pixel] = 0;
    }
    assert_eq!(converted(&unused), [[RED, GREEN]]);
}

#[test]
fn older_bitmaps_are_read_too() {
    // Five, six and five bits.
    let masks = [0xf800_u32, 0x07e0, 0x001f].map(u32::to_le_bytes).concat();
    let pixels = [0x00, 0xf8, 0xe0, 0x07];
    let dib = [&header(40, (2, 1), 16, 3, 0)[..], &masks, &pixels].concat();
    assert_eq!(converted(&dib), [[RED, GREEN]]);
    // Five each.
    let dib = [&header(40, (2, 1), 16, 0, 0)[..], &[0x00, 0x7c, 0xff, 0x7f]].concat();
    assert_eq!(converted(&dib), [[RED, WHITE]]);
    // Numbers in a table with two colours: blue and white.
    let table = [255, 0, 0, 0, 255, 255, 255, 0];
    let dib = [
        &header(40, (3, 1), 1, 0, 0)[..],
        &table,
        &[0b0100_0000, 0, 0, 0],
    ]
    .concat();
    assert_eq!(converted(&dib), [[BLUE, WHITE, BLUE]]);
    let dib = [
        &header(40, (3, 1), 4, 0, 2)[..],
        &table,
        &[0x10, 0x10, 0, 0],
    ]
    .concat();
    assert_eq!(converted(&dib), [[WHITE, BLUE, WHITE]]);
    // The third colour is missing.
    let dib = [&header(40, (3, 1), 8, 0, 2)[..], &table, &[1, 0, 2, 0]].concat();
    assert_eq!(converted(&dib), [[WHITE, BLUE, [0, 0, 0, 255]]]);
}

#[test]
fn strange_bitmaps_are_refused() {
    let result = |dib: &[u8]| Bitmap::new(dib).map(|bitmap| bitmap.size());
    let rows = |header: Vec<u8>| [header, vec![0; 64]].concat();
    let unsupported = Err(ImageError::Unsupported);
    // The first header of all, compressed rows, a PNG file inside.
    assert_eq!(result(&rows(vec![12, 0, 0, 0])), unsupported);
    assert_eq!(result(&rows(header(40, (2, 2), 8, 1, 0))), unsupported);
    assert_eq!(result(&rows(header(40, (2, 2), 0, 5, 0))), unsupported);

    let damaged = Err(ImageError::Damaged);
    assert_eq!(result(&[]), damaged);
    assert_eq!(result(&header(40, (2, 2), 32, 0, 0)[..39]), damaged);
    assert_eq!(result(&rows(header(40, (-2, 2), 32, 0, 0))), damaged);
    assert_eq!(result(&rows(header(40, (0, 2), 32, 0, 0))), damaged);
    // Not enough rows, and more colours than fit.
    assert_eq!(result(&rows(header(40, (5, 4), 32, 0, 0))), damaged);
    assert_eq!(result(&rows(header(40, (1, 1), 32, 0, u32::MAX))), damaged);
    assert_eq!(result(&rows(header(40, (1, 1), 8, 0, 257))), damaged);

    let too_large = Err(ImageError::TooLarge);
    assert_eq!(result(&header(40, (16_385, 1), 32, 0, 0)), too_large);
    assert_eq!(result(&header(40, (10_000, i32::MIN), 32, 0, 0)), too_large);
}

#[test]
fn a_bitmap_for_other_programs_has_every_pixel() {
    let picture = picture(7, 5, true);
    let png = write(&picture, true);
    let mut dib = vec![0; dib::v5_length(7, 5)];
    dib::write_v5(png.as_bytes(), &mut dib).unwrap();
    assert_eq!(converted(&dib), picture);
    // Its last row comes first, in the order blue, green, red, alpha.
    let [red, green, blue, alpha] = picture[4][0];
    assert_eq!(dib[124..128], [blue, green, red, alpha]);
    let mut short = vec![0; dib::v5_length(7, 5) - 1];
    let result = dib::write_v5(png.as_bytes(), &mut short);
    assert_eq!(result, Err(ImageError::Damaged));

    let turned = interlaced(&picture);
    let mut same = vec![0; dib::v5_length(7, 5)];
    dib::write_v5(&turned, &mut same).unwrap();
    assert_eq!(same, dib);
}

proptest! {
    #[test]
    fn invariant_s27_damaged_files_do_no_harm(
        position in any::<prop::sample::Index>(), value in any::<u8>(),
        noise in prop::collection::vec(any::<u8>(), 0..300),
    ) {
        let good = write(&picture(12, 6, true), true);
        let mut bytes = good.as_bytes().to_vec();
        let position = position.index(bytes.len());
        bytes[position] = value;
        let _ = check(&bytes);
        let _ = check(&[SIGNATURE, &noise].concat());
        // With the right sums, the noise gets as far as the decoder.
        let _ = check(&assemble(12, 6, [8, 6, 0], &noise));
        let _ = check(&assemble(12, 6, [8, 6, 1], &stored(&[&noise[..], &[0]].concat())));
    }

    #[test]
    fn damaged_bitmaps_do_no_harm(
        length in prop::sample::select(vec![40_usize, 52, 56, 64, 108, 124]),
        size in (-20..20, -20..20), bits in prop::sample::select(vec![1_u16, 4, 8, 16, 24, 32]),
        compression in 0_u32..5, colors in 0_u32..20,
        rest in prop::collection::vec(any::<u8>(), 0..2000),
    ) {
        let dib = [header(length, size, bits, compression, colors), rest].concat();
        if let Ok(bitmap) = Bitmap::new(&dib) {
            let png = bitmap.to_png().unwrap();
            prop_assert!(check(png.as_bytes()).is_ok());
        }
    }
}
