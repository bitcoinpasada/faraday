//! The mutation sweeps of the crate's parsers, one for each fuzz target (07 §7.4), seeded from
//! the fuzz corpus. Each reads a case as its fuzz target does, short of the target's own
//! cross-checks against rust-bitcoin.

use std::sync::OnceLock;

use faraday_bip::bip39::{Language, Mnemonic};
use faraday_bip::keys::{MasterKey, Network};
use faraday_crypto::work::Compute;
use faraday_psbt::v2::PsbtV2;
use faraday_psbt::{Context, KeyRef, Psbt, inspect};
use faraday_test_support::sweep;

/// The key of BIP-39's `abandon … about` mnemonic, account 0 on testnet, made once.
fn abandon() -> &'static KeyRef {
    static KEY: OnceLock<KeyRef> = OnceLock::new();
    KEY.get_or_init(|| {
        let c = Compute::unchecked();
        let words = "abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                     abandon abandon about";
        let m = Mnemonic::parse(&c, Language::English, words).expect("test vector mnemonic");
        let seed = m.to_seed(&c, b"").expect("ascii passphrase");
        let master = MasterKey::from_seed(&c, &seed, Network::Testnet);
        KeyRef::from_master(&c, &master, 0).expect("test vector account")
    })
}

/// Inspects a read PSBT with no key and with one, and finalizes a copy.
fn review(c: &Compute, psbt: &Psbt, keys: &[KeyRef]) {
    let ctx = Context {
        network: Network::Testnet,
        keys,
        wallets: &[],
        musig_session: None,
    };
    let _ = inspect(c, psbt, &ctx);
    let mut copy = psbt.clone();
    let _ = faraday_psbt::finalize(&mut copy);
}

/// Invariant: No damaged PSBT makes the reader, the review, the finalizer or the version 2 form panic or hang.
/// Regression: A count read from a PSBT's map indexes past the transaction's inputs or outputs.
/// Owner: domain
#[test]
fn hostile_psbt_parse() {
    let keys = core::slice::from_ref(abandon());
    sweep(
        "psbt_parse",
        &[include_bytes!(
            "../../../../fuzz/corpus/psbt_parse/wallet-2of3.psbt.bin"
        )],
        |b| {
            let c = Compute::unchecked();
            if let Ok(psbt) = Psbt::parse_bytes(&c, b) {
                review(&c, &psbt, &[]);
                review(&c, &psbt, keys);
                let _ = PsbtV2::from_v0(&c, &psbt).to_bytes();
            }
            if let Ok(mut v2) = PsbtV2::parse_bytes(&c, b) {
                let _ = v2.locktime();
                if let Ok(v0) = v2.to_v0(&c) {
                    review(&c, &v0, keys);
                    let _ = v2.merge_signed(&v0);
                }
            }
        },
    );
}

/// Invariant: No damaged BIP-174 vector makes the version 0 reader or its review panic or hang.
/// Regression: A key's stated length is taken without checking what is left of its map.
/// Owner: domain
#[test]
fn hostile_psbt_diff() {
    sweep(
        "psbt_diff",
        &[
            include_bytes!("../../../../fuzz/corpus/psbt_diff/bip174-02.psbt.bin"),
            include_bytes!("../../../../fuzz/corpus/psbt_diff/bip174-21.psbt.bin"),
        ],
        |b| {
            let c = Compute::unchecked();
            if let Ok(psbt) = Psbt::parse_bytes(&c, b) {
                review(&c, &psbt, &[]);
            }
        },
    );
}

/// Invariant: No damaged version 2 PSBT makes the BIP-370 reader or its version 0 form panic or hang.
/// Regression: The input or output count of the global map sizes a list before the maps are read.
/// Owner: domain
#[test]
fn hostile_psbt_v2() {
    sweep(
        "psbt_v2",
        &[
            include_bytes!("../../../../fuzz/corpus/psbt_v2/bip370-0.psbt.bin"),
            include_bytes!("../../../../fuzz/corpus/psbt_v2/bip370-5.psbt.bin"),
        ],
        |b| {
            let c = Compute::unchecked();
            if let Ok(psbt) = PsbtV2::parse_bytes(&c, b) {
                let _ = psbt.to_bytes();
                let _ = psbt.to_v0(&c);
            }
            if let Ok(text) = core::str::from_utf8(b) {
                let _ = PsbtV2::parse_base64(&c, text);
            }
        },
    );
}
