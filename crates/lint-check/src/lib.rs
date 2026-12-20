#![doc = "Verification crate proving workspace Clippy guardrails fire when violated."]

/// Proves `clippy::unwrap_used` is active at workspace level.
#[must_use]
#[expect(clippy::unwrap_used, reason = "verify workspace lint fires")]
pub fn check_unwrap_used(v: Option<i32>) -> i32 {
    v.unwrap()
}

/// Proves `clippy::expect_used` is active at workspace level.
#[must_use]
#[expect(clippy::expect_used, reason = "verify workspace lint fires")]
pub fn check_expect_used(v: Option<i32>) -> i32 {
    v.expect("sentinel")
}

/// Proves `clippy::indexing_slicing` is active at workspace level.
#[must_use]
#[expect(clippy::indexing_slicing, reason = "verify workspace lint fires")]
pub fn check_indexing_slicing(slice: &[i32]) -> i32 {
    slice[0]
}

/// Proves `clippy::string_slice` is active at workspace level.
#[must_use]
#[expect(clippy::string_slice, reason = "verify workspace lint fires")]
pub fn check_string_slice(s: &str) -> &str {
    &s[0..1]
}
