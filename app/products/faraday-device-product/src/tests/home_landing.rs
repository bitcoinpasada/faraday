//! Home's Scan lands on Home with what it brought marked Just scanned in the session pane
//! (`docs/SCANNING.md` §5.4, `docs/SESSION-PANE.md` §1, F356), by drawn presses and the
//! fixture's camera: the row of the key, the wallet or the PSBT, and no other, goes at a press on
//! it and at a change of page.

use faraday_port::event::{Input, Key};
use faraday_strings::EN;

use super::home_scan::{WIDE, home_page, open_scan, scanning_at, seed_sheet, seed_sheet_up, seeds};
use super::restore_load_wallet::DESCRIPTION;
use super::{AppPress, Press, Run, session_press};

/// The rows of the drawn pane marked Just scanned: the headline each is drawn with, which stands
/// next to the mark.
fn marked(run: &Run) -> Vec<String> {
    let texts = run.texts();
    texts
        .iter()
        .enumerate()
        .filter(|(_, t)| t.as_str() == EN.session_mark_just_scanned)
        .filter_map(|(i, _)| texts.get(i + 1).cloned())
        .collect()
}

/// How a key's row names it.
fn fp(bytes: [u8; 4]) -> String {
    faraday_organisms::fp_text(bytes).as_str().to_string()
}

/// The windows Home's pane stands in whole: the owner's laptop and monitor.
const PANE: [(u16, u16, u16); 2] = WIDE;

/// Leave Home for Wallets and come back, by the navigation's own presses.
fn away_and_back(run: &mut Run) {
    run.touch(&Press::App(AppPress::Open(super::Page::Device(
        faraday_device::Page::WALLETS,
    ))));
    run.rest();
    run.touch(&Press::App(AppPress::Open(super::Page::Device(
        faraday_device::Page::Home,
    ))));
    run.rest();
}

/// Invariant: A seed read on Home's Scan (a SeedQR and a CompactSeedQR of 16 and of 32 bytes), loaded with Use without a passphrase or with an added passphrase, ends on Home with the key's row marked Just scanned and no other row; the key's row is the Keys row.
/// Regression: The seed sheet closed on Home with nothing to say which row the scan had brought, so the key was one among the rows the pane lists.
/// Owner: app
#[test]
fn a_seed_scanned_on_home_lands_on_its_marked_row() {
    for size in PANE {
        for (code, title, plain, _) in seeds() {
            let mut run = seed_sheet_up(size, &code, title);
            run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::Plain));
            run.rest();
            assert_eq!(run.page(), home_page(), "{size:?}: {title}: Home");
            assert_eq!(marked(&run), vec![fp(plain)], "{size:?}: {title}");
        }
    }
}

/// Invariant: The key a seed with a passphrase makes is the row marked, not the key the seed makes without one.
/// Regression: The mark named the seed's own fingerprint where the key loaded under the passphrase is another.
/// Owner: app
#[test]
fn a_seed_loaded_with_a_passphrase_marks_the_key_it_made() {
    use faraday_pass_field::{Press as F, Which};
    let (code, title, _, with) = seeds()[0].clone();
    let mut run = seed_sheet_up(PANE[0], &code, title);
    run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::AddPass));
    run.rest();
    for which in [Which::First, Which::Again] {
        run.touch_where(seed_sheet(move |s| {
            matches!(s, faraday_seeds::Press::Pass(F::Box(w) | F::At(w, _)) if *w == which)
        }));
        for c in "correct horse".chars() {
            run.input(Input::Key(Key::Char(c)));
        }
        run.rest();
    }
    run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::WithPass));
    run.rest();
    assert_eq!(run.page(), home_page());
    assert_eq!(marked(&run), vec![fp(with)]);
}

