//! The line `--version` prints and how it is read back, and how one build stands against another.

use faraday_paper::build::{
    Fit, Program, compare, describe, parse_version_output, version, version_line,
};
use faraday_strings::{EN, fill};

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

/// Invariant: No damaged copy of a `--version` output makes its reader panic or hang, and what it takes is never an empty build.
/// Regression: A line cut inside a character, or a name with nothing after it, was sliced past its end.
/// Owner: domain
#[test]
fn hostile_core_text_version_output() {
    let now = version_line(Program::DesktopApp, "1.2.3+abc.test");
    let old = format!("{} 0.9", EN.name_faraday_starter_app_old);
    faraday_test_support::sweep("core_text", &[now.as_bytes(), old.as_bytes()], |bytes| {
        if let Ok(text) = std::str::from_utf8(bytes)
            && let Some((_, build)) = parse_version_output(text)
        {
            assert!(!build.is_empty());
        }
    });
}

/// Invariant: A build written over a stick is told as the same, as older than what the stick holds, by the version's numbers, or as a dev build over a stick that holds none.
/// Regression: Versions are compared as text, so 0.10.0 reads as older than 0.9.0 and a stick is taken back without the warning.
/// Owner: domain
#[test]
fn a_build_is_compared_with_what_the_stick_holds() {
    let release = "0.9.0+4d0680b1a2b3";
    for (held, source, want) in [
        (Some(release), release, Fit::Same),
        (Some("0.10.0+ef24784b48d8"), release, Fit::Newer),
        (Some(release), "0.10.0+ef24784b48d8", Fit::Fits),
        // Another build of the same version, and a stick that names none.
        (Some("0.9.0+ef24784b48d8.test"), release, Fit::Fits),
        (None, release, Fit::Fits),
        (Some(release), "0.10.0+ef24784b48d8.dev", Fit::Dev),
        (None, "0.10.0+ef24784b48d8.dev", Fit::Dev),
        (
            Some("0.9.0+4d0680b1a2b3.dev"),
            "0.10.0+ef24784b48d8.dev",
            Fit::Fits,
        ),
    ] {
        assert_eq!(compare(held, source), want, "{source} over {held:?}");
    }
}

/// Invariant: A build is told by its version, its commit and the changes it was built with, as a release, a test release or a dev build, and one of a form not known is told as it is.
/// Regression: A test or dev build is told as a release, or one built with changes as its commit alone.
/// Owner: domain
#[test]
fn a_build_is_described_as_what_it_is() {
    let (n, commit, changes) = ("0.1.0", "ef24784b48d8", "3fa9c1d2");
    for (kind, short, long) in [
        ("test", EN.build_test_release_short, EN.build_test_release),
        ("dev", EN.build_dev, EN.build_dev_changes),
    ] {
        assert_eq!(
            describe(&format!("{n}+{commit}.{kind}")),
            fill(short, &[n, commit])
        );
        assert_eq!(
            describe(&format!("{n}+{commit}.dirty-{changes}.{kind}")),
            fill(long, &[n, commit, changes])
        );
    }
    assert_eq!(describe(n), n);
    for rest in [
        commit.to_string(),
        format!("{commit}.dirty"),
        format!("{commit}.{changes}.test"),
        format!("{commit}.beta"),
    ] {
        assert_eq!(describe(&format!("{n}+{rest}")), format!("{n} ({rest})"));
    }
    // A stick's release string holds the build after its mark; an older stick's names none.
    assert_eq!(version(Some("6.6.84-faraday-0.1.0")), n);
    assert_ne!(
        version(Some("6.6.84")),
        version(Some("6.6.84-faraday-0.1.0"))
    );
}
