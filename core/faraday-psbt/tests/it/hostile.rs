//! The mutation sweeps of the crate's parsers, one for each fuzz target (07 §7.4), seeded from
//! the fuzz corpus. Each reads a case as its fuzz target does, short of the target's own
//! cross-checks against rust-bitcoin.

use std::sync::OnceLock;

use faraday_bip::bip39::{Language, Mnemonic};
use faraday_bip::keys::{MasterKey, Network, ScriptType};
use faraday_crypto::work::Compute;
use faraday_psbt::bitcoin::{Address, OutPoint, ScriptBuf, Transaction, Witness, consensus};
use faraday_psbt::message::{self, Checked, SignedText};
use faraday_psbt::signer::{Kind, check, nonce_view};
use faraday_psbt::transaction::{Spending, decode, read_raw};
use faraday_psbt::v2::PsbtV2;
use faraday_psbt::{Context, KeyRef, Level, Psbt, inspect};
use faraday_test_support::sweep;

use crate::common::hex;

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

/// A file as the crate reads one: version 0, else version 2 as version 0.
fn read_either(c: &Compute, bytes: &[u8]) -> Option<Psbt> {
    if let Ok(p) = Psbt::parse_bytes(c, bytes) {
        return Some(p);
    }
    PsbtV2::parse_bytes(c, bytes).ok()?.to_v0(c).ok()
}

/// Invariant: No damaged pair of sent and returned files makes the signer check or its nonce view panic or hang, and a file checked against itself has no Blocked or Danger finding but a repeated nonce.
/// Regression: An index read from the returned file reaches past the sent file's inputs or outputs.
/// Owner: domain
#[test]
fn hostile_signer_check() {
    sweep(
        "signer_check",
        &[include_bytes!(
            "../../../../fuzz/corpus/signer_check/demo-regtest.psbt.seed"
        )],
        |data| {
            if data.len() < 2 {
                return;
            }
            let c = Compute::unchecked();
            let ctx = Context {
                network: Network::Regtest,
                keys: &[],
                wallets: &[],
                musig_session: None,
            };
            let n = usize::from(u16::from_be_bytes([data[0], data[1]])).min(data.len() - 2);
            let (sb, rb) = data[2..].split_at(n);
            if let (Some(sent), Some(returned)) = (read_either(&c, sb), read_either(&c, rb)) {
                let _ = check(&c, &sent, &returned, sb, rb, &ctx);
                let _ = nonce_view(&sent, &returned);
            }
            if let Some(p) = read_either(&c, sb) {
                let own = p.inner().serialize();
                let report = check(&c, &p, &p, &own, &own, &ctx);
                assert!(
                    report
                        .findings
                        .iter()
                        .all(|f| matches!(f.kind, Kind::RepeatedNonce { .. })
                            || !matches!(f.level, Level::Blocked | Level::Danger)),
                    "a file against itself: {:?}",
                    report.findings
                );
            }
        },
    );
}

/// Published signatures as signed-message files: Trezor's BIP-137, and BIP-322's own P2WPKH and
/// taproot ones.
const SIGNED: [&[u8]; 3] = [
    include_bytes!("../../../../fuzz/corpus/message_verify/signed-bip137.txt"),
    include_bytes!("../../../../fuzz/corpus/message_verify/signed-bip322-p2wpkh.txt"),
    include_bytes!("../../../../fuzz/corpus/message_verify/signed-bip322-p2tr.txt"),
];

/// The file's three parts, its address read, and what the check says of them; `None` where the
/// text is no signed message or its address is none of Mainnet's.
fn checked(text: &str) -> Option<(SignedText, Address, Result<Checked, message::Error>)> {
    let signed = message::parse_signed(text)?;
    let address = faraday_bip::address::parse(&signed.address, Network::Mainnet).ok()?;
    let answer = message::verify(&address, &signed.message, &signed.signature);
    Some((signed, address, answer))
}

/// The first receive address of each script type of the `abandon … about` key, none of which
/// signed a seed.
fn strangers() -> &'static [Address] {
    static ADDRESSES: OnceLock<Vec<Address>> = OnceLock::new();
    ADDRESSES.get_or_init(|| {
        let c = Compute::unchecked();
        let words = "abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                     abandon abandon about";
        let m = Mnemonic::parse(&c, Language::English, words).expect("test vector mnemonic");
        let seed = m.to_seed(&c, b"").expect("ascii passphrase");
        let master = MasterKey::from_seed(&c, &seed, Network::Mainnet);
        ScriptType::ALL
            .iter()
            .map(|&script| {
                let account = master.account_xpub(&c, script, 0).expect("account");
                account.address(false, 0).expect("address")
            })
            .collect()
    })
}

