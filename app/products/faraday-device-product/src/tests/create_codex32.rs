//! Make a new wallet's single key backed up as codex32 shares, as a person makes it on the
//! device: New key on the Keys card opens the codex32 cards for the slot, the set is made there
//! by typed characters or by the dice's pad, Lock in fills the slot and makes the wallet, and
//! Done lands on its Check with the set named. Back and Cancel return to the Keys card with the
//! slot empty. The typed set is BIP 93's second vector, share D typed back as the device made it.

use faraday_codex_shares::Press as S;
use faraday_create::{NewKind, Press as C};
use faraday_port::event::{Input, Key};

use super::{KeysPress, PublishedPress, Run, caution_up, create_press, has, published};
use crate::{AppPress, Press};

/// The wide display and the Pi's panel.
const SIZES: [(u16, u16, u16); 2] = [(1280, 800, 160), (480, 640, 286)];

/// BIP 93's second vector: shares A and C of the set `name`, 2 of 3, and the share D they make.
const SHARES: [&str; 3] = [
    "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm",
    "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn",
    "ms12namedll4f8jlh4e5vdvuldlfxu2jhdnlsm97xvenrxeg",
];

/// A press on the codex32 cards.
fn sheet(p: S) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::CodexShares(p),
    )))
}

/// The Keys card's New key for the single key's slot.
fn new_key() -> Press {
    create_press(C::KeyOnCard(0))
}

/// Whether the Keys card offers New key, scrolled to as a person scrolls to it.
fn offers_new_key(run: &mut Run) -> bool {
    run.scroll_to(&new_key());
    has(run, &new_key())
}

/// Scrolls to `press` as a person does on the cards: the wheel over the page, and where the
/// worksheet under it pans across and takes the wheel, over the page's margin beside it.
fn wheel_beside(run: &mut Run, size: (u16, u16, u16), press: &Press) {
    run.scroll_to(press);
    for _ in 0..60 {
        if has(run, press) {
            return;
        }
        run.input(Input::Wheel {
            at: faraday_port::values::Point {
                x: i32::from(size.0) - 20,
                y: i32::from(size.1) / 2,
            },
            dx: 0,
            dy: 40,
        });
        for _ in 0..4 {
            run.fixtures.advance(100);
            run.settle();
        }
    }
}

fn shows(run: &Run, want: &str) -> bool {
    run.texts().iter().any(|t| t.contains(want))
}

fn tap(run: &mut Run, press: &Press) {
    run.touch(press);
    run.rest();
}

fn typing(run: &mut Run, text: &str) {
    for c in text.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
}

/// Make a new wallet opened from Home, a native SegWit single key backed up as codex32 shares,
/// on its Keys card.
fn on_keys(size: (u16, u16, u16)) -> Run {
    let mut run = Run::start_at(size.0, size.1, size.2);
    run.watch_text();
    tap(
        &mut run,
        &Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Make,
        ))),
    );
    tap(
        &mut run,
        &create_press(C::Kind(NewKind::NativeSegwit.index())),
    );
    tap(
        &mut run,
        &create_press(C::Backup(faraday_forms::Form::Codex32.code())),
    );
    assert!(offers_new_key(&mut run), "the Keys card offers New key");
    run
}

/// [`on_keys`], New key pressed, the scheme 2 of 3 kept and the identifier `id` typed: the
/// Entropy card, its way chosen by its place.
fn on_the_way(size: (u16, u16, u16), id: &str, way: u8) -> Run {
    let mut run = on_keys(size);
    tap(&mut run, &new_key());
    assert!(has(&run, &sheet(S::Next)), "the codex32 cards are up");
    tap(&mut run, &sheet(S::Next));
    typing(&mut run, id);
    tap(&mut run, &sheet(S::Next));
    tap(&mut run, &sheet(S::Way(way)));
    tap(&mut run, &sheet(S::Next));
    run
}

