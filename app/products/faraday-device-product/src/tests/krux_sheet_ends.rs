//! The sheet that opens a Krux code, and what ends it or feeds it, as a person meets it: a stick
//! put in, a lock, a code from Files, a code of raw bytes, and a note used as the next seed's
//! passphrase (`docs/KEF.md` §6).

use faraday_fixture_adapters::Scripted;
use faraday_krux::{Press as KruxPress, Slot};
use faraday_port::event::{Input, Key};
use faraday_seed_checks::Press as SeedPress;
use faraday_strings::EN;

use super::krux_contents::{says_not_taken, scanned_there, sealed, to_the_form};
use super::krux_reads::{in_the_inbox, krux};
use super::krux_sheet::{KEY, PASSPHRASE, code, opened_with, sheet, way};
use super::seed_forms::{at_the_seed_card, reads, seed, tap};
use super::{Run, open_keys_page};

/// The Pi's panel.
const PI: (u16, u16, u16) = (480, 640, 286);

/// Whether the sheet is up.
fn up(run: &Run) -> bool {
    run.draws_where(sheet(|_| true))
}

/// `held` in a Krux code read on Add a key's form, its sheet up with part of a passphrase typed.
fn half_typed(run: &mut Run, held: &[u8]) {
    to_the_form(run);
    scanned_there(run, held);
    run.touch_where(sheet(|k| {
        matches!(
            k,
            KruxPress::Pass(Slot::Read, faraday_pass_field::Press::Box(_))
        )
    }));
    for c in "krux".chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    assert!(up(run), "{:?}", run.texts());
}

/// Invariant: A stick put in while a Krux code's sheet is up closes the sheet, whether a passphrase is being typed or the sheet says what the code held is not taken.
/// Regression: The sheet stayed up with a stick in, over a code read and a line that belonged to it (main's `kef_stick_arrived`).
/// Owner: app
#[test]
fn a_stick_put_in_closes_the_krux_sheet() {
    // A public address, which no page takes from a Krux code.
    const ADDRESS: &[u8] = b"bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq";
    let plug = |run: &mut Run, put_in| {
        let stick = faraday_port::storage::StickId(faraday_text::Text::of("stick"));
        run.fixtures.input(&[Scripted::Stick(stick, put_in)]);
        run.settle();
        run.rest();
    };
    for opened in [false, true] {
        let (mut run, _kit) = in_the_inbox("sheet-stick", &[("a.kef", code())], PI);
        run.fixtures.camera(&["Camera"]);
        run.settle();
        run.watch_text();
        if opened {
            to_the_form(&mut run);
            scanned_there(&mut run, ADDRESS);
            opened_with(&mut run, PASSPHRASE);
            assert!(says_not_taken(&run.texts()), "{:?}", run.texts());
            assert!(up(&run), "the sheet says so");
        } else {
            half_typed(&mut run, ADDRESS);
        }
        plug(&mut run, true);
        assert!(!up(&run), "opened {opened}: {:?}", run.texts());
        plug(&mut run, false);
        assert!(!up(&run), "opened {opened}: it does not come back");
    }
}

/// Invariant: A lock taken while a Krux code's sheet is up, part of its passphrase typed, leaves no sheet: the code is read again after it.
/// Regression: The code read, or what was typed for it, outlived the lock.
/// Owner: app
#[test]
fn a_lock_closes_the_krux_sheet() {
    let mut run = Run::start_cameras(PI.0, PI.1, PI.2, &["Camera"]);
    run.watch_text();
    half_typed(&mut run, super::ORDINARY.as_bytes());
    // Left alone, the device locks itself.
    for _ in 0..120 {
        if run.fixtures.kept().is_some() {
            break;
        }
        run.fixtures.advance(60_000);
        run.settle();
    }
    assert!(run.fixtures.kept().is_some(), "it locked");
    assert!(!up(&run), "{:?}", run.texts());
    assert!(!super::backup_flow_way_in::after_the_lock(&run).draws_where(sheet(|_| true)));
}

/// Invariant: On My seed makes my wallet's Seed card, a Krux code taken From Files on the card's Krux code form asks its passphrase on the sheet, and the seed it holds is the card's.
/// Regression: Only a code the camera read reached the card; one in Files did nothing, or loaded a key in place of answering the card.
/// Owner: app
#[test]
fn the_seed_card_takes_a_krux_code_from_files() {
    let (mut run, _kit) = in_the_inbox("card-file", &[("seed.kef", code())], PI);
    run.watch_text();
    at_the_seed_card(&mut run);
    way(&mut run, "other forms");
    way(&mut run, "krux");
    tap(&mut run, seed(|p| matches!(p, SeedPress::KruxFile(_))));
    assert!(up(&run), "its sheet: {:?}", run.texts());
    opened_with(&mut run, PASSPHRASE);
    assert!(!up(&run), "the code is open: {:?}", run.texts());
    tap(&mut run, seed(|p| *p == SeedPress::NoPass));
    tap(
        &mut run,
        seed(|p| *p == SeedPress::Pick(faraday_seed_checks::Account::NativeSegwit)),
    );
    assert!(reads(&mut run, KEY), "{:?}", run.page_lines());
}

