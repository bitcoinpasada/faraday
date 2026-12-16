//! A wallet's public files, made from its card by presses alone and written to the Outbox, which a
//! lock keeps for the stick.

use faraday_port::event::{Input, Key};

use super::{Run, go_to, has, vanity_press, vanity_searched};
use crate::{AppPress, Press};

fn wallets(p: impl Fn(&faraday_wallets_area::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |press| {
        matches!(
            press,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(w))) if p(w)
        )
    }
}

fn card(p: impl Fn(&faraday_wallets::Press) -> bool) -> impl Fn(&Press) -> bool {
    wallets(move |w| matches!(w, faraday_wallets_area::Press::Wallets(c) if p(c)))
}

pub(super) fn sheet(press: faraday_public_files::Press) -> impl Fn(&Press) -> bool {
    wallets(move |w| matches!(w, faraday_wallets_area::Press::PublicFiles(p) if *p == press))
}

pub(super) fn make(what: faraday_public_files::PublicFile) -> impl Fn(&Press) -> bool {
    wallets(move |w| {
        matches!(
            w,
            faraday_wallets_area::Press::PublicFiles(faraday_public_files::Press::Make(k))
                if *k == what
        )
    })
}

/// A single-key wallet in the session, its card open on the Wallets page and its Public files
/// sheet up.
fn sheet_up() -> Run {
    let mut run = vanity_searched('q');
    run.touch(&vanity_press(faraday_vanity::Press::Use));
    run.rest();
    open_sheet(&mut run);
    run
}

/// The session's one wallet's card opened on the Wallets page.
pub(super) fn open_card(run: &mut Run) {
    go_to(
        run,
        faraday_device::Page::Wallets(faraday_wallets_area::Page::WalletsStart),
        faraday_home::Place::Wallets,
    );
    run.rest();
    run.touch_where(card(|c| matches!(c, faraday_wallets::Press::Open(_))));
    run.rest();
}

/// The session's one wallet's card opened on the Wallets page and its Public files sheet up.
pub(super) fn open_sheet(run: &mut Run) {
    open_card(run);
    let files = card(|c| matches!(c, faraday_wallets::Press::PublicFiles(_)));
    run.scroll_where(&files);
    run.touch_where(&files);
    run.rest();
}

/// The Outbox the lock keeps: the files and their bytes.
pub(super) fn kept_outbox(run: &mut Run) -> Vec<(String, Vec<u8>)> {
    // The sheet is put away first, as it covers the bar's controls.
    run.touch_where(wallets(|w| {
        matches!(
            w,
            faraday_wallets_area::Press::PublicFiles(faraday_public_files::Press::Close)
        )
    }));
    run.rest();
    // The small panel's menu, or the wide window's power button.
    let more = Press::App(AppPress::More);
    run.touch(&if has(run, &more) {
        more
    } else {
        Press::App(AppPress::PowerMenu)
    });
    run.touch(&Press::App(AppPress::Lock));
    let sealing = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Power(
                faraday_power::Press::Lock | faraday_power::Press::LockWithoutSealing
            )))
        )
    };
    if run.draws_where(sealing) {
        run.touch_where(sealing);
    }
    let kept = run.fixtures.kept().expect("the lock kept the Outbox");
    kept.outbox
        .iter()
        .map(|(name, bytes)| (name.as_str().to_owned(), bytes.expose().to_vec()))
        .collect()
}

/// Invariant: Pressing a kind on a wallet's Public files sheet writes that kind's file to the Outbox under the wallet's name, holding the wallet's descriptor, and no other kind's.
/// Regression: the sheet was never reachable or its rows made nothing, so a wallet's public files could not be written to the stick.
/// Owner: app
#[test]
fn a_wallets_descriptor_is_written_to_the_stick_by_its_row() {
    let mut run = sheet_up();
    run.touch_where(make(faraday_public_files::PublicFile::Descriptor));
    run.rest();
    let outbox = kept_outbox(&mut run);
    let [(name, bytes)] = outbox.as_slice() else {
        panic!(
            "one file waits: {:?}",
            outbox.iter().map(|(n, _)| n).collect::<Vec<_>>()
        )
    };
    assert!(name.ends_with("-descriptor.txt"), "{name}");
    let text = String::from_utf8(bytes.clone()).expect("text");
    assert!(text.starts_with("wpkh(") && text.ends_with('\n'), "{text}");
    assert_eq!(text.trim_end().rsplit('#').next().map(str::len), Some(8));
}

/// Invariant: The sheet offers only the files the wallet has: a single-key wallet is offered no Caravan config, multisig config or split sheets, and is offered its wallet file and its backup sheet.
/// Regression: Every kind was offered for every wallet, so a press on one the wallet has no file for wrote nothing (main's rows are the wallet's own).
/// Owner: app
#[test]
fn the_sheet_offers_the_files_the_wallet_has() {
    let run = sheet_up();
    use faraday_public_files::PublicFile as K;
    for k in [K::Caravan, K::MultisigConfig, K::SplitShares] {
        assert!(!run.draws_where(make(k)), "not offered: {}", k.wire());
    }
    for k in [K::Descriptor, K::WalletJson, K::BackupSheet] {
        assert!(run.draws_where(make(k)), "offered: {}", k.wire());
    }
}

/// Invariant: The Wallet file row writes the wallet's `.json` for Sparrow, its label the wallet's name and its descriptor the wallet's, and the Backup sheet row writes the wallet's sheet as a PDF to print.
/// Regression: The wallet file and the backup sheet were not offered, as their text was not built, so neither could be written to the stick.
/// Owner: app
#[test]
fn the_wallet_file_and_the_backup_sheet_are_written_by_their_rows() {
    let mut run = sheet_up();
    run.touch_where(make(faraday_public_files::PublicFile::WalletJson));
    run.rest();
    run.touch_where(make(faraday_public_files::PublicFile::BackupSheet));
    run.rest();
    let outbox = kept_outbox(&mut run);
    let json = outbox
        .iter()
        .find(|(n, _)| n.ends_with("-wallet.json"))
        .map(|(_, b)| String::from_utf8(b.clone()).expect("text"));
    let json =
        json.unwrap_or_else(|| panic!("{:?}", outbox.iter().map(|(n, _)| n).collect::<Vec<_>>()));
    assert!(json.contains("\"descriptor\": \"wpkh("), "{json}");
    assert!(json.contains("\"blockheight\": 0"), "{json}");
    let pdf = outbox.iter().find(|(n, _)| n.ends_with("-backup.pdf"));
    assert!(
        pdf.is_some_and(|(_, b)| b.starts_with(b"%PDF")),
        "the sheet is a PDF: {:?}",
        outbox.iter().map(|(n, _)| n).collect::<Vec<_>>()
    );
}

/// Invariant: Close and Escape both put the Public files sheet away, and its rows are then not drawn.
/// Regression: the sheet had no way out, or Escape left it over the page.
/// Owner: app
#[test]
fn close_and_escape_put_the_public_files_sheet_away() {
    let mut run = sheet_up();
    let row = make(faraday_public_files::PublicFile::Descriptor);
    assert!(run.draws_where(&row));
    run.touch_where(wallets(|w| {
        matches!(
            w,
            faraday_wallets_area::Press::PublicFiles(faraday_public_files::Press::Close)
        )
    }));
    run.rest();
    assert!(!run.draws_where(&row));
    run.touch_where(card(|c| {
        matches!(c, faraday_wallets::Press::PublicFiles(_))
    }));
    run.rest();
    assert!(run.draws_where(&row));
    run.input(Input::Key(Key::Escape));
    run.rest();
    assert!(!run.draws_where(&row));
}
