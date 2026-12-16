//! The build and the program that printed a `--version` line (`main`'s `version.rs`).

pub use faraday_paper::build::{Program, parse_version_output, version_line};
use faraday_strings::{EN, fill};

/// The version About shows when the build scripts set no build ID.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The build ID the build scripts set: the kernel release string's part after `-faraday-`.
/// `None` for a plain `cargo build`, which sets no such environment variable.
pub const BUILD: Option<&str> = option_env!("FARADAY_BUILD");

/// Whether this is a release build: a build ID with nothing after the version. Test releases,
/// dev builds and a plain `cargo build` are not.
pub fn is_release() -> bool {
    BUILD.is_some_and(|b| !b.contains('+'))
}

/// What About shows for the running build: the build ID described when it is set, else the
/// crate's version, marked as a local build.
pub fn version_label() -> String {
    label(BUILD)
}

fn label(build: Option<&str>) -> String {
    match build {
        Some(build) => faraday_paper::build::describe(build),
        None => fill(EN.version_label_local, &[VERSION]),
    }
}

#[cfg(test)]
mod tests;
