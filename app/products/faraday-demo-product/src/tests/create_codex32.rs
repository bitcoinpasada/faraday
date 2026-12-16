//! Make a new wallet's single key backed up as codex32 shares in Faraday Demo, pressed as drawn:
//! New key on the Keys card opens the codex32 cards for the slot, Back there goes by New key's
//! Start back to the Keys card and Cancel comes back to it, as on the device.

use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;

use super::Run;
use crate::Press;

/// A press of the device's wallets area, whatever `is` says of it.
fn create(is: impl Fn(&faraday_create::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Create(FlowPress::Own(c))
            ))) if is(c)
        )
    }
}

/// A press on the codex32 cards, whatever `is` says of it.
fn codex(is: impl Fn(&faraday_codex_shares::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Keys(
                faraday_keys_area::Press::CodexShares(c)
            ))) if is(c)
        )
    }
}

fn next(p: &Press) -> bool {
    codex(|c| *c == faraday_codex_shares::Press::Next)(p)
}

/// A choice on New key's Start card, by its press number.
fn start(index: u8) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Keys(
                faraday_keys_area::Press::KeyGen(FlowPress::Own(faraday_keygen::Press::Start(i)))
            ))) if *i == index
        )
    }
}

fn new_key(p: &Press) -> bool {
    create(|c| *c == faraday_create::Press::KeyOnCard(0))(p)
}

fn settle(run: &mut Run) {
    for _ in 0..10 {
        run.fixtures.advance(100);
        run.settle();
    }
}

fn typing(run: &mut Run, text: &str) {
    for c in text.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    settle(run);
}

/// Whether the Keys card offers New key, the wheel turned to it as a person turns it.
fn offers_new_key(run: &mut Run) -> bool {
    super::wheel_to(run, &new_key);
    run.draws_where(&new_key)
}

/// Make a new wallet opened from Home, its Vault question answered No, a native SegWit single key
/// backed up as codex32 shares, on its Keys card.
fn on_keys() -> Run {
    let mut run = Run::start();
    settle(&mut run);
    run.touch(&Press::App(faraday_online::Press::StartMenu));
    settle(&mut run);
    run.touch_where(&|p| {
        *p == Press::App(faraday_online::Press::Device(faraday_device::Press::Home(
            faraday_home::Press::Make,
        )))
    });
    settle(&mut run);
    run.touch_where(&create(|c| {
        *c == faraday_create::Press::Vault(faraday_present::vault_first::VaultPress::No)
    }));
    settle(&mut run);
    let segwit = faraday_create::NewKind::NativeSegwit.index();
    run.touch_where(&create(move |c| *c == faraday_create::Press::Kind(segwit)));
    settle(&mut run);
    let codex32 = faraday_forms::Form::Codex32.code();
    run.touch_where(&create(move |c| {
        *c == faraday_create::Press::Backup(codex32)
    }));
    settle(&mut run);
    assert!(offers_new_key(&mut run), "the Keys card offers New key");
    run
}

/// Invariant: In Faraday Demo, New key on Make a new wallet's single key backed up as codex32 shares opens the codex32 cards; Back goes a card back, from the first card to New key's Start offering Make codex32 shares as the one way of making the key, beside Type the words of a key already held, and from there lands on the Keys card; Cancel part way lands there too, New key then opening the cards fresh.
/// Regression: The Demo's way back (every Leave turned to Back) left the cards over the wallet's page, or New key on a codex32 backup was refused, so no codex32 card could be reached in the Demo; or Back from the first card skipped New key's Start, which `main` showed answered by the Backup card; or that Start offered no way of a key already held, as `main`'s did.
/// Owner: app
#[test]
fn the_codex32_cards_open_from_make_a_new_wallet_and_come_back_to_keys() {
    let mut run = on_keys();
    run.touch_where(&new_key);
    settle(&mut run);
    assert!(run.draws_where(&next), "the codex32 cards are up");
    run.touch_where(&next);
    typing(&mut run, "demo");
    run.input(Input::Back);
    settle(&mut run);
    assert!(run.draws_where(&next), "one card back, still on the cards");
    run.input(Input::Back);
    settle(&mut run);
    assert!(!run.draws_where(&next), "the cards are down");
    let codex32 = faraday_keygen::Start::Make(faraday_forms::Form::Codex32).index();
    let words = faraday_keygen::Start::Make(faraday_forms::Form::Words).index();
    assert!(run.draws_where(&start(codex32)), "New key's Start");
    assert!(
        !run.draws_where(&start(words)),
        "the Backup card's form is the one way of making the key"
    );
    let typed = faraday_keygen::Start::Type(faraday_forms::Form::Words).index();
    super::wheel_to(&mut run, &start(typed));
    assert!(
        run.draws_where(&start(typed)),
        "the ways of a key already held are offered"
    );
    run.input(Input::Back);
    settle(&mut run);
    assert!(offers_new_key(&mut run), "on the Keys card again");

    let mut run = on_keys();
    run.touch_where(&new_key);
    settle(&mut run);
    run.touch_where(&next);
    typing(&mut run, "half");
    run.touch_where(&next);
    run.touch_where(&codex(|c| *c == faraday_codex_shares::Press::Way(1)));
    run.touch_where(&codex(|c| *c == faraday_codex_shares::Press::Cancel));
    settle(&mut run);
    assert!(!run.draws_where(&next), "Cancel put the cards away");
    assert!(offers_new_key(&mut run), "on the Keys card again");
    run.touch_where(&new_key);
    settle(&mut run);
    let split = codex(|c| matches!(c, faraday_codex_shares::Press::Split(_)));
    super::wheel_to(&mut run, &split);
    assert!(run.draws_where(&split), "New key opens the cards fresh");
}
