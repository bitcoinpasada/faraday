//! Change passphrase and Memory on an open vault, by drawn presses: the new passphrase seals the
//! vault at once and its Unlock takes the new passphrase alone (F301); the dialog's refusals,
//! Cancel and Escape; a seal that cannot be made leaves the vault open and its file as it was;
//! a memory step this computer could not unlock with is refused, one it could is the next seal's.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press; one that opens a vault works out its key too.

#![cfg(test)]

use faraday_pass_field::{Press as PassPress, Which};
use faraday_port::event::{Input, Key};
use faraday_strings::EN;

use super::{Contents, Run, contents, open_the_vault, with_a_vault_given};
use crate::{AppPress, Press};

/// The page of an open vault.
pub(super) fn contents_page() -> (&'static str, u32) {
    let a = faraday_vaults::ANCHORS[2];
    (a.scope, a.n)
}

/// The Unlock page.
pub(super) fn unlock_page() -> (&'static str, u32) {
    let a = faraday_vaults::ANCHORS[1];
    (a.scope, a.n)
}

pub(super) fn unlock() -> impl Fn(&Press) -> bool {
    |p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    }
}

/// The test vault opened from the vault list by drawn presses, its Load sheet declined; the
/// session's randomness given where `random` is some.
pub(super) fn opened(random: Option<[u8; 32]>) -> Run {
    opened_at((480, 640, 286), random)
}

/// [`opened`] on a window of `size`.
pub(super) fn opened_at(size: (u16, u16, u16), random: Option<[u8; 32]>) -> Run {
    let mut run = with_a_vault_given(
        faraday_testkit::test_vault().unwrap_or_default(),
        size,
        random,
    );
    // The small panel's Home tile; a wide window's sidebar.
    let tile = Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    )));
    if super::has(&run, &tile) {
        run.touch(&tile);
    } else {
        run.touch(&Press::App(AppPress::Open(crate::Page::Vaults(
            faraday_vaults::Page::Vaults,
        ))));
    }
    open_the_vault(&mut run);
    run.typed("test vault");
    run.touch_where(unlock());
    run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    assert_eq!(run.page(), contents_page());
    run.watch_text();
    run
}

/// The first words of a line before its first blank, short enough to stand on the first line
/// the line wraps to.
pub(super) fn lead(template: &'static str) -> &'static str {
    let words = template
        .split("{}")
        .find(|w| !w.trim().is_empty())
        .unwrap_or(template);
    let end = words.char_indices().nth(20).map_or(words.len(), |(i, _)| i);
    &words[..end]
}

impl Run {
    pub(super) fn shows_text(&self, line: &str) -> bool {
        self.texts().iter().any(|t| t.contains(line))
    }

    /// Types `text` into Change passphrase's box `which`, pressed first as a person does.
    fn rekey_type(&mut self, which: Which, text: &str) {
        self.touch_where(contents(move |c| {
            *c == Contents::RekeyPass(PassPress::Box(which))
        }));
        self.typed(text);
    }

    pub(super) fn rekey_up(&self) -> bool {
        self.draws_where(contents(|c| matches!(c, Contents::RekeyCancel)))
    }
}

/// Change passphrase opened, the new passphrase typed twice and saved by `save` (the button or
/// Enter).
pub(super) fn changed(run: &mut Run, by_enter: bool) {
    run.touch_where(contents(|c| matches!(c, Contents::ChangePassphrase)));
    assert!(run.rekey_up(), "the dialog is up");
    run.rekey_type(Which::First, "a new passphrase");
    if by_enter {
        // Enter in the first box goes on to the second.
        run.input(Input::Key(Key::Enter));
        run.rest();
        run.typed("a new passphrase");
    } else {
        run.rekey_type(Which::Again, "a new passphrase");
    }
    if by_enter {
        run.input(Input::Key(Key::Enter));
    } else {
        run.touch_where(contents(|c| matches!(c, Contents::RekeySave)));
    }
    run.rest();
}

/// Invariant: Change passphrase's Save seals the open vault at once under the new passphrase and closes it, its Unlock opens, and the old passphrase no longer unlocks it.
/// Regression: the open vault had no Change passphrase, or a changed passphrase did not end with the vault locked and unlocked once with the new passphrase, so the file still opened with the old one (main c5eb530e4).
/// Owner: app
#[test]
fn a_new_passphrase_seals_the_vault_and_the_old_one_no_longer_opens_it() {
    let mut run = opened(Some([7; 32]));
    changed(&mut run, false);
    assert_eq!(
        run.page(),
        unlock_page(),
        "the vault is unlocked once (F301)"
    );
    run.typed("test vault");
    run.touch_where(unlock());
    run.rest();
    assert_eq!(run.page(), unlock_page(), "the old passphrase is refused");
}

/// Back from Unlock, which lands on the vault list (not on the vault sealed), and the vault files
/// the list offers to open, as drawn.
fn listed_vaults(run: &mut Run) -> Vec<Press> {
    let back = |p: &Press| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Back
            ))
        )
    };
    run.touch_where(back);
    run.rest();
    assert_eq!(run.page(), {
        let a = faraday_vaults::ANCHORS[0];
        (a.scope, a.n)
    });
    run.runtime
        .hits()
        .iter()
        .filter(|h| {
            matches!(
                h.press,
                Press::Vaults(faraday_vaults::Press::List(
                    faraday_vault_list::Press::Open(_)
                ))
            )
        })
        .map(|h| h.press.clone())
        .collect()
}

