//! `no_std` image header sniffers (PNG, JPEG, WebP, GIF).
//!
//! The sniffer never needs a whole file. [`sniff_step`] takes one window of at most
//! [`SNIFF_WINDOW`] bytes and either finishes or names the offset of the next window, so a host
//! that copies bytes, such as the WebAssembly glue, needs no knowledge of any format.

use core::fmt;
use core::num::NonZeroU32;

use strum::VariantArray;

use crate::{ImageDetail, ImageInput};

/// Recognized image container format.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, VariantArray)]
pub enum ImageFormat {
    /// Portable Network Graphics.
    Png,
    /// JPEG / JFIF / Exif.
    Jpeg,
    /// WebP (VP8, VP8L, VP8X).
    Webp,
    /// Graphics Interchange Format (GIF87a / GIF89a).
    Gif,
}

impl ImageFormat {
    /// Every format, in declaration order.
    pub const ALL: &'static [Self] = Self::VARIANTS;

    /// Lowercase format name (`"png"`, `"jpeg"`, `"webp"`, `"gif"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpeg",
            Self::Webp => "webp",
            Self::Gif => "gif",
        }
    }
}

impl fmt::Display for ImageFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Dimensions parsed from an image header.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ImageDimensions {
    /// Width in pixels.
    pub width: NonZeroU32,
    /// Height in pixels.
    pub height: NonZeroU32,
    /// Detected image format.
    pub format: ImageFormat,
}

impl ImageDimensions {
    fn new(width: u32, height: u32, format: ImageFormat) -> Result<Self, SniffError> {
        match (NonZeroU32::new(width), NonZeroU32::new(height)) {
            (Some(width), Some(height)) => Ok(Self {
                width,
                height,
                format,
            }),
            _ => Err(SniffError::InvalidHeader),
        }
    }

    /// Converts to an [`ImageInput`] with [`crate::ImageDetail::Auto`].
    #[inline]
    pub const fn into_input(self) -> ImageInput {
        ImageInput {
            width: self.width,
            height: self.height,
            detail: ImageDetail::Auto,
        }
    }
}

/// Why sniffing an image header failed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SniffError {
    /// Bytes did not match any supported image header (PNG, JPEG, WebP, GIF).
    UnknownFormat,
    /// Header ended before dimensions could be read.
    Truncated,
    /// Header structure or dimensions were invalid.
    InvalidHeader,
}

impl SniffError {
    /// The message [`fmt::Display`] writes.
    pub const fn message(self) -> &'static str {
        match self {
            Self::UnknownFormat => "unsupported or unrecognized image format",
            Self::Truncated => "image header is truncated",
            Self::InvalidHeader => "invalid image header",
        }
    }
}

impl fmt::Display for SniffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for SniffError {}

/// The most bytes [`sniff_step`] reads at once. It covers every fixed header, and usually all of a
/// JPEG's short segments, in one step.
pub const SNIFF_WINDOW: usize = 512;

const _: () = {
    assert!(SNIFF_WINDOW >= JPEG_FRAME_LEN);
    let mut i = 0;
    while i < FIXED_HEADERS.len() {
        assert!(SNIFF_WINDOW >= FIXED_HEADERS[i].len());
        i += 1;
    }
};

/// What [`sniff_step`] learned from one window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SniffStep {
    /// The header held the dimensions.
    Done(ImageDimensions),
    /// Call again with the window at this offset, which is past the previous one.
    Seek(usize),
}

/// Reads `(width, height)` and format from PNG, JPEG, WebP, or GIF header bytes without decoding
/// pixel data. Dimensions are returned as stored in the file, without applying EXIF orientation.
pub fn image_dimensions(bytes: &[u8]) -> Result<ImageDimensions, SniffError> {
    let mut offset = 0;
    loop {
        let rest = bytes.get(offset..).unwrap_or_default();
        let window = &rest[..rest.len().min(SNIFF_WINDOW)];
        match sniff_step(offset, window)? {
            SniffStep::Done(dims) => return Ok(dims),
            SniffStep::Seek(next) => offset = next,
        }
    }
}

