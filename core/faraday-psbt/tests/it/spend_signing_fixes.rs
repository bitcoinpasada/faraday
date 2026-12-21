//! Rules of Review and of the version 2 reader that fixes on `main` made,
//! stated from the rules themselves: a time lock is stated only when it
//! holds, a version 3 spend is replaceable, and the version 2 reader
//! refuses an unsigned-transaction type that carries key data and a count
//! of maps its bytes cannot hold.

use std::path::PathBuf;

use bitcoin::hashes::Hash;
use bitcoin::hex::FromHex;
use bitcoin::{Amount, OutPoint, ScriptBuf, Sequence, Transaction, TxIn, TxOut, absolute};
use faraday_bip::keys::Network;
use faraday_crypto::work::Compute;
use faraday_psbt::v2::PsbtV2;
use faraday_psbt::{Context, Inspection, LocktimeKind, Psbt, WarningKind, inspect};
use serde_json::Value;

/// A Unix time well past 500,000,000, so the lock time is a time lock.
const LOCK_TIME: u32 = 1_700_000_000;

/// A one-input, one-output spend of `version` at `LOCK_TIME`, its input
/// at `sequence`, inspected with no key loaded.
fn inspected(version: i32, sequence: Sequence) -> Inspection {
    let c = Compute::unchecked();
    let tx = Transaction {
        version: bitcoin::transaction::Version(version),
        lock_time: absolute::LockTime::from_consensus(LOCK_TIME),
        input: vec![TxIn {
            previous_output: OutPoint::new(bitcoin::Txid::from_byte_array([7; 32]), 0),
            sequence,
            ..TxIn::default()
        }],
        output: vec![TxOut {
            value: Amount::from_sat(90_000),
            script_pubkey: ScriptBuf::new_p2wpkh(&bitcoin::WPubkeyHash::from_byte_array([1; 20])),
        }],
    };
    let mut inner = bitcoin::Psbt::from_unsigned_tx(tx).expect("an unsigned transaction");
    inner.inputs[0].witness_utxo = Some(TxOut {
        value: Amount::from_sat(100_000),
        script_pubkey: ScriptBuf::new_p2wpkh(&bitcoin::WPubkeyHash::from_byte_array([2; 20])),
    });
    let psbt = Psbt::from(inner);
    let ctx = Context {
        network: Network::Regtest,
        keys: &[],
        wallets: &[],
        musig_session: None,
    };
    inspect(&c, &psbt, &ctx)
}

/// Whether Review states the time lock.
fn states_the_lock(insp: &Inspection) -> bool {
    insp.warnings
        .iter()
        .any(|w| w.kind == WarningKind::LocktimeInFuture)
}

/// Invariant: Review states a time lock only when some input's sequence lets it hold, and not when every sequence is final.
/// Regression: The time lock warning reads the lock time alone, so a lock that final sequences turn off is shown as one the spend waits for (main e4f3b7d6b)
/// Owner: domain
#[test]
fn a_time_lock_is_stated_only_when_a_sequence_lets_it_hold() {
    let off = inspected(2, Sequence::MAX);
    assert_eq!(off.locktime.kind, LocktimeKind::Time(LOCK_TIME));
    assert!(!off.locktime.holds);
    assert!(!states_the_lock(&off));

    let on = inspected(2, Sequence(0xFFFF_FFFE));
    assert_eq!(on.locktime.kind, LocktimeKind::Time(LOCK_TIME));
    assert!(on.locktime.holds);
    assert!(states_the_lock(&on));
}

/// Invariant: A version 3 spend is read as replaceable whatever its inputs' sequences say.
/// Regression: Replaceability is read from the inputs' sequences alone, so a version 3 spend with final sequences is shown as final (main e4f3b7d6b)
/// Owner: domain
#[test]
fn a_version_3_spend_is_replaceable_with_final_sequences() {
    assert!(inspected(3, Sequence::MAX).rbf);
    assert!(!inspected(2, Sequence::MAX).rbf);
}

/// The name BIP-370's "required fields only" PSBT starts with in the
/// published vectors.
const REQUIRED_ONLY: &str = "1 input, 2 output PSBTv2, required fields only";

/// BIP-370's "required fields only" PSBT, from the published vectors.
fn required_fields_only() -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/vectors/psbt-bips/vectors.json");
    let file: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("the vectors")).unwrap();
    for case in file.as_array().expect("a list of cases") {
        let name = case["case"].as_str().unwrap_or_default();
        if name.starts_with(REQUIRED_ONLY) {
            return Vec::<u8>::from_hex(case["hex"].as_str().unwrap()).unwrap();
        }
    }
    panic!("no case {REQUIRED_ONLY}");
}

/// Invariant: A version 2 PSBT whose global unsigned-transaction type carries key data is refused as a field that BIP-370 defines without any.
/// Regression: The unsigned-transaction check looks the type up by its whole key, so a pair of that type with key data passes the version 2 reader (main c520e654d)
/// Owner: domain
#[test]
fn a_version_2_unsigned_transaction_type_with_key_data_is_refused() {
    let c = Compute::unchecked();
    let base = required_fields_only();
    assert!(PsbtV2::parse_bytes(&c, &base).is_ok());

    // After the five bytes of the magic: a key of two bytes, type 0x00
    // with key data 0x01, and a value of four bytes.
    let pair: [u8; 8] = [0x02, 0x00, 0x01, 0x04, 0x00, 0x00, 0x00, 0x00];
    let bytes = [&base[..5], &pair[..], &base[5..]].concat();
    assert!(matches!(
        PsbtV2::parse_bytes(&c, &bytes),
        Err(faraday_psbt::v2::Error::Field(_))
    ));
}

/// Invariant: A version 2 PSBT that declares more inputs and outputs than its remaining bytes could hold is refused as truncated.
/// Regression: The version 2 reader reserves room for the declared count of inputs before reading them, so a file declaring billions stops the device for want of memory (main 4bf1d2ece)
/// Owner: domain
#[test]
fn a_version_2_count_beyond_the_bytes_left_is_refused_as_truncated() {
    let c = Compute::unchecked();
    let base = required_fields_only();
    // After the magic, the transaction version's pair (seven bytes), then
    // the input count's: a key of one byte, type 0x04, and a value of one
    // byte, 1.
    let at = 5 + 7;
    assert_eq!(base[at..at + 4], [0x01, 0x04, 0x01, 0x01]);
    // The same pair declaring 2^63 - 1 inputs, its count in its shortest
    // form.
    let huge: [u8; 12] = [
        0x01, 0x04, 0x09, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f,
    ];
    let bytes = [&base[..at], &huge[..], &base[at + 4..]].concat();
    assert!(matches!(
        PsbtV2::parse_bytes(&c, &bytes),
        Err(faraday_psbt::v2::Error::Truncated)
    ));
}
