//! A vault file's lines in Files' menu, run whole by drawn presses: Unlock, View contents and
//! Load wallet with keys each open the vault owner on that very file's vault.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press; one that opens a vault works out its key too.

#![cfg(test)]

use std::path::Path;

use faraday_files_area::{FilesPress, Offer};
use faraday_fixture_adapters::Fixtures;
use faraday_port::event::Input;

use super::{Contents, Run, contents, files_press, go_to};
use crate::Press;

/// The product on the small panel with the test vault in the Inbox as `test.kdbx`, as a stick
/// brings it, and no stick in.
pub(super) fn with_the_vault_in() -> Run {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: vec![(
            faraday_text::Text::of("test.kdbx"),
            faraday_port::bytes::Bytes::new(faraday_testkit::test_vault().unwrap_or_default()),
        )],
        outbox: Vec::new(),
        kept: Vec::new(),
    });
    Run::start_with(fixtures, 480, 640)
}

/// Files, its vault file's menu open.
pub(super) fn the_files_menu(run: &mut Run) {
    go_to(run, faraday_device::Page::FILES, faraday_home::Place::Files);
    run.rest();
    run.touch_where(files_press(|f| matches!(f, FilesPress::Menu(_))));
    run.rest();
}

pub(super) fn offer(is: impl Fn(&Offer) -> bool) -> impl Fn(&Press) -> bool {
    files_press(move |f| matches!(f, FilesPress::Offer(o) if is(o)))
}

fn page(anchor: faraday_port::values::Anchor) -> (&'static str, u32) {
    (anchor.scope, anchor.n)
}

/// From a vault page back to Home: the vault, the list, then Home.
pub(super) fn home(run: &mut Run) {
    for _ in 0..3 {
        if run.page() == page(faraday_home::ANCHORS[0]) {
            return;
        }
        run.input(Input::Back);
    }
}

/// Invariant: A locked vault file's Unlock in Files opens the vault owner's Unlock on that file, and once it is open, its View contents opens that vault's contents and its Load wallet with keys the contents with the Load sheet offered again; Unlock is gone while it is open.
/// Regression: The device could only send the vault owner Out::Vaults, which showed the list, so a vault file's lines in Files could not reach that vault and were never drawn.
/// Owner: app
#[test]
fn each_line_of_a_vault_file_opens_the_owner_on_that_vault() {
    let mut run = with_the_vault_in();
    the_files_menu(&mut run);
    assert!(!run.draws_where(offer(|o| matches!(o, Offer::ViewContents(_)))));
    run.touch_where(offer(|o| matches!(o, Offer::Unlock(_))));
    run.rest();
    assert_eq!(
        run.page(),
        page(faraday_vaults::ANCHORS[1]),
        "Unlock is open"
    );
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    assert_eq!(run.page(), page(faraday_vaults::ANCHORS[2]));
    run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    home(&mut run);

    the_files_menu(&mut run);
    assert!(!run.draws_where(offer(|o| matches!(o, Offer::Unlock(_)))));
    assert!(run.draws_where(offer(|o| matches!(o, Offer::Lock(_)))));
    assert!(
        run.draws_where(offer(|o| matches!(o, Offer::LoadWithKeys(_, n) if *n > 0))),
        "the declined wallets are counted"
    );
    run.touch_where(offer(|o| matches!(o, Offer::ViewContents(_))));
    run.rest();
    assert_eq!(run.page(), page(faraday_vaults::ANCHORS[2]), "its contents");
    assert!(!run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow))));
    home(&mut run);

    the_files_menu(&mut run);
    run.touch_where(offer(|o| matches!(o, Offer::LoadWithKeys(..))));
    run.rest();
    assert_eq!(run.page(), page(faraday_vaults::ANCHORS[2]), "its contents");
    assert!(
        run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow))),
        "the Load sheet is offered again"
    );
}