/// Sniffs the window of a file at `offset`: its next [`SNIFF_WINDOW`] bytes, or all that remain.
/// Start at offset 0 and follow [`SniffStep::Seek`].
pub fn sniff_step(offset: usize, window: &[u8]) -> Result<SniffStep, SniffError> {
    // Only a JPEG seeks, and always to a marker.
    if offset > 0 {
        return scan_jpeg(offset, window, 0);
    }
    match JPEG_START.test(window) {
        Match::Full => return scan_jpeg(0, window, JPEG_START.end()),
        Match::Partial if !window.is_empty() => return Err(SniffError::Truncated),
        Match::Partial | Match::No => {}
    }
    sniff_fixed(window).map(SniffStep::Done)
}

/// Bytes expected at a fixed position.
struct Magic {
    at: usize,
    bytes: &'static [u8],
}

enum Match {
    Full,
    /// The input ends inside or before the magic and agrees with it so far.
    Partial,
    No,
}

impl Magic {
    const fn new(at: usize, bytes: &'static [u8]) -> Self {
        Self { at, bytes }
    }

    const fn end(&self) -> usize {
        self.at + self.bytes.len()
    }

    fn test(&self, input: &[u8]) -> Match {
        let found = input.get(self.at..).unwrap_or_default();
        let found = &found[..found.len().min(self.bytes.len())];
        if !self.bytes.starts_with(found) {
            Match::No
        } else if found.len() == self.bytes.len() {
            Match::Full
        } else {
            Match::Partial
        }
    }
}

fn test_all(magics: &[Magic], input: &[u8]) -> Match {
    let mut result = Match::Full;
    for magic in magics {
        match magic.test(input) {
            Match::Full => {}
            Match::Partial => result = Match::Partial,
            Match::No => return Match::No,
        }
    }
    result
}

#[derive(Clone, Copy)]
enum Endian {
    Big,
    Little,
}

/// An unsigned integer of `len` bytes at `at`, of which `bits` bits above `shift` hold a side's
/// length minus `bias`.
struct Field {
    at: usize,
    len: usize,
    endian: Endian,
    shift: u32,
    bits: u32,
    bias: u32,
}

impl Field {
    const fn new(at: usize, len: usize, endian: Endian) -> Self {
        Self {
            at,
            len,
            endian,
            shift: 0,
            bits: 8 * len as u32,
            bias: 0,
        }
    }

    const fn bits(self, shift: u32, bits: u32) -> Self {
        Self {
            shift,
            bits,
            ..self
        }
    }

    const fn minus_one(self) -> Self {
        Self { bias: 1, ..self }
    }

    fn read(&self, input: &[u8]) -> u32 {
        let push = |value: u32, &byte: &u8| (value << 8) | u32::from(byte);
        let bytes = &input[self.at..self.at + self.len];
        let raw = match self.endian {
            Endian::Big => bytes.iter().fold(0, push),
            Endian::Little => bytes.iter().rev().fold(0, push),
        };
        ((raw >> self.shift) & (u32::MAX >> (32 - self.bits))) + self.bias
    }
}

/// A header whose dimensions sit at fixed positions.
struct FixedHeader {
    format: ImageFormat,
    /// Identifies the container. A file that has it is this format, valid or not.
    signature: &'static [Magic],
    /// What else must hold for `width` and `height` to be where they are.
    layout: &'static [Magic],
    width: Field,
    height: Field,
}

const WEBP: &[Magic] = &[Magic::new(0, b"RIFF"), Magic::new(8, b"WEBP")];

