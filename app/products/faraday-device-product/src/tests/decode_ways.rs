//! Decode's ways in and what it takes from Files, run whole by drawn presses
//! (`docs/spec/09-manifest.md`, Decode; `docs/COMPARE.md` §2.2; `docs/WALLETS.md`).

use std::path::Path;
use std::sync::Arc;

use faraday_decode::DecodePress;
use faraday_fixture_adapters::Fixtures;
use faraday_port::event::Input;
use faraday_present::FlowPress;
use faraday_runtime::{Runtime, Workers};
use faraday_strings::EN;

use super::{NoWake, Run};
use crate::{AppPress, Device, Press};

/// The payment of Bitcoin Core's fee bump tests as its wallet signed it (hex), and the PSBT it
/// was made from, which states the amount its input spends (`tools/vectors/psbt/`).
pub(super) const FINISHED: &str =
    include_str!("../../../../../tools/vectors/psbt/bump-core-original.tx");
const PSBT: &str = include_str!("../../../../../tools/vectors/psbt/bump-core-original.psbt");
/// A PSBT of another unsigned transaction.
const OTHER: &str = include_str!("../../../../../tools/vectors/psbt/signer-core-sent.psbt");

/// The small panel, whose Home is the menu of places.
const SMALL: (u16, u16, u16) = (480, 640, 286);

/// The small panel's width, tall enough that a transaction taken apart is drawn whole.
pub(super) const TALL: (u16, u16, u16) = (480, 3200, 286);

/// The product on `size` with `inbox` From the stick, as a lock leaves it.
pub(super) fn with_inbox(size: (u16, u16, u16), inbox: &[(&str, &str)]) -> Run {
    let files: Vec<(&str, Vec<u8>)> = inbox
        .iter()
        .map(|(name, body)| (*name, body.trim().as_bytes().to_vec()))
        .collect();
    with_inbox_bytes(size, &files)
}

/// [`with_inbox`] with files of any bytes.
pub(super) fn with_inbox_bytes(size: (u16, u16, u16), inbox: &[(&str, Vec<u8>)]) -> Run {
    let (width, height, dpi) = size;
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(width, height, dpi);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: inbox
            .iter()
            .map(|(name, body)| {
                (
                    faraday_text::Text::of(name),
                    faraday_port::bytes::Bytes::new(body.clone()),
                )
            })
            .collect(),
        outbox: Vec::new(),
        kept: Vec::new(),
    });
    let runtime = Runtime::new(Device, Arc::new(NoWake), Workers::Inline);
    let mut run = Run {
        runtime,
        fixtures,
        last: Vec::new(),
        size: (width, height),
    };
    run.settle();
    run
}

fn device(p: faraday_device::Press) -> Press {
    Press::App(AppPress::Device(p))
}

/// Decode's own control `p`.
pub(super) fn decode(p: DecodePress) -> Press {
    device(faraday_device::Press::Signing(
        faraday_signing_area::Press::Decode(FlowPress::Own(p)),
    ))
}

/// Whether the press is Decode's control for a held file.
pub(super) fn is_file(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Signing(
            faraday_signing_area::Press::Decode(FlowPress::Own(DecodePress::File(_)))
        )))
    )
}

/// Home's Check place, then the Check page's Decode row.
pub(super) fn open_decode(run: &mut Run) {
    run.touch(&device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Check),
    )));
    run.touch(&device(faraday_device::Press::Checks(
        faraday_checks_area::Press::Check(faraday_kernel::Tool::Decode),
    )));
    run.watch_text();
    at_decode(run);
}

fn at_decode(run: &Run) {
    let page = faraday_device::anchor(faraday_device::Page::Signing(
        faraday_signing_area::Page::Decode,
    ));
    assert_eq!(run.page(), (page.scope, page.n), "Decode is open");
}

fn shows(run: &Run, want: &str) -> bool {
    run.texts().iter().any(|t| t.contains(want))
}

