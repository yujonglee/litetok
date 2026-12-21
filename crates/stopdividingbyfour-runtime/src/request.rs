use stopdividingbyfour_core::SingleUserEstimator;

use crate::model;

/// Every single-user-message estimator compiled in, sorted by provider model ID.
#[inline]
pub fn request_estimators() -> &'static [SingleUserEstimator<'static>] {
    &model::REQUESTS
}

/// Looks up a single-user-message estimator by its exact provider model ID.
#[inline]
pub fn request_estimator(model: &str) -> Option<&'static SingleUserEstimator<'static>> {
    let requests = request_estimators();
    requests
        .binary_search_by(|r| r.id.as_str().cmp(model))
        .ok()
        .map(|i| &requests[i])
}
