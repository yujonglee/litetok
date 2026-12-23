use rstest::{fixture, rstest};
use stopdividingbyfour_core::{EstimateError, SingleUserEstimator, Spec, FEATURE_COUNT};
use stopdividingbyfour_registry::{EstimatorId, ModelId, TokenizerFamily};

#[fixture]
fn sample_weights() -> [f32; FEATURE_COUNT] {
    let mut weights = [0.0f32; FEATURE_COUNT];
    weights[0] = 1.0;
    weights[1] = 0.25;
    weights
}

#[fixture]
fn sample_spec(sample_weights: [f32; FEATURE_COUNT]) -> Spec<'static> {
    Spec {
        id: EstimatorId::new("test").unwrap(),
        weights: stopdividingbyfour_core::LinearV1Weights::new(sample_weights)
            .expect("finite coefficients"),
    }
}

#[fixture]
fn sample_request(sample_weights: [f32; FEATURE_COUNT]) -> SingleUserEstimator<'static> {
    SingleUserEstimator {
        id: ModelId::new("test-model").unwrap(),
        family: TokenizerFamily::Bpe,
        source_sha256: "test",
        trained: stopdividingbyfour_registry::TrainedFrame(
            stopdividingbyfour_registry::Framing::NONE,
        ),
        weights: stopdividingbyfour_core::LinearV1Weights::new(sample_weights)
            .expect("finite coefficients"),
    }
}

#[rstest]
fn spec_equality_uses_the_estimator_id_and_weight_bits(sample_spec: Spec<'static>) {
    let mut copy = sample_spec;
    assert!(copy == sample_spec);
    copy.id = EstimatorId::new("other").unwrap();
    assert!(copy != sample_spec);

    let mut weights = *sample_spec.weights;
    weights[2] = -0.0;
    copy = sample_spec;
    copy.weights = stopdividingbyfour_core::LinearV1Weights::new(weights).unwrap();
    assert!(copy != sample_spec);
}

#[rstest]
fn fallible_spec_and_prefix_apis_match(sample_spec: Spec<'static>) {
    assert_eq!(sample_spec.try_estimate_bytes(b""), Ok(0));
    assert_eq!(
        sample_spec.try_estimate_bytes(b"hello world"),
        Ok(sample_spec.estimate_bytes(b"hello world"))
    );
    assert_eq!(
        sample_spec.try_raw(b"hello world"),
        Ok(sample_spec.raw(b"hello world"))
    );

    let mut prefix = sample_spec.prefix();
    assert_eq!(prefix.try_append("hello "), Ok(()));
    assert_eq!(prefix.try_append_bytes(b"world"), Ok(()));
    assert_eq!(
        prefix.estimate(),
        sample_spec.estimate_bytes(b"hello world")
    );
}

#[rstest]
fn single_user_estimator_reports_empty_and_matches(sample_request: SingleUserEstimator<'static>) {
    assert_eq!(
        sample_request.try_estimate(""),
        Err(EstimateError::EmptyMessage)
    );
    assert_eq!(
        sample_request.try_estimate("hello"),
        Ok(sample_request.estimate("hello").unwrap())
    );
}

#[rstest]
#[case::too_long(
    EstimateError::TextTooLong,
    "text is longer than the estimator accepts"
)]
#[case::empty(EstimateError::EmptyMessage, "expected a nonempty user message")]
fn estimate_error_display(#[case] err: EstimateError, #[case] expected: &str) {
    assert_eq!(err.to_string(), expected);
}
