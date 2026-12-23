//! A Krux code read for a page that takes a seed: its sheet asks the passphrase over that page, and
//! the seed goes where a SeedQR read there goes (`docs/KEF.md` §6).

use faraday_forms::Form;
use faraday_krux::{Press as KruxPress, Slot};
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;
use faraday_seed_checks::{Account, Press as SeedPress};
use faraday_strings::EN;

use super::home_scan::seed_sheet;
use super::seed_forms::{at_the_seed_card, reads, seed, tap};
use super::spend_backup::{ADDRESS, from_tools, own, said};
use super::{KeysPress, ORDINARY, Run, keys_press, open_keys_page};
use crate::{AppPress, Press};

/// The passphrase the code is sealed under.
pub(super) const PASSPHRASE: &str = "krux test";

/// The master fingerprint of [`ORDINARY`], worked out outside Faraday (BIP-39 and BIP-32 in
/// Python's standard library, with its own secp256k1).
pub(super) const KEY: &str = "bf459b98";

/// [`ORDINARY`]'s words in a Krux code.
pub(super) fn code() -> Vec<u8> {
    faraday_testkit::krux_code(ORDINARY.as_bytes(), PASSPHRASE, b"paper").expect("it is sealed")
}

/// A press of the sheet's own.
pub(super) fn sheet(is: impl Fn(&KruxPress) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Keys(KeysPress::KruxSheet(
                FlowPress::Own(k)
            )))) if is(k)
        )
    }
}

/// Types `passphrase` in the sheet's field and presses Open.
pub(super) fn opened_with(run: &mut Run, passphrase: &str) {
    run.touch_where(sheet(|k| {
        matches!(
            k,
            KruxPress::Pass(Slot::Read, faraday_pass_field::Press::Box(_))
        )
    }));
    for c in passphrase.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    tap(run, sheet(|k| *k == KruxPress::Open));
}

/// What the Seed card's way in `p` presses is called here.
fn named(p: &SeedPress) -> &'static str {
    let SeedPress::Ways(way) = p else { return "" };
    match way {
        faraday_ways_in::Press::Scan => "scan",
        faraday_ways_in::Press::OtherForms => "other forms",
        faraday_ways_in::Press::Form(c) if *c == Form::Krux.code() => "krux",
        _ => "",
    }
}

/// A press on Add a key's page.
pub(super) fn add(is: impl Fn(&faraday_add_key::Press) -> bool) -> impl Fn(&Press) -> bool {
    keys_press(move |k| matches!(k, KeysPress::AddKey(a) if is(a)))
}

/// From Add a key's Krux code form on screen: its Scan, the code read, its passphrase, and the
/// seed sheet's No passphrase.
pub(super) fn scanned_on_the_form(run: &mut Run) {
    tap(run, add(|p| *p == faraday_add_key::Press::KruxScan));
    assert!(run.fixtures.camera_running(), "Scan a Krux code");
    run.fixtures.camera_sees_qr(&code());
    run.rest();
    opened_with(run, PASSPHRASE);
    let id = faraday_strings::fill(EN.kef_id_line, &["paper"]);
    assert!(run.texts().contains(&id), "{:?}", run.texts());
    run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::Plain));
    run.rest();
}

/// Invariant: Back over a Krux code's passphrase sheet puts the sheet away and the form that asked stays.
/// Regression: Back went past the sheet to the page before, or left the sheet up with its code held.
/// Owner: app
#[test]
fn back_over_a_krux_codes_sheet_leaves_the_page_that_asked() {
    use faraday_add_key::Press as Add;
    let mut run = Run::start_cameras(480, 640, 286, &["Camera"]);
    open_keys_page(&mut run, faraday_kernel::Tool::AddKey);
    run.rest();
    tap(
        &mut run,
        add(|p| matches!(p, Add::Ways(faraday_ways_in::Press::OtherForms))),
    );
    tap(
        &mut run,
        add(|p| matches!(p, Add::Ways(faraday_ways_in::Press::Form(c)) if *c == Form::Krux.code())),
    );
    tap(&mut run, add(|p| *p == Add::KruxScan));
    run.fixtures.camera_sees_qr(&code());
    run.rest();
    let passphrase = sheet(|k| {
        matches!(
            k,
            KruxPress::Pass(Slot::Read, faraday_pass_field::Press::Box(_))
        )
    });
    assert!(run.draws_where(&passphrase), "the sheet asks");
    let page = run.page();
    run.input(Input::Back);
    run.rest();
    assert!(!run.draws_where(&passphrase), "the sheet is away");
    assert_eq!(run.page(), page, "the page that asked stays");
    assert!(
        run.draws_where(add(|p| *p == Add::KruxScan)),
        "on the form that asked"
    );
}

