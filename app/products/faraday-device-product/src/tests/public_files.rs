//! A wallet's public files, made from its card by presses alone and written to the Outbox, which a
//! lock keeps for the stick.

use faraday_port::event::{Input, Key};
use faraday_strings::EN;

use super::{Run, open_wallets, vanity_press, vanity_searched};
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

fn make(what: faraday_public_files::PublicFile) -> impl Fn(&Press) -> bool {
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
    open_wallets(&mut run);
    run.touch_where(card(|c| matches!(c, faraday_wallets::Press::Open(_))));
    run.rest();
    run.touch_where(card(|c| {
        matches!(c, faraday_wallets::Press::PublicFiles(_))
    }));
    run.rest();
    run
}

/// The Outbox the lock keeps: the files and their bytes.
fn kept_outbox(run: &mut Run) -> Vec<(String, Vec<u8>)> {
    // The sheet is put away first, as it covers the bar's controls.
    run.touch_where(wallets(|w| {
        matches!(
            w,
            faraday_wallets_area::Press::PublicFiles(faraday_public_files::Press::Close)
        )
    }));
    run.rest();
    run.touch(&Press::App(AppPress::More));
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

/// Invariant: A kind the wallet has no file for writes nothing and the person is told so, so a press is never answered with silence.
/// Regression: a kind that made no file ended without a word, or wrote an empty file.
/// Owner: app
#[test]
fn a_kind_the_wallet_has_no_file_for_says_so_and_writes_nothing() {
    let mut run = sheet_up();
    run.watch_text();
    run.touch_where(make(faraday_public_files::PublicFile::Caravan));
    run.rest();
    assert!(
        run.texts().iter().any(|t| t == EN.public_files_none_made),
        "the toast says it"
    );
    assert!(kept_outbox(&mut run).is_empty());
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
