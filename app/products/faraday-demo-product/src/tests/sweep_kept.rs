//! The Sweep sheet in Faraday Demo, opened by drawn presses and the fixture's camera on Testnet
//! (Practice sweeps nothing): a private key held before the camera on Add a key's Scan, its read
//! card's Sweep way pressed (Home's Scan names a private key and takes none). The page under the sheet left, the sheet goes off the screen with its key;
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

fn add_key(is: impl Fn(&faraday_add_key::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Keys(
                faraday_keys_area::Press::AddKey(a)
            ))) if is(a)
        )
    }
}

/// Faraday Demo on a wide window with a camera, moved to Testnet by Settings and the Lock the
/// change asks for; Add a key opened from Tools on its extended private key form, Settings opened
/// and left by Back (so Forward shows it again); the key held before the camera on Add a key's
/// Scan and the read card's Sweep way pressed: the Sweep sheet is up over Add a key.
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
    run.touch(&device(faraday_device::Press::Power(
        faraday_power::Press::Lock,
    )));
    settle(&mut run);
    run.runtime.record_ink(true);
    run.touch_where(&|p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Home(
                faraday_home::Press::Place(faraday_home::Place::Tools)
            )))
        ) || *p
            == Press::App(faraday_online::Press::Open(faraday_online::Page::Device(
                faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
            )))
    });
    run.touch_where(&|p| {
        *p == device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Catalog(faraday_kernel::Tool::AddKey),
        ))
    });
    settle(&mut run);
    // Add a key's Scan: among its ways in, or on the extended private key's form.
    let scan = add_key(|a| {
        matches!(
            a,
            faraday_add_key::Press::Scan
                | faraday_add_key::Press::Ways(faraday_ways_in::Press::Scan)
        )
    });
    if !run.draws_where(&scan) {
        let xprv = add_key(|a| {
            matches!(
                a,
                faraday_add_key::Press::Ways(faraday_ways_in::Press::Form(c))
                    if *c == faraday_forms::Form::Xprv.code()
            )
        });
        if !run.draws_where(&xprv) {
            run.touch_where(&add_key(|a| {
                matches!(
                    a,
                    faraday_add_key::Press::Ways(faraday_ways_in::Press::OtherForms)
                )
            }));
        }
        run.touch_where(&xprv);
        settle(&mut run);
    }
    let page = run.page();
    run.touch(&settings);
    settle(&mut run);
    run.input(Input::Back);
    settle(&mut run);
    assert_eq!(run.page(), page, "Add a key again");
    run.touch_where(&scan);
    settle(&mut run);
    assert!(run.fixtures.camera_running(), "the camera's stream runs");
    run.fixtures.camera_sees_qr(WIF.as_bytes());
    settle(&mut run);
    run.touch(&device(faraday_device::Press::Scan(
        faraday_scan::Press::Go(0),
    )));
    settle(&mut run);
    assert!(
        sheet_up(&run),
        "the Sweep way opens the sheet: {:?}",
        texts(&run)
    );
    run
}

/// Invariant: In the Demo on Testnet, the Sweep sheet a read card's Sweep way opened over Add a key goes off the screen when the person leaves that page (the mouse's Forward, as the sheet covers the navigation), and is up again with the same key when they come back; a lock ends it.
/// Regression: Leaving the page erased the key read, so the person read it again (A13); or the sheet and its private key stayed up over the next page.
/// Owner: app
#[test]
fn the_sweep_sheet_is_kept_while_its_page_is_left() {
    let mut run = swept_on_testnet();
    let page = run.page();
    run.input(Input::Forward);
    settle(&mut run);
    assert_ne!(run.page(), page, "Settings is shown");
    assert!(
        !texts(&run).join(" ").contains(LEGACY),
        "the page away draws none of the sheet: {:?}",
        texts(&run)
    );
    run.input(Input::Back);
    settle(&mut run);
    assert_eq!(run.page(), page, "back on Add a key");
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
    if run.page() != page {
        run.input(Input::Back);
        settle(&mut run);
    }
    assert!(
        !sheet_up(&run),
        "the lock ended the sheet: {:?}",
        texts(&run)
    );
}
