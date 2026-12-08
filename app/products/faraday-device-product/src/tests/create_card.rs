//! Make a new wallet's card for a key made here, as a person uses it on the device: a way's pad
//! takes its entries from the keyboard, and the words show only once the device check answered
//! Show's own ask. The words are BIP-39's published vector for the entropy typed.

use faraday_create::{NewKind, Press as C};
use faraday_key_making::{Press as M, Way};

use super::{Run, create_press, understood};
use crate::{AppPress, Press};

/// BIP-39's first English vector: sixteen zero bytes of entropy make these twelve words.
const ZERO_WORDS: [&str; 12] = [
    "abandon", "abandon", "abandon", "abandon", "abandon", "abandon", "abandon", "abandon",
    "abandon", "abandon", "abandon", "about",
];

/// Make a new wallet opened by Home's tile, a single key backed up as words, the card opened for
/// its slot on the hex pad, and the entropy typed on the keyboard.
fn hex_typed_on_the_card(mut run: Run) -> Run {
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    for press in [
        C::Kind(NewKind::NativeSegwit.index()),
        C::Backup(faraday_forms::Form::Words.code()),
        C::KeyOnCard(0),
        C::Making(M::Way(Way::Hex.index())),
    ] {
        run.rest();
        run.touch(&create_press(press));
    }
    run.rest();
    run.typed(&"0".repeat(32));
    run.rest();
    run
}

/// As [`hex_typed_on_the_card`], the entropy pressed on the hex pad instead: no hardware key
/// is typed, so the on-screen keyboard serves the fields after it.
fn hex_pressed_on_the_card(mut run: Run) -> Run {
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    for press in [
        C::Kind(NewKind::NativeSegwit.index()),
        C::Backup(faraday_forms::Form::Words.code()),
        C::KeyOnCard(0),
        C::Making(M::Way(Way::Hex.index())),
    ] {
        run.rest();
        run.touch(&create_press(press));
    }
    for _ in 0..32 {
        run.rest();
        run.touch(&create_press(C::Making(M::Hex('0'))));
    }
    run.rest();
    run
}

/// The text the last frame drew, as one line.
fn drawn(run: &Run) -> String {
    run.texts().join(" ")
}

/// Invariant: On Make a new wallet's card, the hex pad takes its 32 digits from the keyboard, Make the words makes BIP-39's words for that entropy, and they are drawn only after Show and the device check's answer, on the small panel and a wide display alike.
/// Regression: The card's ways are refused but the generator's, keys typed on Create's page reach only the xpub field, or the device check's answer to Show never reaches the flow, so the words a person must write down never show.
/// Owner: app
#[test]
fn the_cards_hex_pad_makes_the_vectors_words_shown_after_the_device_check() {
    for (w, h, dpi) in [(1280, 800, 160), (480, 640, 286)] {
        let mut run = hex_typed_on_the_card(Run::start_at(w, h, dpi));
        run.watch_text();
        run.touch(&create_press(C::Making(M::Finish)));
        run.rest();
        assert!(
            !drawn(&run).contains("about"),
            "the words are masked before Show"
        );
        run.touch(&create_press(C::Making(M::Show)));
        run.rest();
        understood(&mut run);
        run.rest();
        // The small panel scrolls: the words stand above the passphrase pair, toward the top.
        if w < 1280 {
            run.wheel_until(&|_| false, -40);
            run.rest();
        }
        let text = drawn(&run);
        if w >= 1280 {
            let mut from = 0;
            for word in ZERO_WORDS {
                let at = text[from..]
                    .find(word)
                    .unwrap_or_else(|| panic!("{word} after {from} in {text}"));
                from += at + word.len();
            }
        } else {
            assert!(text.contains("abandon"), "the words show: {text}");
        }
    }
}

