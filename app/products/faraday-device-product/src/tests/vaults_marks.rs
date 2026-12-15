//! Vaults' list with one vault open: the session pane's rows carry what the vault holds ("In a
//! vault", "Words in a vault", "Not saved") and Save under a key not saved, which saves it into the
//! vault; each vault file's card offers View contents while it is open and Unlock while it is
//! locked. The small panel draws no pane, so no marks and no Save; a key no vault can hold (a
//! master xprv alone) has no Save, and with two vaults open there are no marks. A wallet not saved
//! has its Save too, which writes it into the vault.

#![cfg(test)]

use faraday_pass_field::{Press as PassPress, Which};
use faraday_port::event::{Input, Key};
use faraday_present::{FlowPress, SessionPress};
use faraday_strings::EN;
use faraday_vault_contents::Press as Contents;
use faraday_vault_list::Press as ListPress;

use super::{
    KeysPress, ORDINARY, ORDINARY_TOO, Run, contents, key_typed_on, open_keys_page, open_the_vault,
    with_a_vault, with_the_vault,
};
use crate::{AppPress, Press};

const WIDE: (u16, u16, u16) = (1366, 768, 96);
const SMALL: (u16, u16, u16) = (480, 640, 286);

fn is_save(p: &Press) -> bool {
    matches!(
        p,
        Press::Vaults(faraday_vaults::Press::List(ListPress::SaveKey(..)))
    )
}

fn is_wallet_save(p: &Press) -> bool {
    matches!(
        p,
        Press::Vaults(faraday_vaults::Press::List(ListPress::SaveWallet(_)))
    )
}

/// The text drawn on the pane's row of the only wallet.
fn wallet_row(run: &Run) -> Vec<String> {
    let hit = run
        .runtime
        .hits()
        .iter()
        .find(|h| {
            matches!(
                &h.press,
                Press::Vaults(faraday_vaults::Press::List(ListPress::Session(
                    SessionPress::Wallet(_)
                )))
            )
        })
        .expect("the wallet's row is drawn");
    let ink = run.runtime.seen().ink;
    faraday_app_test::ink_in(ink, (hit.rect.x, hit.rect.y, hit.rect.w, hit.rect.h)).0
}

fn list(press: ListPress) -> Press {
    Press::Vaults(faraday_vaults::Press::List(press))
}

/// Each Save the top layer draws.
fn saves(run: &Run) -> Vec<Press> {
    let hits = run.runtime.hits();
    let top = hits.iter().map(|h| h.layer).max();
    let mut out: Vec<Press> = Vec::new();
    for h in hits
        .iter()
        .filter(|h| Some(h.layer) == top && is_save(&h.press))
    {
        if !out.contains(&h.press) {
            out.push(h.press.clone());
        }
    }
    out
}

/// The text drawn on the pane's row of the key `save` is the Save of.
fn row_of(run: &Run, save: &Press) -> Vec<String> {
    let Press::Vaults(faraday_vaults::Press::List(ListPress::SaveKey(id, _))) = save else {
        panic!("not a Save");
    };
    let row = list(ListPress::Session(SessionPress::Key(*id)));
    let hit = run
        .runtime
        .hits()
        .iter()
        .find(|h| h.press == row)
        .expect("the key's row is drawn");
    let ink = run.runtime.seen().ink;
    faraday_app_test::ink_in(ink, (hit.rect.x, hit.rect.y, hit.rect.w, hit.rect.h)).0
}

/// A master xprv no one has published (of 16 seed bytes made for this test), typed in on Add a
/// key's xprv form and loaded.
pub(super) fn xprv_typed_on(run: &mut Run) {
    const XPRV: &str = "xprv9s21ZrQH143K2nv2QAYMt34gTxJRiMqiT2vz2j72Xcq4fiEwi59SKYWx5Y4b5p2jHH6X6f9gv588KHJBCerVkujcG3akF5haiYFSThKuLW3";
    open_keys_page(run, faraday_kernel::Tool::AddKey);
    let way = |w| {
        Press::App(AppPress::Device(faraday_device::Press::Keys(
            KeysPress::AddKey(faraday_add_key::Press::Ways(w)),
        )))
    };
    let other = way(faraday_ways_in::Press::OtherForms);
    if run.draws_where(|p| *p == other) {
        run.scroll_to(&other);
        run.touch(&other);
        run.rest();
    }
    let xprv = way(faraday_ways_in::Press::Form(
        faraday_forms::Form::Xprv.code(),
    ));
    run.scroll_to(&xprv);
    run.touch(&xprv);
    run.rest();
    for c in XPRV.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    let add = Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::AddKey(faraday_add_key::Press::Recover),
    )));
    run.scroll_to(&add);
    run.touch(&add);
    run.rest();
}