/// Invariant: No damaged signed message makes its readers panic or hang, and one that still verifies is for the same address, message and signature as the undamaged one.
/// Regression: A check of the signature's encoding, its header or its sighash type is dropped, so altered bytes verify, or the address compared is no longer the one the file names.
/// Owner: domain
#[test]
fn hostile_message_verify() {
    for seed in SIGNED {
        let text = core::str::from_utf8(seed).expect("a text seed");
        let (was, address, answer) = checked(text).expect("the seed is a signed message");
        let answer = answer.expect("the seed verifies");
        let signature = faraday_psbt::base64::decode(
            was.signature.strip_prefix("smp").unwrap_or(&was.signature),
        )
        .expect("the seed's signature is base64");

        // The file, damaged as text. Two copies in one file are one message, and not the signed one.
        let twice = [seed, b"\n", seed].concat();
        let (kept, spk) = (was.clone(), address.script_pubkey());
        sweep("message_verify", &[seed, &twice], move |b| {
            let Ok(text) = core::str::from_utf8(b) else {
                return;
            };
            if let Some((now, at, Ok(says))) = checked(text) {
                assert_eq!(at.script_pubkey(), spk, "another address");
                assert_eq!(now.message, kept.message, "another message");
                assert_eq!(says, answer);
            }
            // The first line and the rest the wrong way round, as nobody's signature.
            let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
            for stranger in strangers() {
                assert!(message::verify(stranger, rest, first).is_err());
                assert!(message::verify(stranger, first, rest).is_err());
            }
        });

        // The signature's own bytes, damaged behind sound base64.
        let whole = signature.to_vec();
        sweep("message_verify", &[&signature], move |b| {
            let plain = faraday_psbt::base64::encode(b);
            for text in [format!("smp{plain}"), plain] {
                if message::verify(&address, &was.message, &text).is_ok() {
                    // BIP-137's header also says the address form, which each wallet writes its
                    // own way (the published vectors have both): the signature is the rest.
                    let from = usize::from(whole.len() == 65);
                    assert_eq!(b.get(from..), whole.get(from..), "another signature");
                }
                for stranger in strangers() {
                    assert!(message::verify(stranger, &was.message, &text).is_err());
                }
            }
        });
    }
}

/// The transaction a PSBT is over: what was read, without the signature data its inputs were
/// finalized with.
fn unsigned(tx: &Transaction) -> Transaction {
    let mut tx = tx.clone();
    for input in &mut tx.input {
        input.script_sig = ScriptBuf::new();
        input.witness = Witness::new();
    }
    tx
}

/// Invariant: No damaged raw transaction makes its readers panic or hang, and one that reads is every byte that was given, the same read from bytes and from hex.
/// Regression: The bytes after a transaction, or a flag Core refuses, are dropped, so what is shown is not what the bytes say.
/// Owner: domain
#[test]
fn hostile_transaction() {
    let hex_seed: &[u8] =
        include_bytes!("../../../../fuzz/corpus/transaction/quicklook-sample.txn.txt");
    let legacy = crate::common::unhex(core::str::from_utf8(hex_seed).expect("hex").trim());
    let segwit: &[u8] =
        include_bytes!("../../../../fuzz/corpus/transaction/bip174-extracted.txn.bin");
    for seed in [&legacy[..], segwit] {
        assert!(decode(seed).is_some(), "a seed that reads");
    }
    let twice = [&legacy[..], &legacy[..]].concat();
    sweep("transaction", &[&legacy, segwit, &twice], |b| {
        let tx = decode(b);
        if let Some(tx) = &tx {
            assert_eq!(consensus::serialize(tx), b, "another transaction");
        }
        assert_eq!(read_raw(b), tx, "the bytes");
        let digits = hex(b);
        assert_eq!(read_raw(digits.as_bytes()), tx, "their hex");
        assert_eq!(
            read_raw(digits.to_uppercase().as_bytes()),
            tx,
            "in capitals"
        );
        assert_eq!(Spending::read(b).map(|s| s.tx().clone()), tx);
    });
    sweep("transaction", &[hex_seed], |b| {
        if let Some(tx) = read_raw(b) {
            let text = core::str::from_utf8(b).expect("hex is text");
            assert_eq!(hex(&consensus::serialize(&tx)), text.trim().to_lowercase());
        }
    });
}

/// Invariant: No damaged PSBT read for the outputs it spends makes the reader panic or hang, its transaction is the one its bytes hold, and an input whose previous transaction the file carries never spends another output than the undamaged file says.
/// Regression: A previous transaction is taken without comparing its id with the input's, so an altered one names another output.
/// Owner: domain
#[test]
fn hostile_transaction_in_a_psbt() {
    let of_wallet = faraday_psbt::base64::decode(
        include_str!("../../../../fuzz/corpus/transaction/wallet-2of3.psbt.txt").trim(),
    )
    .expect("the seed is base64");
    let bip174: &[u8] = include_bytes!("../../../../fuzz/corpus/transaction/bip174-20.psbt.bin");
    for seed in [bip174, &of_wallet] {
        let was = Spending::read(seed).expect("the seed reads");
        let spends = |s: &Spending| -> Vec<OutPoint> {
            s.tx().input.iter().map(|i| i.previous_output).collect()
        };
        let from = spends(&was);
        let scripts = |s: &Spending| -> Option<Vec<ScriptBuf>> {
            Some(s.prevouts()?.into_iter().cloned().collect())
        };
        let known = scripts(&was).expect("the seed states each output it spends");
        sweep("transaction", &[seed], move |b| {
            let now = Spending::read(b);
            let text = faraday_psbt::base64::encode(b);
            assert_eq!(Spending::read(text.as_bytes()), now, "the file in base64");
            let Some(now) = now else { return };
            let tx = consensus::serialize(&unsigned(now.tx()));
            assert!(b.windows(tx.len()).any(|w| w == tx), "another transaction");
            if spends(&now) == from
                && let Some(scripts) = scripts(&now)
            {
                assert_eq!(scripts, known, "another output");
            }
        });
    }
}
