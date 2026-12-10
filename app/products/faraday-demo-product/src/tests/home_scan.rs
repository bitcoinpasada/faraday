//! Home's Scan in Faraday Demo, by drawn presses and the fixture's camera: a QR code held before
//! the camera is drawn into its frame and read by the scanner's own pass, as the window's camera
//! adapter reads it, and what it is goes where `docs/SCANNING.md` §4.2 sends it.

use faraday_present::Pressed as _;
use faraday_strings::EN;

use super::Run;
use crate::Press;

/// Faraday's sample seeds Practice takes, as Home's Scan reads them, the seed sheet's title for
/// each, and the master fingerprints each makes with no passphrase and with the samples' one
/// ("faraday"), worked out outside Faraday: the guide's twelve words as a SeedQR (each word's
/// index on the list as four digits) and as a CompactSeedQR (its 128 bits of entropy), and
/// "bacon" twenty-four times as a CompactSeedQR (its 256 bits).
fn samples() -> [(Vec<u8>, &'static str, [u8; 4], [u8; 4]); 3] {
    [
        (
            b"021608661420159102170867142015900216086714211834".to_vec(),
            EN.seed_read_seedqr_read,
            [0x3d, 0xca, 0x68, 0x05],
            [0xab, 0xc8, 0xd7, 0x3b],
        ),
        (
            hex("1b0d8ac66371b2d8ec66361b0d8ec6f2"),
            EN.seed_read_compact_read,
            [0x3d, 0xca, 0x68, 0x05],
            [0xab, 0xc8, 0xd7, 0x3b],
        ),
        (
            hex("1142284508a1142284508a1142284508a1142284508a1142284508a114228450"),
            EN.seed_read_compact_read,
            [0x9a, 0x6a, 0x25, 0x80],
            [0xe0, 0xb4, 0xce, 0xdf],
        ),
    ]
}

/// The samples' passphrase.
const PASSPHRASE: &str = "faraday";

/// A seed no one has published, which Practice does not take, as a SeedQR.
const NOT_A_SAMPLE: &str = "101209810791018202801228107708041164059800370419";

/// The owner's windows: a laptop's and a full-HD monitor's.
const WIDE: [(u16, u16, u16); 2] = [(1280, 800, 96), (1920, 1080, 96)];

/// The first published BIP-39 test seed's key, "abandon" eleven times and "about".
const SEED_KEY: [u8; 4] = [0x73, 0xc5, 0xda, 0x0a];

/// The bytes of a hex string.
fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|k| u8::from_str_radix(&s[k..k + 2], 16).expect("hex"))
        .collect()
}

/// A whole description of a single key on Testnet: ORDINARY's account key at m/84'/1'/0', as
/// `faraday-restore`'s tests read it.
const TESTNET: &str = "wpkh([bf459b98/84h/1h/0h]tpubDDXYaqVmTf6pEsoqkMQyjfRnSYBmzVygJYH8afkmtFV8kvDJmbWoxL48csRzrgJQv9swyex22HBiDLiREA3xkFGLwx6C2pzQScTQRQn9Tmp/<0;1>/*)";

/// The press of the sidebar's and the rail's Scan.
fn open_scan() -> Press {
    Press::App(faraday_online::Press::Device(
        faraday_device::Press::OpenScan,
    ))
}

/// Whether the press is the seed sheet's control of this kind (`Plain`, `Cancel`).
fn seed_sheet(p: &Press, kind: &str) -> bool {
    p.kind().strip_prefix("faraday-seeds.") == Some(kind)
}

/// Faraday Demo on a wide window with a camera, Home's Scan pressed and the camera on, with the
/// text each frame draws recorded.
fn scanning() -> Run {
    scanning_at((1920, 1080, 160))
}

/// Faraday Demo on a display of `size` with a camera, Home's Scan pressed and the camera on,
/// with the text each frame draws recorded.
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn scanning_at(size: (u16, u16, u16)) -> Run {
    let mut run = Run::start_cameras(size.0, size.1, size.2, &["Camera"]);
    run.runtime.record_ink(true);
    run.touch(&open_scan());
    assert!(run.fixtures.camera_running(), "the camera's stream runs");
    run
}

