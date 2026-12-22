//! A tool or test-support crate: the two helpers any crate's tests may use
//! (docs/spec/07-tests.md §7.4 and §9.2). The hostile-input sweep runs a parser over damaged copies
//! of committed seeds; `skip` is the one way a test that lacks what it needs is skipped. It depends
//! on nothing, so a domain crate can take it as a dev-dependency.

mod hostile;
mod skip;

pub use hostile::{CASE_LIMIT, DEFAULT_DIVISOR, DIVISOR_VAR, Failure, run_sweep, sweep};
pub use skip::{SKIPS_FILE_VAR, skip};
