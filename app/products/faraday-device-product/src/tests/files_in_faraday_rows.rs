//! Files' In Faraday, the session pane in its Files mode, holds a row for each open vault and the
//! settings row beside the files, each run by presses on what the page drew: the vault's row
//! opens its contents in Vaults, and the settings row shows only once a choice differs.

#![cfg(test)]

use std::path::Path;

use faraday_files_area::{FilesPress, Offer};
use faraday_fixture_adapters::Fixtures;
use faraday_kernel::settings::Motion;
use faraday_port::event::Input;

use super::{Contents, Run, chose_appearance, contents, files_press, first_appearance, go_to};
use crate::Press;

/// The sizes the pane is read at: the wide layout, and the small panel's one column.
const SIZES: [(u16, u16, u16); 2] = [(1280, 800, 160), (480, 640, 286)];

pub(super) fn page(anchor: faraday_port::values::Anchor) -> (&'static str, u32) {
    (anchor.scope, anchor.n)
}

/// The product at `size` with the test vault in the Inbox as `test.kdbx`, as a stick brings it,
/// and no stick in.
fn with_the_vault_in(size: (u16, u16, u16)) -> Run {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(size.0, size.1, size.2);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: vec![(
            faraday_text::Text::of("test.kdbx"),
            faraday_port::bytes::Bytes::new(faraday_testkit::test_vault().unwrap_or_default()),
        )],
        outbox: Vec::new(),
        kept: Vec::new(),
    });
    Run::start_with(fixtures, size.0, size.1)
}

/// The vault's row, which opens its contents.
fn vault_row(p: &Press) -> bool {
    files_press(|f| matches!(f, FilesPress::Vault(_)))(p)
}

/// The vault unlocked from its file's menu on Files with its passphrase, and the Load sheet it
/// offers declined, then back to Home.
pub(super) fn unlocked(run: &mut Run) {
    go_to(run, faraday_device::Page::FILES, faraday_home::Place::Files);
    run.rest();
    run.touch_where(files_press(|f| matches!(f, FilesPress::Menu(_))));
    run.rest();
    run.touch_where(files_press(|f| {
        matches!(f, FilesPress::Offer(Offer::Unlock(_)))
    }));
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
    assert_eq!(run.page(), page(faraday_vaults::ANCHORS[2]), "unlocked");
    run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    for _ in 0..3 {
        if run.page() == page(faraday_home::ANCHORS[0]) {
            break;
        }
        run.input(Input::Back);
    }
}

/// Invariant: An open vault has a row in Files' In Faraday, and none while it is locked; pressed, the row opens that vault's contents in Vaults, on the wide layout and on the small panel's one column.
/// Regression: Files' session pane listed the files Faraday holds and no row for an open vault, so the vaults open in the session were not among what Faraday holds and their contents were reached only through the vault file's menu.
/// Owner: app
#[test]
fn an_open_vaults_row_in_faraday_opens_its_contents() {
    for size in SIZES {
        let mut run = with_the_vault_in(size);
        go_to(
            &mut run,
            faraday_device::Page::FILES,
            faraday_home::Place::Files,
        );
        run.rest();
        assert!(
            !run.draws_where(vault_row),
            "{size:?}: no row while it is locked"
        );
        unlocked(&mut run);
        go_to(
            &mut run,
            faraday_device::Page::FILES,
            faraday_home::Place::Files,
        );
        run.rest();
        assert!(
            run.draws_where(vault_row),
            "{size:?}: the open vault has its row"
        );
        run.touch_where(vault_row);
        run.rest();
        assert_eq!(
            run.page(),
            page(faraday_vaults::ANCHORS[2]),
            "{size:?}: its contents"
        );
    }
}

/// Settings, by its way in as Home draws it (the bar's, or the ⋮ menu's on a small panel): Back
/// from the page to Home first.
pub(super) fn to_settings(run: &mut Run) {
    for _ in 0..3 {
        if run.page() == page(faraday_home::ANCHORS[0]) {
            break;
        }
        run.input(Input::Back);
        run.rest();
    }
    let place = Press::App(super::AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Settings),
    )));
    // Home's rows are one column: Settings may stand below the fold, where a person scrolls to it.
    if run.page() == page(faraday_home::ANCHORS[0]) {
        run.scroll_to(&place);
    }
    if run.draws_where(|p| *p == place) {
        run.touch(&place);
    } else {
        super::press_cancel(run, |p| *p == super::settings_row());
    }
    run.rest();
}

/// Whether the last frame drew the settings file's row.
fn settings_row_drawn(run: &Run) -> bool {
    run.texts()
        .iter()
        .any(|t| t == faraday_stick_visit::SETTINGS_FILE)
}

