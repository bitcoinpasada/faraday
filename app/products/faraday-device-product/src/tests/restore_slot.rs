//! Restore's open slot, pressed as drawn: a way in over the slot opens Add a key for it, the seed
//! typed there comes back to the slot, and the wallet made from it goes through Check to Done
//! (`docs/WALLETS.md` §2, §11: Restore).

use faraday_port::event::{Input, Key};
use faraday_present::{FlowPress, Pressed as _};
use faraday_strings::EN;

use super::{ORDINARY, Run, go_to, has, home_press};
use crate::{AppPress, Press};

/// The page Restore draws on.
const RESTORE: (&str, u32) = ("restore.Restore", 0);

/// A press of Restore's own controls.
fn restore(p: faraday_restore::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Restore(FlowPress::Own(p)),
    )))
}

/// Type the words over the open slot.
fn words_way() -> Press {
    restore(faraday_restore::Press::Ways(faraday_ways_in::Press::Form(
        faraday_forms::Form::Words.code(),
    )))
}

/// Home's Restore where Home draws it (the wide window's bar), else Restore's tile on the Tools
/// catalog.
fn open_restore(run: &mut Run) {
    let home = home_press(faraday_home::Press::Restore);
    if has(run, &home) {
        run.touch(&home);
    } else {
        go_to(
            run,
            faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
            faraday_home::Place::Tools,
        );
        run.touch(&Press::App(AppPress::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Catalog(faraday_kernel::Tool::RestoreWallet),
        ))));
    }
    run.rest();
    assert_eq!(run.page(), RESTORE, "Restore opens");
}

/// Restore opened on a panel of `size`, a single key of native SegWit chosen and I have the
/// seed pressed: on Keys, its one slot open.
fn at_the_slot(size: (u16, u16, u16)) -> Run {
    let mut run = Run::start_at(size.0, size.1, size.2);
    run.watch_text();
    open_restore(&mut run);
    run.touch(&restore(faraday_restore::Press::Kind(0)));
    run.rest();
    run.touch(&restore(faraday_restore::Press::Seeds));
    run.rest();
    run
}

/// `words` typed on Add a key and its Add pressed.
fn add_words(run: &mut Run, words: &str) {
    for c in words.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    run.touch_where(|p| p.kind() == "faraday-add-key.Add");
    run.rest();
}

/// The container's Continue, on whatever card it stands.
fn onward(run: &mut Run) {
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
}

/// Invariant: Type the words over Restore's open slot opens Add a key for the slot; the seed added there comes back to Restore, which fills the slot, offers Make the wallet, and makes the wallet: Check shows its first addresses, It matches opens Done, and Done's Wallets leaves Restore. On the small panel and a wide window.
/// Regression: The slot's ask of Add a key is dropped by the device, or Add a key's key ends its page and never reaches the slot, so a wallet cannot be restored from its seeds on the device.
/// Owner: app
#[test]
fn a_seed_typed_for_the_slot_fills_it_and_the_wallet_is_made() {
    for size in [(480, 640, 286), (1600, 700, 160)] {
        let mut run = at_the_slot(size);
        assert_eq!(run.page(), RESTORE);
        assert!(
            has(&run, &words_way()),
            "the open slot draws Type the words"
        );
        run.touch(&words_way());
        run.rest();
        assert_ne!(run.page(), RESTORE, "Add a key opens for the slot");
        add_words(&mut run, ORDINARY);
        assert_eq!(run.page(), RESTORE, "the key goes back to Restore");
        assert!(
            !has(&run, &words_way()),
            "the slot is filled: no way in over it"
        );
        onward(&mut run);
        assert!(
            run.texts().iter().any(|t| t == EN.restore_first_addresses),
            "Check shows the wallet's first addresses"
        );
        onward(&mut run);
        let wallets = restore(faraday_restore::Press::Then(faraday_restore::Then::Wallets));
        assert!(has(&run, &wallets), "Done offers Wallets");
        run.touch(&wallets);
        run.rest();
        assert_ne!(run.page(), RESTORE, "Wallets leaves Restore");
    }
}

/// Invariant: Done's Back up this wallet and Another wallet from these seeds each leave Restore for the page they name, as Wallets does.
/// Regression: Done's Back up or Another is dropped on the way up, so the wallet just restored cannot be backed up or a sibling made from its seeds.
/// Owner: app
#[test]
fn dones_back_up_and_another_leave_restore() {
    for (then, name) in [
        (faraday_restore::Then::BackUp, "Back up"),
        (faraday_restore::Then::Another, "Another wallet"),
    ] {
        let mut run = at_the_slot((480, 640, 286));
        run.touch(&words_way());
        run.rest();
        add_words(&mut run, ORDINARY);
        onward(&mut run);
        onward(&mut run);
        let press = restore(faraday_restore::Press::Then(then));
        assert!(has(&run, &press), "Done offers {name}");
        run.touch(&press);
        run.rest();
        assert_ne!(run.page(), RESTORE, "{name} leaves Restore");
    }
}

/// Invariant: Add a key opened for Restore's slot is left by Back or by Escape back to Restore with the slot still open, and the slot asks again: the seed then typed fills it.
/// Regression: Leaving Add a key opened for a slot strands the person off Restore, or ends the slot's ask so the next press of a way in reaches nothing.
/// Owner: app
#[test]
fn back_or_escape_from_the_slots_add_a_key_returns_to_the_open_slot() {
    let mut run = at_the_slot((480, 640, 286));
    for out in [Input::Back, Input::Key(Key::Escape)] {
        run.touch(&words_way());
        run.rest();
        assert_ne!(run.page(), RESTORE, "Add a key opens for the slot");
        run.input(out);
        run.rest();
        assert_eq!(run.page(), RESTORE, "leaving Add a key returns to Restore");
        assert!(has(&run, &words_way()), "the slot is still open");
    }
    run.touch(&words_way());
    run.rest();
    add_words(&mut run, ORDINARY);
    assert_eq!(run.page(), RESTORE);
    assert!(!has(&run, &words_way()), "the slot is filled");
}
