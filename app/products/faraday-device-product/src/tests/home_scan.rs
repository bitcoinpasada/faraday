//! Home's Scan on the device, by drawn presses and the fixture's camera: a QR code held before
//! the camera is drawn into its frame and read by the scanner's own pass, as the camera adapter
//! reads it, and what it is goes where `docs/SCANNING.md` §4.2 sends it. A seed read loads into
//! the session pane's Keys rows (§6), read from the rows themselves: each row's details name its
//! key.

use faraday_port::event::{Input, Key};
use faraday_strings::{EN, fill};

use super::backup_copy_scan::hex;
use super::{AppPress, Press, Run, session_press};

/// A seed no one has published ("leader kingdom ... crucial", the tests' ORDINARY) as a SeedQR:
/// each word's index on the list as four digits; and as a CompactSeedQR: its 128 bits of
/// entropy. Both worked out from the BIP-39 word list outside Faraday.
pub(super) const SEEDQR: &str = "101209810791018202801228107708041164059800370419";
const COMPACT_16: &str = "7e8f558b8b62313321ab24918958129a";

/// A 24-word seed no one has published, as a CompactSeedQR: 256 bits of entropy chosen for the
/// test ("dentist wear blur ... planet review").
const COMPACT_32: &str = "3a9f0c61d7e24b85c0f1a6d39e7b28504c6fe1d28a93b7055de41c8f26b0a97d";

/// The passphrase the tests add.
const PASSPHRASE: &str = "correct horse";

/// The owner's windows: a laptop's and a full-HD monitor's.
pub(super) const WIDE: [(u16, u16, u16); 2] = [(1280, 800, 96), (1920, 1080, 96)];

/// A seed's code as the camera reads it, the seed sheet's title for it, and its key's master
/// fingerprints without and with the passphrase.
type Seed = (Vec<u8>, &'static str, [u8; 4], [u8; 4]);

/// Each code as the camera reads it, the seed sheet's title for it, and the master fingerprints
/// of its seed with no passphrase and with [`PASSPHRASE`], worked out outside Faraday (BIP-39's
/// PBKDF2 and BIP-32's master key in Python's standard library, with its own secp256k1).
pub(super) fn seeds() -> [Seed; 3] {
    [
        (
            SEEDQR.as_bytes().to_vec(),
            EN.seed_read_seedqr_read,
            [0xbf, 0x45, 0x9b, 0x98],
            [0x21, 0x9a, 0xe2, 0xe6],
        ),
        (
            hex(COMPACT_16),
            EN.seed_read_compact_read,
            [0xbf, 0x45, 0x9b, 0x98],
            [0x21, 0x9a, 0xe2, 0xe6],
        ),
        (
            hex(COMPACT_32),
            EN.seed_read_compact_read,
            [0x03, 0xd7, 0xf4, 0x81],
            [0x1d, 0x78, 0xd2, 0xaf],
        ),
    ]
}

/// The press of the sidebar's and the rail's Scan.
pub(super) fn open_scan() -> Press {
    Press::App(AppPress::Device(faraday_device::Press::OpenScan))
}

/// Whether the press is the seed sheet's that `is`.
pub(super) fn seed_sheet(is: impl Fn(&faraday_seeds::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Seeds(s)
            ))) if is(s)
        )
    }
}

/// The device on a wide window with a camera, Home's Scan pressed and the camera on.
pub(super) fn scanning() -> Run {
    scanning_at((1920, 1080, 160))
}

/// The device on a display of `size` with a camera, Home's Scan pressed and the camera on.
pub(super) fn scanning_at(size: (u16, u16, u16)) -> Run {
    let mut run = Run::start_cameras(size.0, size.1, size.2, &["Camera"]);
    run.watch_text();
    run.touch(&open_scan());
    assert!(run.fixtures.camera_running(), "the camera's stream runs");
    run
}

/// `code` held before the camera on Home's Scan on a display of `size`: the seed sheet titled
/// `title` is up.
pub(super) fn seed_sheet_up(size: (u16, u16, u16), code: &[u8], title: &str) -> Run {
    let mut run = scanning_at(size);
    run.fixtures.camera_sees_qr(code);
    run.rest();
    assert!(
        !run.fixtures.camera_running(),
        "{size:?}: {title}: the read ended the scan: {:?}",
        run.texts()
    );
    assert!(
        run.texts().join(" ").contains(title),
        "{size:?}: the seed sheet is up titled {title}: {:?}",
        run.texts()
    );
    run
}