/// Invariant: after Change passphrase, Back from its Unlock lands on the vault list, which offers one copy of the vault, the one the seal wrote over the file it was opened from; that copy opens with the new passphrase and not the old one.
/// Regression: the seal put its file beside the copy it was opened from as `test-2.kdbx`, so the copy under the old passphrase stayed in Files and still opened with it; Back from that Unlock showed the closed vault's page (main ca8d2fddb).
/// Owner: app
#[test]
fn after_a_new_passphrase_one_copy_is_left_and_only_the_new_passphrase_opens_it() {
    let mut run = opened(Some([7; 32]));
    changed(&mut run, false);
    let copies = listed_vaults(&mut run);
    assert_eq!(copies.len(), 1, "one row for the vault");
    run.touch(&copies[0]);
    assert_eq!(run.page(), unlock_page());
    run.typed("test vault");
    run.touch_where(unlock());
    run.rest();
    assert_eq!(run.page(), unlock_page(), "the old passphrase is refused");
    // The refused passphrase stays in its box to be mended: it is taken off first.
    for _ in "test vault".chars() {
        run.input(Input::Key(Key::Backspace));
    }
    run.typed("a new passphrase");
    run.touch_where(unlock());
    run.rest();
    if run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow))) {
        run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    }
    assert_eq!(run.page(), contents_page(), "the new passphrase opens it");
    // The list has one row for a vault however many files hold it: what a lock keeps says how many.
    super::lock_truth::idle_for(&mut run, 31);
    let kept = run.fixtures.kept().expect("the idle lock kept the files");
    assert_eq!(kept.outbox.len(), 1, "the earlier copy was replaced");
}

/// Invariant: after Change passphrase, Enter as well as Save, the new passphrase typed once at Unlock opens the vault again.
/// Regression: the vault sealed for a new passphrase was written under the old one, or Unlock lacked the key file it was sealed with, so the new passphrase did not open it.
/// Owner: app
#[test]
fn enter_saves_and_the_new_passphrase_opens_the_vault() {
    let mut run = opened(Some([7; 32]));
    changed(&mut run, true);
    assert_eq!(run.page(), unlock_page());
    run.typed("a new passphrase");
    run.touch_where(unlock());
    run.rest();
    if run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow))) {
        run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    }
    assert_eq!(run.page(), contents_page());
}

