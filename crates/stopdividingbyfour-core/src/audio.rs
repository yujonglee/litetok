//! Read durations from complete inline clips without decoding sample data.

/// Audio formats accepted in an OpenAI Chat Completions input.
#[derive(Clone, Copy, Debug, strum::EnumString)]
#[strum(serialize_all = "lowercase")]
pub enum AudioFormat {
    /// RIFF/WAVE with integer PCM or IEEE float samples.
    Wav,
    /// MPEG Layer III.
    Mp3,
}

impl AudioFormat {
    /// Duration rounded up once per clip. Empty, invalid or unsupported streams have no duration.
    pub fn duration_ms(self, bytes: &[u8]) -> Option<u64> {
        let (samples, rate) = match self {
            Self::Wav => wav(bytes)?,
            Self::Mp3 => mp3(bytes)?,
        };
        (samples > 0).then(|| (samples * 1000).div_ceil(u64::from(rate)))
    }
}

fn wav(bytes: &[u8]) -> Option<(u64, u32)> {
    let riff = bytes.strip_prefix(b"RIFF")?;
    let (size, body) = riff.split_first_chunk::<4>()?;
    // Non-seekable writers such as ffmpeg use all ones for unknown lengths.
    let size = u32::from_le_bytes(*size);
    if size != u32::MAX && size as usize != body.len() {
        return None;
    }
    let mut chunks = body.strip_prefix(b"WAVE")?;
    let mut format = None;
    let mut data = None;
    while !chunks.is_empty() {
        let (id, rest) = chunks.split_first_chunk::<4>()?;
        let (size, rest) = rest.split_first_chunk::<4>()?;
        let size = match u32::from_le_bytes(*size) {
            u32::MAX if id == b"data" => rest.len(),
            size => size as usize,
        };
        let (chunk, rest) = rest.split_at_checked(size)?;
        // RIFF chunks are word-aligned. Some writers omit the final pad byte.
        chunks = if rest.is_empty() {
            rest
        } else {
            &rest[size % 2..]
        };
        match id {
            b"fmt " if format.is_none() => format = Some(chunk),
            b"data" if data.is_none() => data = Some(size),
            b"fmt " | b"data" => return None,
            _ => {}
        }
    }

    let format = format?;
    let fmt = format.first_chunk::<16>()?;
    let mut encoding = u16::from_le_bytes([fmt[0], fmt[1]]);
    let channels = u16::from_le_bytes([fmt[2], fmt[3]]);
    let rate = u32::from_le_bytes(fmt[4..8].try_into().ok()?);
    let byte_rate = u32::from_le_bytes(fmt[8..12].try_into().ok()?);
    let align = u16::from_le_bytes([fmt[12], fmt[13]]);
    let bits = u16::from_le_bytes([fmt[14], fmt[15]]);
    if encoding == 0xfffe {
        // WAVE_FORMAT_EXTENSIBLE embeds the encoding in a subtype GUID.
        let ext = format.get(16..40)?;
        if u16::from_le_bytes([ext[0], ext[1]]) != 22
            || u16::from_le_bytes([ext[2], ext[3]]) > bits
            || &ext[10..] != b"\0\0\0\0\x10\0\x80\0\0\xaa\0\x38\x9b\x71"
        {
            return None;
        }
        encoding = u16::from_le_bytes([ext[8], ext[9]]);
    }
    let size = data?;
    if !matches!((encoding, bits), (1, 8 | 16 | 24 | 32 | 64) | (3, 32 | 64))
        || channels == 0
        || rate == 0
        || channels.checked_mul(bits / 8)? != align
        || rate.checked_mul(u32::from(align))? != byte_rate
        || !size.is_multiple_of(usize::from(align))
    {
        return None;
    }
    Some(((size / usize::from(align)) as u64, rate))
}

