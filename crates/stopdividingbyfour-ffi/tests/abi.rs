use core::ffi::CStr;
use core::ptr;

#[cfg(any(feature = "estimate", feature = "exact"))]
use rstest::fixture;
use rstest::rstest;
use stopdividingbyfour_ffi::*;
#[cfg(feature = "estimate")]
use stopdividingbyfour_runtime::request_models;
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
#[case(StopDividingByFourStatus::InvalidUtf8 as i32, c"input is not valid UTF-8")]
#[case(StopDividingByFourStatus::InvalidVideo as i32, c"missing or invalid video metadata or unsupported sampling options")]
#[case(1, c"unknown status")]
#[case(-999, c"unknown status")]
fn status_message_accepts_integer_codes(#[case] status: i32, #[case] expected: &CStr) {
    let message = unsafe { CStr::from_ptr(stopdividingbyfour_status_message(status)) };
    assert_eq!(message, expected);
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

    assert!(!stopdividingbyfour_tokenizer_supports_exact(count));
}

#[rstest]
fn lookup_errors_preserve_output() {
    use StopDividingByFourStatus::*;

    type Find = unsafe extern "C" fn(*const u8, usize, *mut usize) -> StopDividingByFourStatus;
    let lookups: &[(Find, StopDividingByFourStatus)] = &[
        (stopdividingbyfour_tokenizer_find, UnknownTokenizer),
        #[cfg(feature = "estimate")]
        (stopdividingbyfour_request_model_find, UnknownModel),
        (stopdividingbyfour_image_spec_find, UnknownImageSpec),
        (stopdividingbyfour_audio_spec_find, UnknownAudioSpec),
        (stopdividingbyfour_video_spec_find, UnknownVideoSpec),
        (
            stopdividingbyfour_image_spec_find_for_model,
            UnsupportedModality,
        ),
        (
            stopdividingbyfour_audio_spec_find_for_model,
            UnsupportedModality,
        ),
        (
            stopdividingbyfour_video_spec_find_for_model,
            UnsupportedModality,
        ),
    ];
    for &(find, missing) in lookups {
        let mut index = usize::MAX;
        let invalid = b"\xff".as_ptr();
        let unknown = b"not_a_registry_entry";
        unsafe {
            assert_eq!(find(invalid, 1, ptr::null_mut()), NullPointer);
            assert_eq!(find(ptr::null(), 1, &mut index), NullPointer);
            assert_eq!(find(ptr::null(), 0, &mut index), missing);
            assert_eq!(find(unknown.as_ptr(), unknown.len(), &mut index), missing);
            assert_eq!(find(invalid, 1, &mut index), InvalidUtf8);
        }
        assert_eq!(index, usize::MAX);
    }
}

