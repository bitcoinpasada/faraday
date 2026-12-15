//! The GPG page's Scan the paperkey on the device, by drawn presses and the fixture's camera: the
//! scanner opens with the camera on over the restore, and a paperkey's code held before it fills
//! every line, so Restore the key keeps the key as the lines typed back do.

use faraday_port::event::Input;

use super::gpg_restore::{at_the_gpg_keys, key_rows};
use super::{Contents, Run, contents, gpg};
use crate::Press;

/// Whether the vault's GPG keys list a key other than those in `before`, scrolled to as a person
/// scrolls the list.
fn another_key(run: &mut Run, before: &[usize]) -> bool {
    let is = |p: &Press| match p {
        Press::Vaults(faraday_vaults::Press::Contents(Contents::Item(i))) => !before.contains(i),
        _ => false,
    };
    run.scroll_where(is);
    run.draws_where(is)
}

/// Invariant: Scan the paperkey on a restore under way opens the scanner with the camera's stream running; the paperkey's code held before the camera ends the scan and fills every line, and Restore the key keeps the key in the open vault, listed under its GPG keys after Back.
/// Regression: Scan the paperkey asked for a scan nobody opened, so no camera came on, or the code read went nowhere and the lines stayed to be typed.
/// Owner: app
#[test]
fn scan_the_paperkey_opens_the_camera_and_its_code_restores_the_key() {
    let (cert, paperkey) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let mut run = at_the_gpg_keys(cert);
    run.fixtures.camera(&["Camera"]);
    run.rest();
    let before = key_rows(&run);
    assert!(!another_key(&mut run, &before));
    run.touch_where(contents(|c| matches!(c, Contents::RestoreGpg)));
    run.touch(&gpg(faraday_gpg::Press::Pick(0)));
    run.touch(&gpg(faraday_gpg::Press::Scan));
    assert!(run.fixtures.camera_running(), "the camera's stream runs");
    run.fixtures.camera_sees_qr(paperkey.as_bytes());
    run.rest();
    assert!(!run.fixtures.camera_running(), "the read ended the scan");
    run.touch(&gpg(faraday_gpg::Press::Restore));
    assert!(
        !run.draws_where(|p| *p == gpg(faraday_gpg::Press::Restore)),
        "every line came from the code: the key is kept and nothing is left to restore"
    );
    run.input(Input::Back);
    assert!(
        another_key(&mut run, &before),
        "the key restored from the code is listed in the vault"
    );
}
