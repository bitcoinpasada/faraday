//! Home's Scan in Faraday Demo, by drawn presses and the fixture's camera: a QR code held before
//! the camera is drawn into its frame and read by the scanner's own pass, as the window's camera
//! adapter reads it, and what it is goes where `docs/SCANNING.md` §4.2 sends it.

use faraday_present::Pressed as _;
use faraday_strings::EN;

use super::Run;
use crate::Press;

/// A seed's code as the camera reads it, the seed sheet's title for it, and its key's master
/// fingerprints without and with the passphrase.
type Seed = (Vec<u8>, &'static str, [u8; 4], [u8; 4]);

/// Faraday's sample seeds Practice takes, as Home's Scan reads them, the seed sheet's title for
/// each, and the master fingerprints each makes with no passphrase and with the samples' one
/// ("faraday"), worked out outside Faraday: the guide's twelve words as a SeedQR (each word's
/// index on the list as four digits) and as a CompactSeedQR (its 128 bits of entropy), and
/// "bacon" twenty-four times as a CompactSeedQR (its 256 bits).
fn samples() -> [Seed; 3] {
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

/// The seed sheet's passphrase field press, if `p` is one.
fn pass_press(p: &Press) -> Option<&faraday_pass_field::Press> {
    match p {
        Press::App(faraday_online::Press::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::Seeds(faraday_seeds::Press::Pass(f)),
        ))) => Some(f),
        _ => None,
    }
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

/// How many Keys rows Home's session pane holds on the wide layout, read from the rows' own
/// presses. Faraday Demo opens no key's details (`docs/SESSION-PANE.md` §2's Open line), so a
/// row names its key only in its drawn title: which key it is, the device's tests read.
fn key_rows(run: &Run) -> usize {
    use faraday_present::SessionPress as S;
    let mut rows: Vec<&faraday_present::SessionPress> = Vec::new();
    for h in run.runtime.hits() {
        if let Some(s @ S::Key(_)) = session(&h.press)
            && !rows.contains(&s)
        {
            rows.push(s);
        }
    }
    rows.len()
}

/// Whether the session pane draws the key whose fingerprint is `fp` as a Keys row's title.
fn titled(run: &Run, fp: [u8; 4]) -> bool {
    let fp: String = fp.iter().map(|b| format!("{b:02x}")).collect();
    texts(run).contains(&fp)
}

/// `code` held before the camera on Home's Scan on a display of `size`: the seed sheet titled
/// `title` is up.
fn seed_sheet_up(size: (u16, u16, u16), code: &[u8], title: &str) -> Run {
    let mut run = scanning_at(size);
    run.fixtures.camera_sees_qr(code);
    rest(&mut run);
    assert!(!run.fixtures.camera_running(), "the read ended the scan");
    assert!(
        texts(&run).join(" ").contains(title),
        "{size:?}: the seed sheet is up titled {title}: {:?}",
        texts(&run)
    );
    run
}

/// Invariant: In the Demo, a SeedQR, and a CompactSeedQR of 16 and of 32 bytes, of Faraday's samples held before the camera on Home's Scan at the owner's window sizes open the seed sheet titled for the form read, and Use without a passphrase loads the sample's key: the sheet goes and the session pane holds one Keys row, titled with that key's fingerprint.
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
            assert_eq!(key_rows(&run), 1, "{size:?}: {title}: one Keys row");
            assert!(
                titled(&run, plain),
                "{size:?}: {title}: the row is the key's"
            );
        }
    }
}

/// Invariant: In the Demo, a sample's SeedQR or CompactSeedQR (16 and 32 bytes) read on Home's Scan and loaded by Add a passphrase, each field pressed and the samples' passphrase typed in it on the keyboard, and Use with it pressed, puts the key the sample makes with that passphrase into the session pane: one Keys row, titled with that key's fingerprint, not the one without.
/// Regression: Only Use without a passphrase was driven from Home's Scan, so a seed loaded with a passphrase was never seen to reach the pane.
/// Owner: app
#[test]
fn a_sample_read_on_homes_scan_loads_with_a_passphrase_into_the_pane() {
    use faraday_pass_field::{Press as F, Which};
    use faraday_port::event::{Input, Key};
    for (code, title, _, with) in samples() {
        let mut run = seed_sheet_up(WIDE[0], &code, title);
        run.touch_where(&|p| seed_sheet(p, "AddPass"));
        rest(&mut run);
        // Each field pressed and the passphrase typed on the computer's keyboard.
        for which in [Which::First, Which::Again] {
            run.touch_where(&|p| {
                matches!(
                    pass_press(p),
                    Some(F::Box(w) | F::At(w, _)) if *w == which
                )
            });
            for c in PASSPHRASE.chars() {
                run.input(Input::Key(Key::Char(c)));
            }
            rest(&mut run);
        }
        run.touch_where(&|p| seed_sheet(p, "WithPass"));
        rest(&mut run);
        assert!(
            !run.draws_where(&|p| seed_sheet(p, "Cancel")),
            "{title}: the sheet is gone: {:?}",
            texts(&run)
        );
        assert_eq!(key_rows(&run), 1, "{title}: one Keys row");
        assert!(
            titled(&run, with),
            "{title}: the row is the passphrased key's"
        );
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
        assert_eq!(key_rows(&run), 0, "{size:?}: no Keys row");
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

/// Invariant: In the Demo, a seed's words on the clipboard pasted on Home's Scan open the seed sheet titled for words, and Use without a passphrase loads the key into the session pane, one Keys row titled with its fingerprint, as a scanned seed does.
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
    assert_eq!(key_rows(&run), 1, "one Keys row");
    assert!(titled(&run, SEED_KEY), "the row is the key's");
}
