//! Zero-dependency, `no_std` image header sniffers (PNG, JPEG, WebP, GIF).

use core::fmt;

use crate::ImageInput;

/// Recognized image container format.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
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
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Detected image format.
    pub format: ImageFormat,
}

impl ImageDimensions {
    /// Converts to an [`ImageInput`] with [`crate::ImageDetail::Auto`].
    #[inline]
    pub const fn into_input(self) -> ImageInput {
        ImageInput::new(self.width, self.height)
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

impl fmt::Display for SniffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownFormat => f.write_str("unsupported or unrecognized image format"),
            Self::Truncated => f.write_str("image header is truncated"),
            Self::InvalidHeader => f.write_str("invalid image header"),
        }
    }
}

impl core::error::Error for SniffError {}

/// Reads `(width, height)` and format from PNG, JPEG, WebP, or GIF header bytes without decoding
/// pixel data.
pub fn image_dimensions(bytes: &[u8]) -> Result<ImageDimensions, SniffError> {
    if bytes.len() >= 8 && &bytes[..8] == b"\x89PNG\r\n\x1a\n" {
        return parse_png(bytes);
    }
    if bytes.len() >= 6 && (&bytes[..6] == b"GIF87a" || &bytes[..6] == b"GIF89a") {
        return parse_gif(bytes);
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return parse_webp(bytes);
    }
    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        return parse_jpeg(bytes);
    }
    Err(SniffError::UnknownFormat)
}

fn parse_png(bytes: &[u8]) -> Result<ImageDimensions, SniffError> {
    if bytes.len() < 24 {
        return Err(SniffError::Truncated);
    }
    if &bytes[12..16] != b"IHDR" {
        return Err(SniffError::InvalidHeader);
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if width == 0 || height == 0 {
        return Err(SniffError::InvalidHeader);
    }
    Ok(ImageDimensions {
        width,
        height,
        format: ImageFormat::Png,
    })
}

fn parse_gif(bytes: &[u8]) -> Result<ImageDimensions, SniffError> {
    if bytes.len() < 10 {
        return Err(SniffError::Truncated);
    }
    let width = u32::from(u16::from_le_bytes([bytes[6], bytes[7]]));
    let height = u32::from(u16::from_le_bytes([bytes[8], bytes[9]]));
    if width == 0 || height == 0 {
        return Err(SniffError::InvalidHeader);
    }
    Ok(ImageDimensions {
        width,
        height,
        format: ImageFormat::Gif,
    })
}

fn parse_webp(bytes: &[u8]) -> Result<ImageDimensions, SniffError> {
    if bytes.len() < 16 {
        return Err(SniffError::Truncated);
    }
    match &bytes[12..16] {
        b"VP8 " => {
            if bytes.len() < 30 {
                return Err(SniffError::Truncated);
            }
            if bytes[23] != 0x9D || bytes[24] != 0x01 || bytes[25] != 0x2A {
                return Err(SniffError::InvalidHeader);
            }
            let width = u32::from(u16::from_le_bytes([bytes[26], bytes[27]]) & 0x3FFF);
            let height = u32::from(u16::from_le_bytes([bytes[28], bytes[29]]) & 0x3FFF);
            if width == 0 || height == 0 {
                return Err(SniffError::InvalidHeader);
            }
            Ok(ImageDimensions {
                width,
                height,
                format: ImageFormat::Webp,
            })
        }
        b"VP8L" => {
            if bytes.len() < 25 {
                return Err(SniffError::Truncated);
            }
            if bytes[20] != 0x2F {
                return Err(SniffError::InvalidHeader);
            }
            let bits = u32::from_le_bytes([bytes[21], bytes[22], bytes[23], bytes[24]]);
            let width = (bits & 0x3FFF) + 1;
            let height = ((bits >> 14) & 0x3FFF) + 1;
            Ok(ImageDimensions {
                width,
                height,
                format: ImageFormat::Webp,
            })
        }
        b"VP8X" => {
            if bytes.len() < 30 {
                return Err(SniffError::Truncated);
            }
            let width = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], 0]) + 1;
            let height = u32::from_le_bytes([bytes[27], bytes[28], bytes[29], 0]) + 1;
            Ok(ImageDimensions {
                width,
                height,
                format: ImageFormat::Webp,
            })
        }
        _ => Err(SniffError::InvalidHeader),
    }
}

fn parse_jpeg(bytes: &[u8]) -> Result<ImageDimensions, SniffError> {
    let mut i = 2;
    while i < bytes.len() {
        // Skip fill bytes until 0xFF marker prefix.
        if bytes[i] != 0xFF {
            return Err(SniffError::InvalidHeader);
        }
        while i < bytes.len() && bytes[i] == 0xFF {
            i += 1;
        }
        if i >= bytes.len() {
            return Err(SniffError::Truncated);
        }
        let marker = bytes[i];
        i += 1;

        // Standalone markers without length.
        if marker == 0x01 || (0xD0..=0xD8).contains(&marker) {
            continue;
        }
        // EOI or Start of Scan without encountering SOF.
        if marker == 0xD9 || marker == 0xDA {
            return Err(SniffError::InvalidHeader);
        }

        if i + 2 > bytes.len() {
            return Err(SniffError::Truncated);
        }
        let seg_len = usize::from(u16::from_be_bytes([bytes[i], bytes[i + 1]]));
        if seg_len < 2 {
            return Err(SniffError::InvalidHeader);
        }

        let is_sof = matches!(
            marker,
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
        );
        if is_sof {
            if i + 7 > bytes.len() || seg_len < 7 {
                return Err(SniffError::Truncated);
            }
            let height = u32::from(u16::from_be_bytes([bytes[i + 3], bytes[i + 4]]));
            let width = u32::from(u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]));
            if width == 0 || height == 0 {
                return Err(SniffError::InvalidHeader);
            }
            return Ok(ImageDimensions {
                width,
                height,
                format: ImageFormat::Jpeg,
            });
        }

        i = i.checked_add(seg_len).ok_or(SniffError::InvalidHeader)?;
    }
    Err(SniffError::Truncated)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    fn sniffs_png() {
        let mut buf = [0u8; 24];
        buf[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
        buf[12..16].copy_from_slice(b"IHDR");
        buf[16..20].copy_from_slice(&1920u32.to_be_bytes());
        buf[20..24].copy_from_slice(&1080u32.to_be_bytes());
        assert_eq!(
            image_dimensions(&buf),
            Ok(ImageDimensions {
                width: 1920,
                height: 1080,
                format: ImageFormat::Png,
            })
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
            Ok(ImageDimensions {
                width: 640,
                height: 480,
                format: ImageFormat::Gif,
            })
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
            Ok(ImageDimensions {
                width: 800,
                height: 600,
                format: ImageFormat::Webp,
            })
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
            Ok(ImageDimensions {
                width: 512,
                height: 256,
                format: ImageFormat::Webp,
            })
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
            Ok(ImageDimensions {
                width: 1024,
                height: 768,
                format: ImageFormat::Webp,
            })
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
            Ok(ImageDimensions {
                width: 1280,
                height: 720,
                format: ImageFormat::Jpeg,
            })
        );
    }

    #[rstest]
    fn rejects_unknown_and_truncated() {
        assert_eq!(
            image_dimensions(b"hello world"),
            Err(SniffError::UnknownFormat)
        );
        assert_eq!(
            image_dimensions(b"\x89PNG\r\n\x1a\nshort"),
            Err(SniffError::Truncated)
        );
        assert_eq!(image_dimensions(&[0xFF, 0xD8]), Err(SniffError::Truncated));
    }
}
