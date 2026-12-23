//! A key's tick on a wallet's card, pressed as drawn, kept by the vault the wallet came from
//! across a lock, and its untick kept too (03 §7, `main`'s `vault_toggle_tick`).
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press; one that opens a vault works out its key too.

use faraday_strings::EN;

use super::coins_moved::{on_testnet, the_card_from_the_vault, through, wallets};
use super::lock_truth::{after_the_lock_with, press_lock};
use super::{Run, has, with_a_vault_given};
use crate::{AppPress, Press};

/// The tick of the Savings wallet's second key, which no key loaded here gives.
fn second_key(p: &Press) -> bool {
    wallets(|w| matches!(w, faraday_wallets::Press::Tick { key: 1, .. }))(p)
}

/// Whether the card reads a key as checked by the person, the page wheeled through.
fn checked_by_you(run: &mut Run) -> bool {
    let (texts, drawn) = through(run, &second_key);
    assert!(drawn, "the second key's tick is drawn: {texts:?}");
    texts.iter().any(|t| t == EN.keycheck_checked)
}

/// Locks with the vault changed (sealed with no question, the randomness in), and opens the
/// sealed copy again in the next process, given `random`, its wallet's card open.
fn locked_and_opened_again(run: &mut Run, random: [u8; 32]) -> Run {
    press_lock(run);
    let lock = Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Lock,
    )));
    if has(run, &lock) {
        run.touch(&lock);
    }
    let mut next = after_the_lock_with(run, Some(random));
    the_card_from_the_vault(&mut next);
    next
}

/// Invariant: On the device, a key of a wallet from a vault ticked on its card reads Checked by you after a lock that sealed the vault and the vault opened again; unticked, it reads not checked after the next lock and opening too.
/// Regression: The tick lived only in the session, so the lock lost it; or the vault kept only ticks and never an untick, so the key read checked again after the lock though the person had unticked it.
/// Owner: app
#[test]
fn a_keys_tick_and_its_untick_are_kept_by_the_vault_across_a_lock() {
    let mut run = on_testnet(
        with_a_vault_given(
            faraday_testkit::savings_vault().unwrap_or_default(),
            (480, 640, 286),
            None,
        ),
        Some([7; 32]),
    );
    the_card_from_the_vault(&mut run);
    assert!(!checked_by_you(&mut run), "no key is ticked yet");
    run.touch_where(second_key);
    run.rest();
    assert!(checked_by_you(&mut run), "the press ticks the key");
    let mut next = locked_and_opened_again(&mut run, [8; 32]);
    assert!(
        checked_by_you(&mut next),
        "the reopened vault keeps the tick"
    );
    next.touch_where(second_key);
    next.rest();
    assert!(!checked_by_you(&mut next), "the press unticks the key");
    let mut last = locked_and_opened_again(&mut next, [9; 32]);
    assert!(
        !checked_by_you(&mut last),
        "the reopened vault keeps the untick"
    );
}
