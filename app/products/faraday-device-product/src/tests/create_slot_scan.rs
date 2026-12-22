//! A seed, a share or a Krux code read on a key slot's Scan of Make a new wallet, and one read on Add a key's own
//! Scan while it stands for that slot, by drawn presses and the fixture's camera
//! (`docs/SCANNING.md` §4.3).

use faraday_create::{NewKind, Press as C};
use faraday_keys_area::Press as KeysPress;
use faraday_present::Pressed as _;
use faraday_strings::EN;

use super::create_codex32::HAND_MADE;
use super::home_scan::{WIDE, seed_sheet, seeds};
use super::krux_sheet;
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

/// Invariant: A Krux code read on Key 2's Scan asks its passphrase on a sheet over Make a new wallet: Cancel leaves the page with Key 2 still asked, and the right passphrase opens the seed sheet, whose key stands in Key 2. One read on the own Scan of Add a key, open for Key 2, ends in Key 2 as well.
/// Regression: Both scans showed the code on the read card with no way into the slot, or its seed was loaded as a key of the session's with the slot forgotten (main 30d954098).
/// Owner: app
#[test]
fn a_krux_code_on_a_key_slots_scan_and_on_add_a_keys_fills_that_slot() {
    let passed = |run: &mut Run| {
        krux_sheet::opened_with(run, krux_sheet::PASSPHRASE);
        let id = faraday_strings::fill(EN.kef_id_line, &["paper"]);
        assert!(run.texts().contains(&id), "{:?}", run.texts());
        run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::Plain));
        run.rest();
        assert!(
            slot_row(run, "2").contains(krux_sheet::KEY),
            "the code's key stands in Key 2: {:?}",
            run.texts()
        );
    };
    let cancel = krux_sheet::sheet(|k| *k == faraday_krux::Press::CancelRead);
    let mut run = on_key_2();
    scan(&mut run, &create_press(C::Scan(1)), &krux_sheet::code());
    run.touch_where(cancel);
    run.rest();
    assert!(!run.draws_where(krux_sheet::sheet(|_| true)), "it closed");
    assert!(has(&run, &create_press(C::Scan(1))), "Key 2 is asked still");
    scan(&mut run, &create_press(C::Scan(1)), &krux_sheet::code());
    passed(&mut run);

    let mut run = on_key_2();
    scan(&mut run, &create_press(C::Scan(1)), HAND_MADE[0].as_bytes());
    scan(&mut run, &add_key_scan(), &krux_sheet::code());
    passed(&mut run);
}

/// Invariant: A codex32 share a Krux code held, read on Key 2's Scan of Make a new wallet, opens Add a key's codex32 form for that slot with the share in; the share that completes the set, read on the form's own Scan, puts the key in Key 2.
/// Regression: What the code held went to Add a key for itself, so the set's key was loaded and Key 2 still waited (main's `scan_part_routed` for a slot).
/// Owner: app
#[test]
fn a_share_a_krux_code_held_on_a_key_slots_scan_fills_that_slot() {
    let mut run = on_key_2();
    let held = super::krux_contents::sealed(HAND_MADE[0].as_bytes());
    scan(&mut run, &create_press(C::Scan(1)), &held);
    krux_sheet::opened_with(&mut run, krux_sheet::PASSPHRASE);
    assert!(has(&run, &add_key_scan()), "Add a key's form is up");
    scan(&mut run, &add_key_scan(), HAND_MADE[1].as_bytes());
    assert!(
        slot_row(&run, "2").contains(HAND_KEY),
        "the shares' key stands in Key 2: {:?}",
        run.texts()
    );
}