/// Half a second of the clock, so what the last press changed is drawn.
fn rest(run: &mut Run) {
    for _ in 0..5 {
        run.fixtures.advance(100);
        run.settle();
    }
}

/// The lines of text the last frame drew.
fn texts(run: &Run) -> Vec<String> {
    faraday_app_test::ink_texts(run.runtime.seen().ink)
}

/// Whether the press is on a row of Home's session pane, and which.
fn session(p: &Press) -> Option<&faraday_present::SessionPress> {
    match p {
        Press::App(faraday_online::Press::Device(faraday_device::Press::Home(
            faraday_home::Press::Session(s),
        ))) => Some(s),
        _ => None,
    }
}

/// The fingerprints of the keys Home's session pane's Keys rows hold on the wide layout: each
/// row pressed opens the key's details, whose offers name the key, and pressed again closes them.
fn pane_keys(run: &mut Run) -> Vec<[u8; 4]> {
    use faraday_present::SessionPress as S;
    let mut rows: Vec<Press> = Vec::new();
    for h in run.runtime.hits() {
        if matches!(session(&h.press), Some(S::Key(_))) && !rows.contains(&h.press) {
            rows.push(h.press.clone());
        }
    }
    let mut keys = Vec::new();
    for row in rows {
        run.touch(&row);
        rest(run);
        eprintln!(
            "DBG hits {:?}",
            run.runtime
                .hits()
                .iter()
                .map(|h| h.press.kind())
                .collect::<Vec<_>>()
        );
        keys.extend(
            run.runtime
                .hits()
                .iter()
                .find_map(|h| match session(&h.press) {
                    Some(S::Use(_, fp)) => Some(*fp),
                    _ => None,
                }),
        );
        run.touch(&row);
        rest(run);
    }
    keys
}

/// `code` held before the camera on Home's Scan on a display of `size`: the seed sheet titled
/// `title` is up.
fn seed_sheet_up(size: (u16, u16, u16), code: &[u8], title: &str) -> Run {
    let mut run = scanning_at(size);
    run.fixtures.camera_sees_qr(code);
    rest(&mut run);
    assert!(!run.fixtures.camera_running(), "the read ended the scan");
    assert!(
        texts(&run).iter().any(|t| t == title),
        "{size:?}: the seed sheet is up titled {title}: {:?}",
        texts(&run)
    );
    run
}

/// Invariant: In the Demo, a SeedQR, and a CompactSeedQR of 16 and of 32 bytes, of Faraday's samples held before the camera on Home's Scan at the owner's window sizes open the seed sheet titled for the form read, and Use without a passphrase loads the sample's key: the sheet goes and the session pane's Keys rows hold that key.
/// Regression: The test of a seed scanned on Home's Scan found the key's fingerprint drawn anywhere on the screen, not in the session pane's rows; and the sheet named no form read (main 19ee1e6bb).
/// Owner: app
#[test]
fn a_sample_read_on_homes_scan_loads_its_key_into_the_pane() {
    for size in WIDE {
        for (code, title, plain, _) in samples() {
            let mut run = seed_sheet_up(size, &code, title);
            run.touch_where(&|p| seed_sheet(p, "Plain"));
            rest(&mut run);
            assert!(
                !run.draws_where(&|p| seed_sheet(p, "Cancel")),
                "{size:?}: {title}: the sheet is gone"
            );
            assert_eq!(pane_keys(&mut run), vec![plain], "{size:?}: {title}");
        }
    }
}