/// Invariant: A finished transaction chosen from Files has its amounts going in, and so its fee, from a PSBT of the same unsigned transaction in Files, named by the file; with no such PSBT, or only one of another transaction, they read as not here (COMPARE §2.2).
/// Regression: A finished transaction decoded from Files stated no amount and no fee whatever PSBT Files held, because the composite passed the decoding no PSBT.
/// Owner: app
#[test]
fn a_finished_transaction_takes_its_amounts_from_a_psbt_in_files() {
    let mut run = with_inbox(TALL, &[("pay.tx", FINISHED), ("pay.psbt", PSBT)]);
    open_decode(&mut run);
    run.touch_where(is_file);
    for _ in 0..5 {
        run.rest();
    }
    run.watch_text();
    let from = EN.decode_amounts_from.replace("{}", "pay.psbt");
    assert!(shows(&run, &from), "{:?}", run.texts());
    assert!(!shows(&run, EN.decode_fee_not_stated), "{:?}", run.texts());

    for body in [OTHER, ""] {
        let mut files = vec![("pay.tx", FINISHED)];
        if !body.is_empty() {
            files.push(("other.psbt", body));
        }
        let mut run = with_inbox(TALL, &files);
        open_decode(&mut run);
        run.touch_where(is_file);
        for _ in 0..5 {
            run.rest();
        }
        run.watch_text();
        assert!(shows(&run, EN.decode_amounts_none), "{:?}", run.texts());
        assert!(shows(&run, EN.decode_fee_not_stated), "{:?}", run.texts());
    }
}

/// Invariant: On Decode's landing with a transaction held, Open Files opens the Files page, and Back from it returns to Decode with its landing.
/// Regression: Open Files was drawn only on the landing with nothing held.
/// Owner: app
#[test]
fn open_files_on_the_landing_goes_to_files_and_back_returns() {
    let mut run = with_inbox(SMALL, &[("pay.tx", FINISHED)]);
    open_decode(&mut run);
    assert!(shows(&run, "pay.tx"), "{:?}", run.texts());
    run.touch(&decode(DecodePress::Files));
    let files = faraday_device::anchor(faraday_device::Page::FILES);
    assert_eq!(run.page(), (files.scope, files.n));
    run.input(Input::Back);
    run.watch_text();
    at_decode(&run);
    assert!(shows(&run, "pay.tx"), "{:?}", run.texts());
}

/// Invariant: A transaction taken apart while no wallet is loaded offers Load a wallet, which opens Restore, and Back from Restore returns to the transaction still taken apart; it is not offered once a wallet is loaded.
/// Regression: Load a wallet was not routed to Decode, so no way to load a wallet was drawn on the transaction.
/// Owner: app
#[test]
fn load_a_wallet_opens_restore_and_back_returns_to_the_transaction() {
    let mut run = with_inbox(TALL, &[("pay.tx", FINISHED)]);
    open_decode(&mut run);
    run.touch_where(is_file);
    for _ in 0..5 {
        run.rest();
    }
    run.watch_text();
    assert!(shows(&run, EN.decode_load_a_wallet), "{:?}", run.texts());
    run.touch(&decode(DecodePress::LoadWallet));
    let restore = faraday_device::anchor(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::Restore,
    ));
    assert_eq!(run.page(), (restore.scope, restore.n));
    run.input(Input::Back);
    run.watch_text();
    at_decode(&run);
    assert!(shows(&run, EN.decode_amounts_in), "{:?}", run.texts());
}

/// Invariant: Check a signer's two cards holding a finished transaction each, its Result states the fee from a PSBT of the same unsigned transaction in Files, which is on neither card; with no such PSBT the fee reads as not known (COMPARE §2.2).
/// Regression: A finished transaction's amounts were taken only from the other card's PSBT, so a pair of finished transactions never stated a fee.
/// Owner: app
#[test]
fn check_a_signers_finished_transactions_take_their_fee_from_a_psbt_in_files() {
    let result = |files: &[(&str, &str)]| {
        let mut run = with_inbox(TALL, files);
        run.touch(&device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Check),
        )));
        run.touch(&device(faraday_device::Press::Checks(
            faraday_checks_area::Press::Check(faraday_kernel::Tool::SignerCheck),
        )));
        for slot in [faraday_decode::Slot::Sent, faraday_decode::Slot::Returned] {
            run.touch_where(move |p: &Press| {
                matches!(
                    p,
                    Press::App(AppPress::Device(faraday_device::Press::Signing(
                        faraday_signing_area::Press::Signer(FlowPress::Own(
                            faraday_decode::SignerPress::Pick(s, _)
                        ))
                    ))) if *s == slot
                )
            });
        }
        run.watch_text();
        run.texts()
    };
    let two = [("a.tx", FINISHED), ("b.tx", FINISHED)];
    let alone = result(&two);
    assert!(
        alone.iter().any(|t| t.contains(EN.compare_fee_not_known)),
        "{alone:?}"
    );
    let held = result(&[("a.tx", FINISHED), ("b.tx", FINISHED), ("pay.psbt", PSBT)]);
    assert!(
        !held.iter().any(|t| t.contains(EN.compare_fee_not_known)),
        "{held:?}"
    );
    assert!(held.iter().any(|t| t.contains("sat/vB")), "{held:?}");
}
