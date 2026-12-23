//! The wallet confirmation sheet of Make a new wallet on the small panel: a wallet of three keys
//! the session holds back stands on its sheet taller than the panel, and the wheel takes the
//! sheet's body up to its hold.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press.

use faraday_create::{NewKind, Press as C};
use faraday_present::Pressed as _;
use faraday_strings::EN;

use super::wallet_card::card;
use super::{AppPress, Press, Run, create_press, go_to, has};

/// The three keys of a 2 of 3 native SegWit multisig, each with its origin, as a cosigner
/// would hand them over.
const KEYS: [&str; 3] = [
    "[bf459b98/48h/0h/1h/2h]xpub6FQezqvpgNUXX9wRvk37K6g5dwYsmZPxFg5uYGtpz35WdL86WkZCjnm8kmZLAe1vLBPdKMFChtToM8dMJyN6wMJHCBYHbwTnTuL547nv6Me",
    "[c0344c97/48h/0h/1h/2h]xpub6E9RC8Vah1XEE7R9rLQMDaVpa2sLeSTKHbbyo1W9Tgy6GMKCJhkkDDX5VQ6ZUyidihv6Ky63PCXxpYbnMidLxfnyCLaFKunMXZrD3hz9Vbu",
    "[3596be95/48h/0h/1h/2h]xpub6DoQGQA3oRyQNKXDFQ8PEKta8oQaAb2sx9Pt7m5nQHt5ceT1eFJbX9fRwcgLZqWCih4Yu81pgRnFvc8vmhhZgGZWmt86qGFKQTjYYqk7zUw",
];

/// Make a new wallet on its Keys card of a multisig, the three cosigners' keys typed into their
/// slots and the wallet made: the session holds it back for its sheet.
fn held_for_its_sheet(w: u16, h: u16, dpi: u16) -> Run {
    let mut run = Run::start_at(w, h, dpi);
    run.watch_text();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    run.rest();
    run.touch(&create_press(C::Vault(
        faraday_present::vault_first::VaultPress::No,
    )));
    run.rest();
    run.touch(&create_press(C::Kind(NewKind::Multi.index())));
    run.rest();
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
    for (slot, text) in (0u8..).zip(KEYS) {
        let open = create_press(C::XpubOpen(slot));
        run.scroll_to(&open);
        assert!(
            has(&run, &open),
            "slot {slot} takes a typed key: {:?} {:?}",
            run.runtime
                .hits()
                .iter()
                .map(|h| h.press.kind())
                .collect::<Vec<_>>(),
            run.texts()
        );
        run.touch(&open);
        run.rest();
        run.typed(text);
        let take = create_press(C::XpubTake);
        run.scroll_to(&take);
        run.touch(&take);
        run.rest();
    }
    run.scroll_where(|p| p.kind() == "faraday-present.Forward");
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
    run
}

/// Invariant: A wallet of three keys the session holds back stands on its confirmation sheet with each key and its hold, and on the small panel, where the sheet is taller than the panel, the wheel takes its body up to the hold, which held to its end adds the wallet and puts the sheet away.
/// Regression: The sheet's scroll and its hold were kept under one key, and the hold, drawn each frame not pressed, took the scroll's place away, so the wheel moved nothing and the hold stood below the cut of the sheet out of reach.
/// Owner: app
#[test]
fn the_wheel_takes_the_held_wallets_sheet_to_its_hold_on_the_small_panel() {
    let mut run = held_for_its_sheet(480, 640, 286);
    let hold = create_press(C::Confirm);
    assert!(
        run.texts().iter().any(|t| t == EN.wallet_confirm_head),
        "the sheet stands: {:?}",
        run.texts()
    );
    assert!(!has(&run, &hold), "the hold is below the cut of the sheet");
    run.wheel_until(&|p| *p == hold, 40);
    assert!(has(&run, &hold), "the wheel took the sheet to its hold");
    run.hold(&hold);
    run.rest();
    assert!(
        !run.texts().iter().any(|t| t == EN.wallet_confirm_head),
        "the held hold adds the wallet and the sheet goes: {:?}",
        run.texts()
    );
}

/// Invariant: On the sheet of a wallet made of cosigners' keys a press on a key reads it "Checked by you", and the wallet the hold adds keeps it: its page counts one key fewer not checked.
/// Regression: The sheet of Make a new wallet said nothing of a key nobody had compared and took no tick, where Check a multisig setup's did.
/// Owner: app
#[test]
fn a_key_ticked_on_the_sheet_stays_ticked_in_the_made_wallet() {
    let mut run = held_for_its_sheet(1920, 1500, 160);
    let count = |run: &Run, want: &str| run.texts().iter().filter(|t| *t == want).count();
    assert_eq!(count(&run, EN.keycheck_unchecked), 3, "{:?}", run.texts());
    run.touch(&create_press(C::Tick(1)));
    run.rest();
    assert_eq!(count(&run, EN.keycheck_checked), 1, "{:?}", run.texts());
    run.hold(&create_press(C::Confirm));
    run.rest();
    // The hold says the wallet added, and how many keys nobody has compared.
    let said = faraday_strings::fill(EN.keycheck_added_many, &["", "2"]);
    assert!(
        run.texts().iter().any(|t| t.ends_with(&said)),
        "{:?}",
        run.texts()
    );
    go_to(
        &mut run,
        faraday_device::Page::WALLETS,
        faraday_home::Place::Wallets,
    );
    run.rest();
    run.touch_where(card(|c| matches!(c, faraday_wallets::Press::Open(_))));
    run.rest();
    let line = faraday_strings::fill(EN.keycheck_line_many, &["2"]);
    let shown = run.texts().join(" ");
    assert!(shown.contains(&line), "{shown}");
}