/// Invariant: A note a Krux code held, used as a passphrase where the code was read for Key 2 (on Key 2's Scan, or on the own Scan of Add a key open for Key 2), goes on to a scan whose seed fills Key 2 with that passphrase.
/// Regression: The seed read next was loaded for the session with the slot forgotten, and Key 2 stayed empty.
/// Owner: app
#[test]
fn a_krux_note_used_as_a_passphrase_keeps_the_key_slot() {
    use faraday_krux::Press as K;
    let (seed, _, _, with_pass) = &seeds()[0];
    let key: String = with_pass.iter().map(|b| format!("{b:02x}")).collect();
    let note = super::krux_contents::sealed(b"correct horse");
    for on_add_a_key in [false, true] {
        let mut run = on_key_2();
        if on_add_a_key {
            scan(&mut run, &create_press(C::Scan(1)), HAND_MADE[0].as_bytes());
            scan(&mut run, &add_key_scan(), &note);
        } else {
            scan(&mut run, &create_press(C::Scan(1)), &note);
        }
        krux_sheet::opened_with(&mut run, krux_sheet::PASSPHRASE);
        run.touch_where(krux_sheet::sheet(|k| *k == K::UsePassphrase));
        run.rest();
        assert!(run.fixtures.camera_running(), "{:?}", run.texts());
        run.fixtures.camera_sees_qr(seed);
        run.rest();
        run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::WithPass));
        run.rest();
        assert!(
            slot_row(&run, "2").contains(&key),
            "on Add a key {on_add_a_key}: {:?}",
            run.texts()
        );
    }
}

/// Invariant: A cosigner's account key a Krux code held, read on Key 2's Scan of Make a new wallet, stands in Key 2 with Key 1 still waiting; one opened on Add a key's Krux code form while the wallet waits for a key goes to the wallet too, in the first slot that waits.
/// Regression: The key was only filed, or read on Key 2's Scan it filled Key 1, the first slot that waited (main's `create_scan_arrived`).
/// Owner: app
#[test]
fn an_account_key_a_krux_code_held_on_a_key_slots_scan_fills_that_slot() {
    let mut run = on_key_2();
    let held = super::krux_contents::sealed(super::spend_backup::COSIGNERS[0].as_bytes());
    scan(&mut run, &create_press(C::Scan(1)), &held);
    krux_sheet::opened_with(&mut run, krux_sheet::PASSPHRASE);
    assert!(
        slot_row(&run, "2").contains("e3648d1b"),
        "the cosigner's key stands in Key 2: {:?}",
        run.texts()
    );
    assert!(!slot_row(&run, "1").contains("e3648d1b"), "Key 1 waits");

    let mut run = on_key_2();
    super::krux_contents::to_the_form(&mut run);
    super::krux_contents::scanned_there(&mut run, super::spend_backup::COSIGNERS[0].as_bytes());
    krux_sheet::opened_with(&mut run, krux_sheet::PASSPHRASE);
    assert!(
        slot_row(&run, "1").contains("e3648d1b"),
        "the wallet has the key: {:?}",
        run.texts()
    );
}

/// Invariant: A cosigner's account key with a Nostr private key under it, held in a Krux code and opened on Add a key while a wallet being made waits for a key, is said not to be taken, on the sheet, which stays up; the private key is not shown.
/// Regression: The two went to the wallet's slot, and the text was filed in Files as a public key with the private key in it.
/// Owner: app
#[test]
fn an_account_key_with_a_secret_under_it_is_not_the_waiting_slots() {
    use super::krux_contents::{not_taken, scanned_there, to_the_form};
    let secret = "nsec1vl029mgpspedva04g90vltkh6fvh240zqtv9k0t9af8935ke9laqsnlfe5";
    let held = format!("{}\n{secret}\n", super::spend_backup::COSIGNERS[0]);
    let mut run = on_key_2();
    to_the_form(&mut run);
    scanned_there(&mut run, held.as_bytes());
    krux_sheet::opened_with(&mut run, krux_sheet::PASSPHRASE);
    let texts = run.texts();
    assert!(texts.contains(&not_taken(EN.read_account_key)), "{texts:?}");
    assert!(!texts.iter().any(|t| t.contains("nsec1")), "{texts:?}");
}
