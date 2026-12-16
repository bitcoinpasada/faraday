use super::*;

/// Invariant: About names a plain build as a local build of the crate's version, and a build with an ID by that ID described; a release is an ID with no plus.
/// Regression: A local build is shown as a release, or a test release's ID is shown raw.
/// Owner: app
#[test]
fn a_local_build_says_so_and_a_release_has_no_plus() {
    assert_eq!(label(None), fill(EN.version_label_local, &[VERSION]));
    assert_eq!(label(Some("1.0.0")), "1.0.0");
    assert_ne!(label(Some("1.0.0+abc1234.test")), "1.0.0+abc1234.test");
}
