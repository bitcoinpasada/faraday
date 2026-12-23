//! Files' Add to vault, run whole by drawn presses: the vault owner's answer stands where the
//! press was made.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press; one that opens a vault works out its key too.

#![cfg(test)]

use faraday_files_area::{FilesPress, Offer};
use faraday_fixture_adapters::Scripted;
use faraday_port::event::Input;
use faraday_port::storage::StickId;

use super::{Contents, Kit, Run, contents, files_press, files_press_visit, go_to};
use crate::Press;

/// The product on the small panel with a stick holding the test vault as `test.kdbx` and
/// `files`: every file copied into the Inbox from the stick, then the stick pulled (Unlock wants
/// no stick in the way).
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
pub(super) fn with_files(tag: &str, files: &[(&str, &[u8])]) -> (Run, Kit) {
    let dir = std::env::temp_dir().join(format!(
        "device-product-vault-add-{tag}-{}",
        std::process::id()
    ));
    let stick = dir.join("stick");
    std::fs::create_dir_all(&stick).expect("the kit folder");
    std::fs::write(
        stick.join("test.kdbx"),
        faraday_testkit::test_vault().unwrap_or_default(),
    )
    .expect("the vault");
    for (name, body) in files {
        std::fs::write(stick.join(name), body).expect("the file");
    }
    let kit = Kit(dir);
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    run.watch_text();
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    run.touch_where(files_press_visit(|p| {
        matches!(p, faraday_stick_visit::Press::Copy(_))
    }));
    run.rest();
    run.fixtures.input(&[Scripted::Stick(
        StickId(faraday_text::Text::of("stick")),
        false,
    )]);
    run.settle();
    run.rest();
    (run, kit)
}

fn offer(is: impl Fn(&Offer) -> bool) -> impl Fn(&Press) -> bool {
    files_press(move |f| matches!(f, FilesPress::Offer(o) if is(o)))
}

fn files_page() -> (&'static str, u32) {
    let a = faraday_device::anchor(faraday_device::Page::FILES);
    (a.scope, a.n)
}

/// Files, the menu of the file whose menu offers what `is` picks; false if none does.
fn menu_offering(run: &mut Run, is: impl Fn(&Offer) -> bool + Copy) -> bool {
    go_to(run, faraday_device::Page::FILES, faraday_home::Place::Files);
    run.rest();
    let menus: Vec<Press> = run
        .runtime
        .hits()
        .iter()
        .filter(|h| files_press(|f| matches!(f, FilesPress::Menu(_)))(&h.press))
        .map(|h| h.press.clone())
        .collect();
    for menu in menus {
        run.touch(&menu);
        run.rest();
        if run.draws_where(offer(is)) {
            return true;
        }
        run.input(Input::Back);
        run.rest();
    }
    false
}

/// The test vault unlocked from Files, its Load sheet declined, and the person back on Files.
pub(super) fn unlocked(run: &mut Run) {
    assert!(menu_offering(run, |o| matches!(o, Offer::Unlock(_))));
    run.touch_where(offer(|o| matches!(o, Offer::Unlock(_))));
    run.rest();
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.rest();
    run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    run.rest();
}

/// Add to vault on the file whose menu offers it, and its sheet's Add to vault.
pub(super) fn add(run: &mut Run) {
    assert!(menu_offering(run, |o| matches!(o, Offer::AddToVault(_))));
    run.touch_where(offer(|o| matches!(o, Offer::AddToVault(_))));
    run.rest();
    run.watch_text();
    run.touch_where(files_press(|f| matches!(f, FilesPress::AddGo)));
    run.rest();
}

/// Invariant: Add to vault on a text file in Files, once its sheet said yes, keeps the person on Files and says there that the file is in the vault as a note.
/// Regression: The app showed the vault list for every vault ask of Files, so Add to vault took the person off Files to a page that had not asked, and its answer stood there.
/// Owner: app
#[test]
fn add_to_vault_answers_on_files() {
    let (mut run, _kit) = with_files("note", &[("shopping.txt", b"milk and eggs\n")]);
    unlocked(&mut run);
    add(&mut run);
    assert_eq!(run.page(), files_page(), "the person stays on Files");
    let said = faraday_text::Text::fill(
        faraday_strings::EN.vaults_is_in_the_vault_as_a_note,
        &["shopping.txt"],
    );
    assert!(
        run.texts().join(" ").contains(said.as_str()),
        "the answer stands on Files: {:?}",
        run.texts()
    );
}