/// Presses the Seed card's way in of that name.
pub(super) fn way(run: &mut Run, name: &str) {
    tap(run, seed(|p| named(p) == name));
}

/// Invariant: On My seed makes my wallet's Seed card a Krux code read by the card's own scanner, or by its Krux code form's Scan, asks its passphrase on a sheet over the card: a wrong one is said and asked again, Cancel leaves the card with nothing taken, and the right one brings the seed's words to the Passphrase card, whose key is the seed's.
/// Regression: The card said the code was no seed, or the seed went to the seed sheet and loaded a key in place of answering the card (main 3d302b97a7).
/// Owner: app
#[test]
fn the_seed_card_takes_the_seed_of_a_krux_code() {
    let mut run = Run::start_cameras(480, 640, 286, &["Camera"]);
    run.watch_text();
    at_the_seed_card(&mut run);
    way(&mut run, "scan");
    run.fixtures.camera_sees_qr(&code());
    run.rest();
    assert!(!run.fixtures.camera_running(), "the code is read");
    opened_with(&mut run, "not it");
    assert!(
        run.texts().join(" ").contains(EN.kef_failed),
        "{:?}",
        run.texts()
    );
    tap(&mut run, sheet(|k| *k == KruxPress::CancelRead));
    assert!(!run.draws_where(sheet(|_| true)), "the sheet is gone");
    way(&mut run, "other forms");
    way(&mut run, "krux");
    tap(&mut run, seed(|p| *p == SeedPress::KruxScan));
    assert!(run.fixtures.camera_running(), "Scan a Krux code");
    run.fixtures.camera_sees_qr(&code());
    run.rest();
    opened_with(&mut run, PASSPHRASE);
    assert!(!run.draws_where(sheet(|_| true)), "the code is open");
    tap(&mut run, seed(|p| *p == SeedPress::NoPass));
    tap(
        &mut run,
        seed(|p| *p == SeedPress::Pick(Account::NativeSegwit)),
    );
    assert!(reads(&mut run, KEY), "{:?}", run.page_lines());
}

/// Invariant: A Krux code read by What do you have?'s scanner asks its passphrase on a sheet over the tab, and the seed it holds is the tab's, as a SeedQR read there is: the seed sheet asks how it loads, with the code's id, and the wallet it opens holds the seed's first address.
/// Regression: The scanner named the code as one it cannot use, or its seed went to Add a key and the tab never heard of it (main 30d954098).
/// Owner: app
#[test]
fn the_spend_tab_takes_the_seed_of_a_krux_code() {
    let mut run = Run::start_cameras(1280, 800, 96, &["Camera"]);
    from_tools(&mut run);
    if !run.fixtures.camera_running() {
        run.bring_where(own(faraday_spend_backup::Press::Scan));
        run.rest();
    }
    run.fixtures.camera_sees_qr(&code());
    run.rest();
    opened_with(&mut run, PASSPHRASE);
    let id = faraday_strings::fill(EN.kef_id_line, &["paper"]);
    assert!(run.texts().contains(&id), "{:?}", run.texts());
    run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::Plain));
    run.rest();
    run.input(Input::Key(Key::Escape));
    run.rest();
    run.bring_where(own(faraday_spend_backup::Press::Everything));
    run.rest();
    assert!(said(&mut run).replace(' ', "").contains(ADDRESS));
}

/// Invariant: Add a key's Other forms offers Krux code, whose form takes no typing and has Scan a Krux code; the code read there asks its passphrase, the seed sheet asks how the seed loads, and its key is loaded.
/// Regression: Add a key drew no Krux code row, so a person with a key in a Krux code had to know of the Krux tool to load it.
/// Owner: app
#[test]
fn add_a_keys_krux_code_form_loads_the_codes_key() {
    use faraday_add_key::Press as Add;
    let mut run = Run::start_cameras(480, 640, 286, &["Camera"]);
    run.watch_text();
    open_keys_page(&mut run, faraday_kernel::Tool::AddKey);
    run.rest();
    tap(
        &mut run,
        add(|p| matches!(p, Add::Ways(faraday_ways_in::Press::OtherForms))),
    );
    tap(
        &mut run,
        add(|p| matches!(p, Add::Ways(faraday_ways_in::Press::Form(c)) if *c == Form::Krux.code())),
    );
    scanned_on_the_form(&mut run);
    assert!(reads(&mut run, KEY), "{:?}", run.page_lines());
}
