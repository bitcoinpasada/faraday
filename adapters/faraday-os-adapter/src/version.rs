//! What a `--version` line says (`docs/STARTER.md` §5.2): the installed copy is asked its
//! version, and a file that does not answer in the words of Faraday's Starter or Demo is another
//! program's. The words are the app's (`faraday-settings`' `version.rs`), read here from the same
//! strings, because an adapter has no edge to the application.

use faraday_strings::EN;

/// Which Faraday program printed a `--version` line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Program {
    /// The Starter.
    StarterApp,
    /// The desktop app (Faraday Demo).
    DesktopApp,
}

impl Program {
    /// The words a program's line starts with, current first and the names it went by after.
    fn names(self) -> [&'static str; 3] {
        match self {
            Program::StarterApp => [
                EN.name_faraday_starter_app,
                EN.name_faraday_starter_app_old,
                EN.name_faraday_starter_app_old2,
            ],
            Program::DesktopApp => [
                EN.name_faraday_desktop,
                EN.name_faraday_desktop_old,
                EN.name_faraday_desktop_old2,
            ],
        }
    }
}

/// The build string of this build, as the Starter prints it: what the build scripts set, else
/// the crate's version.
pub(crate) fn this_build() -> &'static str {
    option_env!("FARADAY_BUILD").unwrap_or(env!("CARGO_PKG_VERSION"))
}

/// Which program, and which build string, a `--version` output is: its first line is a program's
/// name (an earlier name too), a space, and the build.
pub(crate) fn parse_version_output(output: &str) -> Option<(Program, &str)> {
    let line = output.lines().next()?.trim();
    [Program::StarterApp, Program::DesktopApp]
        .into_iter()
        .find_map(|p| {
            let rest = p
                .names()
                .into_iter()
                .find_map(|n| line.strip_prefix(n).filter(|r| r.starts_with(' ')))?;
            let build = rest.strip_prefix(' ')?.trim();
            (!build.is_empty()).then_some((p, build))
        })
}
