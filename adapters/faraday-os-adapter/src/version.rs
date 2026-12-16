//! What a `--version` line says (`docs/STARTER.md` §5.2): the installed copy is asked its
//! version, and a file that does not answer in the words of Faraday's Starter or Demo is another
//! program's. The rule is `faraday-paper`'s, the one the app reads too; this is the build string
//! of this build.

pub(crate) use faraday_paper::build::{Program, parse_version_output};

/// The build string of this build, as the Starter prints it: what the build scripts set, else
/// the crate's version.
pub(crate) fn this_build() -> &'static str {
    option_env!("FARADAY_BUILD").unwrap_or(env!("CARGO_PKG_VERSION"))
}