/// Home's page, as the runtime names the page it stands on.
pub(super) fn home_page() -> (&'static str, u32) {
    let a = faraday_device::anchor(faraday_device::Page::Home);
    (a.scope, a.n)
}

/// The fingerprints of the keys the session pane's Keys rows hold on the wide layout: each row
/// pressed opens the key's details beside the pane, whose offers name the key by its
/// fingerprint, and pressed again closes them.
pub(super) fn pane_keys(run: &mut Run) -> Vec<[u8; 4]> {
    use faraday_present::SessionPress as S;
    let mut rows: Vec<Press> = Vec::new();
    for h in run.runtime.hits() {
        if matches!(session_press(&h.press), Some(S::Key(_))) && !rows.contains(&h.press) {
            rows.push(h.press.clone());
        }
    }
    let mut keys = Vec::new();
    for row in rows {
        run.touch(&row);
        run.rest();
        keys.extend(
            run.runtime
                .hits()
                .iter()
                .find_map(|h| match session_press(&h.press) {
                    Some(S::Use(_, fp)) => Some(*fp),
                    _ => None,
                }),
        );
        run.touch(&row);
        run.rest();
    }
    keys
}

/// Invariant: A SeedQR, and a CompactSeedQR of 16 and of 32 bytes, held before the camera on Home's Scan at the owner's window sizes open the seed sheet titled for the form read, and Use without a passphrase loads the seed's key: the sheet goes, Home stays, and the session pane's Keys rows hold that key.
/// Regression: The test of a seed scanned on Home's Scan found the key's fingerprint drawn anywhere on the screen, which the Published words caution over the page also draws, so it never saw whether the key reached the pane's rows; a CompactSeedQR whose bytes are no UTF-8 was read as lossy text, named "Nothing Faraday reads", the camera staying on; and the sheet named no form read (main 19ee1e6bb).
/// Owner: app
#[test]
fn a_seed_read_on_homes_scan_loads_its_key_into_the_pane() {
    for size in WIDE {
        for (code, title, plain, _) in seeds() {
            let mut run = seed_sheet_up(size, &code, title);
            run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::Plain));
            run.rest();
            assert!(
                !run.draws_where(seed_sheet(|_| true)),
                "{size:?}: {title}: the sheet is gone"
            );
            assert_eq!(run.page(), home_page(), "{size:?}: {title}: Home stays");
            assert_eq!(pane_keys(&mut run), vec![plain], "{size:?}: {title}");
        }
    }
}

/// Invariant: A SeedQR, and a CompactSeedQR of 16 and of 32 bytes, read on Home's Scan and loaded by Add a passphrase, the passphrase typed in both fields and Use with it, put the key the seed makes with that passphrase into the session pane's Keys rows, and not the key it makes without one.
/// Regression: Only Use without a passphrase was driven from Home's Scan, so a seed loaded with a passphrase was never seen to reach the pane.
/// Owner: app
#[test]
fn a_seed_read_on_homes_scan_loads_with_a_passphrase_into_the_pane() {
    use faraday_pass_field::{Press as F, Which};
    for (code, title, _, with) in seeds() {
        let mut run = seed_sheet_up(WIDE[0], &code, title);
        run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::AddPass));
        run.rest();
        for which in [Which::First, Which::Again] {
            run.touch_where(seed_sheet(move |s| {
                matches!(s, faraday_seeds::Press::Pass(F::Box(w) | F::At(w, _)) if *w == which)
            }));
            for c in PASSPHRASE.chars() {
                run.input(Input::Key(Key::Char(c)));
            }
            run.rest();
        }
        run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::WithPass));
        run.rest();
        assert!(
            !run.draws_where(seed_sheet(|_| true)),
            "{title}: the sheet is gone: {:?}",
            run.texts()
        );
        assert_eq!(pane_keys(&mut run), vec![with], "{title}");
    }
}