/// Invariant: Change passphrase refuses an empty passphrase, then two that differ, and stays up with nothing sealed; Cancel, and Escape, put it away with the vault still open.
/// Regression: Save with nothing typed or with a mistyped repeat sealed the vault under a passphrase the person did not mean, or Escape left the typed passphrase up.
/// Owner: app
#[test]
fn change_passphrase_refuses_empty_and_differing_and_cancel_leaves_the_vault_open() {
    let mut run = opened(Some([7; 32]));
    run.touch_where(contents(|c| matches!(c, Contents::ChangePassphrase)));
    // The keyboard rises under the first box by itself, and the dialog stands above it.
    run.rest();
    run.touch_where(contents(|c| matches!(c, Contents::RekeySave)));
    assert!(
        run.shows_text(EN.vaults_every_passphrase),
        "{:?}",
        run.texts()
    );
    run.rekey_type(Which::First, "one passphrase");
    run.rekey_type(Which::Again, "another passphrase");
    run.touch_where(contents(|c| matches!(c, Contents::RekeySave)));
    assert!(
        run.shows_text(EN.vaults_each_passphrase),
        "{:?}",
        run.texts()
    );
    assert!(run.rekey_up());
    assert_eq!(run.page(), contents_page());
    run.touch_where(contents(|c| matches!(c, Contents::RekeyCancel)));
    assert!(!run.rekey_up());
    assert_eq!(run.page(), contents_page());
    run.touch_where(contents(|c| matches!(c, Contents::ChangePassphrase)));
    assert!(run.rekey_up());
    run.input(Input::Key(Key::Escape));
    assert!(!run.rekey_up());
    assert_eq!(run.page(), contents_page());
}

/// Invariant: a new passphrase whose seal cannot be made (the session's randomness not come) leaves the vault open and whole with the reason said: nothing is closed, it takes a change again, and the one vault file is the one it was opened from, byte for byte.
/// Regression: Change passphrase closed the vault before its seal was written, losing it, or wrote part of a file over the one it was opened from.
/// Owner: app
#[test]
fn a_seal_that_cannot_be_made_leaves_the_vault_open_and_its_file_as_it_was() {
    let mut run = opened(None);
    changed(&mut run, false);
    assert_eq!(run.page(), contents_page(), "the vault stays open");
    assert!(run.shows_text(EN.no_randomness), "{:?}", run.texts());
    // Nothing was closed or taken: the vault's items are listed and it takes a change again.
    assert!(run.draws_where(contents(|c| matches!(c, Contents::Kind(_)))));
    assert!(run.draws_where(contents(|c| matches!(c, Contents::ChangePassphrase))));
    // What a lock keeps is Files as it stands: the idle lock has no randomness to seal with either.
    super::lock_truth::idle_for(&mut run, 31);
    let kept = run.fixtures.kept().expect("the idle lock kept the files");
    let files: Vec<&Vec<u8>> = kept.outbox.iter().map(|(_, b)| b.expose()).collect();
    let given = faraday_testkit::test_vault().unwrap_or_default();
    assert!(files == [&given], "the file it was opened from, alone");
}

/// Invariant: Memory refuses at the press a step this computer could not unlock with, the dialog staying up with why; a step it could is taken for the next seal and said so.
/// Regression: a vault was sealed at a memory step the device cannot give, so it could not be opened on it again.
/// Owner: app
#[test]
fn memory_refuses_a_step_this_computer_cannot_unlock_and_takes_one_it_can() {
    let mut run = opened(Some([7; 32]));
    run.touch_where(contents(|c| matches!(c, Contents::MemoryAsk)));
    assert!(run.rekey_up());
    // The fixture computer has 1 GiB free: the largest step needs more beside the app.
    run.touch_where(contents(|c| matches!(c, Contents::MemoryStep(4))));
    run.rest();
    assert!(run.rekey_up(), "a refused step leaves the dialog up");
    assert!(
        run.shows_text(lead(EN.vaults_needs_this_computer)),
        "{:?}",
        run.texts()
    );
    assert!(!run.shows_text(lead(EN.vault_memory_next_seal)));
    run.touch_where(contents(|c| matches!(c, Contents::MemoryStep(1))));
    run.rest();
    assert!(!run.rekey_up());
    assert!(
        run.shows_text(lead(EN.vault_memory_next_seal)),
        "{:?}",
        run.texts()
    );
    run.touch_where(contents(|c| matches!(c, Contents::MemoryAsk)));
    run.input(Input::Back);
    assert!(!run.rekey_up(), "Back closes the dialog as Cancel does");
    assert_eq!(run.page(), contents_page());
}

