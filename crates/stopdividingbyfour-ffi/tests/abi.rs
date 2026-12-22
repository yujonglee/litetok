use core::ffi::CStr;
use core::ptr;

#[cfg(any(feature = "estimate", feature = "exact"))]
use rstest::fixture;
use rstest::rstest;
use stopdividingbyfour_ffi::*;
#[cfg(feature = "estimate")]
use stopdividingbyfour_runtime::request_estimators;
use stopdividingbyfour_runtime::TextTokenizer;

#[cfg(any(feature = "estimate", feature = "exact"))]
#[fixture]
fn o200k_index() -> usize {
    let mut idx = 0;
    let name = b"o200k_base";
    assert_eq!(
        unsafe { stopdividingbyfour_tokenizer_find(name.as_ptr(), name.len(), &mut idx) },
        StopDividingByFourStatus::Ok
    );
    idx
}

#[rstest]
fn status_messages_are_nonempty(
    #[values(
        StopDividingByFourStatus::Ok,
        StopDividingByFourStatus::NullPointer,
        StopDividingByFourStatus::UnknownTokenizer,
        StopDividingByFourStatus::UnknownModel,
        StopDividingByFourStatus::TextTooLong,
        StopDividingByFourStatus::EmptyMessage,
        StopDividingByFourStatus::InvalidUtf8,
        StopDividingByFourStatus::ExactUnavailable,
        StopDividingByFourStatus::BufferTooSmall,
        StopDividingByFourStatus::UnknownImageSpec,
        StopDividingByFourStatus::UnknownAudioSpec,
        StopDividingByFourStatus::UnsupportedModality,
        StopDividingByFourStatus::InvalidDimensions,
        StopDividingByFourStatus::InvalidImage,
        StopDividingByFourStatus::InvalidDetail,
        StopDividingByFourStatus::TruncatedImage
    )]
    status: StopDividingByFourStatus,
) {
    let msg = unsafe { CStr::from_ptr(stopdividingbyfour_status_message(status)) }
        .to_str()
        .unwrap();
    assert!(!msg.is_empty());
}

#[rstest]
fn tokenizer_discovery_and_lookup() {
    let count = stopdividingbyfour_tokenizer_count();
    assert_eq!(count, TextTokenizer::all().len());
    assert!(count > 0);

    for index in 0..count {
        let mut name_ptr = ptr::null();
        let mut name_len = 0;
        assert_eq!(
            unsafe { stopdividingbyfour_tokenizer_name(index, &mut name_ptr, &mut name_len) },
            StopDividingByFourStatus::Ok
        );
        let name = unsafe { core::slice::from_raw_parts(name_ptr, name_len) };

        let mut found = usize::MAX;
        assert_eq!(
            unsafe { stopdividingbyfour_tokenizer_find(name.as_ptr(), name.len(), &mut found) },
            StopDividingByFourStatus::Ok
        );
        assert_eq!(found, index);

        let mut fam_ptr = ptr::null();
        let mut fam_len = 0;
        assert_eq!(
            unsafe { stopdividingbyfour_tokenizer_family(index, &mut fam_ptr, &mut fam_len) },
            StopDividingByFourStatus::Ok
        );
        assert!(fam_len > 0);
    }

    let mut found = 0;
    let bad = b"not_a_tokenizer";
    assert_eq!(
        unsafe { stopdividingbyfour_tokenizer_find(bad.as_ptr(), bad.len(), &mut found) },
        StopDividingByFourStatus::UnknownTokenizer
    );
    assert_eq!(
        unsafe { stopdividingbyfour_tokenizer_find(ptr::null(), 0, &mut found) },
        StopDividingByFourStatus::UnknownTokenizer
    );
    assert_eq!(
        unsafe { stopdividingbyfour_tokenizer_find(bad.as_ptr(), bad.len(), ptr::null_mut()) },
        StopDividingByFourStatus::NullPointer
    );
    assert!(!stopdividingbyfour_tokenizer_supports_exact(count));
}

