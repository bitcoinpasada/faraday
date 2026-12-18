//! The mutation sweeps of the crate's parsers, one for each fuzz target (07 §7.4), seeded from
//! the fuzz corpus. Each reads a case as its fuzz target does, its round trips included; the
//! SLIP-39 sweep recovers what read but does not split it again.

use faraday_bip::aezeed::{self, NUM_WORDS};
use faraday_bip::bsms::{DescriptorRecord, SignerRecord};
use faraday_bip::codex32::Codex32;
use faraday_bip::json::{self, Value};
use faraday_bip::keys::{MasterKey, Network};
use faraday_bip::miniscript::descriptor::DescriptorPublicKey;
use faraday_bip::musig::{
    AggNonce, PartialSig, PubNonce, SecNonce, parse_musig_expr, parse_tr_musig,
};
use faraday_bip::policy::{WalletPolicy, parse_script_descriptor};
use faraday_bip::silent_wallet::{self, SilentWallet};
use faraday_bip::slip39::{self, Share};
use faraday_bip::{address, coldcard, multisig_config, silent, slip132, wif, xkey};
use faraday_crypto::work::Compute;
use faraday_test_support::sweep;

/// The case as text, or nothing: every text parser here takes UTF-8 only, as its fuzz target does.
fn text(bytes: &[u8]) -> Option<&str> {
    core::str::from_utf8(bytes).ok()
}

/// Invariant: No damaged address makes the address reader panic or hang, on any network.
/// Regression: A bech32 data part's length is trusted when the witness program is cut from it.
/// Owner: domain
#[test]
fn hostile_address() {
    sweep(
        "address",
        &[include_bytes!(
            "../../../../fuzz/corpus/address/mainnet.txt"
        )],
        |b| {
            let Some(t) = text(b) else { return };
            let _ = address::parses(t);
            for network in Network::ALL {
                let _ = address::parse(t, network);
            }
        },
    );
}

/// Invariant: No damaged aezeed mnemonic or passphrase makes its decoder panic or hang.
/// Regression: The cipher seed's version or birthday is read before its checksum is checked.
/// Owner: domain
#[test]
fn hostile_aezeed() {
    sweep(
        "aezeed",
        &[include_bytes!("../../../../fuzz/corpus/aezeed/words.bin")],
        |b| {
            let Some((&plen, rest)) = b.split_first() else {
                return;
            };
            let plen = usize::from(plen).min(rest.len());
            let (pass, rest) = rest.split_at(plen);
            let mut words = [0u16; NUM_WORDS];
            for (w, pair) in words.iter_mut().zip(rest.chunks(2)) {
                let v = u16::from(pair[0]) | pair.get(1).map_or(0, |&h| u16::from(h) << 8);
                *w = v % 2048;
            }
            let _ = aezeed::decode_at_cost(&Compute::unchecked(), &words, pass, 16);
        },
    );
}

/// Invariant: No damaged BSMS signer or descriptor record makes its reader panic or hang.
/// Regression: A record's line count is trusted and a missing line is indexed.
/// Owner: domain
#[test]
fn hostile_bsms() {
    sweep(
        "bsms",
        &[
            include_bytes!("../../../../fuzz/corpus/bsms/signer.txt"),
            include_bytes!("../../../../fuzz/corpus/bsms/descriptor.txt"),
        ],
        |b| {
            let Some(t) = text(b) else { return };
            let _ = SignerRecord::parse(t);
            let _ = DescriptorRecord::parse(&Compute::unchecked(), t);
        },
    );
}

/// Writes a read value back as JSON text, as the fuzz target does.
fn write(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.as_ref().to_string(),
        Value::String(s) => json::quote(s),
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(write).collect();
            format!("[{}]", items.join(","))
        }
        Value::Object(members) => {
            let members: Vec<String> = members
                .iter()
                .map(|(k, v)| format!("{}:{}", json::quote(k), write(v)))
                .collect();
            format!("{{{}}}", members.join(","))
        }
    }
}

/// Invariant: No damaged JSON makes the reader or the Coldcard export reader panic or hang, and what reads reads the same once written back.
/// Regression: An escape at the end of a string reads past the text, or a number is written back in another form.
/// Owner: domain
#[test]
fn hostile_json() {
    sweep(
        "json",
        &[
            include_bytes!("../../../../fuzz/corpus/json/nested.json"),
            include_bytes!("../../../../fuzz/corpus/json/coldcard.json"),
        ],
        |b| {
            let Some(t) = text(b) else { return };
            if let Ok(v) = json::parse(t) {
                assert_eq!(json::parse(&write(&v)), Ok(v));
            }
            if coldcard::looks_like_export(t) {
                let _ = coldcard::parse(&Compute::unchecked(), t);
            }
        },
    );
}

/// Invariant: No damaged extended private key makes the master key reader panic or hang.
/// Regression: The base58 payload's length is trusted before the key's bytes are sliced.
/// Owner: domain
#[test]
fn hostile_master_key() {
    sweep(
        "master_key",
        &[include_bytes!(
            "../../../../fuzz/corpus/master_key/xpub-not-xprv.txt"
        )],
        |b| {
            let Some(t) = text(b) else { return };
            let _ = MasterKey::decode(&Compute::unchecked(), t);
        },
    );
}

