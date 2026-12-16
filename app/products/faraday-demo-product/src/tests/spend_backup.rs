//! Spend from a backup in Faraday Demo (F351), by drawn presses and the fixture's camera: a sample
//! wallet's seed and description read and its transaction signed, and a wallet of two samples
//! shaped by hand on the small panel.

use std::path::Path;

use faraday_fixture_adapters::Fixtures;
use faraday_port::event::{Input, Key, TouchPhase};
use faraday_present::FlowPress as F;
use faraday_spend_backup::{Form, Press as B, Step};
use faraday_strings::EN;

use super::Run;
use super::home_scan::{samples, seed_sheet, texts};
use super::messages_samples::settle;
use super::spend_codes::signed_off_its_codes;
use crate::Press;

/// A cosigner's account key at BIP-48's native SegWit path on Testnet, and the first receive
/// address of the wallet any two of it and the samples' guide words and "bacon" spend from,
/// worked out outside Faraday (BIP-39, BIP-32, BIP-67 and BIP-173 in Python's standard library,
/// with its own secp256k1).
const COSIGNER: &str = "[e3648d1b/48h/1h/0h/2h]tpubDEtBgUzoabXKgbWPwBSEWdZ1NXJBPzGyrVaL5FCrqZghd3AGfTQU6f6iu9ah2aV5YmYeEb2ZerBVeDunkdDtmw2umFXbWbEsgs818acDi74";
const SHAPED: &str = "tb1q8zrlh8dqtg3dcpzq7dz6l03a627vjfyevdmffmde4pvfy7st43vs0nuat3";

/// A press of the tab that `is`.
fn tab(is: impl Fn(&F<Step, B>) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::SpendBackup(s)
            ))) if is(s)
        )
    }
}

fn own(which: B) -> impl Fn(&Press) -> bool {
    tab(move |s| matches!(s, F::Own(p) if *p == which))
}

fn forward() -> impl Fn(&Press) -> bool {
    tab(|s| matches!(s, F::Forward(_)))
}

/// Turns the wheel over the page, down and then back up, until a control whose press `is` is
/// drawn, and touches it. A turn is less than the small panel shows, so none is passed over, and
/// the turns reach the end of a long page (Tools).
fn bring(run: &mut Run, is: impl Fn(&Press) -> bool) {
    for i in 0..120 {
        if run.draws_where(&is) {
            break;
        }
        run.input(Input::Wheel {
            at: faraday_port::values::Point { x: 240, y: 300 },
            dx: 0,
            dy: if i < 60 { 120 } else { -120 },
        });
        settle(run);
    }
    run.touch_where(&is);
    settle(run);
}

/// Records what is drawn from here on.
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn read_pages(run: &mut Run) {
    run.runtime.record_ink(true);
}

/// The tab opened by Home's Spend from a backup, the map's Start pressed: What do you have?.
fn from_home(run: &mut Run) {
    read_pages(run);
    bring(run, |p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Home(
                faraday_home::Press::SpendBackup
            )))
        )
    });
    bring(run, forward());
}

/// The same from its tile of Tools: the small panel's Home draws no way of its own to the tab.
fn from_tools(run: &mut Run) {
    read_pages(run);
    bring(run, |p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Home(
                faraday_home::Press::Place(faraday_home::Place::Tools)
            )))
        )
    });
    bring(run, |p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Tools(
                faraday_tools_area::Press::Catalog(faraday_kernel::Tool::SpendBackup)
            )))
        )
    });
    bring(run, forward());
}

/// This code read by the tab's scanner, opened where it is not on already.
fn scanned(run: &mut Run, code: &[u8]) {
    if !run.fixtures.camera_running() {
        bring(run, own(B::Scan));
    }
    run.fixtures.camera_sees_qr(code);
    settle(run);
}

/// The seed of this code read and loaded with no passphrase.
fn seed_scanned(run: &mut Run, code: &[u8]) {
    scanned(run, code);
    run.touch_where(&|p| seed_sheet(p, "Plain"));
    settle(run);
}

