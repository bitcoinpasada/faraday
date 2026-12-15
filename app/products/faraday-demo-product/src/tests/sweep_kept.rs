//! The Sweep sheet in Faraday Demo, opened by drawn presses and the fixture's camera on Testnet
//! (Practice sweeps nothing): a private key held before the camera on Home's Scan, its read card's
//! Sweep way pressed. The page under the sheet left, the sheet goes off the screen with its key;
//! the page shown again, the sheet is up again with it; a lock ends it (A13).

use faraday_port::event::Input;
use faraday_strings::EN;

use super::Run;
use crate::Press;

/// A private key of Testnet's, compressed, made for this test alone (the SHA-256 of "faraday
/// sweep kept").
const WIF: &str = "cSzCq1y8NSvvWpX33sjXFep7gJc593KpYkqJVPYMYThXQpbcnrgR";

/// The legacy (P2PKH) address of `WIF`'s key on Testnet, the key's name on the sheet, worked out
/// outside Faraday (Python's hashlib over the key's compressed public key).
const LEGACY: &str = "mq6v3wECLNZGSH68YrvgmBHqvWiYBhTiog";

/// The motion after a press run to its end.
fn settle(run: &mut Run) {
    for _ in 0..10 {
        run.fixtures.advance(100);
        run.settle();
    }
}

/// The lines of text the last frame drew.
fn texts(run: &Run) -> Vec<String> {
    faraday_app_test::ink_texts(run.runtime.seen().ink)
}

/// Whether the Sweep sheet is drawn: its title and the key's name.
fn sheet_up(run: &Run) -> bool {
    let t = texts(run).join(" ");
    t.contains(EN.catalog_sweep_key) && t.contains(LEGACY)
}

fn device(press: faraday_device::Press) -> Press {
    Press::App(faraday_online::Press::Device(press))
}

/// Faraday Demo on a wide window with a camera, moved to Testnet by Settings and the Lock the
/// change asks for, Settings opened once and left by Back (so Forward shows it again), and the
/// key held before the camera on Home's Scan, the read card's Sweep way pressed.
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn swept_on_testnet() -> Run {
    let mut run = Run::start_cameras(1920, 1080, 160, &["Camera"]);
    let settings = Press::App(faraday_online::Press::Open(faraday_online::Page::Settings(
        faraday_settings::Page::Settings,
    )));
    run.touch(&settings);
    run.touch(&Press::Settings(faraday_settings::Press::ModeAsk(
        faraday_settings::ModeAsked::Testnet,
    )));
    settle(&mut run);
    run.touch(&device(faraday_device::Press::Power(faraday_power::Press::Lock)));
    settle(&mut run);
    run.runtime.record_ink(true);
    let home = run.page();
    run.touch(&settings);
    settle(&mut run);
    run.input(Input::Back);
    settle(&mut run);
    assert_eq!(run.page(), home, "Home again");
    run.touch(&device(faraday_device::Press::OpenScan));
    assert!(run.fixtures.camera_running(), "the camera's stream runs");
    run.fixtures.camera_sees_qr(WIF.as_bytes());
    settle(&mut run);
    run.touch(&device(faraday_device::Press::Scan(faraday_scan::Press::Go(0))));
    settle(&mut run);
    assert!(sheet_up(&run), "the Sweep way opens the sheet: {:?}", texts(&run));
    run
}

/// Invariant: In the Demo on Testnet, the Sweep sheet a read card's Sweep way opened over Home goes off the screen when the person leaves Home (the mouse's Forward, as the sheet covers the navigation), and is up again with the same key when they come back; a lock ends it.
/// Regression: Leaving the page erased the key read, so the person read it again (A13); or the sheet and its private key stayed up over the next page.
/// Owner: app
#[test]
fn the_sweep_sheet_is_kept_while_its_page_is_left() {
    let mut run = swept_on_testnet();
    let home = run.page();
    run.input(Input::Forward);
    settle(&mut run);
    assert_ne!(run.page(), home, "Settings is shown");
    assert!(
        !texts(&run).join(" ").contains(LEGACY),
        "the page away draws none of the sheet: {:?}",
        texts(&run)
    );
    run.input(Input::Back);
    settle(&mut run);
    assert_eq!(run.page(), home, "back on Home");
    assert!(
        sheet_up(&run),
        "the sheet is up again with its key: {:?}",
        texts(&run)
    );
    // Away once more, and the Lock.
    run.input(Input::Forward);
    settle(&mut run);
    run.touch(&Press::App(faraday_online::Press::More));
    run.touch(&Press::App(faraday_online::Press::Lock));
    settle(&mut run);
    let lock = device(faraday_device::Press::Power(faraday_power::Press::Lock));
    if run.on_screen(&lock) {
        run.touch(&lock);
        settle(&mut run);
    }
    if run.page() != home {
        run.input(Input::Back);
        settle(&mut run);
    }
    assert!(!sheet_up(&run), "the lock ended the sheet: {:?}", texts(&run));
}