/// Invariant: No damaged multisig configuration file makes its reader panic or hang.
/// Regression: A `Policy: M of N` line's numbers are used to index the keys before they are checked.
/// Owner: domain
#[test]
fn hostile_multisig_config() {
    sweep(
        "multisig_config",
        &[include_bytes!(
            "../../../../fuzz/corpus/multisig_config/coldcard.txt"
        )],
        |b| {
            let Some(t) = text(b) else { return };
            let c = Compute::unchecked();
            let _ = multisig_config::parse(&c, t);
            let _ = multisig_config::parse_named(&c, t);
        },
    );
}

/// Invariant: No damaged MuSig2 nonce, partial signature or musig() expression makes its reader panic or hang, and each value that reads is written back as the same bytes.
/// Regression: A nonce's point is read without checking it is on the curve, or a nested musig() is parsed by its brackets' count.
/// Owner: domain
#[test]
fn hostile_musig() {
    sweep(
        "musig",
        &[
            include_bytes!("../../../../fuzz/corpus/musig/nonce-zero.bin"),
            include_bytes!("../../../../fuzz/corpus/musig/tr-musig.txt"),
        ],
        |b| {
            if let Ok(v) = PubNonce::from_bytes(b) {
                assert_eq!(v.serialize(), b);
            }
            if let Ok(v) = AggNonce::from_bytes(b) {
                assert_eq!(v.serialize(), b);
            }
            if let Ok(v) = PartialSig::from_bytes(b) {
                assert_eq!(v.serialize(), b);
            }
            if let Ok(v) = SecNonce::from_bytes(b) {
                assert_eq!(v.serialize(), b);
            }
            if let Some(t) = text(b) {
                let _ = parse_musig_expr(t);
                let _ = parse_tr_musig(t);
            }
        },
    );
}

/// Invariant: No damaged wallet policy or output descriptor makes their readers panic or hang.
/// Regression: A key placeholder's index is used before it is checked against the key list.
/// Owner: domain
#[test]
fn hostile_policy() {
    sweep(
        "policy",
        &[
            include_bytes!("../../../../fuzz/corpus/policy/descriptor.txt"),
            include_bytes!("../../../../fuzz/corpus/policy/wallet-2of3.policy"),
        ],
        |b| {
            let Some(t) = text(b) else { return };
            let c = Compute::unchecked();
            let _ = WalletPolicy::parse_any(&c, t);
            let _ = parse_script_descriptor::<DescriptorPublicKey>(&c, t);
        },
    );
}

/// Invariant: No damaged silent payment address, scan key or wallet record makes its reader panic or hang, and a wallet that reads reads the same once written back.
/// Regression: The bech32m data's length is trusted when the two keys are cut from it.
/// Owner: domain
#[test]
fn hostile_silent() {
    sweep(
        "silent",
        &[
            include_bytes!("../../../../fuzz/corpus/silent/address.txt"),
            include_bytes!("../../../../fuzz/corpus/silent/record.txt"),
            include_bytes!("../../../../fuzz/corpus/silent/keystone-sp.txt"),
        ],
        |b| {
            let Some(t) = text(b) else { return };
            let c = Compute::unchecked();
            let _ = silent::decode_address(t);
            let _ = silent::decode_scan_key(&c, t);
            if let Ok(w) = silent_wallet::parse_descriptor(&c, t) {
                assert_eq!(SilentWallet::parse(&w.to_text()), Some(w));
            }
            if let Some(w) = SilentWallet::parse(t) {
                assert_eq!(SilentWallet::parse(&w.to_text()), Some(w));
            }
        },
    );
}

/// Invariant: No damaged extended key, SLIP-132 key or WIF key makes its reader panic or hang.
/// Regression: The version bytes are matched before the payload's length is checked.
/// Owner: domain
#[test]
fn hostile_xkey() {
    sweep(
        "xkey",
        &[
            include_bytes!("../../../../fuzz/corpus/xkey/zpub.txt"),
            include_bytes!("../../../../fuzz/corpus/xkey/wif.txt"),
        ],
        |b| {
            let Some(t) = text(b) else { return };
            let _ = xkey::decode_xpriv(t);
            let _ = xkey::decode_xpub(t);
            let _ = slip132::decode_xpub(t);
            let _ = wif::SingleKey::decode(&Compute::unchecked(), t);
        },
    );
}

/// Invariant: No damaged SLIP-39 or codex32 share makes the share readers or the recovery of what read panic or hang.
/// Regression: Shares of different lengths or thresholds are combined before they are checked to be one set.
/// Owner: domain
#[test]
fn hostile_seed_parts() {
    sweep(
        "seed_parts",
        &[
            include_bytes!("../../../../fuzz/corpus/seed_parts/codex32-set-1.txt"),
            include_bytes!("../../../../fuzz/corpus/seed_parts/slip39-case-1.txt"),
        ],
        |b| {
            let Some(t) = text(b) else { return };
            let mut slip = Vec::new();
            let mut codex = Vec::new();
            for line in t.lines().take(64) {
                if let Ok(s) = Share::parse(line) {
                    slip.push(s);
                }
                if let Ok(s) = Codex32::parse(line) {
                    codex.push(s);
                }
            }
            if !slip.is_empty() {
                let _ = slip39::check_gathered(&slip);
                let _ = slip39::recover_ems(&slip);
                if slip.iter().all(|s| s.iteration_exponent() == 0) {
                    let _ = slip39::recover(&Compute::unchecked(), &slip, b"");
                }
            }
            if !codex.is_empty() {
                let _ = Codex32::recover(&codex);
            }
            let _ = Share::parse(t);
        },
    );
}
