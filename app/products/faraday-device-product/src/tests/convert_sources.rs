//! Convert a seed's sources on the device as a person brings one in from the From card: an LND
//! aezeed typed in its card, a SLIP-39 set typed share by share, and a key added through Add a
//! key, which comes back to Convert.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press.

use faraday_convert::{Press as C, SetAct, Target};
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;
use faraday_present::Pressed as _;
use faraday_strings::EN;

use super::backup_flow_way_in::after_the_lock;
use super::{KeysPress, ORDINARY, Run, has, keys_press, open_keys_page, understood};
use crate::{AppPress, Press};

/// An aezeed made by LND's own `aezeed` package at the cost a released LND uses, with no
/// passphrase (`core/faraday-bip/src/aezeed.rs`, `PRODUCTION_1`).
pub(super) const AEZEED: &str = "above judge emerge veteran reform crunch system all snap please shoulder \
    vault hurt city quarter cover enlist swear success suggest drink wagon enrich body";

/// The 16-byte seed LND's vectors carry: LND's BIP-32 seed is the aezeed's entropy.
const AEZEED_SEED: &str = "81b637d86359e6960de795e41e0b4cfd";

/// SLIP-39's published vector 4, the two shares of its 2-of-3 set (member numbers 3 and 1).
const SHARE_A: &str = "shadow pistol academic always adequate wildlife fancy gross oasis cylinder \
    mustang wrist rescue view short owner flip making coding armed";
const SHARE_B: &str = "shadow pistol academic acid actress prayer class unknown daughter sweater \
    depict flip twice unkind craft early superior advocate guest smoking";

/// The set's share at member number 2, worked out by `python-shamir-mnemonic`
/// (`tools/reference/slip39`): its `_interpolate` of the two shares above at index 1.
const SHARE_2: &str = "shadow pistol academic agency acid license obtain preach firefly permit \
    flavor library learn tension flea unusual nylon terminal exercise become";

/// SLIP-39's published vector 6: a share of another set (another identifier).
const OTHER_SET: &str = "adequate smoking academic acid debut wine petition glen cluster slow \
    rhyme slow simple epidemic rumor junk tracks treat olympic tolerate";

fn on_card(p: FlowPress<faraday_convert::Step, C>) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::Convert(p),
    )))
}

/// Touches Convert's own drawn control that sends `p`.
fn press(run: &mut Run, p: C) {
    let press = on_card(FlowPress::Own(p));
    run.scroll_to(&press);
    run.touch(&press);
    run.rest();
}

/// Touches the flow container's drawn Continue (Make on Settings).
fn forward(run: &mut Run) {
    let next = on_card(FlowPress::continue_hit());
    run.scroll_to(&next);
    run.touch(&next);
    run.rest();
}

fn typed(run: &mut Run, text: &str) {
    for c in text.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
}

fn enter(run: &mut Run) {
    run.input(Input::Key(Key::Enter));
    run.rest();
}

fn drawn(run: &Run) -> String {
    run.texts().join(" ")
}

/// Whether `needle` is drawn, the page turned by the wheel down and then up until it is: on the
/// small panel the on-screen keyboard stands over the lower part of the card.
fn shows(run: &mut Run, needle: &str) -> bool {
    for dy in [40, -40] {
        for _ in 0..30 {
            if drawn(run).contains(needle) {
                return true;
            }
            run.input(Input::Wheel {
                at: faraday_port::values::Point { x: 240, y: 200 },
                dx: 0,
                dy,
            });
            run.rest();
        }
    }
    drawn(run).contains(needle)
}

fn on_page(run: &Run, page: faraday_keys_area::Page) -> bool {
    let a = faraday_device::anchor(faraday_device::Page::Keys(page));
    run.page() == (a.scope, a.n)
}

/// The product started again in Testnet: Settings' Testnet asks the Lock sheet, its Lock keeps
/// the mode, and the next process starts in it. LND's and SLIP-39's published vectors are
/// Faraday's own samples, refused as a key's source on Mainnet.
fn on_testnet() -> Run {
    let mut run = Run::start();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Settings),
    ))));
    run.touch(&Press::Settings(faraday_settings::Press::ModeAsk(
        faraday_settings::ModeAsked::Testnet,
    )));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Lock,
    ))));
    after_the_lock(&run)
}

/// Convert open on From with the card of the way `way` under Other forms.
fn at_entry(run: &mut Run, way: faraday_ways_in::Press) {
    open_keys_page(run, faraday_kernel::Tool::Convert);
    run.watch_text();
    press(run, C::Ways(faraday_ways_in::Press::OtherForms));
    press(run, C::Ways(way));
}

/// Shows the value of the Result card: Show, then the device check's Understood.
fn show(run: &mut Run) {
    press(run, C::Show);
    understood(run);
    run.rest();
}

