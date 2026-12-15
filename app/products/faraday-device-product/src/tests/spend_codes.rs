//! A spend's results handed on as codes (`docs/WALLETS.md` §4, `docs/QR.md` §7.1), run whole by
//! drawn presses: Show as QR on Collect and Finish, and the codes read back off the drawn frames
//! as the next device's camera reads them.

use faraday_app_test::{CodeReader, Given};
use faraday_present::FlowPress as F;
use faraday_spend::Press as S;
use faraday_strings::EN;

use super::decode_ways::with_inbox_bytes;
use super::*;

/// The small panel.
const SMALL: (u16, u16, u16) = (480, 640, 286);

/// The display a stick's computer has.
const WIDE: (u16, u16, u16) = (1920, 1080, 160);

fn own(p: S) -> impl Fn(&Press) -> bool {
    spend_press(move |s| matches!(s, F::Own(o) if *o == p))
}

/// The product on `size` with `name` in the Inbox and the key of `ORDINARY` typed in, the file's
/// Sign offer touched on Files: Spend open on it.
fn opened(size: (u16, u16, u16), name: &str, psbt: Vec<u8>) -> Run {
    let run = with_inbox_bytes(size, &[(name, psbt)]);
    let mut run = key_typed_on(run, ORDINARY);
    run.watch_text();
    sign_from_files(&mut run);
    run
}

fn sign_from_files(run: &mut Run) {
    go_to(
        run,
        faraday_device::Page::Files(faraday_files_area::Page::Files),
        faraday_home::Place::Files,
    );
    run.rest();
    run.touch_where(files_press(|f| {
        matches!(f, faraday_files_area::FilesPress::Menu(_))
    }));
    run.touch_where(files_press(|f| {
        matches!(
            f,
            faraday_files_area::FilesPress::Offer(faraday_files_area::Offer::Sign(_))
        )
    }));
    run.rest();
}

/// The steps gone through by their drawn Continues, and Sign here touched.
fn signed(run: &mut Run) {
    let sign = own(S::SignHere);
    let forward = spend_press(|s| matches!(s, F::Forward(_)));
    for _ in 0..30 {
        if run.draws_where(&sign) {
            break;
        }
        run.bring_where(&forward);
        run.rest();
    }
    run.bring_where(&sign);
    run.rest();
}

fn done(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Scan(
            faraday_scan::Press::QrDone
        )))
    )
}

/// Show as QR `press` touched on a display `width` pixels wide: what its sheet's codes give,
/// watched as a camera watches them, and how many codes that took; the sheet, titled `title`, is put away by its Done.
fn scanned(run: &mut Run, width: u16, press: S, title: &str) -> (Given, usize) {
    run.bring_where(own(press));
    run.rest();
    assert!(run.draws_where(done), "the code sheet stands");
    let drawn = run.texts().join(" ");
    assert!(drawn.contains(title), "titled {title}: {drawn}");
    run.paint();
    let mut reader = CodeReader::default();
    let mut given = Given::Nothing;
    for _ in 0..600 {
        given = reader.read(run.last(), width);
        if !matches!(given, Given::Nothing | Given::Part) {
            break;
        }
        run.fixtures.advance(100);
        run.settle();
    }
    run.touch_where(done);
    run.rest();
    assert!(!run.draws_where(done), "Done put the sheet away");
    (given, reader.codes())
}

/// The Outbox's file ending in `end`, as the lock keeps it.
fn kept_file(run: &mut Run, end: &str) -> Vec<u8> {
    // The small panel's bar has More, the wide display's the power menu.
    let more = Press::App(AppPress::More);
    if has(run, &more) {
        run.touch(&more);
    } else {
        run.touch(&Press::App(AppPress::PowerMenu));
    }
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
    let names: Vec<_> = kept.outbox.iter().map(|(n, _)| n.clone()).collect();
    kept.outbox
        .iter()
        .find(|(name, _)| name.as_str().ends_with(end))
        .map(|(_, bytes)| bytes.expose().to_vec())
        .unwrap_or_else(|| panic!("{end} is in the Outbox: {names:?}"))
}