/// Holds the confirmation sheet's hold down until it is full, scrolled to where the sheet is
/// taller than the screen.
fn confirm(run: &mut Run) {
    let hold = own(B::Confirm);
    for _ in 0..40 {
        if run.draws_where(&hold) {
            break;
        }
        run.input(Input::Wheel {
            at: faraday_port::values::Point { x: 240, y: 300 },
            dx: 0,
            dy: 40,
        });
        settle(run);
    }
    let hits = run.runtime.hits();
    let rect = hits.iter().find(|h| hold(&h.press)).map(|h| h.rect);
    let rect = rect.unwrap_or_else(|| panic!("the sheet is up: {:?}", texts(run)));
    let at = faraday_port::values::Point {
        x: rect.x + rect.w / 2,
        y: rect.y + rect.h / 2,
    };
    for phase in [TouchPhase::Down, TouchPhase::Up] {
        run.input(Input::Touch { at, phase });
        for _ in 0..3 {
            settle(run);
        }
    }
}

/// Invariant: In Faraday Demo, Home's Spend from a backup reads a sample wallet's description and seed by the camera, its transaction in Files is the one offered, and signed on Spend's page it carries that seed's signature.
/// Regression: The Demo drew no way to the tab, or Practice refused its own sample there.
/// Owner: app
#[test]
fn a_samples_backup_signs_its_transaction_in_the_demo() {
    let savings = faraday_testkit::kits().swap_remove(0);
    let (unsigned, _) = faraday_testkit::spend().expect("the Savings spend");
    let mut fixtures = Fixtures::demo(Path::new(""));
    fixtures.display_of(1280, 3000, 160);
    fixtures.camera(&["Camera"]);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: vec![(
            faraday_port::Text::of("savings.psbt"),
            faraday_port::bytes::Bytes::new(unsigned),
        )],
        outbox: Vec::new(),
        kept: Vec::new(),
    });
    let mut run = Run::start_fixtures(fixtures);
    from_home(&mut run);
    scanned(&mut run, savings.descriptor.as_bytes());
    confirm(&mut run);
    let [_, _, (bacon, _, key, _)] = samples();
    // The description opened the wallet, so the tab went on to Check the money: its key is read
    // on What do you have?, a step back, and loads with nothing asked.
    run.input(Input::Key(Key::Escape));
    settle(&mut run);
    scanned(&mut run, &bacon);
    // The camera comes back for the wallet's next key.
    if run.fixtures.camera_running() {
        run.input(Input::Key(Key::Escape));
        settle(&mut run);
    }
    bring(&mut run, forward());
    bring(&mut run, forward());
    bring(&mut run, tab(|s| matches!(s, F::Own(B::UsePsbt(_)))));
    let signed = faraday_testkit::read_psbt(&signed_off_its_codes(&mut run)).expect("a PSBT");
    assert!(!signed.inputs.is_empty());
    for input in &signed.inputs {
        let by = input.partial_sigs.keys().next().expect("a signature");
        let (from, _) = &input.bip32_derivation[&by.inner];
        assert_eq!(from.to_bytes(), key);
    }
}

/// Invariant: In Faraday Demo on the small panel, two sample seeds with no description and a cosigner's typed account key are shaped into their wallet, whose first address Check the money shows once its sheet's hold is full.
/// Regression: I can't find one drew nothing in the Demo.
/// Owner: app
#[test]
fn samples_with_no_description_are_shaped_into_their_wallet_in_the_demo() {
    let mut run = Run::start_cameras(480, 640, 286, &["Camera"]);
    from_tools(&mut run);
    let [(guide, ..), _, (bacon, ..)] = samples();
    seed_scanned(&mut run, &guide);
    seed_scanned(&mut run, &bacon);
    if run.fixtures.camera_running() {
        run.input(Input::Key(Key::Escape));
        settle(&mut run);
    }
    bring(&mut run, own(B::NoDescription));
    bring(&mut run, own(B::Shape(Form::Keys(true))));
    bring(&mut run, own(B::Shape(Form::TypeKey)));
    for c in COSIGNER.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    bring(&mut run, own(B::Shape(Form::UseTyped)));
    bring(&mut run, own(B::Shape(Form::Make)));
    confirm(&mut run);
    let mut page = String::new();
    for _ in 0..20 {
        page.push_str(&texts(&run).concat().replace(' ', ""));
        run.input(Input::Wheel {
            at: faraday_port::values::Point { x: 240, y: 300 },
            dx: 0,
            dy: 24,
        });
        settle(&mut run);
    }
    assert!(page.contains(SHAPED), "{page}");
    bring(&mut run, forward());
    assert!(
        !texts(&run)
            .join(" ")
            .contains(EN.spend_backup_no_money_shows)
    );
}