const FIXED_HEADERS: &[FixedHeader] = &[
    FixedHeader {
        format: ImageFormat::Png,
        signature: &[Magic::new(0, b"\x89PNG\r\n\x1a\n")],
        layout: &[Magic::new(12, b"IHDR")],
        width: Field::new(16, 4, Endian::Big),
        height: Field::new(20, 4, Endian::Big),
    },
    FixedHeader {
        format: ImageFormat::Gif,
        signature: &[Magic::new(0, b"GIF87a")],
        layout: &[],
        width: Field::new(6, 2, Endian::Little),
        height: Field::new(8, 2, Endian::Little),
    },
    FixedHeader {
        format: ImageFormat::Gif,
        signature: &[Magic::new(0, b"GIF89a")],
        layout: &[],
        width: Field::new(6, 2, Endian::Little),
        height: Field::new(8, 2, Endian::Little),
    },
    // Lossy.
    FixedHeader {
        format: ImageFormat::Webp,
        signature: WEBP,
        layout: &[Magic::new(12, b"VP8 "), Magic::new(23, b"\x9d\x01\x2a")],
        width: Field::new(26, 2, Endian::Little).bits(0, 14),
        height: Field::new(28, 2, Endian::Little).bits(0, 14),
    },
    // Lossless.
    FixedHeader {
        format: ImageFormat::Webp,
        signature: WEBP,
        layout: &[Magic::new(12, b"VP8L"), Magic::new(20, b"\x2f")],
        width: Field::new(21, 4, Endian::Little).bits(0, 14).minus_one(),
        height: Field::new(21, 4, Endian::Little).bits(14, 14).minus_one(),
    },
    // Extended.
    FixedHeader {
        format: ImageFormat::Webp,
        signature: WEBP,
        layout: &[Magic::new(12, b"VP8X")],
        width: Field::new(24, 3, Endian::Little).minus_one(),
        height: Field::new(27, 3, Endian::Little).minus_one(),
    },
];

impl FixedHeader {
    /// How many bytes the dimensions need. Every magic ends before the fields do.
    const fn len(&self) -> usize {
        let width = self.width.at + self.width.len;
        let height = self.height.at + self.height.len;
        if width > height {
            width
        } else {
            height
        }
    }
}

fn sniff_fixed(input: &[u8]) -> Result<ImageDimensions, SniffError> {
    if input.is_empty() {
        return Err(SniffError::UnknownFormat);
    }
    let mut error = SniffError::UnknownFormat;
    for header in FIXED_HEADERS {
        match test_all(header.signature, input) {
            Match::Full => {}
            Match::Partial => return Err(SniffError::Truncated),
            Match::No => continue,
        }
        match test_all(header.layout, input) {
            Match::Full if input.len() >= header.len() => {
                let (width, height) = (header.width.read(input), header.height.read(input));
                return ImageDimensions::new(width, height, header.format);
            }
            Match::Full | Match::Partial => return Err(SniffError::Truncated),
            Match::No => error = SniffError::InvalidHeader,
        }
    }
    Err(error)
}

const JPEG_START: Magic = Magic::new(0, b"\xff\xd8");
/// Marker prefix and code, segment length, precision, height and width of a start of frame.
const JPEG_FRAME_LEN: usize = 9;