/// From the strings made: Sheets read, each string typed back as `back` gives it (skipped where
/// it gives none), and Lock in.
fn locked_in(run: &mut Run, back: &[Option<&str>; 3]) {
    tap(run, &sheet(S::Next));
    tap(run, &sheet(S::Next));
    for string in back {
        match string {
            Some(s) => {
                typing(run, &s[3..]);
                tap(run, &sheet(S::Next));
            }
            None => {
                tap(run, &sheet(S::Skip));
                tap(run, &sheet(S::Skip));
            }
        }
    }
    run.scroll_to(&sheet(S::Lock));
    assert!(
        has(run, &sheet(S::Lock)),
        "Lock in is offered once every string is through"
    );
    tap(run, &sheet(S::Lock));
}

/// Invariant: From Home, Make a new wallet's single key backed up as codex32 shares reaches the codex32 cards by New key, and BIP 93's second vector typed there (the data of shares A and C of the set `name`) makes the published strings: A, C and share D, each typed back as the device made it, are taken, and Lock in loads the key, which as a published sample brings the Published words caution with Remove alone. At a wide window and on the Pi's panel.
/// Regression: New key on a codex32 backup was refused ("not yet"), so no codex32 card could be reached from Make a new wallet; or a character went to the wrong share, so the strings made were not the vector's and the typed-back share D was refused.
/// Owner: app
#[test]
fn the_codex32_cards_opened_for_a_wallet_make_bip93s_second_vector() {
    for size in SIZES {
        let mut run = on_the_way(size, "name", 1);
        typing(&mut run, &SHARES[0][9..35]);
        typing(&mut run, &SHARES[1][9..35]);
        locked_in(&mut run, &SHARES.map(Some));
        assert!(caution_up(&run), "the sample key is cautioned");
        assert!(!run.draws_where(published(PublishedPress::Keep)));
    }
}

/// Invariant: The codex32 cards opened from Make a new wallet make the key from rolls pressed on the dice's pad, ten faces a character for the 52 characters of two shares, and Lock in fills the slot and makes the wallet: Done lands on its Check, which names the set by the identifier typed.
/// Regression: The dice's pad is not drawn or not live on the cards opened for a wallet, so the key could be made only by typed characters.
/// Owner: app
#[test]
fn the_codex32_cards_make_the_wallets_key_from_rolls_on_the_pad() {
    // The wide window alone: on the Pi's panel the Enter card's controls under the dice sheet
    // take no press yet (the spec's codex-shares Open line).
    let mut run = on_the_way(SIZES[0], "cash", 0);
    // Two of three: the data of two shares, 26 characters each. Each character: the five dice
    // rolled twice, every pair unequal, so none is struck.
    for _ in 0..52 {
        for face in [1, 2, 1, 2, 1, 2, 1, 2, 1, 2] {
            run.touch(&sheet(S::Face(face)));
        }
    }
    run.rest();
    locked_in(&mut run, &[None, None, None]);
    assert!(
        has(&run, &sheet(S::Next)),
        "the Made card's Done: {:?}",
        run.texts()
    );
    tap(&mut run, &sheet(S::Next));
    assert!(!has(&run, &sheet(S::Next)), "the codex32 cards are down");
    assert!(
        shows(&run, "codex32 cash · 2 of 3"),
        "Check names the set: {:?}",
        run.texts()
    );
}

