//! The line `--version` prints and how it is read back.

use faraday_paper::build::{Program, parse_version_output, version_line};
use faraday_strings::EN;

/// Invariant: A `--version` output is a Faraday program's only when its first line is the program's name, a space and a build string, under the name now or an earlier one.
/// Regression: A file of another program, a name with no build, a name that only starts like ours or a later line is taken as one of ours, so the Starter replaces or trusts a file that is not its own.
/// Owner: domain
#[test]
fn only_a_line_of_our_own_name_and_a_build_is_a_version_output() {
    let line = version_line(Program::DesktopApp, "1.2.3+abc.test");
    assert_eq!(
        parse_version_output(&line),
        Some((Program::DesktopApp, "1.2.3+abc.test"))
    );
    let old = format!("{} 0.9", EN.name_faraday_starter_app_old);
    assert_eq!(
        parse_version_output(&old),
        Some((Program::StarterApp, "0.9"))
    );
    assert_eq!(
        parse_version_output(&format!(
            "  {}  \nignored",
            version_line(Program::StarterApp, "2.0")
        )),
        Some((Program::StarterApp, "2.0"))
    );
    for refused in [
        String::new(),
        EN.name_faraday_desktop.to_string(),
        format!("{} ", EN.name_faraday_desktop),
        format!("{}x 1.0", EN.name_faraday_desktop),
        format!("other\n{}", version_line(Program::DesktopApp, "1.0")),
        "Some other program 1.0".to_string(),
    ] {
        assert_eq!(parse_version_output(&refused), None, "{refused:?}");
    }
}