#[rstest]
fn name_errors_preserve_outputs() {
    use StopDividingByFourStatus::*;

    type Name = unsafe extern "C" fn(usize, *mut *const u8, *mut usize) -> StopDividingByFourStatus;
    let writers: &[(Name, StopDividingByFourStatus)] = &[
        (stopdividingbyfour_tokenizer_name, UnknownTokenizer),
        (stopdividingbyfour_tokenizer_family, UnknownTokenizer),
        #[cfg(feature = "estimate")]
        (stopdividingbyfour_request_model_name, UnknownModel),
        (stopdividingbyfour_image_spec_name, UnknownImageSpec),
        (stopdividingbyfour_audio_spec_name, UnknownAudioSpec),
        (stopdividingbyfour_video_spec_name, UnknownVideoSpec),
    ];
    for &(write, missing) in writers {
        let mut name = ptr::null();
        let mut len = usize::MAX;
        unsafe {
            assert_eq!(write(usize::MAX, ptr::null_mut(), &mut len), NullPointer);
            assert_eq!(write(usize::MAX, &mut name, ptr::null_mut()), NullPointer);
            assert_eq!(write(usize::MAX, &mut name, &mut len), missing);
        }
        assert!(name.is_null());
        assert_eq!(len, usize::MAX);
    }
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
fn request_model_names_round_trip() {
    let count = stopdividingbyfour_request_model_count();
    assert_eq!(count, request_models().len());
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
}

#[cfg(all(feature = "estimate", feature = "all-tokenizers"))]
#[rstest]
#[case("gpt-6-astra", StopDividingByFourTextFallback::None)]
#[case("Qwen/Qwen3-8B", StopDividingByFourTextFallback::None)]
#[case("gemini-2.5-pro", StopDividingByFourTextFallback::NoEstimator)]
#[case("gemini-3.8-flash", StopDividingByFourTextFallback::NoEstimator)]
#[case("unlisted-model", StopDividingByFourTextFallback::UnknownModel)]
fn best_effort_text(#[case] model: &str, #[case] fallback: StopDividingByFourTextFallback) {
    let text = "Hello, 세계!";
    let expected = stopdividingbyfour_runtime::estimate_text(model, text).unwrap();
    let mut out = core::mem::MaybeUninit::uninit();
    let status = unsafe {
        stopdividingbyfour_estimate_text(
            model.as_ptr(),
            model.len(),
            text.as_ptr(),
            text.len(),
            out.as_mut_ptr(),
        )
    };
    assert_eq!(status, StopDividingByFourStatus::Ok);
    let result = unsafe { out.assume_init() };
    let id = unsafe { core::slice::from_raw_parts(result.estimator, result.estimator_len) };
    assert_eq!(result.count, expected.count);
    assert_eq!(id, expected.estimator.as_bytes());
    assert_eq!(result.fallback, fallback);
}

#[cfg(all(feature = "estimate", feature = "all-tokenizers"))]
#[test]
fn shared_request_cases() {
    use serde_json::{json, value::RawValue, Value};

    #[derive(serde::Deserialize)]
    struct Case {
        api: String,
        name: String,
        body: Box<RawValue>,
        estimate: Option<Value>,
    }

    let cases: Vec<Case> = serde_json::from_str(include_str!(
        "../../stopdividingbyfour-providers/tests/requests.json"
    ))
    .unwrap();
    assert!(!cases.is_empty());
    for case in cases {
        let estimate = match case.api.as_str() {
            "messages" => stopdividingbyfour_estimate_messages,
            "chat_completions" => stopdividingbyfour_estimate_chat_completions,
            "responses" => stopdividingbyfour_estimate_responses,
            api => panic!("unknown API {api}"),
        };
        let body = case.body.get();
        let mut result = StopDividingByFourRequestEstimate::default();
        let status = unsafe { estimate(body.as_ptr(), body.len(), &mut result) };
        let Some(expected) = case.estimate else {
            assert_ne!(status, StopDividingByFourStatus::Ok, "{}", case.name);
            assert_eq!(result, StopDividingByFourRequestEstimate::default());
            continue;
        };
        assert_eq!(status, StopDividingByFourStatus::Ok, "{}", case.name);
        assert_eq!(
            result.total,
            result.text + result.image + result.audio + result.overhead
        );
        assert_eq!(
            json!({
                "text": result.text,
                "image": result.image,
                "audio": result.audio,
                "overhead": result.overhead,
                "calibrated": result.calibrated,
            }),
            expected,
            "{}",
            case.name
        );
    }
}

#[cfg(feature = "estimate")]
#[test]
fn invalid_messages_leave_output_untouched() {
    use StopDividingByFourStatus as Status;
    let mut out = StopDividingByFourRequestEstimate {
        total: 42,
        ..Default::default()
    };
    unsafe {
        assert_eq!(
            stopdividingbyfour_estimate_messages(ptr::null(), 1, &mut out),
            Status::NullPointer
        );
        assert_eq!(
            stopdividingbyfour_estimate_messages(ptr::null(), 0, ptr::null_mut()),
            Status::NullPointer
        );
        assert_eq!(
            stopdividingbyfour_estimate_messages(ptr::null(), 0, &mut out),
            Status::InvalidRequest
        );
        assert_eq!(
            stopdividingbyfour_estimate_messages([0xff].as_ptr(), 1, &mut out),
            Status::InvalidUtf8
        );
    }
    assert_eq!(out.total, 42);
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

#[test]
fn video_ffi_counts_static_and_preserves_output_on_error() {
    let id = b"gemini-3.5-flash";
    let mut index = usize::MAX;
    let mut tokens = 0;
    unsafe {
        assert_eq!(
            stopdividingbyfour_video_spec_find_for_model(id.as_ptr(), id.len(), &mut index),
            StopDividingByFourStatus::Ok
        );
        assert!(index < stopdividingbyfour_video_spec_count());
        let mut name = std::ptr::null();
        let mut len = 0;
        assert_eq!(
            stopdividingbyfour_video_spec_name(index, &mut name, &mut len),
            StopDividingByFourStatus::Ok
        );
        assert_eq!(std::slice::from_raw_parts(name, len), b"gemini-video-3-4");
        let mut roundtrip = usize::MAX;
        assert_eq!(
            stopdividingbyfour_video_spec_find(name, len, &mut roundtrip),
            StopDividingByFourStatus::Ok
        );
        assert_eq!(roundtrip, index);
        assert_eq!(
            stopdividingbyfour_video_count(index, 2000, 3, 0.5, false, &mut tokens),
            StopDividingByFourStatus::Ok
        );
        assert_eq!(tokens, 285);
        for (resolution, fps) in [(4, 1.0), (0, -1.0)] {
            assert_eq!(
                stopdividingbyfour_video_count(index, 2000, resolution, fps, true, &mut tokens),
                StopDividingByFourStatus::InvalidVideo
            );
            assert_eq!(tokens, 285);
        }
    }
}

#[test]
fn video_ffi_uses_model_default_for_zero_fps() {
    let id = b"marengo3.5";
    let resolution = StopDividingByFourVideoResolution::Default as u8;
    let mut spec = usize::MAX;
    let mut tokens = 0;
    unsafe {
        assert_eq!(
            stopdividingbyfour_video_spec_find_for_model(id.as_ptr(), id.len(), &mut spec),
            StopDividingByFourStatus::Ok
        );
        assert_eq!(
            stopdividingbyfour_video_count(spec, 60_000, resolution, 0.0, true, &mut tokens),
            StopDividingByFourStatus::Ok
        );
        assert_eq!(tokens, 200_000);
        assert_eq!(
            stopdividingbyfour_video_count(spec, 60_000, resolution, 1.0, true, &mut tokens),
            StopDividingByFourStatus::InvalidVideo
        );
        assert_eq!(tokens, 200_000);
    }
}

#[test]
fn video_metadata_ffi_uses_provider_sampling_and_preserves_output_on_error() {
    let mut spec = usize::MAX;
    let mut tokens = 0;
    let id = b"qwen3-vl-plus";
    unsafe {
        assert_eq!(
            stopdividingbyfour_video_spec_find_for_model(id.as_ptr(), id.len(), &mut spec),
            StopDividingByFourStatus::Ok
        );
        for (source_frames, status) in [
            (318, StopDividingByFourStatus::Ok),
            (0, StopDividingByFourStatus::InvalidVideo),
        ] {
            assert_eq!(
                stopdividingbyfour_video_count_with_metadata(
                    spec,
                    10600,
                    0,
                    0.0,
                    false,
                    1280,
                    720,
                    source_frames,
                    0,
                    &mut tokens,
                ),
                status
            );
            assert_eq!(tokens, 6536);
        }
    }
}
