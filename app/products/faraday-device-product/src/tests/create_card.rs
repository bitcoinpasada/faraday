//! Make a new wallet's card for a key made here, as a person uses it on the device: a way's pad
//! takes its entries from the keyboard, and the words made from entries on the screen show at
//! once. The words are BIP-39's published vector for the entropy typed.

use faraday_create::{NewKind, Press as C};
use faraday_key_making::{Press as M, Way};
use faraday_present::Pressed as _;

use super::{Run, create_press, has, understood};
use crate::{AppPress, Press};

/// BIP-39's first English vector: sixteen zero bytes of entropy make these twelve words.
const ZERO_WORDS: [&str; 12] = [
    "abandon", "abandon", "abandon", "abandon", "abandon", "abandon", "abandon", "abandon",
    "abandon", "abandon", "abandon", "about",
];

/// Make a new wallet opened by Home's tile and a single key backed up as words: the making stands
/// on its slot.
fn card_opened(run: &mut Run) {
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    for press in [
        C::Vault(faraday_present::vault_first::VaultPress::No),
        C::Kind(NewKind::NativeSegwit.index()),
        C::Backup(faraday_forms::Form::Words.code()),
    ] {
        run.rest();
        run.touch(&create_press(press));
    }
}

/// [`card_opened`], then 12 words chosen, the hex pad chosen under Other ways, and the entropy
/// typed on the keyboard.
fn hex_typed_on_the_card(mut run: Run) -> Run {
    card_opened(&mut run);
    for press in [
        C::Making(M::Words(12)),
        C::OtherWays,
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
    card_opened(&mut run);
    for press in [
        C::Making(M::Words(12)),
        C::OtherWays,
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
pub(super) fn drawn(run: &Run) -> String {
    run.texts().join(" ")
}

/// Every line the page draws, read from its top to its foot, joined: a row is its place and word.
fn read_whole(run: &mut Run) -> String {
    run.wheel_until(&|_| false, -40);
    run.rest();
    let mut text = drawn(run);
    for _ in 0..40 {
        for x in [240, 900] {
            run.input(faraday_port::event::Input::Wheel {
                at: run.over_the_page(x, 320),
                dx: 0,
                dy: 16,
            });
        }
        run.rest();
        text.push(' ');
        text.push_str(&drawn(run));
    }
    text
}

/// Invariant: On Make a new wallet's card, the hex pad takes its 32 digits from the keyboard, Make the words makes BIP-39's words for that entropy, and they are drawn at once with no Show words and no device check, on the small panel and a wide display alike: the entropy is on the screen, so the words hide nothing.
/// Regression: The card's ways are refused but the generator's, keys typed on Create's page reach only the xpub field, or the words a person must write down stay behind an eye that asks the device check though the digits they came from are on the screen.
/// Owner: app
#[test]
fn the_cards_hex_pad_makes_the_vectors_words_shown_at_once() {
    for (w, h, dpi) in [(1280, 800, 160), (480, 640, 286)] {
        let mut run = hex_typed_on_the_card(Run::start_at(w, h, dpi));
        run.watch_text();
        run.touch(&create_press(C::Making(M::Finish)));
        run.rest();
        assert!(
            !super::dice_working::drawn(&mut run, |p| *p == create_press(C::Making(M::Show))),
            "no Show words is drawn"
        );
        let text = read_whole(&mut run);
        for (place, word) in (1..).zip(ZERO_WORDS) {
            let row = format!("{place} {word}");
            assert!(text.contains(&row), "{w}x{h}: {row} in {text}");
        }
    }
}

/// Invariant: On the device, the card's passphrase pair, opened by Add a passphrase, is typed on the on-screen keyboard that comes up when a field of the pair is pressed, and a passphrase typed and repeated there locks in, with no ask to show the passphrase first: the single key made is checked as it is made, so Check opens with Back up now at its foot in place of It matches.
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
    run.touch(&create_press(C::AddPassphrase));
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
/// the passphrase opened by Add a passphrase with its eye open.
pub(super) fn zebrapass_shown_on_the_card(kit: &super::Kit) -> Run {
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
    run.touch(&create_press(C::AddPassphrase));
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

/// Invariant: On the small panel, Make a new wallet's Lock and start again, drawn dimmed under the Vault question's warning with a key loaded, takes a press anywhere in its target grown to the touch floor, outside the button as drawn too, and says it is not yet built.
/// Regression: A dimmed control the app answers takes a press only on its drawn box, smaller than the touch floor, so a finger beside it presses nothing and the person never learns why it is dimmed; or the control, to be reachable, is drawn as if it were live.
/// Owner: app
#[test]
fn the_dimmed_lock_and_start_again_answers_from_the_edge_of_its_touch_target() {
    use faraday_fixture_adapters::Scripted;
    let not_yet = faraday_strings::EN.keygen_not_yet;
    let mut run = super::with_typed_at((480, 640, 286), super::ORDINARY);
    super::create_vault_first::make(&mut run);
    let stick = create_press(C::Vault(faraday_present::vault_first::VaultPress::Stick));
    run.scroll_to(&stick);
    run.touch(&stick);
    run.rest();
    let again = create_press(C::Vault(
        faraday_present::vault_first::VaultPress::LockAgain,
    ));
    run.scroll_to(&again);
    run.watch_text();
    assert!(
        !drawn(&run).contains(not_yet),
        "nothing says not yet before the press"
    );
    let (rect, target) = run
        .runtime
        .hits()
        .iter()
        .find(|h| h.press == again)
        .map(|h| (h.rect, h.target))
        .expect("the dimmed button takes a press");
    // A point of the target outside the button as drawn: above or below it, else beside it.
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
            "the target is grown past the button as drawn: {rect:?} {target:?}"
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

/// Invariant: On the small panel, a single key's card makes its key from the dice by default: 12 words pressed, the rolls touched on the dice pad, Make the words and Make the wallet, and Check opens with Back up now.
/// Regression: The card's dice pad, below the fold of the small panel, cannot be reached, or the card makes the key from another way than the dice F282 chose.
/// Owner: app
#[test]
fn a_single_keys_words_are_rolled_on_the_cards_dice_pad() {
    let s = &faraday_strings::EN;
    let mut run = Run::start_at(480, 640, 286);
    card_opened(&mut run);
    run.rest();
    run.touch(&create_press(C::Making(M::Words(12))));
    // The dice that name the words take six rolls for each word but the last, four for it, each
    // naming face from one to four.
    for face in (1..=4).cycle().take(70) {
        run.rest();
        let roll = create_press(C::Making(M::Roll(face)));
        run.scroll_to(&roll);
        run.touch(&roll);
    }
    run.rest();
    run.watch_text();
    for press in [C::Making(M::Finish), C::Lock] {
        let press = create_press(press);
        run.scroll_to(&press);
        run.touch(&press);
        run.rest();
    }
    let text = drawn(&run);
    assert!(
        text.contains(s.wallet_done_back_up_now),
        "Check opens on Back up now: {text}"
    );
}

/// Invariant: On the small panel a single key backed up as words opens Keys on its making with no press: no New key is drawn, and the count, scrolled to and touched, draws the dice pad.
/// Regression: Keys opens on New key, so the person presses once more to reach the making the decision puts in place.
/// Owner: app
#[test]
fn a_single_keys_making_stands_on_keys_with_no_press() {
    let mut run = Run::start_at(480, 640, 286);
    card_opened(&mut run);
    run.rest();
    let open = create_press(C::KeyOnCard(0));
    assert!(!has(&run, &open), "no New key on the slot");
    run.scroll_to(&open);
    assert!(!has(&run, &open), "no New key anywhere on the page");
    let twelve = create_press(C::Making(M::Words(12)));
    run.wheel_until(&|p| *p == twelve, -40);
    run.wheel_until(&|p| *p == twelve, 40);
    run.touch(&twelve);
    run.rest();
    let roll = create_press(C::Making(M::Roll(1)));
    run.scroll_to(&roll);
    assert!(has(&run, &roll), "the dice pad's roll keys are drawn");
}

/// Invariant: On the small panel a multisig's Key 1 stands its making on Keys with no press; once Key 1 is left for someone else, Key 2's New words opens its making with its count and Change.
/// Regression: Key 2 can only take a scanned or typed key once Key 1 is set, or its card opened by New words has no Change to put it away.
/// Owner: app
#[test]
fn a_multisigs_key_2_makes_its_key_through_new_words() {
    let mut run = Run::start_at(480, 640, 286);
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
    let twelve = create_press(C::Making(M::Words(12)));
    run.scroll_to(&twelve);
    assert!(has(&run, &twelve), "Key 1's making stands");
    run.touch(&create_press(C::SlotLater(0)));
    run.rest();
    run.touch(&create_press(C::KeyOnCard(1)));
    run.rest();
    run.scroll_to(&twelve);
    assert!(has(&run, &twelve), "Key 2's making");
    let change = create_press(C::CardAway);
    run.scroll_to(&change);
    assert!(has(&run, &change), "with Change");
}