/// Invariant: Files' In Faraday has no settings row at the settings a first start gives, and has one once a choice made in Settings differs from them; the row is not pressed (its write to a stick is the visit's).
/// Regression: The settings row showed at default settings, so Files listed a row for a file that held nothing the person had chosen (main b007ac257).
/// Owner: app
#[test]
fn the_settings_row_shows_only_once_a_choice_differs() {
    for size in SIZES {
        let mut run = Run::start_at(size.0, size.1, size.2);
        run.watch_text();
        go_to(
            &mut run,
            faraday_device::Page::FILES,
            faraday_home::Place::Files,
        );
        run.rest();
        assert!(!settings_row_drawn(&run), "{size:?}: none at the defaults");

        to_settings(&mut run);
        let mut a = first_appearance();
        a.motion = Motion::Off;
        chose_appearance(&mut run, a);
        run.rest();
        go_to(
            &mut run,
            faraday_device::Page::FILES,
            faraday_home::Place::Files,
        );
        run.rest();
        assert!(
            settings_row_drawn(&run),
            "{size:?}: a choice differs: the row"
        );

        to_settings(&mut run);
        chose_appearance(&mut run, first_appearance());
        run.rest();
        go_to(
            &mut run,
            faraday_device::Page::FILES,
            faraday_home::Place::Files,
        );
        run.rest();
        assert!(!settings_row_drawn(&run), "{size:?}: chosen back: no row");
    }
}

/// The product at `size` with a stick in that holds the wallet description `savings.txt`, on
/// Files, the file copied into the Inbox and the stick left in; the kit's folder goes with the
/// guard.
fn with_a_stick_and_a_wallet_file(size: (u16, u16, u16)) -> (Run, super::Kit) {
    with_a_stick_and(size, "savings.txt", super::restore_load_wallet::DESCRIPTION)
}

/// As [`with_a_stick_and_a_wallet_file`], of the file `name` that holds `text`.
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
fn with_a_stick_and(size: (u16, u16, u16), name: &str, text: &str) -> (Run, super::Kit) {
    let dir = std::env::temp_dir().join(format!(
        "device-product-in-faraday-rows-{name}-{}-{}",
        std::process::id(),
        size.0
    ));
    std::fs::create_dir_all(dir.join("stick")).expect("the kit folder");
    std::fs::write(dir.join("stick").join(name), text).expect("the file");
    let kit = super::Kit(dir);
    let mut run = Run::start_kit(&kit.0, size.0, size.1, size.2);
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    run.touch_where(super::files_press_visit(|p| {
        matches!(p, faraday_stick_visit::Press::Copy(_))
    }));
    run.rest();
    // On one column the card shown is In Faraday's tab.
    let tab = files_press(|f| matches!(f, FilesPress::Tab(false)));
    if run.draws_where(&tab) {
        run.touch_where(&tab);
        run.rest();
    }
    (run, kit)
}

/// The top edge of the first drawn control whose press `is`.
fn top_of(run: &Run, is: impl Fn(&Press) -> bool) -> Option<i32> {
    run.runtime
        .hits()
        .iter()
        .filter(|h| is(&h.press))
        .map(|h| h.rect.y)
        .min()
}

/// Invariant: With a stick in, In Faraday's file rows come before what the Inbox's files give together on the small panel, and the summary comes first on the wide layout.
/// Regression: At 480 wide with a stick in, the summary sat ahead of the file rows, so the files were pushed off a small panel (main f8df51208).
/// Owner: app
#[test]
fn with_a_stick_in_the_summary_follows_the_files_on_the_small_panel_only() {
    let found = files_press(|f| matches!(f, FilesPress::Found(_)));
    let file = super::files_press_visit(|p| matches!(p, faraday_stick_visit::Press::FileMenu(..)));
    let (run, _kit) = with_a_stick_and_a_wallet_file(SIZES[1]);
    let (found_y, file_y) = (top_of(&run, &found), top_of(&run, &file));
    assert!(
        found_y.zip(file_y).is_some_and(|(s, f)| s > f),
        "small panel: the file row {file_y:?} stands above the summary {found_y:?}"
    );
    let (run, _kit) = with_a_stick_and_a_wallet_file(SIZES[0]);
    let (found_y, file_y) = (top_of(&run, &found), top_of(&run, &file));
    assert!(
        found_y.zip(file_y).is_some_and(|(s, f)| s < f),
        "wide: the summary {found_y:?} stands above the file row {file_y:?}"
    );
}

/// Invariant: In Faraday, the button of a PSBT's row opens Check a signer, its menu's first offer, in one press, with no stick in and with one in that holds the file already; where the button leaves the name no room, as on the small panel, a press on the row itself does it.
/// Regression: A file's row had no button, so each use of a file took its menu first; on a narrow row the offer was in the menu alone. (main ee9b0bceb)
/// Owner: app
#[test]
fn a_files_row_does_its_menus_first_offer_in_one_press() {
    const PSBT: &str = include_str!("../../../../../tools/vectors/psbt/wallet-2of3.psbt");
    let checks = page(faraday_device::anchor(faraday_device::Page::Signing(
        faraday_signing_area::Page::SignerCheck,
    )));
    for size in SIZES {
        let mut run = super::restore_load_wallet::on_files_with(size, "spend.psbt", PSBT);
        run.touch_where(files_press(|f| {
            matches!(f, FilesPress::Offer(Offer::CheckSigner(_)))
        }));
        run.rest();
        assert_eq!(run.page(), checks, "{size:?}, no stick: {:?}", run.texts());

        let (mut run, _kit) = with_a_stick_and(size, "spend.psbt", PSBT);
        run.touch_where(super::files_press_visit(|p| {
            matches!(p, faraday_stick_visit::Press::FileFirst(_))
        }));
        run.rest();
        assert_eq!(
            run.page(),
            checks,
            "{size:?}, a stick in: {:?}",
            run.texts()
        );
    }
}