#[cfg(feature = "estimate")]
#[rstest]
fn estimate_and_prefix_match_runtime(o200k_index: usize) {
    let idx = o200k_index;
    let tok = TextTokenizer::from_name("o200k_base").unwrap();

    let text = b"Hello, world! 12345 \xe4\xbd\xa0\xe5\xa5\xbd";
    let mut est = 0;
    assert_eq!(
        unsafe { stopdividingbyfour_count_estimate(idx, text.as_ptr(), text.len(), &mut est) },
        StopDividingByFourStatus::Ok
    );
    assert_eq!(est, tok.count_estimate_bytes(text));

    // Null pointer with zero length is valid and returns 0.
    assert_eq!(
        unsafe { stopdividingbyfour_count_estimate(idx, ptr::null(), 0, &mut est) },
        StopDividingByFourStatus::Ok
    );
    assert_eq!(est, 0);

    // Null pointer with nonzero length fails cleanly.
    assert_eq!(
        unsafe { stopdividingbyfour_count_estimate(idx, ptr::null(), 5, &mut est) },
        StopDividingByFourStatus::NullPointer
    );

    // Prefix checkpoint works even on an unaligned byte buffer.
    let size = stopdividingbyfour_prefix_size();
    assert!(size > 0);
    assert!(stopdividingbyfour_prefix_align() > 0);

    let mut raw = vec![0u8; size + 1];
    let buf = &mut raw[1..];
    assert_eq!(
        unsafe { stopdividingbyfour_prefix_init(idx, buf.as_mut_ptr(), size - 1) },
        StopDividingByFourStatus::BufferTooSmall
    );
    assert_eq!(
        unsafe { stopdividingbyfour_prefix_init(idx, buf.as_mut_ptr(), size) },
        StopDividingByFourStatus::Ok
    );

    let part1 = b"Hello, ";
    let part2 = b"world! 12345 \xe4\xbd\xa0\xe5\xa5\xbd";
    assert_eq!(
        unsafe {
            stopdividingbyfour_prefix_append(buf.as_mut_ptr(), size, part1.as_ptr(), part1.len())
        },
        StopDividingByFourStatus::Ok
    );

    // Fork by copying bytes.
    let mut forked = buf.to_vec();
    assert_eq!(
        unsafe {
            stopdividingbyfour_prefix_append(buf.as_mut_ptr(), size, part2.as_ptr(), part2.len())
        },
        StopDividingByFourStatus::Ok
    );

    let mut full_est = 0;
    let mut full_len = 0;
    assert_eq!(
        unsafe { stopdividingbyfour_prefix_estimate(buf.as_ptr(), size, &mut full_est) },
        StopDividingByFourStatus::Ok
    );
    assert_eq!(
        unsafe { stopdividingbyfour_prefix_byte_len(buf.as_ptr(), size, &mut full_len) },
        StopDividingByFourStatus::Ok
    );
    assert_eq!(full_est, tok.count_estimate_bytes(text));
    assert_eq!(full_len, text.len());

    // Forked copy is unaffected.
    let mut fork_est = 0;
    assert_eq!(
        unsafe { stopdividingbyfour_prefix_estimate(forked.as_ptr(), size, &mut fork_est) },
        StopDividingByFourStatus::Ok
    );
    assert_eq!(fork_est, tok.count_estimate_bytes(part1));
    assert_eq!(
        unsafe { stopdividingbyfour_prefix_append(forked.as_mut_ptr(), size, ptr::null(), 0) },
        StopDividingByFourStatus::Ok
    );

    // Aligned buffer exercises the zero-copy fast path.
    let mut aligned = vec![0usize; size.div_ceil(core::mem::size_of::<usize>())];
    let aligned_ptr = aligned.as_mut_ptr().cast::<u8>();
    assert_eq!(
        unsafe { stopdividingbyfour_prefix_init(idx, aligned_ptr, size) },
        StopDividingByFourStatus::Ok
    );
    assert_eq!(
        unsafe { stopdividingbyfour_prefix_append(aligned_ptr, size, part1.as_ptr(), part1.len()) },
        StopDividingByFourStatus::Ok
    );
    assert_eq!(
        unsafe { stopdividingbyfour_prefix_append(aligned_ptr, size, part2.as_ptr(), part2.len()) },
        StopDividingByFourStatus::Ok
    );
    let mut aligned_est = 0;
    let mut aligned_len = 0;
    assert_eq!(
        unsafe { stopdividingbyfour_prefix_estimate(aligned_ptr, size, &mut aligned_est) },
        StopDividingByFourStatus::Ok
    );
    assert_eq!(
        unsafe { stopdividingbyfour_prefix_byte_len(aligned_ptr, size, &mut aligned_len) },
        StopDividingByFourStatus::Ok
    );
    assert_eq!(aligned_est, tok.count_estimate_bytes(text));
    assert_eq!(aligned_len, text.len());
}

#[cfg(feature = "estimate")]
#[rstest]
fn request_models_and_single_user() {
    let count = stopdividingbyfour_request_model_count();
    assert_eq!(count, request_estimators().len());
    if count == 0 {
        return;
    }

    let mut name_ptr = ptr::null();
    let mut name_len = 0;
    assert_eq!(
        unsafe { stopdividingbyfour_request_model_name(0, &mut name_ptr, &mut name_len) },
        StopDividingByFourStatus::Ok
    );
    let name = unsafe { core::slice::from_raw_parts(name_ptr, name_len) };

    let mut found = usize::MAX;
    assert_eq!(
        unsafe { stopdividingbyfour_request_model_find(name.as_ptr(), name.len(), &mut found) },
        StopDividingByFourStatus::Ok
    );
    assert_eq!(found, 0);

    let text = b"Explain FFI in one sentence.";
    let mut by_idx = 0;
    let mut by_name = 0;
    assert_eq!(
        unsafe {
            stopdividingbyfour_estimate_single_user(0, text.as_ptr(), text.len(), &mut by_idx)
        },
        StopDividingByFourStatus::Ok
    );
    assert_eq!(
        unsafe {
            stopdividingbyfour_estimate_single_user_by_name(
                name.as_ptr(),
                name.len(),
                text.as_ptr(),
                text.len(),
                &mut by_name,
            )
        },
        StopDividingByFourStatus::Ok
    );
    assert_eq!(by_idx, by_name);
    assert!(by_idx > 0);

    // Empty message returns EmptyMessage.
    assert_eq!(
        unsafe { stopdividingbyfour_estimate_single_user(0, ptr::null(), 0, &mut by_idx) },
        StopDividingByFourStatus::EmptyMessage
    );
}

