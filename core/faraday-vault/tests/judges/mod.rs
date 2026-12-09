//! The one rule for an outside tool a cross-check needs (docs/spec/07-tests.md TS27): where it is
//! missing the test says so and skips under plain `just`, and fails under `just crosscheck`, which
//! sets `FARADAY_JUDGES_REQUIRED`, so that a cross-check never passes by not running.

/// Called where `tool` is not installed: panics when judges are required, and otherwise says the
/// check is skipped, for the caller to return.
pub fn missing(tool: &str) {
    eprintln!("{tool} is not installed: skipped");
    if std::env::var_os("FARADAY_JUDGES_REQUIRED").is_some() {
        panic!("FARADAY_JUDGES_REQUIRED is set and {tool} is not installed");
    }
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