fn mp3(mut bytes: &[u8]) -> Option<(u64, u32)> {
    if bytes.starts_with(b"ID3") {
        let (tag, rest) = bytes.split_first_chunk::<10>()?;
        // ID3v2 sizes use seven bits per byte and exclude the optional v2.4 footer.
        let mut size = 0usize;
        for &digit in &tag[6..] {
            if digit >= 128 {
                return None;
            }
            size = size * 128 + usize::from(digit);
        }
        let footer = if tag[3] == 4 && tag[5] & 0x10 != 0 {
            10
        } else {
            0
        };
        bytes = rest.get(size + footer..)?;
    }

    let mut rate = 0;
    let mut samples = 0u64;
    let mut trim = 0;
    while !bytes.is_empty() {
        let &[sync, version_layer, bitrate_rate, mode] = bytes.first_chunk::<4>()?;
        // Eleven sync bits and Layer III. MPEG-2 and 2.5 have half as many samples per frame.
        if sync != 0xff || version_layer & 0xe6 != 0xe2 {
            if mp3_trailer(bytes) {
                break;
            }
            return None;
        }
        let version = (version_layer >> 3) & 3;
        let divisor = match version {
            3 => 1,
            2 => 2,
            0 => 4,
            _ => return None,
        };
        let rate_index = usize::from((bitrate_rate >> 2) & 3);
        let frame_rate = [44100, 48000, 32000].get(rate_index)? / divisor;
        let bitrates = if version == 3 {
            [
                0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
            ]
        } else {
            [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160]
        };
        let kbps = *bitrates.get(usize::from(bitrate_rate >> 4))?;
        if kbps == 0 || (rate != 0 && frame_rate != rate) {
            return None;
        }
        let frame_samples = if version == 3 { 1152 } else { 576 };
        let padding = u32::from((bitrate_rate >> 1) & 1);
        let size = frame_samples * 125 * kbps / frame_rate + padding;
        let (frame, rest) = bytes.split_at_checked(size as usize)?;
        bytes = rest;
        let first = rate == 0;
        rate = frame_rate;
        if first {
            let side_info = match (version == 3, mode >> 6 == 3) {
                (true, false) => 32,
                (false, true) => 9,
                _ => 17,
            };
            let tag = frame.get(4 + side_info..)?;
            if tag.starts_with(b"Xing") || tag.starts_with(b"Info") {
                trim = encoder_padding(tag)?;
                continue;
            }
        }
        samples += u64::from(frame_samples);
    }
    Some((samples.checked_sub(trim)?, rate))
}

// APEv2 can precede an ID3v1 tag. Its size includes the footer but excludes
// the optional header. Require it to account for all bytes after the last frame.
fn mp3_trailer(mut bytes: &[u8]) -> bool {
    if let Some((rest, id3)) = bytes.split_last_chunk::<128>() {
        if id3.starts_with(b"TAG") {
            bytes = rest;
        }
    }
    let Some(footer) = bytes.last_chunk::<32>() else {
        return bytes.is_empty();
    };
    if !footer.starts_with(b"APETAGEX\xd0\x07\0\0") {
        return false;
    }
    let size = u32::from_le_bytes([footer[12], footer[13], footer[14], footer[15]]) as usize;
    if footer[23] & 0x80 != 0 {
        return bytes[..20] == footer[..20] && size >= 32 && bytes.len() - 32 == size;
    }
    size == bytes.len()
}

// A Xing/Info frame can include a LAME extension with two 12-bit sample counts
// for encoder delay and end padding. Count actual frames even for VBR streams.
fn encoder_padding(tag: &[u8]) -> Option<u64> {
    let flags = *tag.get(7)?;
    let mut offset = 8;
    for (flag, size) in [(1, 4), (2, 4), (4, 100), (8, 4)] {
        if flags & flag != 0 {
            offset += size;
        }
    }
    let extension = tag.get(offset..)?;
    if !matches!(extension.get(..4), Some(b"LAME" | b"Lavc" | b"Lavf")) {
        return Some(0);
    }
    let packed = extension.get(21..24)?;
    let value = u32::from_be_bytes([0, packed[0], packed[1], packed[2]]);
    Some(u64::from((value >> 12) + (value & 0xfff)))
}