/// Invariant: A seed read on Home's Scan, a stick put in while its sheet is up and Use pressed, is refused on the seed sheet, which stays open saying keys load only with no stick attached, and no key comes into the session pane. (Home's Scan does not open the camera with a stick in, and the self-test gate is behind the failed self-test's own page, so a stick put in at the sheet is the gate a person can meet there.)
/// Regression: The sheet closed at Use and handed the words to Add a key, whose refusal was a line on its own page, not on screen from Home: the key never reached the session and nothing said why (`docs/SCANNING.md` §6).
/// Owner: app
#[test]
fn a_seed_read_on_homes_scan_with_a_stick_put_in_is_refused_on_the_sheet() {
    let kit = super::Kit::with_an_empty_stick();
    let stick = faraday_port::storage::StickId(faraday_text::Text::of("stick"));
    let (w, h, dpi) = WIDE[0];
    let mut fixtures = faraday_fixture_adapters::Fixtures::device(&kit.0);
    fixtures.display_of(w, h, dpi);
    fixtures.camera(&["Camera"]);
    let mut run = Run::start_with(fixtures, w, h);
    run.fixtures
        .input(&[faraday_fixture_adapters::Scripted::Stick(
            stick.clone(),
            false,
        )]);
    run.settle();
    run.watch_text();
    run.touch(&open_scan());
    assert!(run.fixtures.camera_running(), "the camera's stream runs");
    run.fixtures.camera_sees_qr(SEEDQR.as_bytes());
    run.rest();
    assert!(
        run.texts().iter().any(|t| t == EN.seed_read_seedqr_read),
        "the seed sheet is up: {:?}",
        run.texts()
    );
    run.fixtures
        .input(&[faraday_fixture_adapters::Scripted::Stick(stick, true)]);
    run.settle();
    run.rest();
    run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::Plain));
    run.rest();
    assert!(
        run.draws_where(seed_sheet(|s| *s == faraday_seeds::Press::Cancel)),
        "the sheet stays: {:?}",
        run.texts()
    );
    let says = EN
        .stick_keys_keys_load
        .split("{}")
        .next()
        .unwrap_or_default();
    assert!(
        run.texts().iter().any(|t| t.starts_with(says)),
        "the sheet says why: {:?}",
        run.texts()
    );
    assert_eq!(pane_keys(&mut run), Vec::<[u8; 4]>::new(), "no key loaded");
}

/// Invariant: A code Home's Scan has nowhere to take is named on the scanner's line by what it is, and the camera stays on for the next code.
/// Regression: The scan closed on any code and nothing said what had happened to it.
/// Owner: app
#[test]
fn a_code_homes_scan_does_not_take_is_named_and_the_camera_stays_on() {
    let mut run = scanning();
    run.fixtures.camera_sees_qr(b"hello, a plain text");
    run.rest();
    assert!(run.fixtures.camera_running(), "the camera stays on");
    let named = fill(
        EN.read_not_here,
        &[faraday_scan::said::label(faraday_scan::Kind::Text, &EN)],
    );
    assert!(
        run.texts().contains(&named),
        "the line names the text: {:?}",
        run.texts()
    );
}

/// A wallet description of another network than the session's, so it does not load here.
pub(super) fn description_not_loading() -> String {
    super::restore_load_wallet::TESTNET.to_string()
}

/// Whether a line on screen says a description was not loaded.
pub(super) fn says_not_loaded(texts: &[String]) -> bool {
    let (head, tail) = EN.read_not_loaded.split_once("{}").expect("it says why");
    texts
        .iter()
        .any(|t| t.starts_with(head) && t.ends_with(tail) && t.len() > head.len() + tail.len())
}

/// Invariant: A wallet description Home's Scan reads that does not load is said on the scanner's line, the scan stays open with the camera on, and no confirmation sheet comes up.
/// Regression: The scan closed and the refusal was a passing note, so the person was left where they pressed with nothing in the session (F356 point 9).
/// Owner: app
#[test]
fn a_description_that_does_not_load_is_said_on_homes_scan() {
    let mut run = Run::start_cameras(480, 640, 286, &["Camera"]);
    run.watch_text();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Scan,
    ))));
    run.rest();
    assert!(run.fixtures.camera_running(), "Home's Scan is on");
    run.fixtures
        .camera_sees_qr(description_not_loading().as_bytes());
    run.rest();
    assert!(says_not_loaded(&run.texts()), "{:?}", run.texts());
    assert!(run.fixtures.camera_running(), "the scan stays open");
    assert!(
        !run.texts()
            .iter()
            .any(|t| t.starts_with(EN.wallet_confirm_head)),
        "{:?}",
        run.texts()
    );
}