/// The Krux tool opened, `code` read by its own Scan and opened with its passphrase.
fn read_on_the_tool(run: &mut Run, code: &[u8]) {
    open_keys_page(run, faraday_kernel::Tool::KruxCode);
    run.rest();
    tap(run, krux(|k| *k == KruxPress::Scan));
    run.fixtures.camera_sees_qr(code);
    run.rest();
    run.touch_where(krux(|k| {
        matches!(
            k,
            KruxPress::Pass(Slot::Read, faraday_pass_field::Press::Box(_))
        )
    }));
    for c in PASSPHRASE.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    tap(run, krux(|k| *k == KruxPress::Open));
}

/// The scan a note's Use as a passphrase opened: a SeedQR read there comes to its sheet with the
/// note in its fields, and its key loads with it.
fn seed_with_the_note(run: &mut Run) {
    use super::home_scan::seed_sheet;
    use faraday_seeds::Press as S;
    assert!(run.fixtures.camera_running(), "{:?}", run.texts());
    assert!(
        run.texts().iter().any(|t| t == EN.scan_scan_a_seedqr),
        "{:?}",
        run.texts()
    );
    let (code, _, _, with_pass) = &super::home_scan::seeds()[0];
    run.fixtures.camera_sees_qr(code);
    run.rest();
    assert!(!run.draws_where(seed_sheet(|s| *s == S::AddPass)));
    run.touch_where(seed_sheet(|s| *s == S::WithPass));
    run.rest();
    let key: String = with_pass.iter().map(|b| format!("{b:02x}")).collect();
    assert!(reads(run, &key), "{key}: {:?}", run.page_lines());
}

/// Invariant: A Krux code of raw bytes, which are no text, read by the Krux tool's own Scan is opened there as one from Files is: its passphrase, then the note it holds.
/// Regression: Only a code that is text reached the tool from the camera, so one as a Krux device draws it by default was dropped.
/// Owner: app
#[test]
fn the_tools_own_scan_opens_a_code_of_raw_bytes() {
    let raw = sealed(b"a note of the tool's");
    assert!(core::str::from_utf8(&raw).is_err(), "it is no text");
    let mut run = Run::start_cameras(PI.0, PI.1, PI.2, &["Camera"]);
    run.watch_text();
    read_on_the_tool(&mut run, &raw);
    assert!(
        run.draws_where(krux(|k| *k == KruxPress::UsePassphrase)),
        "the note is open: {:?}",
        run.texts()
    );
}

/// Invariant: A note opened from a Krux code on Add a key's form and used as a passphrase opens Add a key's own Scan, titled for a SeedQR, and the seed read there comes to its sheet with that passphrase in its fields, and loads with it.
/// Regression: Home's Scan opened in its place, which takes descriptions and PSBTs and lands on Home (main's `kef_use_as_passphrase` opened the scanner of a seed).
/// Owner: app
#[test]
fn a_note_used_as_a_passphrase_goes_on_to_add_a_keys_scan() {
    let mut run = Run::start_cameras(PI.0, PI.1, PI.2, &["Camera"]);
    run.watch_text();
    to_the_form(&mut run);
    scanned_there(&mut run, b"correct horse");
    opened_with(&mut run, PASSPHRASE);
    tap(&mut run, sheet(|k| *k == KruxPress::UsePassphrase));
    seed_with_the_note(&mut run);
}

/// Invariant: A note opened by the Krux tool and used as a passphrase goes on to Add a key's Scan, and the seed read there loads with that passphrase.
/// Regression: The tool kept the passphrase and opened no scan, or the scan's read was lost as the page changed under it (main's `kef_use_as_passphrase`).
/// Owner: app
#[test]
fn a_note_the_tool_opened_is_the_next_scans_passphrase() {
    let mut run = Run::start_cameras(PI.0, PI.1, PI.2, &["Camera"]);
    run.watch_text();
    read_on_the_tool(&mut run, &sealed(b"correct horse"));
    tap(&mut run, krux(|k| *k == KruxPress::UsePassphrase));
    seed_with_the_note(&mut run);
}
