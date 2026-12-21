//! The one rule for an outside tool a cross-check needs (docs/spec/07-tests.md TS27): where it is
//! missing the test is skipped under plain `just`, and fails under `just crosscheck`, which sets
//! `FARADAY_JUDGES_REQUIRED` to 1, so that a cross-check never passes by not running.

/// Called where `tool` is not installed: skips the test, or fails it where judges are required,
/// for the caller to return.
pub fn missing(tool: &str) {
    faraday_test_support::skip("JUDGES", &format!("{tool} is not installed"));
}

/// `result` of starting `tool`, or none where it did not start (`missing` has then said so).
pub fn started<T>(tool: &str, result: std::io::Result<T>) -> Option<T> {
    match result {
        Ok(v) => Some(v),
        Err(_) => {
            missing(tool);
            None
        }
    }
}
