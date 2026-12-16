//! A seed or a share read on a key slot's Scan of Make a new wallet, and one read on Add a key's own
//! Scan while it stands for that slot, by drawn presses and the fixture's camera
//! (`docs/SCANNING.md` §4.3).

use faraday_create::{NewKind, Press as C};
use faraday_keys_area::Press as KeysPress;
use faraday_present::Pressed as _;
use faraday_strings::EN;

use super::create_codex32::HAND_MADE;
use super::home_scan::{WIDE, seed_sheet, seeds};
use super::{AppPress, Press, Run, create_press, has};

/// The master fingerprint of the key [`HAND_MADE`] makes, worked out outside Faraday (BIP-32's
/// master key in Python's standard library, with its own secp256k1).
const HAND_KEY: &str = "8ba5cc44";

/// Add a key's own Scan.
fn add_key_scan() -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::AddKey(faraday_add_key::Press::Ways(faraday_ways_in::Press::Scan)),
    )))
}

/// `press` pressed, and `code` held before the camera it turns on.
fn scan(run: &mut Run, press: &Press, code: &[u8]) {
    run.scroll_to(press);
    run.touch(press);
    run.rest();
    assert!(
        run.fixtures.camera_running(),
        "the press turns the camera on"
    );
    run.fixtures.camera_sees_qr(code);
    run.rest();
    assert!(
        !run.fixtures.camera_running(),
        "the read ended the scan: {:?}",
        run.texts()
    );
}

/// Make a new wallet on Keys for a multisig of three with a camera, its slots empty and Key 2's
/// question open.
fn on_key_2() -> Run {
    let (w, h, dpi) = WIDE[0];
    let mut run = Run::start_cameras(w, h, dpi, &["Camera"]);
    run.watch_text();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    run.rest();
    let no = faraday_present::vault_first::VaultPress::No;
    for press in [C::Vault(no), C::Kind(NewKind::Multi.index())] {
        run.touch(&create_press(press));
        run.rest();
    }
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
    // Key 1 is left for later, which asks for Key 2.
    run.touch(&create_press(C::SlotLater(0)));
    run.rest();
    assert!(has(&run, &create_press(C::Scan(1))), "Key 2 is asked");
    run
}

/// What Make a new wallet's row of key `n` says, its page on screen.
fn slot_row(run: &Run, n: &str) -> String {
    let create = faraday_create::ANCHORS[0];
    let shown = run.texts();
    assert_eq!(
        run.page(),
        (create.scope, create.n),
        "Make a new wallet is up: {shown:?}"
    );
    let name = EN.create_slot_mark.replace("{}", n);
    shown
        .iter()
        .rposition(|t| *t == name)
        .and_then(|i| shown.get(i + 1))
        .cloned()
        .unwrap_or_default()
}

/// Invariant: With Key 1 of a multisig left for later, a SeedQR read on Key 2's Scan opens the seed sheet, and the key it loads stands in Key 2, Key 1 still waiting; then a codex32 share read on Key 3's Scan opens Add a key's codex32 form with it in, and the share that completes the set, read on that form's own Scan, puts the key in Key 3.
/// Regression: A seed or a share on a key slot's Scan was shown on the read card with no way into the slot, so a key of the wallet had to be loaded elsewhere first; a share on Add a key's own Scan did nothing.
/// Owner: app
#[test]
fn a_seed_and_a_share_on_a_key_slots_scan_fill_that_slot() {
    let mut run = on_key_2();
    let (code, title, ..) = &seeds()[0];
    scan(&mut run, &create_press(C::Scan(1)), code);
    assert!(
        run.texts().join(" ").contains(title),
        "the seed sheet is up: {:?}",
        run.texts()
    );
    run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::Plain));
    run.rest();
    assert!(
        slot_row(&run, "2").contains("bf459b98"),
        "the seed's key stands in Key 2: {:?}",
        run.texts()
    );
    assert!(
        !slot_row(&run, "1").contains("bf459b98"),
        "Key 1 still waits: {:?}",
        run.texts()
    );

    scan(&mut run, &create_press(C::Scan(2)), HAND_MADE[0].as_bytes());
    assert!(has(&run, &add_key_scan()), "Add a key's form is up");
    scan(&mut run, &add_key_scan(), HAND_MADE[1].as_bytes());
    assert!(
        slot_row(&run, "3").contains(HAND_KEY),
        "the shares' key stands in Key 3: {:?}",
        run.texts()
    );
}

/// Invariant: With Add a key open on a share read on Key 2's Scan, a SeedQR read on its own Scan opens the seed sheet, and the key it loads goes to Key 2 as the shares' would; Make a new wallet is up again.
/// Regression: Add a key's own Scan did nothing with a SeedQR or a seed's words, and the key a seed sheet handed it forgot the slot Add a key was opened for.
/// Owner: app
#[test]
fn a_seed_on_add_a_keys_own_scan_goes_where_add_a_key_was_begun_for() {
    let mut run = on_key_2();
    scan(&mut run, &create_press(C::Scan(1)), HAND_MADE[0].as_bytes());
    let (code, title, ..) = &seeds()[0];
    scan(&mut run, &add_key_scan(), code);
    assert!(
        run.texts().join(" ").contains(title),
        "the seed sheet is up: {:?}",
        run.texts()
    );
    run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::Plain));
    run.rest();
    assert!(
        slot_row(&run, "2").contains("bf459b98"),
        "the seed's key stands in Key 2: {:?}",
        run.texts()
    );
}
