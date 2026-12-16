//! Make a new wallet's Scan its xpub in Faraday Demo, run by drawn presses with the fixture's
//! camera: what it reads goes into the key slot it was pressed on.

use faraday_create::{NewKind, Press as C};
use faraday_present::{FlowPress, Pressed as _};
use faraday_strings::EN;

use super::Run;
use crate::Press;

/// A cosigner's native SegWit multisig account key, with its origin.
const KEY: &str = "[0f056943/48h/1h/0h/2h]tpubDF2rnouQaaYrXF4noGTv6rQYmx87cQ4GrUdhpvXkhtChwQPbdGTi8GA88NUaSrwZBwNsTkC9bFkkC8vDyGBVVAQTZ2AS6gs68RQXtXcCvkP";

fn create(press: C) -> Press {
    Press::App(faraday_online::Press::Device(
        faraday_device::Press::Wallets(faraday_wallets_area::Press::Create(FlowPress::Own(press))),
    ))
}

fn settle(run: &mut Run) {
    for _ in 0..10 {
        run.fixtures.advance(100);
        run.settle();
    }
}

fn pressed(run: &mut Run, press: &Press) {
    super::wheel_to(run, &|p| p == press);
    run.touch_where(&|p| p == press);
    settle(run);
}

fn texts(run: &Run) -> Vec<String> {
    faraday_app_test::ink_texts(run.runtime.seen().ink)
}

/// Invariant: With Key 1 and Key 2 of a multisig both left for a cosigner, Key 2 opened again and its Scan pressed, the scanner asks for Key 2's xpub, and the account key the camera reads stands in Key 2; Key 1 still waits.
/// Regression: The scan asked for a seed and named no slot: the scanner refused an xpub as a kind it does not take, and a key that came went to the first slot that waited.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn a_cosigners_key_scanned_on_key_2_stands_in_key_2() {
    let mut run = Run::start_cameras(1280, 800, 170, &["Camera"]);
    run.runtime.record_ink(true);
    settle(&mut run);
    pressed(
        &mut run,
        &Press::App(faraday_online::Press::Device(faraday_device::Press::Home(
            faraday_home::Press::Make,
        ))),
    );
    let no = faraday_present::vault_first::VaultPress::No;
    pressed(&mut run, &create(C::Vault(no)));
    pressed(&mut run, &create(C::Kind(NewKind::Multi.index())));
    run.touch_where(&|p| p.kind() == "faraday-present.Forward");
    settle(&mut run);
    pressed(&mut run, &create(C::SlotLater(0)));
    pressed(&mut run, &create(C::SlotLater(1)));
    pressed(&mut run, &create(C::SlotPick(1)));
    pressed(&mut run, &create(C::Scan(1)));
    let title = EN.scan_title_xpub.replace("{}", "2");
    let shown = texts(&run);
    assert!(
        shown.iter().any(|t| t.contains(&title)),
        "the scanner is titled for Key 2: {shown:?}"
    );
    run.fixtures.camera_code(KEY.as_bytes());
    settle(&mut run);
    assert!(!run.fixtures.camera_running(), "the camera is off");
    let shown = texts(&run);
    // What a key's row in Your choices says: the line after its name, the rows being the last
    // things drawn with those names.
    let row = |n: &str| {
        let at = shown
            .iter()
            .rposition(|t| *t == EN.create_slot_mark.replace("{}", n));
        at.and_then(|i| shown.get(i + 1)).cloned()
    };
    assert_eq!(
        row("1").as_deref(),
        Some(EN.create_someone_else),
        "Key 1 still waits: {shown:?}"
    );
    assert!(
        row("2").is_some_and(|t| t.contains("0f056943")),
        "the key stands in Key 2: {shown:?}"
    );
    assert!(
        run.draws_where(&|p| *p == create(C::Scan(2))),
        "Key 3 is the one asked next"
    );
}
