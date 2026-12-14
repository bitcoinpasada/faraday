//! Convert a seed's SLIP-39 set on the device as a person types one in: Other forms on the From
//! card, the set's way, one share typed in its box, Tab completing its last word, and Enter giving
//! it to the session.

use faraday_convert::Press as C;
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;

use super::{Run, open_keys_page};
use crate::{AppPress, Press};

/// SLIP-39's published vector 4, one share of its 2-of-3 set.
const SHARE: &str = "shadow pistol academic always adequate wildlife fancy gross oasis cylinder \
    mustang wrist rescue view short owner flip making coding armed";

fn on_card(p: FlowPress<faraday_convert::Step, C>) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        faraday_keys_area::Press::Convert(p),
    )))
}

/// Touches Convert's own drawn control that sends `p`.
fn press(run: &mut Run, p: C) {
    let press = on_card(FlowPress::Own(p));
    run.scroll_to(&press);
    run.touch(&press);
    run.rest();
}

/// Invariant: On the device, Convert's From card offers a SLIP-39 set under Other forms; its card takes a share typed key by key, Tab completes a last word that can become one word only, and Enter gives it to the session; a share the session refuses (a published sample, on Mainnet) is said under the card with the public-sample line and stays in its box to be put right.
/// Regression: Convert's From drew Add a key alone, so a SLIP-39 set could not be the source of a new share or a rotation; or Tab moved the focus off the share box instead of completing the word; or a refused share was wiped with nothing said; or a sample's set was refused with another line than the public sample's (main 5ac5643f1)
/// Owner: app
#[test]
fn a_share_typed_on_from_goes_to_the_session() {
    let mut run = Run::start();
    open_keys_page(&mut run, faraday_kernel::Tool::Convert);
    run.watch_text();
    press(&mut run, C::Ways(faraday_ways_in::Press::OtherForms));
    press(
        &mut run,
        C::Ways(faraday_ways_in::Press::Form(
            faraday_forms::Form::Slip39.code(),
        )),
    );
    // The last word part typed: "arme" can become "armed" only, and Tab completes it.
    for c in SHARE[..SHARE.len() - 1].chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    let drawn = run.texts().join(" ");
    assert!(
        drawn.contains("coding arme") && !drawn.contains("coding armed"),
        "the box takes the keys: {drawn}"
    );
    run.input(Input::Key(Key::Tab));
    run.rest();
    let drawn = run.texts().join(" ");
    assert!(
        drawn.contains("coding armed"),
        "Tab in the box completes the word: {drawn}"
    );
    run.input(Input::Key(Key::Enter));
    run.rest();
    let drawn = run.texts().join(" ");
    let not_added = faraday_strings::EN
        .convert_set_not_added
        .replace("{}", faraday_strings::EN.published_sample_line);
    assert!(
        drawn.contains(&not_added),
        "the session refused the sample's share with the public-sample line: {drawn}"
    );
    assert!(
        drawn.contains("coding armed"),
        "the refused share stays: {drawn}"
    );
}
