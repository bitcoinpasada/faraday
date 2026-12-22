//! The reader of Bitcoin Core's wallets against the wallets Bitcoin Core made
//! (`tools/vectors/core-wallet/`, by its `gen.py`): what they hold as Core lists it, what is
//! refused, and no damaged record that ends the reader.

mod hostile;
mod lists;
mod refuses;

use faraday_bip::keys::Network;
use faraday_core_wallet::{Refusal, Wallet, read};
use faraday_crypto::work::Compute;

/// The wallets of `tools/vectors/core-wallet/`, each its records and what Core answered of it.
const WALLETS: [(&str, &str); 10] = [
    (
        "activemultisig",
        include_str!("../../../../tools/vectors/core-wallet/activemultisig.json"),
    ),
    (
        "blank",
        include_str!("../../../../tools/vectors/core-wallet/blank.json"),
    ),
    (
        "encrypted",
        include_str!("../../../../tools/vectors/core-wallet/encrypted.json"),
    ),
    (
        "imported",
        include_str!("../../../../tools/vectors/core-wallet/imported.json"),
    ),
    (
        "labels",
        include_str!("../../../../tools/vectors/core-wallet/labels.json"),
    ),
    (
        "migrated",
        include_str!("../../../../tools/vectors/core-wallet/migrated.json"),
    ),
    (
        "multisig",
        include_str!("../../../../tools/vectors/core-wallet/multisig.json"),
    ),
    (
        "plain",
        include_str!("../../../../tools/vectors/core-wallet/plain.json"),
    ),
    (
        "uncompressed",
        include_str!("../../../../tools/vectors/core-wallet/uncompressed.json"),
    ),
    (
        "watchonly",
        include_str!("../../../../tools/vectors/core-wallet/watchonly.json"),
    ),
];

/// The application id of a regtest wallet.
const REGTEST: u32 = 0xFABF_B5DA;

/// A record of a wallet's `main` table: its key and its value.
type Record = (Vec<u8>, Vec<u8>);

#[expect(clippy::disallowed_methods, reason = "a mint: the Core wallet's tests")]
fn c() -> Compute {
    Compute::new(faraday_crypto::work::Hooks {
        count: |_| {},
        stop: || false,
        progress: |_, _| {},
    })
}

/// What Core said of the wallet `name`.
fn core(name: &str) -> serde_json::Value {
    let (_, json) = WALLETS.iter().find(|(n, _)| *n == name).expect("a wallet");
    serde_json::from_str(json).expect("json")
}

/// Every record of the wallet `name`, as Core wrote it.
fn records(name: &str) -> Vec<Record> {
    let hex = |v: &serde_json::Value| {
        faraday_crypto::hex::decode_vec(v.as_str().expect("a string")).expect("hex")
    };
    let wallet = core(name);
    let rows = wallet["records"].as_array().expect("records");
    rows.iter().map(|r| (hex(&r[0]), hex(&r[1]))).collect()
}

/// What the records are read as, with no passphrase.
fn read_records(records: &[Record]) -> Result<Wallet, Refusal> {
    read(&c(), REGTEST, records, Network::Regtest, None)
}

/// The type of a record: its key's first string.
fn kind(key: &[u8]) -> &str {
    let len = usize::from(key[0]);
    std::str::from_utf8(&key[1..=len]).expect("a record type")
}

/// The key of a record of type `name`, with `tail` after it.
fn key(name: &str, tail: &[u8]) -> Vec<u8> {
    let mut out = vec![u8::try_from(name.len()).expect("short")];
    out.extend(name.as_bytes());
    out.extend(tail);
    out
}