fn opens_a_file(p: &Press) -> bool {
    matches!(
        p,
        Press::Vaults(faraday_vaults::Press::List(ListPress::Open(_)))
    )
}

/// The test vault unlocked by its passphrase on a display of `size`, its Load sheet declined.
fn unlocked_at(size: (u16, u16, u16)) -> Run {
    unlocked(vaults_at(size))
}

/// The test vault of `run`, on Vaults' list, unlocked by its passphrase, its Load sheet declined.
fn unlocked(mut run: Run) -> Run {
    open_the_vault(&mut run);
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
    if run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow))) {
        run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    }
    run.rest();
    run
}

/// The test vault in Files on a display of `size`, on Vaults' list.
fn vaults_at(size: (u16, u16, u16)) -> Run {
    let mut run = with_the_vault(size);
    to_vaults(&mut run);
    run
}

/// Vaults' list, from the navigation where it is drawn, else from Home's place.
fn to_vaults(run: &mut Run) {
    let open = Press::App(AppPress::Open(crate::Page::Vaults(
        faraday_vaults::Page::Vaults,
    )));
    if run.draws_where(|p| *p == open) {
        run.touch(&open);
    } else {
        // The small panel has no navigation: Back to Home, then its Vaults.
        let place = Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Vaults),
        )));
        for _ in 0..4 {
            if run.draws_where(|p| *p == place) {
                break;
            }
            run.input(faraday_port::event::Input::Back);
            run.rest();
        }
        run.touch(&place);
    }
    run.rest();
    run.watch_text();
}

fn shows(run: &Run, line: &str) -> bool {
    run.texts().iter().any(|t| t == line)
}

/// Invariant: With one vault open, a key loaded after it reads "Not saved" on its row of Vaults' pane with Save under it; Save writes the key into the vault, so the row reads "In a vault" and Save goes.
/// Regression: The marks drawn by no one, Save routed nowhere, or the marks not read again after the save, so the key kept reading "Not saved" with its Save.
/// Owner: app
#[test]
fn save_under_a_key_not_saved_puts_it_in_the_open_vault() {
    let mut run = key_typed_on(unlocked_at(WIDE), ORDINARY);
    to_vaults(&mut run);
    assert_eq!(run.page().0, "vaults.Vaults");
    assert!(shows(&run, EN.session_mark_not_saved), "{:?}", run.texts());
    assert!(!shows(&run, EN.session_mark_in_a_vault));
    run.touch_where(is_save);
    run.rest();
    assert!(!run.draws_where(is_save), "Save goes once the key is saved");
    assert!(shows(&run, EN.session_mark_in_a_vault), "{:?}", run.texts());
    assert!(!shows(&run, EN.session_mark_not_saved));
    // The key's row keeps its own press: it opens the key's details.
    let key = run
        .runtime
        .hits()
        .iter()
        .find(|h| {
            matches!(
                &h.press,
                Press::Vaults(faraday_vaults::Press::List(ListPress::Session(
                    SessionPress::Key(_)
                )))
            )
        })
        .map(|h| h.press.clone());
    assert!(key.is_some(), "the key's row keeps its press");
}

fn is_lock(p: &Press) -> bool {
    matches!(
        p,
        Press::Vaults(faraday_vaults::Press::List(ListPress::Lock(_)))
    )
}