/// Walks JPEG segments from the marker at `i` in the window at `offset`.
fn scan_jpeg(offset: usize, window: &[u8], mut i: usize) -> Result<SniffStep, SniffError> {
    let seek = |i: usize| {
        let next = offset.checked_add(i).ok_or(SniffError::InvalidHeader)?;
        Ok(SniffStep::Seek(next))
    };
    // A marker the window cuts off is read again from the start of a window. If it was already
    // there, the file ends.
    let incomplete = |marker: usize| match marker {
        0 => Err(SniffError::Truncated),
        _ => seek(marker),
    };

    if window.is_empty() {
        return Err(SniffError::Truncated);
    }
    while i < window.len() {
        if window[i] != 0xFF {
            return Err(SniffError::InvalidHeader);
        }
        // Any number of 0xFF fill bytes may precede the marker code.
        while window.get(i + 1) == Some(&0xFF) {
            i += 1;
        }
        let segment = &window[i..];
        let Some(&marker) = segment.get(1) else {
            return incomplete(i);
        };
        match marker {
            // Standalone markers have no length.
            0x01 | 0xD0..=0xD8 => {
                i += 2;
                continue;
            }
            // The image or its scan data ends the headers.
            0xD9 | 0xDA => return Err(SniffError::InvalidHeader),
            _ => {}
        }

        let Some(&[_, _, len_hi, len_lo]) = segment.first_chunk() else {
            return incomplete(i);
        };
        let len = usize::from(u16::from_be_bytes([len_hi, len_lo]));
        let is_frame = matches!(
            marker,
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
        );
        if len < if is_frame { JPEG_FRAME_LEN - 2 } else { 2 } {
            return Err(SniffError::InvalidHeader);
        }
        if is_frame {
            let Some(&[.., h_hi, h_lo, w_hi, w_lo]) = segment.first_chunk::<JPEG_FRAME_LEN>()
            else {
                return incomplete(i);
            };
            let width = u32::from(u16::from_be_bytes([w_hi, w_lo]));
            let height = u32::from(u16::from_be_bytes([h_hi, h_lo]));
            return ImageDimensions::new(width, height, ImageFormat::Jpeg).map(SniffStep::Done);
        }
        i += 2 + len;
    }
    seek(i)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    fn formats_are_listed_in_declaration_order() {
        for (index, &format) in ImageFormat::ALL.iter().enumerate() {
            assert_eq!(format as usize, index);
        }
    }

    #[rstest]
    fn sniffs_png() {
        let mut buf = [0u8; 24];
        buf[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
        buf[12..16].copy_from_slice(b"IHDR");
        buf[16..20].copy_from_slice(&1920u32.to_be_bytes());
        buf[20..24].copy_from_slice(&1080u32.to_be_bytes());
        assert_eq!(
            image_dimensions(&buf),
            ImageDimensions::new(1920, 1080, ImageFormat::Png)
        );
    }

    #[rstest]
    fn sniffs_gif() {
        let mut buf = [0u8; 10];
        buf[..6].copy_from_slice(b"GIF89a");
        buf[6..8].copy_from_slice(&640u16.to_le_bytes());
        buf[8..10].copy_from_slice(&480u16.to_le_bytes());
        assert_eq!(
            image_dimensions(&buf),
            ImageDimensions::new(640, 480, ImageFormat::Gif)
        );
    }

    #[rstest]
    fn sniffs_webp_variants() {
        // VP8 lossy
        let mut vp8 = [0u8; 30];
        vp8[..4].copy_from_slice(b"RIFF");
        vp8[8..16].copy_from_slice(b"WEBPVP8 ");
        vp8[23..26].copy_from_slice(&[0x9D, 0x01, 0x2A]);
        vp8[26..28].copy_from_slice(&800u16.to_le_bytes());
        vp8[28..30].copy_from_slice(&600u16.to_le_bytes());
        assert_eq!(
            image_dimensions(&vp8),
            ImageDimensions::new(800, 600, ImageFormat::Webp)
        );

        // VP8L lossless
        let mut vp8l = [0u8; 25];
        vp8l[..4].copy_from_slice(b"RIFF");
        vp8l[8..16].copy_from_slice(b"WEBPVP8L");
        vp8l[20] = 0x2F;
        let bits: u32 = (512 - 1) | ((256 - 1) << 14);
        vp8l[21..25].copy_from_slice(&bits.to_le_bytes());
        assert_eq!(
            image_dimensions(&vp8l),
            ImageDimensions::new(512, 256, ImageFormat::Webp)
        );

        // VP8X extended
        let mut vp8x = [0u8; 30];
        vp8x[..4].copy_from_slice(b"RIFF");
        vp8x[8..16].copy_from_slice(b"WEBPVP8X");
        let w = (1024u32 - 1).to_le_bytes();
        let h = (768u32 - 1).to_le_bytes();
        vp8x[24..27].copy_from_slice(&w[..3]);
        vp8x[27..30].copy_from_slice(&h[..3]);
        assert_eq!(
            image_dimensions(&vp8x),
            ImageDimensions::new(1024, 768, ImageFormat::Webp)
        );
    }

    #[rstest]
    fn sniffs_jpeg_after_app0() {
        let mut buf = [0u8; 24];
        buf[0] = 0xFF;
        buf[1] = 0xD8; // SOI
        buf[2] = 0xFF;
        buf[3] = 0xE0; // APP0
        buf[4..6].copy_from_slice(&4u16.to_be_bytes()); // len = 4 (2 len + 2 payload)
        buf[8] = 0xFF;
        buf[9] = 0xC0; // SOF0
        buf[10..12].copy_from_slice(&11u16.to_be_bytes());
        buf[12] = 8; // precision
        buf[13..15].copy_from_slice(&720u16.to_be_bytes()); // height
        buf[15..17].copy_from_slice(&1280u16.to_be_bytes()); // width
        assert_eq!(
            image_dimensions(&buf),
            ImageDimensions::new(1280, 720, ImageFormat::Jpeg)
        );
    }

    #[rstest]
    fn rejects_unknown_and_truncated() {
        assert_eq!(
            image_dimensions(b"hello world"),
            Err(SniffError::UnknownFormat)
        );
        assert_eq!(
            image_dimensions(b"\x89PNG\r\n\x1a\n\0\0"),
            Err(SniffError::Truncated)
        );
        assert_eq!(image_dimensions(&[0xFF, 0xD8]), Err(SniffError::Truncated));
    }

    fn png() -> Vec<u8> {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend([0, 0, 0, 3, 0, 0, 0, 2]);
        png
    }

    fn webp(chunk: &[u8]) -> Vec<u8> {
        [b"RIFF\0\0\0\0WEBP", chunk].concat()
    }

    /// A JPEG whose start of frame follows `before`.
    fn jpeg(before: &[u8]) -> Vec<u8> {
        let frame = b"\xff\xc0\0\x0b\x08\0\x02\0\x03";
        [b"\xff\xd8", before, frame].concat()
    }

    fn segment(len: u16) -> Vec<u8> {
        let mut segment = vec![0xFF, 0xE1];
        segment.extend(len.to_be_bytes());
        segment.resize(2 + usize::from(len), 0);
        segment
    }

    #[rstest]
    #[case::png(png())]
    #[case::gif87(b"GIF87a\x03\0\x02\0".to_vec())]
    #[case::gif89(b"GIF89a\x03\0\x02\0".to_vec())]
    #[case::vp8(webp(b"VP8 \0\0\0\0\0\0\0\x9d\x01\x2a\x03\0\x02\0"))]
    #[case::vp8l(webp(b"VP8L\0\0\0\0\x2f\x02\x40\0\0"))]
    #[case::vp8x(webp(b"VP8X\0\0\0\0\0\0\0\0\x02\0\0\x01\0\0"))]
    #[case::jpeg(jpeg(&[]))]
    // APP1 with a little-endian TIFF orientation tag set to 6 (90° clockwise).
    #[case::jpeg_rotated(jpeg(
        b"\xff\xe1\0\x22Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0"
    ))]
    #[case::jpeg_segments(jpeg(&[segment(2), segment(700), segment(40)].concat()))]
    #[case::jpeg_fill(jpeg(&[0xFF; 1200]))]
    fn every_shorter_prefix_is_truncated(#[case] file: Vec<u8>) {
        let dims = image_dimensions(&file).unwrap();
        assert_eq!((dims.width.get(), dims.height.get()), (3, 2));
        for len in 1..file.len() {
            assert_eq!(
                image_dimensions(&file[..len]),
                Err(SniffError::Truncated),
                "{len} bytes"
            );
        }
    }

    #[rstest]
    fn a_window_edge_anywhere_in_a_segment_is_seamless() {
        for len in 480..530 {
            let dims = image_dimensions(&jpeg(&segment(len))).unwrap();
            assert_eq!((dims.width.get(), dims.height.get()), (3, 2), "{len}");
        }
    }

    #[rstest]
    fn large_segments_are_skipped_unread() {
        let file = jpeg(&[segment(u16::MAX), segment(u16::MAX)].concat());
        let first = sniff_step(0, &file[..SNIFF_WINDOW]);
        assert_eq!(first, Ok(SniffStep::Seek(2 + 65_537)));
        let second = sniff_step(65_539, &file[65_539..][..SNIFF_WINDOW]);
        assert_eq!(second, Ok(SniffStep::Seek(2 + 2 * 65_537)));
    }

    #[rstest]
    #[case::empty(b"", SniffError::UnknownFormat)]
    #[case::webp_codec(b"RIFF\0\0\0\0WEBPnope", SniffError::InvalidHeader)]
    #[case::scan_before_frame(b"\xff\xd8\xff\xda", SniffError::InvalidHeader)]
    #[case::short_frame(b"\xff\xd8\xff\xc0\0\x06", SniffError::InvalidHeader)]
    #[case::zero_width(b"GIF89a\0\0\x02\0", SniffError::InvalidHeader)]
    fn malformed_headers_are_not_truncated(#[case] file: &[u8], #[case] error: SniffError) {
        assert_eq!(image_dimensions(file), Err(error));
    }
}