/// Invariant: Back on the codex32 cards opened from Make a new wallet goes a card back, and from the first card lands on the Keys card with New key offered again; Cancel part way lands there too, and New key then opens the cards fresh on their first card. At a wide window and on the Pi's panel.
/// Regression: Cancel leaves the person on a bare New key page, or Back from the first card leaves the worksheet up over the wallet's page, so the slot cannot be filled.
/// Owner: app
#[test]
fn back_and_cancel_on_the_codex32_cards_return_to_the_keys_card() {
    for size in SIZES {
        let mut run = on_keys(size);
        tap(&mut run, &new_key());
        tap(&mut run, &sheet(S::Next));
        typing(&mut run, "cash");
        run.input(Input::Back);
        run.rest();
        assert!(
            has(&run, &sheet(S::Next)),
            "one card back, still on the cards"
        );
        run.input(Input::Back);
        run.rest();
        assert!(!has(&run, &sheet(S::Next)), "the cards are down");
        assert!(offers_new_key(&mut run), "on the Keys card again");

        // Part way: the identifier typed and the way chosen.
        let mut run = on_keys(size);
        tap(&mut run, &new_key());
        tap(&mut run, &sheet(S::Next));
        typing(&mut run, "half");
        tap(&mut run, &sheet(S::Next));
        tap(&mut run, &sheet(S::Way(1)));
        tap(&mut run, &sheet(S::Cancel));
        assert!(!has(&run, &sheet(S::Next)), "Cancel put the cards away");
        assert!(offers_new_key(&mut run), "on the Keys card again");

        // On the Enter card, characters typed: its Cancel is reached as a person scrolls to it.
        let mut run = on_the_way(size, "deep", 1);
        typing(&mut run, &SHARES[0][9..20]);
        wheel_beside(&mut run, size, &sheet(S::Cancel));
        assert!(
            has(&run, &sheet(S::Cancel)),
            "the Enter card's Cancel at {size:?}"
        );
        tap(&mut run, &sheet(S::Cancel));
        assert!(!has(&run, &sheet(S::Next)), "Cancel put the cards away");
        assert!(offers_new_key(&mut run), "on the Keys card again");
        tap(&mut run, &new_key());
        let split = |p: &Press| {
            matches!(
                p,
                Press::App(AppPress::Device(faraday_device::Press::Keys(
                    KeysPress::CodexShares(S::Split(_))
                )))
            )
        };
        run.scroll_where(split);
        assert!(
            run.draws_where(split),
            "New key opens the cards fresh, on the scheme"
        );
    }
}

/// Shares A and C of a 2-of-3 set `hand` of the 16-byte seed 5a5a…5a, which no sample uses, as a
/// person who made the set by hand would have them written.
const HAND_MADE: [&str; 2] = [
    "ms12handannnnnnnnnnnnnnnnnnnnnnnnnnz469mdue22sgh",
    "ms12handc7ehtd2yc7ehtd2yc7ehtd2yc7whzczpgggnt640",
];

/// Invariant: On the codex32 cards opened from Make a new wallet, shares made by hand go on to Add a key's codex32 form, and the strings typed there whole (each then Add share) load the key, which fills the single key's slot: Make a new wallet's page is up again and goes on to its Check. At a wide window and on the Pi's panel.
/// Regression: Shares made by hand were typed on an Add a key that had forgotten the slot, so the key loaded on a bare page and the wallet was never made from it.
/// Owner: app
#[test]
fn shares_made_by_hand_are_typed_for_the_slot_and_make_the_wallet() {
    for size in SIZES {
        let mut run = on_the_way(size, "hand", 2);
        assert!(!has(&run, &sheet(S::Next)), "the codex32 cards are down");
        let part = Press::App(AppPress::Device(faraday_device::Press::Keys(
            KeysPress::AddKey(faraday_add_key::Press::Part),
        )));
        for string in HAND_MADE {
            typing(&mut run, string);
            tap(&mut run, &part);
        }
        let create = faraday_create::ANCHORS[0];
        assert_eq!(
            run.page(),
            (create.scope, create.n),
            "Make a new wallet is up again at {size:?}: {:?}",
            run.texts()
        );
        let descriptor = create_press(C::Descriptor);
        run.scroll_to(&descriptor);
        assert!(
            has(&run, &descriptor),
            "the wallet is made, on its Check at {size:?}: {:?}",
            run.texts()
        );
    }
}