#[cfg(feature = "exact")]
#[rstest]
fn exact_count_and_encode(o200k_index: usize) {
    let idx = o200k_index;
    assert!(stopdividingbyfour_tokenizer_supports_exact(idx));

    let text = b"Hello, world!";
    let mut count = 0;
    assert_eq!(
        unsafe { stopdividingbyfour_count_exact(idx, text.as_ptr(), text.len(), &mut count) },
        StopDividingByFourStatus::Ok
    );
    assert_eq!(count, 4);

    // Measure first with null buffer and zero cap.
    let mut len = 0;
    assert_eq!(
        unsafe {
            stopdividingbyfour_encode(idx, text.as_ptr(), text.len(), ptr::null_mut(), 0, &mut len)
        },
        StopDividingByFourStatus::BufferTooSmall
    );
    assert_eq!(len, 4);

    let mut ids = vec![0u32; len];
    assert_eq!(
        unsafe {
            stopdividingbyfour_encode(
                idx,
                text.as_ptr(),
                text.len(),
                ids.as_mut_ptr(),
                ids.len(),
                &mut len,
            )
        },
        StopDividingByFourStatus::Ok
    );
    assert_eq!(ids, [13225, 11, 2375, 0]);

    // Invalid UTF-8 fails cleanly.
    let bad_utf8 = [0xff, 0xfe];
    assert_eq!(
        unsafe {
            stopdividingbyfour_count_exact(idx, bad_utf8.as_ptr(), bad_utf8.len(), &mut count)
        },
        StopDividingByFourStatus::InvalidUtf8
    );
}

#[rstest]
fn image_audio_and_sniff_ffi() {
    assert!(stopdividingbyfour_image_spec_count() > 0);
    assert!(stopdividingbyfour_audio_spec_count() > 0);

    let model = b"gpt-4o";
    let mut img_idx = 0;
    assert_eq!(
        unsafe {
            stopdividingbyfour_image_spec_find_for_model(model.as_ptr(), model.len(), &mut img_idx)
        },
        StopDividingByFourStatus::Ok
    );

    let mut tokens = 0;
    assert_eq!(
        unsafe {
            stopdividingbyfour_image_count(
                img_idx,
                1024,
                1024,
                StopDividingByFourImageDetail::High as u8,
                &mut tokens,
            )
        },
        StopDividingByFourStatus::Ok
    );
    assert_eq!(tokens, 765);

    assert_eq!(
        unsafe {
            stopdividingbyfour_image_count(
                img_idx,
                0,
                1024,
                StopDividingByFourImageDetail::High as u8,
                &mut tokens,
            )
        },
        StopDividingByFourStatus::InvalidDimensions
    );

    assert_eq!(
        unsafe { stopdividingbyfour_image_count(img_idx, 1024, 1024, 99, &mut tokens) },
        StopDividingByFourStatus::InvalidDetail
    );

    let audio_model = b"gemini-2.5-flash";
    let mut audio_idx = 0;
    assert_eq!(
        unsafe {
            stopdividingbyfour_audio_spec_find_for_model(
                audio_model.as_ptr(),
                audio_model.len(),
                &mut audio_idx,
            )
        },
        StopDividingByFourStatus::Ok
    );
    assert_eq!(
        unsafe { stopdividingbyfour_audio_count(audio_idx, 1000, &mut tokens) },
        StopDividingByFourStatus::Ok
    );
    assert_eq!(tokens, 32);

    #[cfg(feature = "sniff")]
    {
        let mut png = Vec::new();
        png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&640u32.to_be_bytes());
        png.extend_from_slice(&480u32.to_be_bytes());
        let (mut w, mut h) = (0, 0);
        assert_eq!(
            unsafe { stopdividingbyfour_image_dimensions(png.as_ptr(), png.len(), &mut w, &mut h) },
            StopDividingByFourStatus::Ok
        );
        assert_eq!((w, h), (640, 480));
    }
}

#[cfg(feature = "sniff")]
#[rstest]
#[case::complete(b"GIF89a\x03\0\x02\0", StopDividingByFourStatus::Ok)]
#[case::truncated(b"GIF89a\x03\0", StopDividingByFourStatus::TruncatedImage)]
#[case::unknown(b"nope", StopDividingByFourStatus::InvalidImage)]
#[case::zero_width(b"GIF89a\0\0\x02\0", StopDividingByFourStatus::InvalidImage)]
fn image_header_status(#[case] file: &[u8], #[case] expected: StopDividingByFourStatus) {
    let (mut width, mut height) = (0, 0);
    let status = unsafe {
        stopdividingbyfour_image_dimensions(file.as_ptr(), file.len(), &mut width, &mut height)
    };
    assert_eq!(status, expected);
}