/// Invariant: A press on the marked key's row opens its details and the mark is gone; the row stands unmarked on Home after the person has been to another page and back.
/// Regression: The mark stood until a lock, so a row was marked Just scanned long after it had been seen.
/// Owner: app
#[test]
fn the_mark_goes_at_a_press_on_the_row_and_at_a_change_of_page() {
    use faraday_present::SessionPress as S;
    let (code, title, plain, _) = seeds()[0].clone();
    let mut run = seed_sheet_up(PANE[1], &code, title);
    run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::Plain));
    run.rest();
    assert_eq!(marked(&run), vec![fp(plain)]);
    let row = run
        .runtime
        .hits()
        .iter()
        .find(|h| matches!(session_press(&h.press), Some(S::Key(_))))
        .map(|h| h.press.clone())
        .expect("the key's row is drawn");
    run.touch(&row);
    run.rest();
    assert!(
        run.runtime
            .hits()
            .iter()
            .any(|h| matches!(session_press(&h.press), Some(S::Use(..)))),
        "the key's details are open"
    );
    assert!(marked(&run).is_empty(), "the press cleared the mark");

    let mut run = seed_sheet_up(PANE[1], &code, title);
    run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::Plain));
    run.rest();
    assert_eq!(marked(&run), vec![fp(plain)]);
    away_and_back(&mut run);
    assert_eq!(run.page(), home_page());
    assert!(marked(&run).is_empty(), "Home shows no mark once left");
}

/// Invariant: The next scan clears the mark of the last: a second seed read on Home's Scan marks its own key's row and the first key's row stands unmarked.
/// Regression: Two rows stood marked Just scanned after two scans.
/// Owner: app
#[test]
fn the_next_scan_marks_its_own_row_alone() {
    let all = seeds();
    let (first, second) = (&all[0], &all[2]);
    let mut run = seed_sheet_up(PANE[0], &first.0, first.1);
    run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::Plain));
    run.rest();
    assert_eq!(marked(&run), vec![fp(first.2)]);
    run.touch(&open_scan());
    run.fixtures.camera_sees_qr(&second.0);
    run.rest();
    run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::Plain));
    run.rest();
    assert_eq!(marked(&run), vec![fp(second.2)]);
}

/// Invariant: A wallet description read on Home's Scan is loaded as a wallet with no Restore between: its confirmation sheet comes up over Home, its hold adds the wallet, and Home shows the wallet's row marked Just scanned and no other; where the session holds the wallet already, a second scan marks that row and loads no second.
/// Regression: Home's Scan opened Restore on a scanned description, to make a wallet "like I'm going to make a wallet with it".
/// Owner: app
#[test]
fn a_description_scanned_on_home_loads_the_wallet_and_marks_its_row() {
    for size in PANE {
        let mut run = scanning_at(size);
        run.fixtures.camera_sees_qr(DESCRIPTION.as_bytes());
        run.rest();
        assert!(
            !run.fixtures.camera_running(),
            "{size:?}: the read ended the scan"
        );
        assert!(
            run.texts()
                .iter()
                .any(|t| t.starts_with(EN.wallet_confirm_head)),
            "{size:?}: its sheet is up over the page: {:?}",
            run.texts()
        );
        assert_ne!(
            run.page(),
            super::restore_load_wallet::restore_page(),
            "{size:?}: Restore is not opened"
        );
        run.hold(&Press::App(AppPress::Device(faraday_device::Press::Files(
            faraday_files_area::Press::Files(faraday_files_area::FilesPress::WalletHold),
        ))));
        run.rest();
        assert_eq!(run.page(), home_page(), "{size:?}: Home");
        let name = EN.wallet_default_name;
        assert_eq!(marked(&run), vec![name.to_string()], "{size:?}");
        away_and_back(&mut run);
        assert!(marked(&run).is_empty(), "{size:?}: the mark is gone");
        assert_eq!(wallet_rows(&run), 1, "{size:?}: one wallet row");

        // The same description again: the held wallet's row is marked, no second is loaded.
        run.touch(&open_scan());
        run.fixtures.camera_sees_qr(DESCRIPTION.as_bytes());
        run.rest();
        if run
            .texts()
            .iter()
            .any(|t| t.starts_with(EN.wallet_confirm_head))
        {
            run.hold(&Press::App(AppPress::Device(faraday_device::Press::Files(
                faraday_files_area::Press::Files(faraday_files_area::FilesPress::WalletHold),
            ))));
            run.rest();
        }
        assert_eq!(
            marked(&run),
            vec![name.to_string()],
            "{size:?}: held already"
        );
        assert_eq!(wallet_rows(&run), 1, "{size:?}: not loaded twice");
    }
}

