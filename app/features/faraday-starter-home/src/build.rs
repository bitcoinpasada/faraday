//! The running Starter's build as About and Home's cards say it. `main` showed the crate's
//! version alone (`env!("CARGO_PKG_VERSION")`); its build label fix, never landed there, shows the
//! build ID the build scripts set, described as `faraday_paper::build::describe` says it, and the
//! crate's version marked as a local build when none is set: a behaviour change over `main`.

use faraday_strings::EN;

/// The crate's version: what a plain `cargo build` carries.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The build ID the build scripts set; `None` for a plain `cargo build`.
const BUILD: Option<&str> = option_env!("FARADAY_BUILD");

/// The running build as the person reads it.
pub fn label() -> String {
    match BUILD {
        Some(build) => faraday_paper::build::describe(build),
        None => faraday_strings::fill(EN.version_label_local, &[VERSION]),
    }
}

/// The running build's version number, to compare with the installed copy's.
pub(crate) fn number() -> Option<(u64, u64, u64)> {
    faraday_paper::build::version_number(BUILD.unwrap_or(VERSION))
}