/// Invariant: An open vault's card on Vaults' list offers Lock beside View contents, and its press asks the app's Lock on the Lock sheet, which names that vault under Kept; a locked vault's card offers no Lock.
/// Regression: The card drew no Lock, as no press of a vault page reached the app's Lock, so a vault was locked only from Files' menu or the bar.
/// Owner: app
#[test]
fn an_open_vaults_card_locks_through_the_lock_sheet() {
    let run = vaults_at(WIDE);
    assert!(!run.draws_where(is_lock), "a locked vault has no Lock");
    let mut run = key_typed_on(unlocked(run), ORDINARY);
    to_vaults(&mut run);
    assert!(run.draws_where(is_lock), "{:?}", run.texts());
    assert_eq!(run.sheets(), 0);
    run.touch_where(is_lock);
    run.rest();
    assert_eq!(
        run.sheets(),
        1,
        "the Lock sheet asks first: {:?}",
        run.texts()
    );
    assert!(
        run.texts()
            .join(" ")
            .contains(EN.vaults_lock_sealed_already),
        "the sheet keeps the open vault: {:?}",
        run.texts()
    );
}

/// Invariant: With one read-only vault open (a newer format), a key loaded after it reads "Not saved" on its row of Vaults' pane with no Save under it: the vault takes no record.
/// Regression: Save was drawn under a key whose one open vault is read-only, and its press was refused after the gate; nothing held "none on a read-only vault", as no product test could open a read-only vault.
/// Owner: app
#[test]
fn a_read_only_vault_offers_no_save() {
    let mut run = with_a_vault(faraday_testkit::read_only_vault().unwrap_or_default(), WIDE);
    to_vaults(&mut run);
    let mut run = key_typed_on(unlocked(run), ORDINARY);
    to_vaults(&mut run);
    assert_eq!(run.page().0, "vaults.Vaults");
    assert!(shows(&run, EN.session_mark_not_saved), "{:?}", run.texts());
    assert!(!run.draws_where(is_save), "no Save into a read-only vault");
}

/// Invariant: With no vault open, Vaults' pane carries no vault marks and no Save, and the locked vault's card offers Unlock, which opens Unlock.
/// Regression: Marks or Save drawn with no vault to save into, or the card's button routed nowhere.
/// Owner: app
#[test]
fn a_locked_vault_gives_no_marks_and_its_card_unlocks() {
    let mut run = key_typed_on(vaults_at(WIDE), ORDINARY);
    to_vaults(&mut run);
    assert!(!run.draws_where(is_save));
    assert!(!shows(&run, EN.session_mark_not_saved));
    assert!(
        shows(&run, EN.vault_locked_not_written),
        "{:?}",
        run.texts()
    );
    assert!(shows(&run, EN.vault_unlock));
    run.touch_where(opens_a_file);
    run.rest();
    let unlock = faraday_vaults::ANCHORS[1];
    assert_eq!(run.page(), (unlock.scope, unlock.n));
}

/// Invariant: An open vault's card offers View contents, which opens its contents again.
/// Regression: The card of an open vault still offers Unlock, or its View contents opens Unlock again over an open vault.
/// Owner: app
#[test]
fn an_open_vaults_card_offers_view_contents() {
    let mut run = unlocked_at(WIDE);
    // Back from the contents Unlock opened is the list.
    run.input(faraday_port::event::Input::Back);
    run.rest();
    run.watch_text();
    assert_eq!(run.page().0, "vaults.Vaults");
    assert!(shows(&run, EN.vault_view_contents), "{:?}", run.texts());
    assert!(!shows(&run, EN.vault_unlock));
    run.touch_where(opens_a_file);
    run.rest();
    assert!(
        run.draws_where(contents(|_| true)),
        "View contents shows the vault's contents"
    );
}

/// Invariant: On the small panel Vaults' list draws no pane, so no vault marks and no Save, and the open vault is a card in the one column, with View contents that opens the file.
/// Regression: Save drawn on the small panel by the list itself, outside the session pane.
/// Owner: app
#[test]
fn the_small_panel_draws_no_save() {
    let mut run = key_typed_on(unlocked_at((480, 640, 286)), ORDINARY);
    to_vaults(&mut run);
    assert!(!run.draws_where(is_save));
    assert!(!shows(&run, EN.session_mark_not_saved));
    assert!(run.draws_where(opens_a_file));
    assert!(shows(&run, EN.vault_view_contents));
}