/// Invariant: A wallet description read by the sidebar's Scan while another page is on show (Add a key, opened from Tools) comes up as the confirmation sheet over that page, and its hold lands on Home with the wallet's row marked Just scanned.
/// Regression: On a window wide enough for the session pane the hold panicked with "layout settles in one frame": the frame the held press led to was drawn as the settling one, so Home could not report that it stands the pane.
/// Owner: app
#[test]
fn a_description_confirmed_over_another_page_lands_on_its_marked_row() {
    for size in PANE {
        let mut run = Run::start_cameras(size.0, size.1, size.2, &["Camera"]);
        run.watch_text();
        super::open_keys_page(&mut run, faraday_kernel::Tool::AddKey);
        run.rest();
        run.touch(&open_scan());
        run.fixtures.camera_sees_qr(DESCRIPTION.as_bytes());
        run.rest();
        assert_ne!(
            run.page(),
            home_page(),
            "{size:?}: the sheet is over the page"
        );
        run.hold(&Press::App(AppPress::Device(faraday_device::Press::Files(
            faraday_files_area::Press::Files(faraday_files_area::FilesPress::WalletHold),
        ))));
        run.rest();
        assert_eq!(run.page(), home_page(), "{size:?}: Home");
        assert_eq!(
            marked(&run),
            vec![EN.wallet_default_name.to_string()],
            "{size:?}"
        );
    }
}

/// The wallet rows Home's pane draws: each opens its wallet.
fn wallet_rows(run: &Run) -> usize {
    use faraday_present::SessionPress as S;
    run.runtime
        .hits()
        .iter()
        .filter(|h| matches!(session_press(&h.press), Some(S::Wallet(_))))
        .count()
}

/// Invariant: A wallet description Cancelled on its confirmation sheet loads nothing and marks nothing, and Home stays as it was.
/// Regression: The scan's landing was set before the wallet was held.
/// Owner: app
#[test]
fn a_cancelled_description_lands_on_nothing() {
    let mut run = scanning_at(PANE[0]);
    run.fixtures.camera_sees_qr(DESCRIPTION.as_bytes());
    run.rest();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Files(
        faraday_files_area::Press::Files(faraday_files_area::FilesPress::WalletCancel),
    ))));
    run.rest();
    assert!(marked(&run).is_empty());
    assert_eq!(wallet_rows(&run), 0);
}

/// Invariant: A PSBT read on Home's Scan is filed and Home shows its Waiting row, with Sign, marked Just scanned and no other; Sign on the row opens the spend.
/// Regression: Home's Scan named a PSBT on its line, and from any other scanner its review opened at once.
/// Owner: app
#[test]
fn a_psbt_scanned_on_home_is_filed_and_its_waiting_row_marked() {
    for size in PANE {
        let kit = faraday_testkit::kits().remove(1);
        let psbt = faraday_testkit::unsigned(&kit).unwrap_or_default();
        let mut run = scanning_at(size);
        run.fixtures.camera_sees_qr(&psbt);
        run.rest();
        assert!(
            !run.fixtures.camera_running(),
            "{size:?}: the read ended the scan"
        );
        assert_eq!(run.page(), home_page(), "{size:?}: Home");
        assert_eq!(
            marked(&run),
            vec![EN.scan_psbt_file.to_string()],
            "{size:?}"
        );
        run.touch_where(|p| {
            matches!(
                session_press(p),
                Some(faraday_present::SessionPress::Sign(_))
            )
        });
        run.rest();
        assert_ne!(
            run.page(),
            home_page(),
            "{size:?}: Sign leaves Home for Spend"
        );
    }
}