/// Invariant: On the device, the card's passphrase pair is typed on the on-screen keyboard that comes up when a field of the pair is pressed, and a passphrase typed and repeated there locks in, with no ask to show the passphrase first: the single key made is checked as it is made, so Check opens with Back up now at its foot in place of It matches.
/// Regression: Keys typed on screen reach the pair as if typed blind on a keyboard, so Lock in asks to show every passphrase typed on screen, the keyboard covers Show before the person asks for the pair, or a key just made here asks It matches before Back up now.
/// Owner: app
#[test]
fn a_passphrase_typed_on_the_screen_keyboard_locks_in() {
    use faraday_pass_field::{Press as P, Which};
    use faraday_port::event::{Key, KeyBy, Typed};
    let s = &faraday_strings::EN;
    let mut run = hex_pressed_on_the_card(Run::start_at(480, 640, 286));
    run.watch_text();
    run.touch(&create_press(C::Making(M::Finish)));
    run.rest();
    for which in [Which::First, Which::Again] {
        run.touch(&create_press(C::Pass(P::Box(which))));
        run.rest();
        for c in "pw".chars() {
            run.touch(&create_press(C::PassKey(Typed {
                key: Key::Char(c),
                by: KeyBy::Screen,
            })));
            run.rest();
        }
    }
    run.touch(&create_press(C::Lock));
    run.rest();
    let text = drawn(&run);
    assert!(
        !text.contains(s.keygen_show_the_passphrase_first),
        "no ask to show it first: {text}"
    );
    assert!(
        text.contains(s.wallet_done_back_up_now),
        "Check opens on Back up now: {text}"
    );
}

/// Make a new wallet's card on the small panel with the stick of an empty kit pulled out first (a
/// field takes no key while one is in), the hex pad's key finished, and "zebrapass" typed into
/// the card's passphrase with its eye open.
fn zebrapass_shown_on_the_card(kit: &super::Kit) -> Run {
    use faraday_fixture_adapters::Scripted;
    use faraday_pass_field::{Press as P, Which};
    let stick = faraday_port::storage::StickId(faraday_text::Text::of("stick"));
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    run.fixtures.input(&[Scripted::Stick(stick, false)]);
    run.settle();
    run.touch(&Press::App(AppPress::Open(crate::Page::Device(
        faraday_device::Page::Home,
    ))));
    let mut run = hex_pressed_on_the_card(run);
    run.watch_text();
    run.touch(&create_press(C::Making(M::Finish)));
    run.rest();
    run.touch(&create_press(C::Pass(P::Eye)));
    run.touch(&create_press(C::Pass(P::Box(Which::First))));
    run.typed("zebrapass");
    run.rest();
    assert!(drawn(&run).contains("zebrapass"), "typed: {}", drawn(&run));
    run
}

/// Puts away any sheet still up by its drawn Cancel, checks by its drawn title and passphrase box
/// that the page is still the card's Keys step, and opens the eye again (answering the device
/// check where Show asks one): every sheet over the page closed it.
fn back_on_the_card_with_the_eye_open(run: &mut Run) {
    use faraday_pass_field::{Press as P, Which};
    let away = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Power(
                faraday_power::Press::Away
            )))
        )
    };
    if run.sheets() > 0 {
        run.touch_where(away);
        run.rest();
    }
    assert_eq!(run.sheets(), 0, "no sheet is up: {}", drawn(run));
    // The small panel's bar is the step's title there: it names the way back, Backup, the step
    // before Keys.
    let title = faraday_text::Text::fill(
        faraday_strings::EN.bar_back_to,
        &[faraday_strings::EN.create_backup],
    );
    assert!(
        run.texts().iter().any(|t| t == title.as_str()),
        "the page is still the Keys step: {}",
        drawn(run)
    );
    let eye = create_press(C::Pass(P::Eye));
    assert!(
        run.draws_where(|p| *p == create_press(C::Pass(P::Box(Which::First)))),
        "the card's passphrase is still drawn: {}",
        drawn(run)
    );
    run.touch(&eye);
    run.rest();
    let asked = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Devices(
                faraday_devices::Press::Understood
            )))
        )
    };
    if run.draws_where(asked) {
        understood(run);
        run.rest();
    }
}