/// Invariant: With one writable vault open, a key loaded from a master xprv alone, which no vault key record can hold, reads "Not saved" on its row with no Save under it, while a words key beside it keeps its Save, which saves it.
/// Regression: Save drawn under every key not saved, so the xprv key's Save made no record and its press did nothing.
/// Owner: app
#[test]
fn a_key_of_an_xprv_alone_reads_not_saved_with_no_save() {
    let mut run = key_typed_on(unlocked_at(WIDE), ORDINARY);
    xprv_typed_on(&mut run);
    to_vaults(&mut run);
    let not_saved = |run: &Run| {
        run.texts()
            .iter()
            .filter(|t| *t == EN.session_mark_not_saved)
            .count()
    };
    assert_eq!(not_saved(&run), 2, "{:?}", run.texts());
    assert_eq!(saves(&run).len(), 1, "only the words key has Save");
    run.touch_where(is_save);
    run.rest();
    assert!(!run.draws_where(is_save), "no Save is left");
    assert!(shows(&run, EN.session_mark_in_a_vault), "{:?}", run.texts());
    assert_eq!(not_saved(&run), 1, "the xprv key keeps its mark");
}

/// Invariant: Save under a key with a BIP-39 passphrase writes its words without the passphrase: that key's own row then reads "Words in a vault" with no Save, and the same words' key without a passphrase reads "In a vault".
/// Regression: Save wrote the key's passphrase into the vault, which the person was never asked for, so the passphrase key read "In a vault".
/// Owner: app
#[test]
fn a_passphrase_keys_save_writes_its_words_alone() {
    let mut run = key_typed_on(unlocked_at(WIDE), ORDINARY);
    to_vaults(&mut run);
    let plain = saves(&run);
    assert_eq!(plain.len(), 1, "the typed key's Save");
    super::vanity_finds_on_passphrase(&mut run, 0);
    run.touch(&super::vanity_press(faraday_vanity::Press::Use));
    run.rest();
    to_vaults(&mut run);
    let pass = saves(&run)
        .into_iter()
        .find(|p| !plain.contains(p))
        .expect("the passphrase key's Save");
    run.touch(&pass);
    run.rest();
    run.watch_text();
    let row = row_of(&run, &pass);
    assert!(
        row.iter().any(|t| t == EN.session_mark_words_in_a_vault),
        "{row:?}"
    );
    assert!(!row.iter().any(|t| t == EN.session_mark_in_a_vault));
    assert!(!run.draws_where(is_save), "no Save is left");
    let other = row_of(&run, &plain[0]);
    assert!(
        other.iter().any(|t| t == EN.session_mark_in_a_vault),
        "{other:?}"
    );
}

/// Invariant: With two vaults open, Vaults' pane draws no vault marks and no Save, though a key not in either is loaded: neither vault is the one to save into.
/// Regression: The marks read the first open vault, so Save wrote into whichever vault was opened first.
/// Owner: app
#[test]
fn two_open_vaults_give_no_marks() {
    // The test vault in Files with randomness given from the start, to make the second vault.
    let mut fixtures = faraday_fixture_adapters::Fixtures::device(std::path::Path::new(""));
    fixtures.display_of(WIDE.0, WIDE.1, WIDE.2);
    fixtures.randomness([9; 32]);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: Vec::new(),
        outbox: vec![(
            faraday_text::Text::of("test.kdbx"),
            faraday_port::bytes::Bytes::new(faraday_testkit::test_vault().unwrap_or_default()),
        )],
        kept: Vec::new(),
    });
    let mut run = Run {
        runtime: faraday_runtime::Runtime::new(
            crate::Device,
            std::sync::Arc::new(super::NoWake),
            faraday_runtime::Workers::Inline,
        ),
        fixtures,
        last: Vec::new(),
        size: (WIDE.0, WIDE.1),
    };
    run.settle();
    to_vaults(&mut run);
    let mut run = key_typed_on(unlocked(run), ORDINARY);
    to_vaults(&mut run);
    assert!(run.draws_where(is_save), "one vault open: Save");
    run.touch(&list(ListPress::Create));
    run.rest();
    let pass_box = |which| {
        list(ListPress::Flow(FlowPress::Own(
            faraday_vault_list::CreatePress::Pass(0, PassPress::Box(which)),
        )))
    };
    for which in [Which::First, Which::Again] {
        run.touch(&pass_box(which));
        for c in "correct horse".chars() {
            run.input(Input::Key(Key::Char(c)));
        }
    }
    run.touch(&list(ListPress::Flow(FlowPress::continue_hit())));
    run.rest();
    let unlock = faraday_vaults::ANCHORS[1];
    assert_eq!(
        run.page(),
        (unlock.scope, unlock.n),
        "the made vault's Unlock: {:?}",
        run.texts()
    );
    run.typed("correct horse");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.rest();
    if run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow))) {
        run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
        run.rest();
    }
    // Back from the contents Unlock opened, both vaults' tabs over it, is the list.
    run.input(Input::Back);
    run.rest();
    run.watch_text();
    assert_eq!(run.page().0, "vaults.Vaults", "{:?}", run.texts());
    assert_eq!(
        run.texts()
            .iter()
            .filter(|t| *t == EN.vault_view_contents)
            .count(),
        2,
        "both vaults are open: {:?}",
        run.texts()
    );
    assert!(!run.draws_where(is_save));
    assert!(!shows(&run, EN.session_mark_not_saved), "{:?}", run.texts());
    assert!(!shows(&run, EN.session_mark_in_a_vault));
}