/// Invariant: on a computer that does not say what memory it has free, Memory refuses every step above Light's with why, the dialog left up and nothing taken.
/// Regression: a computer that does not report free memory took any memory step, so the vault was sealed at a cost it might not open again (main 6415d884a).
/// Owner: app
#[test]
fn memory_unknown_refuses_a_step_above_light() {
    let mut run = opened(Some([7; 32]));
    run.fixtures.memory_unknown();
    run.touch_where(contents(|c| matches!(c, Contents::MemoryAsk)));
    run.touch_where(contents(|c| matches!(c, Contents::MemoryStep(1))));
    run.rest();
    assert!(run.rekey_up(), "a refused step leaves the dialog up");
    assert!(
        run.shows_text(lead(EN.vaults_memory_unknown_unlock)),
        "{:?}",
        run.texts()
    );
    assert!(!run.shows_text(lead(EN.vault_memory_next_seal)));
}

/// The open vault given a made key file by its ⋮, the hold held to its end: its `.keyx` is in the
/// Outbox.
fn key_file_made(run: &mut Run) {
    for want in [Contents::More, Contents::KeyAsk, Contents::KeyMake] {
        run.touch_where(contents(move |c| *c == want));
        run.rest();
    }
    run.hold(&Press::Vaults(faraday_vaults::Press::Contents(
        Contents::KeyHold,
    )));
}

/// Files opened and its `.keyx` deleted, by the ⋮ whose menu names it and the hold that asks.
fn key_file_deleted(run: &mut Run) {
    use faraday_files_area::{FilesPress, Press as AreaPress};
    super::stick_visit_routes::open_files(run);
    for menu in super::files_delete::menus(run) {
        run.touch(&menu);
        run.rest();
        if run.shows_text(".keyx") {
            break;
        }
        run.touch_where(super::files_press(|f| matches!(f, FilesPress::Close)));
        run.rest();
    }
    run.touch_where(super::files_press(|f| matches!(f, FilesPress::Remove(_))));
    run.rest();
    assert!(run.shows_text(".keyx"), "{:?}", run.texts());
    run.hold(&Press::App(AppPress::Device(faraday_device::Press::Files(
        AreaPress::Files(FilesPress::DeleteHold),
    ))));
    assert!(!run.shows_text(".keyx"), "{:?}", run.texts());
}

/// Vaults from the navigation, and the open vault's page.
fn back_to_the_vault(run: &mut Run) {
    run.touch(&Press::App(AppPress::Open(crate::Page::Vaults(
        faraday_vaults::Page::Vaults,
    ))));
    run.rest();
    if run.page() != contents_page() {
        open_the_vault(run);
        run.rest();
    }
    assert_eq!(run.page(), contents_page());
}

/// Invariant: after a key file made for an open vault is deleted from Files, Change passphrase seals the vault without it: the file the vault list then offers opens with the new passphrase alone.
/// Regression: only a Lock took back a made key whose `.keyx` was gone, so Change passphrase sealed the vault under a key file nobody had and its file could never be opened again.
/// Owner: app
#[test]
fn a_new_passphrase_never_seals_the_vault_under_a_deleted_key_file() {
    let mut run = opened_at((1400, 1600, 96), Some([7; 32]));
    key_file_made(&mut run);
    key_file_deleted(&mut run);
    back_to_the_vault(&mut run);
    changed(&mut run, false);
    // From the list, and not the Unlock the change opened: that one holds the key it sealed with.
    let copies = listed_vaults(&mut run);
    assert_eq!(copies.len(), 1);
    run.touch(&copies[0]);
    run.typed("a new passphrase");
    run.touch_where(unlock());
    run.rest();
    if run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow))) {
        run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    }
    assert_eq!(run.page(), contents_page(), "{:?}", run.texts());
}
