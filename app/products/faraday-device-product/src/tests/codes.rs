//! The codes screen's own presses through drawn hits: an entry's Show as QR, which opens the code
//! sheet marked Secret.

use std::path::Path;
use std::sync::Arc;

use faraday_fixture_adapters::Fixtures;
use faraday_present::Pressed as _;
use faraday_runtime::{Runtime, Workers};

use super::{Contents, NoWake, Run, contents, open_the_vault};
use crate::{AppPress, Device, Press};

fn scan_press(is: impl Fn(&faraday_scan::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::App(AppPress::Device(faraday_device::Press::Scan(s))) if is(s))
}

fn codes_press(is: impl Fn(&faraday_totp::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::Vaults(faraday_vaults::Press::Totp(t)) if is(t))
}

/// The product on a `width` by `height` display with a vault of three entries with TOTP secrets in
/// the session's Outbox, opened, its clock checked on Set the time, and the codes screen up.
pub(super) fn at_the_codes(width: u16, height: u16, dpi: u16) -> Run {
    let file = faraday_testkit::vault_of_codes(3).unwrap_or_default();
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(width, height, dpi);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: Vec::new(),
        outbox: vec![(
            faraday_text::Text::of("codes.kdbx"),
            faraday_port::bytes::Bytes::new(file),
        )],
        kept: Vec::new(),
    });
    let mut run = Run {
        runtime: Runtime::new(Device, Arc::new(NoWake), Workers::Inline),
        fixtures,
        last: Vec::new(),
        size: (width, height),
    };
    run.settle();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    ))));
    open_the_vault(&mut run);
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.touch_where(contents(|c| matches!(c, Contents::Kind(2))));
    run.touch_where(contents(|c| matches!(c, Contents::OpenCodes)));
    // The device check is understood, and the clock the codes need is checked on Set the time.
    run.touch_where(|p| p.kind() == "faraday-devices.Understood");
    let zone_list = Press::Settings(faraday_settings::Press::ZoneList(true));
    run.scroll_to(&zone_list);
    run.touch(&zone_list);
    run.touch_where(|p| matches!(p, Press::Settings(faraday_settings::Press::Zone(_))));
    run.touch(&Press::Settings(faraday_settings::Press::Keep));
    run.input(faraday_port::event::Input::Back);
    open_the_vault(&mut run);
    run.touch_where(contents(|c| matches!(c, Contents::Kind(2))));
    run.touch_where(contents(|c| matches!(c, Contents::OpenCodes)));
    let codes = faraday_vaults::ANCHORS[3];
    assert_eq!(run.page(), (codes.scope, codes.n));
    run
}

/// Invariant: An entry's Show as QR opens the code sheet only after the device check; the sheet offers Done alone (no format, no part size, no picture), and Done puts it away, leaving the entry's page with no code drawn in it.
/// Regression: The secret's QR code was drawn in the entry's page itself, with none of the sheet's Secret marking, formats or picture rules.
/// Owner: app
#[test]
fn show_as_qr_opens_the_secret_sheet_after_the_device_check_and_done_puts_it_away() {
    let mut run = at_the_codes(480, 640, 286);
    run.touch_where(codes_press(|t| matches!(t, faraday_totp::Press::Row(_))));
    let show = contents(|c| matches!(c, Contents::Eye(faraday_vault_contents::Secret::TotpQr)));
    let done = scan_press(|s| *s == faraday_scan::Press::QrDone);
    assert!(run.draws_where(&show) && !run.draws_where(&done));
    run.touch_where(&show);
    // The device check may ask once more: it is understood, and the sheet is up.
    if run.draws_where(|p| p.kind() == "faraday-devices.Understood") {
        run.touch_where(|p| p.kind() == "faraday-devices.Understood");
    }
    assert!(run.draws_where(&done), "the code sheet is up");
    assert!(!run.draws_where(scan_press(|s| matches!(
        s,
        faraday_scan::Press::QrFormat(_)
    ))));
    assert!(!run.draws_where(scan_press(|s| *s == faraday_scan::Press::QrPng)));
    run.touch_where(&done);
    assert!(!run.draws_where(&done));
    assert!(run.draws_where(&show));
}

/// Invariant: The code sheet Show as QR opens comes over an entry's page as every sheet does: the TOTP secret the eye showed and the live code are taken off before it is drawn, and they stay off after Done puts it away.
/// Regression: The secret and the code stayed held and drawn under the code sheet, and came back as they were when Done put it away.
/// Owner: app
#[test]
fn show_as_qr_takes_the_shown_secret_and_the_code_off_the_page() {
    let mut run = at_the_codes(480, 640, 286);
    run.touch_where(codes_press(|t| matches!(t, faraday_totp::Press::Row(_))));
    run.touch_where(contents(|c| {
        matches!(c, Contents::Eye(faraday_vault_contents::Secret::Totp))
    }));
    if run.draws_where(|p| p.kind() == "faraday-devices.Understood") {
        run.touch_where(|p| p.kind() == "faraday-devices.Understood");
    }
    let on_show = |run: &mut Run| {
        run.watch_text();
        let texts = run.texts();
        (
            texts.iter().any(|t| t.contains("JBSWY3DPEHPK3PXP"))
                || texts.iter().any(|t| t == "Hide"),
            texts.iter().any(|t| t == "Code"),
        )
    };
    assert_eq!(
        on_show(&mut run),
        (true, true),
        "the secret and the code are drawn"
    );
    run.touch_where(contents(|c| {
        matches!(c, Contents::Eye(faraday_vault_contents::Secret::TotpQr))
    }));
    if run.draws_where(|p| p.kind() == "faraday-devices.Understood") {
        run.touch_where(|p| p.kind() == "faraday-devices.Understood");
    }
    let done = scan_press(|s| *s == faraday_scan::Press::QrDone);
    assert!(run.draws_where(&done), "the code sheet is up");
    assert_eq!(
        on_show(&mut run),
        (false, false),
        "nothing of them under the sheet"
    );
    run.touch_where(&done);
    assert!(!run.draws_where(&done));
    assert_eq!(
        on_show(&mut run),
        (false, false),
        "they stay off after Done"
    );
}