/// Invariant: A GPG public key read on Home's Scan is filed under its user ID's name and the last eight digits of its fingerprint, and Home is shown.
/// Regression: Home's Scan named the key on its line and kept nothing, or filed every key under one name, where two keys clash (main a9e168e4d).
/// Owner: app
#[test]
fn a_gpg_key_scanned_on_home_is_filed_under_its_own_name() {
    let (cert, _) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let key = faraday_pgp::Certificate::read(&cert).expect("a key Faraday restores");
    let digits: String = faraday_pgp::fingerprint_text(&key.fingerprint())
        .as_str()
        .split(' ')
        .collect();
    let named = format!("-{}.asc", &digits[32..]);
    let mut run = scanning_at(PANE[0]);
    run.fixtures.camera_sees_qr(&cert);
    run.rest();
    assert!(!run.fixtures.camera_running(), "the read ended the scan");
    assert_eq!(run.page(), home_page(), "Home");
    super::go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    assert!(
        run.texts().iter().any(|t| t.contains(&named)),
        "the key is in Files as {named}: {:?}",
        run.texts()
    );
}

/// The wallet's row on Home: the line under its name says "Signatures n of m" while a spend of it
/// is under way.
fn signatures_line(run: &Run) -> Option<String> {
    run.texts().into_iter().find(|t| {
        t.starts_with(
            EN.home_card_signatures
                .split('{')
                .next()
                .unwrap_or_default(),
        )
    })
}

/// Invariant: A PSBT read on Home's Scan that is another device's copy of the spend under way is added to that spend, not filed, and Home marks the spend's wallet row; a PSBT of another transaction read at the same time is filed and its Waiting row marked, the spend as it was.
/// Regression: Home's Scan of a PSBT during a spend was not checked against the spend and went to Files (main 14a7ba01d).
/// Owner: app
#[test]
fn a_copy_of_the_spend_under_way_is_added_to_it_and_the_spends_row_marked() {
    let (mut run, psbt) = super::with_a_wallet_and_its_psbt_in_the_inbox_seen_by(&["Camera"]);
    run.touch_where(|p| {
        matches!(
            session_press(p),
            Some(faraday_present::SessionPress::Sign(_))
        )
    });
    run.rest();
    let to_home = Press::App(AppPress::Open(super::Page::Device(
        faraday_device::Page::Home,
    )));
    run.touch(&to_home);
    run.rest();
    assert!(
        signatures_line(&run).is_some(),
        "the spend is under way: {:?}",
        run.texts()
    );
    let line = signatures_line(&run);
    run.touch(&open_scan());
    assert!(run.fixtures.camera_running(), "the camera's stream runs");
    run.fixtures.camera_sees_qr(&psbt);
    run.rest();
    assert_eq!(run.page(), home_page());
    let rows = marked(&run);
    assert_eq!(rows.len(), 1, "one row marked: {:?}", run.texts());
    assert_ne!(rows[0], EN.scan_psbt_file, "the copy was not filed");
    assert!(signatures_line(&run).is_some(), "the spend's row stands");

    // A PSBT of another transaction is filed, and its row alone is marked.
    let other = faraday_testkit::unsigned(&faraday_testkit::kits().remove(1)).unwrap_or_default();
    assert_ne!(other, psbt);
    run.touch(&open_scan());
    run.fixtures.camera_sees_qr(&other);
    run.rest();
    assert_eq!(marked(&run), vec![EN.scan_psbt_file.to_string()]);
    assert_eq!(signatures_line(&run), line, "the spend is as it was");
}