#[cfg(test)]
mod tests {
    use super::AudioFormat::{Mp3, Wav};
    use rstest::rstest;

    #[test]
    fn wav_counts_complete_sample_frames_and_skips_padded_metadata() {
        // Two stereo 16-bit sample frames at 1.5 kHz, with an odd length JUNK chunk.
        let clip = b"RIFF\x36\0\0\0WAVEJUNK\x01\0\0\0a\0fmt \x10\0\0\0\
                     \x01\0\x02\0\xdc\x05\0\0\x70\x17\0\0\x04\0\x10\0data\x08\0\0\0abcdefgh";
        assert_eq!(Wav.duration_ms(clip), Some(2));
        assert_eq!(Mp3.duration_ms(clip), None);
        for n in 0..clip.len() {
            assert_eq!(Wav.duration_ms(&clip[..n]), None);
        }
        // Invalid encoding, channels, rate, byte rate, alignment, depth or data length.
        for offset in [30, 32, 34, 38, 42, 44, 50] {
            let mut broken = *clip;
            broken[offset] = 0;
            assert_eq!(Wav.duration_ms(&broken), None);
        }
    }

    #[test]
    fn wav_accepts_unknown_stream_sizes_only_for_riff_and_data() {
        let mut clip = *b"RIFF\xff\xff\xff\xffWAVEfmt \x10\0\0\0\
                          \x01\0\x01\0\xe8\x03\0\0\xd0\x07\0\0\x02\0\x10\0data\xff\xff\xff\xffabcd";
        assert_eq!(Wav.duration_ms(&clip), Some(2));
        assert_eq!(Wav.duration_ms(&clip[..44]), None); // No samples.
        assert_eq!(Wav.duration_ms(&clip[..47]), None); // Partial sample.
        for (offset, size) in [(4, 40u32), (40, 4)] {
            let mut known = clip;
            known[offset..offset + 4].copy_from_slice(&size.to_le_bytes());
            assert_eq!(Wav.duration_ms(&known), Some(2));
            for size in [0, u32::MAX - 1] {
                let mut broken = clip;
                broken[offset..offset + 4].copy_from_slice(&size.to_le_bytes());
                assert_eq!(Wav.duration_ms(&broken), None);
            }
        }
        clip[16..20].fill(0xff);
        assert_eq!(Wav.duration_ms(&clip), None);
    }

    #[test]
    fn wav_counts_64_bit_integer_sample_frames() {
        let clip = b"RIFF\x2c\0\0\0WAVEfmt \x10\0\0\0\
                     \x01\0\x01\0\xe8\x03\0\0\x40\x1f\0\0\x08\0\x40\0data\x08\0\0\0abcdefgh";
        assert_eq!(Wav.duration_ms(clip), Some(1));
    }

    #[test]
    fn extensible_wav_requires_a_recognized_subtype() {
        let mut clip = *b"RIFF\x40\0\0\0WAVEfmt \x28\0\0\0\
                          \xfe\xff\x01\0\x40\x1f\0\0\0\x7d\0\0\x04\0\x20\0\
                          \x16\0\x20\0\x04\0\0\0\x03\0\0\0\0\0\x10\0\x80\0\0\xaa\0\x38\x9b\x71\
                          data\x04\0\0\0\0\0\0\0";
        assert_eq!(Wav.duration_ms(&clip), Some(1));
        clip[59] = 0;
        assert_eq!(Wav.duration_ms(&clip), None);
    }