/// Invariant: With one vault open, a wallet made after it reads "Not saved" on its row of Vaults' pane with Save under it; Save writes the wallet into the vault, so its row reads "In a vault" and its Save goes.
/// Regression: A wallet's row carried its mark with no Save, or Save sent nothing the vault owner answered, so a wallet could not be saved from Vaults.
/// Owner: app
#[test]
fn save_under_a_wallet_not_saved_puts_it_in_the_open_vault() {
    let mut run = super::making_a_wallet_on(key_typed_on(unlocked_at(WIDE), ORDINARY));
    let forward = super::create_flow(FlowPress::continue_hit());
    for _ in 0..2 {
        run.scroll_to(&forward);
        run.touch(&forward);
        run.rest();
    }
    to_vaults(&mut run);
    assert_eq!(run.page().0, "vaults.Vaults");
    let row = wallet_row(&run);
    assert!(
        row.iter().any(|t| t == EN.session_mark_not_saved),
        "{row:?}"
    );
    assert!(run.draws_where(is_wallet_save), "{:?}", run.texts());
    run.touch_where(is_wallet_save);
    run.rest();
    assert!(
        !run.draws_where(is_wallet_save),
        "Save goes once the wallet is saved"
    );
    let row = wallet_row(&run);
    assert!(
        row.iter().any(|t| t == EN.session_mark_in_a_vault),
        "{row:?}"
    );
}

/// Invariant: A locked vault file kept in the Outbox alone, made and never written, reads "Locked · not written yet" on its card, on a wide window and on the small panel; once copied from a stick it reads "Locked" with its currency "On {stick} · current", and the Lock is the open vault's alone.
/// Regression: The card of a locked vault read "Locked" whatever the file's bytes were, so a vault only in the Outbox, which a power-off loses, looked as safe as one on a stick (`main`'s `list_compact` read "Locked · not written yet", and its currency line was drawn on every card).
/// Owner: app
#[test]
fn a_locked_card_says_where_its_file_stands() {
    for size in [WIDE, SMALL] {
        let run = vaults_at(size);
        assert!(
            shows(&run, EN.vault_locked_not_written),
            "{size:?}: {:?}",
            run.texts()
        );
        assert!(!run.draws_where(is_lock), "a locked vault has no Lock");
    }
    let (mut run, _kit) = super::vault_add_answer::with_files("currency", &[]);
    to_vaults(&mut run);
    assert!(!shows(&run, EN.vault_locked_not_written));
    let on = faraday_strings::fill(EN.vaults_on_current, &["stick"]);
    assert!(
        shows(&run, &format!("{} \u{b7} {on}", EN.vault_locked)),
        "{:?}",
        run.texts()
    );
}