fn the_part_reads_back(size: (u16, u16, u16)) {
    let psbt =
        faraday_testkit::registrable_with(ORDINARY).expect("a PSBT with its cosigners' keys");
    let mut run = opened(size, "shared-unsigned.psbt", psbt);
    run.bring_where(own(S::RegisterOpen));
    run.rest();
    run.hold(&Press::App(AppPress::Device(
        faraday_device::Press::Signing(faraday_signing_area::Press::Spend(F::Own(S::RegisterHold))),
    )));
    run.rest();
    signed(&mut run);
    let (given, codes) = scanned(&mut run, size.0, S::QrPart, EN.act_psbt_for_the_next);
    assert!(codes > 1, "several codes in turn: {codes}");
    let Given::Psbt(scanned) = given else {
        panic!("the {codes} codes read back as a PSBT: {given:?}");
    };
    let part = faraday_testkit::read_psbt(&scanned).expect("a PSBT");
    assert_eq!(
        part.inputs[0].partial_sigs.len(),
        1,
        "it carries this device's signature"
    );
    assert_eq!(scanned, kept_file(&mut run, ".psbt"), "as the file would");
}

/// Invariant: On a 2-of-3 this device signed first, Collect's Show as QR opens the code sheet titled PSBT for the next signer, whose several codes, read in turn off the small panel, give the same bytes as the part file in the Outbox, this device's signature in it.
/// Regression: A device without a stick could not pass a half-signed PSBT on, or its codes gave the PSBT as it came in, unsigned.
/// Owner: app
#[test]
fn collects_show_as_qr_reads_back_as_the_part_file() {
    the_part_reads_back(SMALL);
}

/// Invariant: On the wide display the codes of Collect's Show as QR read back as the part file too.
/// Regression: The wide layout's sheet drew its codes cut off or too small to read.
/// Owner: app
#[test]
fn collects_show_as_qr_reads_back_on_the_wide_display() {
    the_part_reads_back(WIDE);
}

fn the_results_read_back(mut run: Run, width: u16) {
    run.watch_text();
    sign_from_files(&mut run);
    signed(&mut run);
    let (signed, _) = scanned(&mut run, width, S::QrSigned, EN.act_signed_psbt);
    let (tx, _) = scanned(&mut run, width, S::QrTx, EN.act_finished_tx);
    let Given::Psbt(signed) = signed else {
        panic!("the signed PSBT reads back as one: {signed:?}");
    };
    let Given::Transaction(tx) = tx else {
        panic!("the transaction reads back as one: {tx:?}");
    };
    assert_eq!(signed, kept_file(&mut run, "-signed.psbt"));
    let kept = run.fixtures.kept().expect("the lock kept the Outbox");
    let file = kept
        .outbox
        .iter()
        .find(|(name, _)| name.as_str().ends_with("-final.txn"))
        .map(|(_, bytes)| bytes.expose().to_vec())
        .expect("the finished transaction is in the Outbox");
    // The file holds the transaction's hex, as a wallet takes it.
    let hex: String = tx.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(hex.as_bytes(), file);
}

/// Invariant: Once the device's key finishes a spend, Finish's two Show as QR give, read off the small panel, the signed PSBT and the finished transaction as their files in the Outbox hold them.
/// Regression: Finish gave its results as files alone, so a device without a stick could hand nothing back; or one button showed the other result's code.
/// Owner: app
#[test]
fn finishs_show_as_qr_reads_back_as_each_result() {
    the_results_read_back(with_a_wallet_and_its_psbt_in_the_inbox(), SMALL.0);
}

/// Invariant: On the wide display Finish's two Show as QR read back as their files too.
/// Regression: The wide layout's sheet drew its codes cut off or too small to read.
/// Owner: app
#[test]
fn finishs_show_as_qr_reads_back_on_the_wide_display() {
    let run = with_a_wallet_and_its_psbt_in_the_inbox_seen_by(&["Camera"]).0;
    the_results_read_back(run, WIDE.0);
}
