//! Convert a seed's codex32 split on the device as a person makes one: a key typed in on Add a
//! key's hex seed form, Convert's codex32 row, shares needed and made set on their steppers,
//! Make, and the shares shown after the device check.

use faraday_convert::{Press as C, Target};
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;
use faraday_present::Pressed as _;

use super::{KeysPress, Run, has, keys_press, open_keys_page, understood};
use crate::{AppPress, Press};

/// 16 seed bytes in hex that no standard and no sample publishes.
const SEED: &str = "8c1f4e2a7b9d3065c4e1f8a2b7d90e36";

fn on_card(p: FlowPress<faraday_convert::Step, C>) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::Convert(p),
    )))
}

/// Presses Convert's own drawn control that sends `p`.
fn press(run: &mut Run, p: C) {
    let press = on_card(FlowPress::Own(p));
    run.scroll_to(&press);
    run.touch(&press);
    run.rest();
}

/// The device with randomness to answer with, the seed typed in on Add a key's hex seed form,
/// and Convert open on the key's codex32 row: its Settings card.
fn at_codex32_settings() -> Run {
    let mut run = Run::start();
    run.fixtures.randomness([0x5a; 32]);
    open_keys_page(&mut run, faraday_kernel::Tool::AddKey);
    let way = |w| {
        Press::App(AppPress::Device(faraday_device::Press::Keys(
            KeysPress::AddKey(faraday_add_key::Press::Ways(w)),
        )))
    };
    let other = way(faraday_ways_in::Press::OtherForms);
    run.scroll_to(&other);
    run.touch(&other);
    run.rest();
    // The hex seed form waits under Other forms, further down the list.
    let hex = way(faraday_ways_in::Press::Form(
        faraday_forms::Form::HexSeed.code(),
    ));
    run.scroll_to(&hex);
    run.touch(&hex);
    run.rest();
    for c in SEED.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    // Add key: on a form other than the words, the press that reads the form and loads it.
    let add = Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::AddKey(faraday_add_key::Press::Recover),
    )));
    run.scroll_to(&add);
    run.touch(&add);
    run.rest();
    open_keys_page(&mut run, faraday_kernel::Tool::Convert);
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::Convert(FlowPress::Own(C::Key(_))))
    }));
    run.rest();
    press(&mut run, C::To(Target::Codex32.place()));
    run.watch_text();
    run
}

/// Invariant: On the device, codex32's shares needed and made are set on Settings' drawn steppers and Make splits the key into that many shares of that threshold, shown after the device check.
/// Regression: The steppers were drawn nowhere and every press on them refused, so Convert could make the codex32 secret alone and never a set of shares.
/// Owner: app
#[test]
fn the_steppers_set_the_shares_needed_and_made_of_the_split() {
    let mut run = at_codex32_settings();
    press(&mut run, C::K(1));
    press(&mut run, C::N(1));
    let make = on_card(FlowPress::continue_hit());
    run.scroll_to(&make);
    run.touch(&make);
    run.rest();
    press(&mut run, C::Show);
    understood(&mut run);
    run.rest();
    // One share shows at a time; Next share is drawn until the last.
    let next = on_card(FlowPress::Own(C::Part(1)));
    let mut shares = Vec::new();
    loop {
        let drawn = run.texts().join(" ");
        let at = drawn
            .find("ms1")
            .unwrap_or_else(|| panic!("a share in {drawn}"));
        shares.push(drawn[at..].chars().take(9).collect::<String>());
        if !has(&run, &next) {
            break;
        }
        press(&mut run, C::Part(1));
    }
    assert_eq!(shares.len(), 3, "{shares:?}");
    for share in &shares {
        // `ms1`, the threshold, four characters of identifier, then the share's index.
        assert_eq!(&share[3..4], "2", "{shares:?}");
    }
    shares.sort();
    shares.dedup();
    assert_eq!(shares.len(), 3, "three shares, each at its own index");
}

/// Invariant: A step of shares needed below the codex32 secret alone is drawn, pressed and refused with why, and the setting stays the secret alone.
/// Regression: The refused step changed nothing and said nothing, or stepped to a threshold of 1, which BIP-93 does not take.
/// Owner: app
#[test]
fn a_step_below_the_secret_alone_is_refused_with_why() {
    let mut run = at_codex32_settings();
    press(&mut run, C::K(-1));
    let drawn = run.texts().join(" ");
    assert!(
        drawn.contains(faraday_strings::EN.convert_codex32_k_bounds),
        "{drawn}"
    );
    // Still the secret alone: a step of shares made is refused as one string, as it is only
    // while shares needed is 0.
    press(&mut run, C::N(1));
    let drawn = run.texts().join(" ");
    assert!(
        drawn.contains(faraday_strings::EN.convert_codex32_n_alone),
        "{drawn}"
    );
}