/// Invariant: An open vault's card says "Open" with its currency under it where nothing is changed ("Never written" for a file in the Outbox), and with a change says "Open · 1 unsaved change", then "Open · 2 unsaved changes" as each key is saved into it, and no currency line.
/// Regression: The card of an open vault said "Open" and nothing more, so a vault with edits only a seal would write looked like one with none, and `main`'s count of unsaved changes and its currency line were not drawn anywhere on the list.
/// Owner: app
#[test]
fn an_open_card_counts_its_unsaved_changes_and_names_its_currency() {
    let mut run = unlocked_at(WIDE);
    run.input(Input::Back);
    run.rest();
    run.watch_text();
    let never = format!(
        "{} \u{b7} {}",
        EN.vault_open_button, EN.vaults_never_written
    );
    assert!(shows(&run, &never), "{:?}", run.texts());
    let mut run = key_typed_on(run, ORDINARY);
    to_vaults(&mut run);
    run.touch_where(is_save);
    run.rest();
    assert!(
        shows(&run, "Open \u{b7} 1 unsaved change"),
        "{:?}",
        run.texts()
    );
    assert!(!shows(&run, &never));
    let mut run = key_typed_on(run, ORDINARY_TOO);
    to_vaults(&mut run);
    run.touch_where(is_save);
    run.rest();
    assert!(
        shows(&run, "Open \u{b7} 2 unsaved changes"),
        "{:?}",
        run.texts()
    );
}

/// Invariant: A vault open from a copy of a stick's file reads "Open" with "On {stick} · current" under it on its card, until it has changes.
/// Regression: The card drew no currency line, so a vault whose bytes a stick holds read the same as one in the Outbox alone.
/// Owner: app
#[test]
fn an_open_card_names_the_stick_that_holds_its_bytes() {
    let (mut run, _kit) = super::vault_add_answer::with_files("open-currency", &[]);
    to_vaults(&mut run);
    let mut run = unlocked(run);
    run.input(Input::Back);
    run.rest();
    run.watch_text();
    let on = faraday_strings::fill(EN.vaults_on_current, &["stick"]);
    assert!(
        shows(&run, &format!("{} \u{b7} {on}", EN.vault_open_button)),
        "{:?}",
        run.texts()
    );
}

/// Invariant: On the small panel an open vault's card is drawn in the one column with View contents and Lock, and the Lock asks first on the Lock sheet, which keeps the vault.
/// Regression: The small panel and the Pi drew the vault as a row with one press, so Lock was reachable there only from Files' menu and the bar.
/// Owner: app
#[test]
fn the_small_panels_vault_card_locks() {
    let mut run = key_typed_on(unlocked_at(SMALL), ORDINARY);
    to_vaults(&mut run);
    assert!(run.draws_where(is_lock), "{:?}", run.texts());
    assert!(shows(&run, EN.vault_view_contents));
    assert_eq!(run.sheets(), 0);
    run.touch_where(is_lock);
    run.rest();
    assert_eq!(run.sheets(), 1, "{:?}", run.texts());
    assert!(
        run.texts()
            .join(" ")
            .contains(EN.vaults_lock_sealed_already),
        "{:?}",
        run.texts()
    );
}

/// Invariant: Adding the same text file to the open vault a second time says it is already in the vault and adds nothing: the vault's card still counts one unsaved change.
/// Regression: `main` kept a note of the same text again for each press, and Add to vault's answer said nothing of a file the vault held.
/// Owner: app
#[test]
fn a_file_already_in_the_vault_says_so_and_adds_nothing() {
    let (mut run, _kit) =
        super::vault_add_answer::with_files("twice", &[("shopping.txt", b"milk and eggs\n")]);
    super::vault_add_answer::unlocked(&mut run);
    super::vault_add_answer::add(&mut run);
    let held = faraday_text::Text::fill(EN.vaults_file_already_in_vault, &["shopping.txt"]);
    assert!(!run.texts().join(" ").contains(held.as_str()));
    super::vault_add_answer::add(&mut run);
    // The first answer is still up (`TOAST_SHOW_MS`, 4000 ms): the second comes up behind it.
    run.fixtures.advance(4100);
    run.settle();
    run.rest();
    run.watch_text();
    assert!(
        run.texts().join(" ").contains(held.as_str()),
        "{:?}",
        run.texts()
    );
    to_vaults(&mut run);
    assert!(
        shows(&run, "Open \u{b7} 1 unsaved change"),
        "nothing was added the second time: {:?}",
        run.texts()
    );
}
