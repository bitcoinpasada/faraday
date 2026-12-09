//! What the device does with the scan's binary code, its Cancel and its read card's Sweep way:
//! each reaches the Sweep sheet. The camera's answer naming the stream and the scan's own presses
//! are sent as the scan's messages, and the camera's codes as the facts the root gives the
//! composite, the camera's holder's; the Sweep sheet's own presses are pressed where its sheet
//! draws them.

use faraday_app_test::TestView;
use faraday_forms::Form;
use faraday_kernel::{AtLock, Carried, Ctx, Feature};
use faraday_port::AskId;
use faraday_port::bytes::Bytes;
use faraday_seeds::Press as Sweep;
use faraday_text::secret::SecretText;

use super::{secret_presses as over_presses, settle};
use crate::{Device, Msg, Out, State};

/// A private key of the network the test view is on.
const WIF: &str = "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn";

fn sweep(press: Sweep) -> crate::Press {
    crate::Press::Wallets(faraday_wallets_area::Press::Seeds(press))
}

/// Presses `press` where the sheet over the page draws it.
fn press_drawn(state: &mut State, press: Sweep, cx: &Ctx<'_>) -> Vec<Out> {
    let press = sweep(press);
    assert!(over_presses(state, cx).contains(&press), "drawn");
    settle(state, Msg::Press(press), cx)
}

/// The camera names stream `n` and reads `code` in it.
fn camera_reads(state: &mut State, n: u32, code: Vec<u8>, cx: &Ctx<'_>) -> Vec<Out> {
    let stream = AskId { generation: 1, n };
    let _ = settle(state, Msg::Scan(faraday_scan::Msg::Streaming(stream)), cx);
    let bytes = Bytes::new(code);
    let fact = faraday_port::event::CameraFact::Code { stream, bytes };
    settle(state, Msg::CameraFact(fact), cx)
}

/// A PSBT, as its binary bytes, of one input and one output.
pub(super) fn binary_psbt() -> Vec<u8> {
    use faraday_bip::bitcoin::{self, Address, address::NetworkUnchecked};
    let script = "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq"
        .parse::<Address<NetworkUnchecked>>()
        .map(|a| a.assume_checked().script_pubkey())
        .unwrap_or_default();
    let tx = bitcoin::Transaction {
        version: bitcoin::transaction::Version::TWO,
        lock_time: bitcoin::absolute::LockTime::ZERO,
        input: vec![bitcoin::TxIn {
            previous_output: bitcoin::OutPoint {
                txid: bitcoin::Txid::from_raw_hash(bitcoin::hashes::Hash::all_zeros()),
                vout: 0,
            },
            script_sig: bitcoin::ScriptBuf::new(),
            sequence: bitcoin::Sequence::MAX,
            witness: bitcoin::Witness::new(),
        }],
        output: vec![bitcoin::TxOut {
            value: bitcoin::Amount::from_sat(99_000),
            script_pubkey: script.clone(),
        }],
    };
    let mut psbt = bitcoin::Psbt::from_unsigned_tx(tx).unwrap_or_else(|_| unreachable!());
    psbt.inputs[0].witness_utxo = Some(bitcoin::TxOut {
        value: bitcoin::Amount::from_sat(100_000),
        script_pubkey: script,
    });
    let bytes = psbt.serialize();
    assert!(core::str::from_utf8(&bytes).is_err(), "a binary code");
    bytes
}

/// The Sweep sheet open with the key its own Scan read, and its Scan pressed again for the PSBT.
fn sweep_waits_for_its_psbt(state: &mut State, cx: &Ctx<'_>) {
    // The Sweep tool is not wired on the device yet: its sheet opens as the tool's press opens it.
    let open = faraday_seeds::Msg::Press(Sweep::SweepOpen);
    let _ = settle(
        state,
        Msg::Wallets(faraday_wallets_area::Msg::Seeds(open)),
        cx,
    );
    let outs = press_drawn(state, Sweep::SweepScan, cx);
    assert!(outs.iter().any(|o| matches!(o, Out::Camera(true))));
    let _ = camera_reads(state, 1, WIF.as_bytes().to_vec(), cx);
    assert!(state.wallets.holds().typed, "the key is read");
    let outs = press_drawn(state, Sweep::SweepScan, cx);
    assert!(outs.iter().any(|o| matches!(o, Out::Camera(true))));
}

/// Invariant: A PSBT read as a binary code on the Sweep sheet's scan reaches the sheet and opens its review; after Cancel on that scan, a code that comes late does not.
/// Regression: The device dropped every binary code, so a PSBT a wallet shows as one was never reviewed; and no one told the sheet its scan was cancelled, so it kept waiting and a stray code opened a review nobody scanned.
/// Owner: app
#[test]
fn a_binary_psbt_on_the_sweeps_scan_opens_its_review_and_cancel_ends_the_wait() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    sweep_waits_for_its_psbt(&mut state, &cx);
    let _ = camera_reads(&mut state, 2, binary_psbt(), &cx);
    // With the review open, Scan is no longer drawn.
    assert!(!over_presses(&state, &cx).contains(&sweep(Sweep::SweepScan)));
    // Cancel: the code that comes after is not the sheet's.
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    sweep_waits_for_its_psbt(&mut state, &cx);
    let cancel = faraday_scan::Msg::Press(faraday_scan::Press::Cancel);
    let _ = settle(&mut state, Msg::Scan(cancel), &cx);
    let _ = settle(&mut state, Msg::ScannedCode(Bytes::new(binary_psbt())), &cx);
    assert!(over_presses(&state, &cx).contains(&sweep(Sweep::SweepScan)));
}

/// Invariant: A private key carded on another scan opens the Sweep sheet on that key by the card's Sweep way, and the scan that carded it has ended: a later answer does not reach the page that asked.
/// Regression: The device dropped every way over from the read card, so Sweep on a carded key did nothing; or the asking page still waited and took a later code.
/// Owner: app
#[test]
fn a_carded_private_keys_sweep_way_opens_the_sweep_sheet_on_it() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let form = faraday_keys_area::Msg::AddKey(faraday_add_key::Msg::Form(Form::Xprv.code()));
    let _ = settle(&mut state, Msg::Keys(form), &cx);
    let ask = faraday_keys_area::Msg::Asked(faraday_keys_area::Ask::Scan(
        faraday_keys_area::Asker::AddKey,
        faraday_kernel::ScanFor::AddKey,
    ));
    let _ = settle(&mut state, Msg::Keys(ask), &cx);
    // A key scan cards a private key with its one way, Sweep.
    let _ = camera_reads(&mut state, 1, WIF.as_bytes().to_vec(), &cx);
    assert!(!state.wallets.holds().typed);
    let go = faraday_scan::Msg::Press(faraday_scan::Press::Go(0));
    let _ = settle(&mut state, Msg::Scan(go), &cx);
    assert!(state.wallets.holds().typed, "the Sweep sheet holds the key");
    assert!(over_presses(&state, &cx).contains(&sweep(Sweep::SweepDone)));
    let late = Msg::Scanned(SecretText::of("xprv-scanned"));
    let _ = settle(&mut state, late, &cx);
    assert!(!state.keys().add_key().typed(), "Add a key's scan is over");
}
