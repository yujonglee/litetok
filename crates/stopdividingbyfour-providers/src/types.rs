//! Wire types for fields the estimator reads as arbitrary JSON. Keep provider-defined
//! objects open, while distinguishing them from strings, numbers and booleans.
use specta::Type;

#[derive(Type)]
#[specta(rename = "object")]
pub(crate) struct OpaqueObject;

// Only absent or null values are countable for content stored by the provider.
pub(crate) type Stored = ();
pub(crate) type Settings = Option<OpaqueObject>;
pub(crate) type Parallel = Option<bool>;
pub(crate) type Effort = Option<String>;
pub(crate) type Content = crate::request::Content<OpaqueObject>;
pub(crate) type OptionalContent = Option<Content>;
pub(crate) type Choice = Option<ToolChoice>;

#[derive(Type)]
#[specta(untagged)]
#[expect(dead_code, reason = "only used to generate declarations")]
pub(crate) enum ToolChoice {
    Name(String),
    Object(OpaqueObject),
}