    #[test]
    fn mp3_walks_variable_bitrate_frames_and_validates_boundaries() {
        // MPEG-1 Layer III at 48 kHz, 32 then 64 kbps.
        let mut clip = b"ID3\x04\0\0\0\0\0\x01A".to_vec();
        let mut first = [0; 96];
        first[..4].copy_from_slice(&[0xff, 0xfb, 0x14, 0xc0]);
        clip.extend(first);
        let mut second = [0; 192];
        second[..4].copy_from_slice(&[0xff, 0xfb, 0x54, 0xc0]);
        clip.extend(second);
        assert_eq!(Mp3.duration_ms(&clip), Some(48));
        assert_eq!(Wav.duration_ms(&clip), None);
        assert_eq!(Mp3.duration_ms(&clip[..clip.len() - 1]), None);
        for byte in [0x04, 0xf4, 0x1c, 0x10] {
            clip[13] = byte;
            assert_eq!(Mp3.duration_ms(&clip), None);
        }
    }

    #[test]
    fn mp3_skips_multibyte_id3v24_tag_and_footer() {
        let mut clip = b"ID3\x04\0\x10\0\0\x01\x01".to_vec();
        clip.extend([0; 129]);
        clip.extend(b"3DI\x04\0\x10\0\0\x01\x01");
        clip.extend([0xff, 0xfb, 0x14, 0xc0]);
        clip.extend([0; 92]);
        assert_eq!(Mp3.duration_ms(&clip), Some(24));
    }

    #[test]
    fn mp3_accepts_bounded_ape_metadata_before_id3v1() {
        let mut clip = vec![0; 96];
        clip[..4].copy_from_slice(&[0xff, 0xfb, 0x14, 0xc0]);
        let mut tag = [0; 32];
        tag[..12].copy_from_slice(b"APETAGEX\xd0\x07\0\0");
        tag[12] = 32;
        clip.extend(tag);
        assert_eq!(Mp3.duration_ms(&clip), Some(24));
        clip[96 + 23] = 0xa0;
        tag[23] = 0x80;
        clip.extend(tag);
        let mut id3 = [0; 128];
        id3[..3].copy_from_slice(b"TAG");
        clip.extend(id3);
        assert_eq!(Mp3.duration_ms(&clip), Some(24));
        clip[128 + 12] = 33;
        assert_eq!(Mp3.duration_ms(&clip), None);
    }

    // Each header gives a 192-byte frame. After the Info frame, trim 576 leading
    // and 96 trailing samples from two audio frames at 48, 24 or 12 kHz.
    #[rstest]
    #[case::mpeg1_stereo([0xff, 0xfb, 0x54, 0], 32, 34)]
    #[case::mpeg1_mono([0xff, 0xfb, 0x54, 0xc0], 17, 34)]
    #[case::mpeg2_stereo([0xff, 0xf3, 0x84, 0], 17, 20)]
    #[case::mpeg2_mono([0xff, 0xf3, 0x84, 0xc0], 9, 20)]
    #[case::mpeg25_mono([0xff, 0xe3, 0x44, 0xc0], 9, 40)]
    fn mp3_excludes_info_frame_and_encoder_padding(
        #[case] header: [u8; 4],
        #[case] side_info: usize,
        #[case] ms: u64,
        #[values(0, 0x0f)] flags: u8,
    ) {
        let mut clip = [0; 3 * 192];
        for frame in clip.chunks_mut(192) {
            frame[..4].copy_from_slice(&header);
        }
        let tag = 4 + side_info;
        clip[tag..tag + 4].copy_from_slice(b"Info");
        clip[tag + 7] = flags;
        let extension = tag + if flags == 0 { 8 } else { 120 };
        clip[extension + 21..extension + 24].copy_from_slice(&[0x24, 0, 96]);
        for encoder in [b"LAME", b"Lavc", b"Lavf"] {
            clip[extension..extension + 4].copy_from_slice(encoder);
            assert_eq!(Mp3.duration_ms(&clip), Some(ms));
        }
        assert_eq!(Mp3.duration_ms(&clip[..192]), None);
    }
}