/// Invariant: On the device, an LND aezeed typed in its From card and read with Enter is the source of a conversion, and its master seed in hex is the 16 bytes LND's vectors carry, shown after the device check.
/// Regression: Convert's From had no card for an aezeed, so a Lightning node's seed could not be written as a master seed; or the card's Enter read nothing; or the seed shown was not the aezeed's entropy.
/// Owner: app
#[test]
fn a_typed_aezeed_converts_to_its_master_seed() {
    let mut run = on_testnet();
    at_entry(&mut run, faraday_ways_in::Press::Aezeed);
    typed(&mut run, AEZEED);
    enter(&mut run);
    // Read and held: To lists the aezeed's rows.
    press(&mut run, C::To(Target::SeedHex.place()));
    show(&mut run);
    assert!(
        shows(&mut run, AEZEED_SEED),
        "the aezeed's seed: {}",
        drawn(&run)
    );
}

/// Invariant: On the device, a SLIP-39 set's shares typed one at a time on From are held while they belong to one set: a share of another set is refused with SLIP-39's words and the set stays as it was; one share of a 2-of-3 is not enough, and the second makes Add a share, which gives the set's share at the number chosen word for word as SLIP-39's reference implementation interpolates it.
/// Regression: A share of another set joined the set held, or was refused with nothing said; or a short set offered the actions; or Add a share gave a share another implementation does not make at that number.
/// Owner: app
#[test]
fn a_slip39_set_typed_share_by_share_gives_the_share_at_a_number() {
    let mut run = on_testnet();
    at_entry(
        &mut run,
        faraday_ways_in::Press::Form(faraday_forms::Form::Slip39.code()),
    );
    typed(&mut run, SHARE_A);
    enter(&mut run);
    assert!(
        shows(&mut run, EN.convert_set_not_enough),
        "one share of two is not enough: {}",
        drawn(&run)
    );
    assert!(
        !has(&run, &on_card(FlowPress::Own(C::Held))),
        "a short set is not offered as the source"
    );
    typed(&mut run, OTHER_SET);
    enter(&mut run);
    let other =
        faraday_strings::bip::slip39_error(&faraday_bip::slip39::Error::MismatchedIdentifiers);
    let refused = EN.convert_set_not_added.replace("{}", other.as_str());
    assert!(
        shows(&mut run, &refused),
        "a share of another set is refused: {}",
        drawn(&run)
    );
    assert!(
        shows(&mut run, EN.convert_set_not_enough),
        "the set held stays as it was: {}",
        drawn(&run)
    );
    // The refused share is put right: the box emptied, the set's second share typed.
    for _ in OTHER_SET.chars() {
        run.input(Input::Key(Key::Backspace));
    }
    typed(&mut run, SHARE_B);
    enter(&mut run);
    assert!(
        shows(&mut run, EN.convert_set_enough),
        "two of two needed: {}",
        drawn(&run)
    );
    // The set held is the source's row, at the top of From above the card: it opens To.
    let held = on_card(FlowPress::Own(C::Held));
    run.wheel_until(&|p| *p == held, -40);
    run.touch(&held);
    run.rest();
    press(&mut run, C::SetAct(SetAct::Add));
    // The first number not typed is 2: shares 1 and 3 are the ones typed.
    forward(&mut run);
    show(&mut run);
    assert!(
        shows(&mut run, SHARE_2),
        "share 2, as the reference makes it: {}",
        drawn(&run)
    );
}

/// Invariant: On the device, the From card's Add a key opens Add a key, and a key added there comes back to Convert's From with the key offered as a row whose press opens To; Escape from Add a key comes back to From with nothing added.
/// Regression: Add a key from Convert ended on another page, so the key added had to be found again through Tools, or Convert started over without it (main's "a key added from the tool returns to it").
/// Owner: app
#[test]
fn a_key_added_from_the_from_card_comes_back_to_convert() {
    let mut run = Run::start();
    open_keys_page(&mut run, faraday_kernel::Tool::Convert);
    let row = keys_press(|k| matches!(k, KeysPress::Convert(FlowPress::Own(C::Key(_)))));
    assert!(!run.draws_where(&row), "no key loaded yet");
    // Escape on Add a key: back on From, nothing added.
    press(&mut run, C::Ways(faraday_ways_in::Press::AddAKey));
    assert!(
        on_page(&run, faraday_keys_area::Page::Entry),
        "Add a key opens"
    );
    run.input(Input::Key(Key::Escape));
    run.rest();
    assert!(
        on_page(&run, faraday_keys_area::Page::Convert),
        "Escape comes back to Convert"
    );
    assert!(!run.draws_where(&row));
    // A key added.
    press(&mut run, C::Ways(faraday_ways_in::Press::AddAKey));
    typed(&mut run, ORDINARY);
    run.touch_where(|p| p.kind() == "faraday-add-key.Add");
    run.rest();
    assert!(
        on_page(&run, faraday_keys_area::Page::Convert),
        "the key added comes back to Convert"
    );
    run.touch_where(&row);
    run.rest();
    assert!(
        run.draws_where(keys_press(|k| matches!(
            k,
            KeysPress::Convert(FlowPress::Own(C::To(_)))
        ))),
        "the key's row opens To"
    );
}