/// Invariant: A stick put in empties the passphrase typed on Make a new wallet's key card: pulled out again, the page still on the card and its eye opened again, the passphrase is not drawn.
/// Regression: The card's passphrase pair sat in a hand-written lock impl that did not pass a stick's arrival on, so a passphrase typed there survived a stick put in.
/// Owner: app
#[test]
fn a_stick_put_in_empties_the_passphrase_typed_on_the_new_wallets_card() {
    use faraday_fixture_adapters::Scripted;
    let stick = faraday_port::storage::StickId(faraday_text::Text::of("stick"));
    let kit = super::Kit::with_an_empty_stick();
    let mut run = zebrapass_shown_on_the_card(&kit);
    run.fixtures.input(&[Scripted::Stick(stick.clone(), true)]);
    run.settle();
    run.rest();
    assert_eq!(run.sheets(), 1, "the stick raised the Lock sheet");
    run.fixtures.input(&[Scripted::Stick(stick, false)]);
    run.settle();
    run.rest();
    back_on_the_card_with_the_eye_open(&mut run);
    assert!(
        !drawn(&run).contains("zebrapass"),
        "the passphrase is gone: {}",
        drawn(&run)
    );
}

/// Invariant: The Power sheet opened from the menu over Make a new wallet's key card and put away, with no stick put in, keeps the passphrase typed: its eye opened again, the passphrase is drawn.
/// Regression: A sheet over the page emptied the card's passphrase, so the person lost what they typed to any sheet, or the stick's test above passed only because the sheet closed the eye.
/// Owner: app
#[test]
fn the_power_sheet_put_away_keeps_the_passphrase_typed_on_the_new_wallets_card() {
    let kit = super::Kit::with_an_empty_stick();
    let mut run = zebrapass_shown_on_the_card(&kit);
    run.touch(&Press::App(AppPress::More));
    run.rest();
    run.touch(&Press::App(AppPress::Power));
    run.rest();
    assert_eq!(run.sheets(), 1, "the Power sheet is up: {:?}", run.texts());
    back_on_the_card_with_the_eye_open(&mut run);
    assert!(
        drawn(&run).contains("zebrapass"),
        "the passphrase is kept: {}",
        drawn(&run)
    );
}

/// Invariant: On the small panel, Make a new wallet's switch for a vault already on a stick, drawn dimmed before any key, takes a press anywhere in its target grown to the touch floor, outside the switch as drawn too, and says it is not yet built.
/// Regression: A dimmed control the app answers takes a press only on its drawn box, smaller than the touch floor, so a finger beside it presses nothing and the person never learns why it is dimmed; or the switch, to be reachable, is drawn as if it were live.
/// Owner: app
#[test]
fn the_dimmed_vault_switch_answers_from_the_edge_of_its_touch_target() {
    use faraday_fixture_adapters::Scripted;
    let not_yet = faraday_strings::EN.keygen_not_yet;
    let mut run = Run::start_at(480, 640, 286);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    for press in [
        C::Kind(NewKind::NativeSegwit.index()),
        C::Backup(faraday_forms::Form::Words.code()),
    ] {
        run.rest();
        run.touch(&create_press(press));
    }
    run.rest();
    let switch = create_press(C::ExistingVault(true));
    run.scroll_to(&switch);
    run.watch_text();
    assert!(
        !drawn(&run).contains(not_yet),
        "nothing says not yet before the press"
    );
    let (rect, target) = run
        .runtime
        .hits()
        .iter()
        .find(|h| h.press == switch)
        .map(|h| (h.rect, h.target))
        .expect("the dimmed switch takes a press");
    // A point of the target outside the switch as drawn: above or below it, else beside it.
    let (cx, cy) = (rect.x + rect.w / 2, rect.y + rect.h / 2);
    let at = if target.y < rect.y {
        (cx, target.y)
    } else if target.y + target.h > rect.y + rect.h {
        (cx, target.y + target.h - 1)
    } else if target.x < rect.x {
        (target.x, cy)
    } else {
        assert!(
            target.x + target.w > rect.x + rect.w,
            "the target is grown past the switch as drawn: {rect:?} {target:?}"
        );
        (target.x + target.w - 1, cy)
    };
    run.fixtures
        .input(&[Scripted::Touch(faraday_port::values::Point {
            x: at.0,
            y: at.1,
        })]);
    run.settle();
    run.rest();
    // The reason stands at the card's foot: the page turned down to it.
    run.wheel_until(&|_| false, 40);
    run.rest();
    assert!(
        drawn(&run).contains(not_yet),
        "the press says not yet: {}",
        drawn(&run)
    );
}