/// Invariant: In the Demo, a sample's SeedQR or CompactSeedQR (16 and 32 bytes) read on Home's Scan and loaded by Add a passphrase, the samples' passphrase typed in both fields on the keyboard (Tab between them) and Enter, puts the key the sample makes with that passphrase into the session pane's Keys rows.
/// Regression: Only Use without a passphrase was driven from Home's Scan, so a seed loaded with a passphrase was never seen to reach the pane.
/// Owner: app
#[test]
fn a_sample_read_on_homes_scan_loads_with_a_passphrase_into_the_pane() {
    use faraday_port::event::{Input, Key};
    for (code, title, _, with) in samples() {
        let mut run = seed_sheet_up(WIDE[0], &code, title);
        run.touch_where(&|p| seed_sheet(p, "AddPass"));
        rest(&mut run);
        // Typed on the computer's keyboard: the passphrase, Tab to the field again, the same,
        // and Enter for Use with it.
        for key in [Key::Tab, Key::Enter] {
            run.fixtures
                .input(&[faraday_fixture_adapters::Scripted::Text(
                    faraday_text::Text::of(PASSPHRASE),
                )]);
            run.settle();
            run.input(Input::Key(key));
            rest(&mut run);
        }
        assert!(
            !run.draws_where(&|p| seed_sheet(p, "Cancel")),
            "{title}: the sheet is gone: {:?}",
            texts(&run)
        );
        assert_eq!(pane_keys(&mut run), vec![with], "{title}");
    }
}

/// Invariant: In the Demo, a seed that is none of Faraday's samples read on Home's Scan and Use pressed is refused on the seed sheet, which stays open saying Practice does not take it, and nothing comes into the session pane.
/// Regression: The sheet closed at Use and handed the words to Add a key, whose refusal was a line on its own page, not on screen from Home: the key never reached the session and nothing said why (`docs/SCANNING.md` §6).
/// Owner: app
#[test]
fn a_seed_practice_does_not_take_is_refused_on_the_seed_sheet() {
    for size in WIDE {
        let mut run = seed_sheet_up(size, NOT_A_SAMPLE.as_bytes(), EN.seed_read_seedqr_read);
        run.touch_where(&|p| seed_sheet(p, "Plain"));
        rest(&mut run);
        assert!(
            run.draws_where(&|p| seed_sheet(p, "Cancel")),
            "{size:?}: the sheet stays"
        );
        assert!(
            texts(&run).join(" ").contains(EN.practice_refused),
            "{size:?}: the sheet says why: {:?}",
            texts(&run)
        );
        assert_eq!(pane_keys(&mut run), Vec::<[u8; 4]>::new(), "{size:?}");
    }
}

/// Invariant: In the Demo, a wallet's description held before the camera on Home's Scan opens Restore on it, standing on its Seeds card with the description's one slot open.
/// Regression: Home's Scan read the description, closed, and no wallet came: the scan's answer had no area to go to and was dropped.
/// Owner: app
#[test]
fn a_description_read_on_homes_scan_opens_restore_on_it() {
    let mut run = scanning();
    run.fixtures.camera_sees_qr(TESTNET.as_bytes());
    rest(&mut run);
    assert!(!run.fixtures.camera_running(), "the read ended the scan");
    let restore = faraday_device::anchor(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::Restore,
    ));
    assert_eq!(run.page(), (restore.scope, restore.n), "Restore is open");
    let not_here = Press::App(faraday_online::Press::Device(
        faraday_device::Press::Wallets(faraday_wallets_area::Press::Restore(
            faraday_present::FlowPress::Own(faraday_restore::Press::NotHere),
        )),
    ));
    run.touch_where(&|p| *p == not_here);
    rest(&mut run);
    assert!(
        !run.draws_where(&|p| *p == not_here),
        "the description's one slot was open"
    );
}

/// Invariant: In the Demo, a seed's words on the clipboard pasted on Home's Scan open the seed sheet titled for words, and Use without a passphrase loads the key into the session pane's Keys rows, as a scanned seed does.
/// Regression: Home's Scan refused a seed pasted on Faraday Demo (main 73211253c).
/// Owner: app
#[test]
fn a_seed_pasted_on_homes_scan_loads_its_key() {
    let mut run = scanning();
    run.fixtures.clipboard(
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
    );
    run.touch_where(&|p| p.kind() == "faraday-scan.Paste");
    rest(&mut run);
    assert!(
        texts(&run).iter().any(|t| t == EN.seed_read_words_read),
        "the seed sheet is up: {:?}",
        texts(&run)
    );
    run.touch_where(&|p| seed_sheet(p, "Plain"));
    rest(&mut run);
    assert!(
        !run.draws_where(&|p| seed_sheet(p, "Cancel")),
        "the sheet is gone"
    );
    assert_eq!(
        pane_keys(&mut run),
        vec![SEED_KEY],
        "the key is in the pane"
    );
}
