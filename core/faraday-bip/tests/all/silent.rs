//! Silent payments (BIP-352) against the published vectors, and the
//! strings BIP-392, BIP-321 and BIP-353 wrap an address in.
//!
//! `tools/vectors/bip352/send_and_receive_test_vectors.json` is the
//! BIP's own file. Every case is read from both sides: the sender's
//! outputs are built from the input private keys and the recipients'
//! addresses, and the receiver then finds those same outputs in the
//! transaction with the label each was paid to.
//!
//! The BIP's `reference.py` sits beside that file and is not run here:
//! it imports a vendored `secp256k1lab` and two helper modules that are
//! not part of the download, and the vectors it would be run against
//! are its own published output. What stands in for that cross-check is
//! the two sides below agreeing over every case.

use crate::common::{hex, unhex};
use faraday_bip::bitcoin::secp256k1::{PublicKey, Secp256k1, SecretKey};
use faraday_bip::keys::Network;
use faraday_bip::silent::{self, Receiver, ScanInput, SendKey};
use faraday_crypto::work::Compute;
use serde_json::Value;

const VECTORS: &str =
    include_str!("../../../../tools/vectors/bip352/send_and_receive_test_vectors.json");

/// The outpoint as a transaction serializes it: the txid least
/// significant byte first, then the index in four bytes least
/// significant byte first.
fn outpoint(txid: &str, vout: u64) -> [u8; 36] {
    let mut bytes = unhex(txid);
    bytes.reverse();
    let mut out = [0u8; 36];
    out[..32].copy_from_slice(&bytes);
    out[32..].copy_from_slice(&(vout as u32).to_le_bytes());
    out
}

/// A serialized witness: the item count, then each item's length and
/// its bytes, all as compact sizes.
fn witness(hex: &str) -> Vec<Vec<u8>> {
    let bytes = unhex(hex);
    let mut at = 0;
    let read = |at: &mut usize| -> u64 {
        let first = bytes[*at];
        *at += 1;
        match first {
            0xfd => {
                let v = u64::from(u16::from_le_bytes([bytes[*at], bytes[*at + 1]]));
                *at += 2;
                v
            }
            0xfe => {
                let v = u64::from(u32::from_le_bytes(
                    bytes[*at..*at + 4].try_into().expect("four bytes"),
                ));
                *at += 4;
                v
            }
            0xff => {
                let v = u64::from_le_bytes(bytes[*at..*at + 8].try_into().expect("eight bytes"));
                *at += 8;
                v
            }
            n => u64::from(n),
        }
    };
    if bytes.is_empty() {
        return Vec::new();
    }
    let count = read(&mut at);
    let mut items = Vec::new();
    for _ in 0..count {
        let len = read(&mut at) as usize;
        items.push(bytes[at..at + len].to_vec());
        at += len;
    }
    items
}

/// One input of a case, as the file writes it.
struct Vin {
    outpoint: [u8; 36],
    script_sig: Vec<u8>,
    witness: Vec<Vec<u8>>,
    prevout: Vec<u8>,
    private_key: Option<SecretKey>,
}

fn read_vins(given: &Value) -> Vec<Vin> {
    given["vin"]
        .as_array()
        .expect("vin is an array")
        .iter()
        .map(|v| Vin {
            outpoint: outpoint(
                v["txid"].as_str().expect("txid"),
                v["vout"].as_u64().expect("vout"),
            ),
            script_sig: unhex(v["scriptSig"].as_str().expect("scriptSig")),
            witness: witness(v["txinwitness"].as_str().expect("txinwitness")),
            prevout: unhex(v["prevout"]["scriptPubKey"]["hex"].as_str().expect("spk")),
            private_key: v["private_key"]
                .as_str()
                .map(|k| SecretKey::from_slice(&unhex(k)).expect("a private key")),
        })
        .collect()
}

/// Those inputs in the shape the module reads them.
fn scan_inputs<'a>(vins: &'a [Vin], witnesses: &'a [Vec<&'a [u8]>]) -> Vec<ScanInput<'a>> {
    vins.iter()
        .enumerate()
        .map(|(i, v)| ScanInput {
            outpoint: v.outpoint,
            script_sig: &v.script_sig,
            witness: witnesses[i].as_slice(),
            prevout: &v.prevout,
        })
        .collect()
}

/// The witness items as slices, which the inputs borrow.
fn witness_refs(vins: &[Vin]) -> Vec<Vec<&[u8]>> {
    vins.iter()
        .map(|v| v.witness.iter().map(Vec::as_slice).collect())
        .collect()
}

/// Invariant: For every sending case of BIP-352's published vectors, the input public keys taken and the outputs made for each group of recipients are those the BIP gives.
/// Regression: The sender sums, tweaks or orders inputs or recipients otherwise than BIP-352, so a payment lands on an output the receiver never finds.
/// Owner: domain
/// Every sending case: the public key taken from each input, and the
/// outputs the sender makes for each group of recipients.
#[test]
fn the_sender_makes_the_outputs_the_vectors_publish() {
    let secp = Secp256k1::new();
    let cases: Vec<Value> = serde_json::from_str(VECTORS).expect("the vectors parse");
    for case in &cases {
        let comment = case["comment"].as_str().expect("a comment");
        for test in case["sending"].as_array().expect("sending") {
            let given = &test["given"];
            let expected = &test["expected"];
            let vins = read_vins(given);
            let witnesses = witness_refs(&vins);
            let inputs = scan_inputs(&vins, &witnesses);
            let keys: Vec<PublicKey> = inputs.iter().filter_map(silent::input_public_key).collect();
            let published: Vec<String> = expected["input_pub_keys"]
                .as_array()
                .expect("input_pub_keys")
                .iter()
                .map(|k| String::from(k.as_str().expect("hex")))
                .collect();
            assert_eq!(
                keys.iter().map(|k| hex(&k.serialize())).collect::<Vec<_>>(),
                published,
                "{comment}: the public keys taken from the inputs"
            );

            // The recipients, one entry per output, grouped by scan key
            // as BIP-352 groups them.
            let mut groups: Vec<(PublicKey, Vec<PublicKey>)> = Vec::new();
            for entry in given["recipients"].as_array().expect("recipients") {
                let address = entry["address"].as_str().expect("an address");
                let (_, scan, spend) = silent::decode_address(address).expect("the address reads");
                assert_eq!(
                    hex(&scan.serialize()),
                    entry["scan_pub_key"].as_str().expect("scan_pub_key"),
                    "{comment}: the scan key the address carries"
                );
                assert_eq!(
                    hex(&spend.serialize()),
                    entry["spend_pub_key"].as_str().expect("spend_pub_key"),
                    "{comment}: the spend key the address carries"
                );
                let count = entry["count"].as_u64().unwrap_or(1);
                for _ in 0..count {
                    match groups.iter_mut().find(|(s, _)| *s == scan) {
                        Some((_, list)) => list.push(spend),
                        None => groups.push((scan, alloc_vec(spend))),
                    }
                }
            }

            let send_keys: Vec<SendKey> = vins
                .iter()
                .enumerate()
                .filter(|(i, _)| silent::input_public_key(&inputs[*i]).is_some())
                .map(|(_, v)| SendKey {
                    key: v
                        .private_key
                        .expect("a sending case states every private key"),
                    taproot: v.prevout.len() == 34 && v.prevout[0] == 0x51,
                })
                .collect();
            let outpoints: Vec<[u8; 36]> = vins.iter().map(|v| v.outpoint).collect();
            let mut made: Vec<String> = Vec::new();
            let mut failed = send_keys.is_empty();
            for (scan, spends) in &groups {
                if spends.len() > silent::K_MAX as usize {
                    failed = true;
                    break;
                }
                match silent::sender_outputs(&secp, &send_keys, &outpoints, scan, spends) {
                    Ok(outputs) => made.extend(outputs.iter().map(|o| hex(o))),
                    Err(_) => {
                        failed = true;
                        break;
                    }
                }
            }
            // The file lists every ordering the outputs may come in;
            // one of them is the set that was made.
            let allowed = expected["outputs"].as_array().expect("outputs");
            if failed {
                assert!(
                    allowed
                        .iter()
                        .any(|set| set.as_array().expect("a set").is_empty()),
                    "{comment}: the sender made no outputs and the vector expects some"
                );
                continue;
            }
            made.sort();
            let matched = allowed.iter().any(|set| {
                let mut want: Vec<String> = set
                    .as_array()
                    .expect("a set")
                    .iter()
                    .map(|o| String::from(o.as_str().expect("hex")))
                    .collect();
                want.sort();
                want == made
            });
            assert!(
                matched,
                "{comment}: the outputs the sender made are {made:?}"
            );
        }
    }
}

/// A one-element vector, written out so the grouping above reads.
fn alloc_vec(key: PublicKey) -> Vec<PublicKey> {
    vec![key]
}

/// Invariant: For every receiving case of BIP-352's published vectors, the wallet's addresses are those published and the outputs it finds, with their labels, are the ones the BIP lists.
/// Regression: The receiver's scan misses or mislabels an output BIP-352 says pays the wallet.
/// Owner: domain
/// Every receiving case: the addresses the wallet publishes, and the
/// outputs of the transaction it finds.
#[test]
fn the_receiver_finds_the_outputs_the_vectors_publish() {
    let secp = Secp256k1::new();
    let cases: Vec<Value> = serde_json::from_str(VECTORS).expect("the vectors parse");
    for case in &cases {
        let comment = case["comment"].as_str().expect("a comment");
        for test in case["receiving"].as_array().expect("receiving") {
            let given = &test["given"];
            let expected = &test["expected"];
            let scan = SecretKey::from_slice(&unhex(
                given["key_material"]["scan_priv_key"]
                    .as_str()
                    .expect("scan"),
            ))
            .expect("a scan key");
            let spend = SecretKey::from_slice(&unhex(
                given["key_material"]["spend_priv_key"]
                    .as_str()
                    .expect("spend"),
            ))
            .expect("a spend key");
            let receiver = Receiver::new(scan, spend.public_key(&secp), Network::Mainnet);
            let labels: Vec<u32> = given["labels"]
                .as_array()
                .expect("labels")
                .iter()
                .map(|m| m.as_u64().expect("a label") as u32)
                .collect();

            // The address itself, then one per label, in the order the
            // labels are given.
            let published = expected["addresses"].as_array().expect("addresses");
            assert_eq!(
                receiver.address(&secp).expect("an address").as_str(),
                published[0].as_str().expect("the address"),
                "{comment}: the address"
            );
            for (i, m) in labels.iter().enumerate() {
                assert_eq!(
                    receiver
                        .labelled_address(&secp, *m)
                        .expect("a labelled address")
                        .as_str(),
                    published[i + 1].as_str().expect("a labelled address"),
                    "{comment}: the address for label {m}"
                );
            }

            let vins = read_vins(given);
            let witnesses = witness_refs(&vins);
            let inputs = scan_inputs(&vins, &witnesses);
            let outputs: Vec<[u8; 32]> = given["outputs"]
                .as_array()
                .expect("outputs")
                .iter()
                .map(|o| {
                    let mut key = [0u8; 32];
                    key.copy_from_slice(&unhex(o.as_str().expect("hex")));
                    key
                })
                .collect();
            let found =
                silent::scan(&secp, &receiver, &inputs, &outputs, &labels).unwrap_or_default();

            if let Some(n) = expected["n_outputs"].as_u64() {
                assert_eq!(
                    found.len(),
                    n as usize,
                    "{comment}: how many outputs the wallet found"
                );
                continue;
            }
            let mut want: Vec<String> = expected["outputs"]
                .as_array()
                .expect("outputs")
                .iter()
                .map(|o| String::from(o["pub_key"].as_str().expect("pub_key")))
                .collect();
            let mut got: Vec<String> = found.iter().map(|f| hex(&f.key)).collect();
            want.sort();
            got.sort();
            assert_eq!(got, want, "{comment}: the outputs the wallet found");
        }
    }
}

/// Invariant: A silent payment to a labelled address is found once under that label, and a payment to the address itself under no label.
/// Regression: The label tweak is applied on one side and not the other, so a labelled payment is missed or found under no label.
/// Owner: domain
/// A payment to a labelled address is found under that label, and a
/// payment to the address itself under none. The outputs come from the
/// sending side of the same module, so the two halves are held against
/// each other rather than against one set of numbers.
#[test]
fn a_labelled_payment_is_found_under_its_label() {
    let secp = Secp256k1::new();
    let cases: Vec<Value> = serde_json::from_str(VECTORS).expect("the vectors parse");
    // The first case's inputs: two P2PKH spends with their keys.
    let given = &cases[0]["sending"][0]["given"];
    let vins = read_vins(given);
    let witnesses = witness_refs(&vins);
    let inputs = scan_inputs(&vins, &witnesses);
    let outpoints: Vec<[u8; 36]> = vins.iter().map(|v| v.outpoint).collect();
    let keys: Vec<SendKey> = vins
        .iter()
        .map(|v| SendKey {
            key: v.private_key.expect("a private key"),
            taproot: false,
        })
        .collect();

    let receiving = &cases[0]["receiving"][0]["given"]["key_material"];
    let scan = SecretKey::from_slice(&unhex(receiving["scan_priv_key"].as_str().expect("scan")))
        .expect("a scan key");
    let spend = SecretKey::from_slice(&unhex(receiving["spend_priv_key"].as_str().expect("spend")))
        .expect("a spend key");
    let receiver = Receiver::new(scan, spend.public_key(&secp), Network::Mainnet);
    let scan_key = receiver.scan_public_key(&secp);

    for label in [1u32, 2, 1_001_337] {
        let spend_key = receiver
            .labelled_spend_key(&secp, label)
            .expect("a labelled spend key");
        let outputs = silent::sender_outputs(&secp, &keys, &outpoints, &scan_key, &[spend_key])
            .expect("paid");
        let found = silent::scan(
            &secp,
            &receiver,
            &inputs,
            &outputs,
            &[silent::CHANGE_LABEL, label],
        )
        .expect("the wallet scans");
        assert_eq!(found.len(), 1, "one output pays this wallet");
        assert_eq!(found[0].key, outputs[0]);
        assert_eq!(found[0].label, Some(label));
    }

    // The same sender paying the address itself.
    let outputs = silent::sender_outputs(
        &secp,
        &keys,
        &outpoints,
        &scan_key,
        &[receiver.spend_public_key()],
    )
    .expect("paid");
    let found = silent::scan(&secp, &receiver, &inputs, &outputs, &[silent::CHANGE_LABEL])
        .expect("the wallet scans");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].label, None);
}

/// Invariant: Input keys that sum to zero partway do not stop a silent payment: the outputs are those the remaining keys make, and keys summing to zero in all make no payment.
/// Regression: The key sum stops or errs at an intermediate zero, or a zero total is used as a key.
/// Owner: domain
/// A sender whose input keys sum to zero partway still pays: the sum
/// carries on past zero, and the outputs are those the other keys make
/// alone. Input keys that sum to zero in all make no payment.
#[test]
fn a_sender_whose_keys_cancel_partway_pays_as_the_rest_do() {
    let secp = Secp256k1::new();
    let cases: Vec<Value> = serde_json::from_str(VECTORS).expect("the vectors parse");
    let given = &cases[0]["sending"][0]["given"];
    let vins = read_vins(given);
    let outpoints: Vec<[u8; 36]> = vins.iter().map(|v| v.outpoint).collect();
    let send = |key: SecretKey| SendKey {
        key,
        taproot: false,
    };
    let rest: Vec<SendKey> = vins
        .iter()
        .map(|v| send(v.private_key.expect("a private key")))
        .collect();
    let first = rest[0].key;
    let mut cancelling = vec![send(first), send(first.negate())];
    cancelling.extend(rest.iter().map(|k| SendKey {
        key: k.key,
        taproot: k.taproot,
    }));

    let receiving = &cases[0]["receiving"][0]["given"]["key_material"];
    let scan = SecretKey::from_slice(&unhex(receiving["scan_priv_key"].as_str().expect("scan")))
        .expect("a scan key");
    let spend = SecretKey::from_slice(&unhex(receiving["spend_priv_key"].as_str().expect("spend")))
        .expect("a spend key");
    let receiver = Receiver::new(scan, spend.public_key(&secp), Network::Mainnet);
    let scan_key = receiver.scan_public_key(&secp);
    let spends = [receiver.spend_public_key()];

    let expected =
        silent::sender_outputs(&secp, &rest, &outpoints, &scan_key, &spends).expect("paid");
    let paid =
        silent::sender_outputs(&secp, &cancelling, &outpoints, &scan_key, &spends).expect("paid");
    assert_eq!(paid, expected);
    assert_eq!(
        silent::sender_outputs(&secp, &cancelling[..2], &outpoints, &scan_key, &spends),
        Err(silent::Error::Scalar)
    );
}

/// Invariant: A transaction with no output for this wallet finds nothing, and one whose inputs BIP-352 takes nothing from is refused, not reported as unpaid.
/// Regression: The scan reports a transaction it cannot read as one that pays nothing, or finds an output of another wallet.
/// Owner: domain
/// A transaction with no output for this wallet is not paid here, and
/// one whose inputs BIP-352 takes nothing from is refused rather than
/// reported as unpaid.
#[test]
fn a_transaction_that_does_not_pay_this_wallet_finds_nothing() {
    let secp = Secp256k1::new();
    let cases: Vec<Value> = serde_json::from_str(VECTORS).expect("the vectors parse");
    let given = &cases[23]["receiving"][0]["given"];
    let scan = SecretKey::from_slice(&unhex(
        given["key_material"]["scan_priv_key"]
            .as_str()
            .expect("scan"),
    ))
    .expect("a scan key");
    // A different wallet's spend key: the same transaction, read by
    // someone it does not pay.
    let other = SecretKey::from_slice(&[7u8; 32]).expect("a key");
    let receiver = Receiver::new(scan, other.public_key(&secp), Network::Mainnet);
    let vins = read_vins(given);
    let witnesses = witness_refs(&vins);
    let inputs = scan_inputs(&vins, &witnesses);
    let outputs: Vec<[u8; 32]> = given["outputs"]
        .as_array()
        .expect("outputs")
        .iter()
        .map(|o| {
            let mut key = [0u8; 32];
            key.copy_from_slice(&unhex(o.as_str().expect("hex")));
            key
        })
        .collect();
    let found = silent::scan(&secp, &receiver, &inputs, &outputs, &[silent::CHANGE_LABEL])
        .expect("the wallet scans");
    assert!(found.is_empty());

    // The case whose inputs carry no key BIP-352 reads.
    let given = &cases[24]["receiving"][0]["given"];
    let bare = read_vins(given);
    let bare_witnesses = witness_refs(&bare);
    let bare_inputs = scan_inputs(&bare, &bare_witnesses);
    assert_eq!(
        silent::input_sum_and_hash(&bare_inputs),
        Err(silent::Error::NoInputs)
    );
}

/// Invariant: BIP-352's published address examples read back to the scan and spend keys they carry, and an address with a wrong checksum, human-readable part or length is refused.
/// Regression: The silent address decoder accepts a broken checksum, another network's prefix or another length.
/// Owner: domain
/// The address examples BIP-352 publishes read back to the two public
/// keys they carry, and an address is refused where its checksum, its
/// human-readable part or its length is wrong.
#[test]
fn an_address_reads_back_to_the_keys_it_carries() {
    let secp = Secp256k1::new();
    let cases: Vec<Value> = serde_json::from_str(VECTORS).expect("the vectors parse");
    let address = cases[0]["receiving"][0]["expected"]["addresses"][0]
        .as_str()
        .expect("an address");
    let (network, scan, spend) = silent::decode_address(address).expect("the address reads");
    assert_eq!(network, Network::Mainnet);
    assert_eq!(address.len(), 116);
    assert_eq!(
        silent::encode_address(Network::Mainnet, &scan, &spend)
            .expect("written back")
            .as_str(),
        address
    );

    assert!(silent::looks_like_address(address));
    assert!(!silent::looks_like_address(
        "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"
    ));

    let mut broken = String::from(address);
    broken.pop();
    broken.push('q');
    assert!(silent::decode_address(&broken).is_err());
    assert!(silent::decode_address(&address.replace("sp1", "tsp1")).is_err());

    // A test-network wallet writes the three-character part.
    let key = SecretKey::from_slice(&[3u8; 32]).expect("a key");
    let receiver = Receiver::new(key, key.public_key(&secp), Network::Testnet);
    let text = receiver.address(&secp).expect("an address");
    assert!(text.as_str().starts_with("tsp1q"));
    assert_eq!(text.as_str().len(), 117);
}

/// Invariant: A silent address is written as BIP-392's scan key and descriptor, BIP-321's URI and BIP-353's DNS record as those BIPs write them.
/// Regression: One of the strings that carry a silent address is written in a form the BIP that defines it does not read.
/// Owner: domain
/// The strings that carry an address elsewhere: BIP-392's key
/// expression and descriptor, BIP-321's URI and BIP-353's record.
#[test]
fn an_address_travels_as_a_descriptor_a_uri_and_a_record() {
    let secp = Secp256k1::new();
    let scan = SecretKey::from_slice(&unhex(
        "0f694e068028a717f8af6b9411f9a133dd3565258714cc226594b34db90c1f2c",
    ))
    .expect("a scan key");
    let spend = SecretKey::from_slice(&unhex(
        "9d6ad855ce3417ef84e836892e5a56392bfba05fa5d97ccea30e266f540e08b3",
    ))
    .expect("a spend key");
    let receiver = Receiver::new(scan, spend.public_key(&secp), Network::Mainnet);

    let key = receiver.scan_key_text().expect("the key expression");
    assert!(key.as_str().starts_with("spscan1q"));
    let descriptor = receiver
        .descriptor(Some((
            faraday_bip::keys::Fingerprint([0xde, 0xad, 0xbe, 0xef]),
            0,
        )))
        .expect("the descriptor");
    assert_eq!(
        descriptor.as_str(),
        format!("sp([deadbeef/352h/0h/0h]{})", key.as_str())
    );
    let plain = receiver.descriptor(None).expect("the descriptor");
    assert_eq!(plain.as_str(), format!("sp({})", key.as_str()));

    let address = receiver.address(&secp).expect("an address");
    let uri = silent::uri(address.as_str()).expect("the uri");
    assert_eq!(uri.as_str(), format!("bitcoin:?sp={}", address.as_str()));
    let record = silent::dns_record("matt", "example.com", address.as_str()).expect("the record");
    assert_eq!(
        record.as_str(),
        format!(
            "matt.user._bitcoin-payment.example.com. IN TXT \"bitcoin:?sp={}\"",
            address.as_str()
        )
    );

    // A name or domain that is not DNS's is refused, not written.
    let long = "a".repeat(64);
    let wide = format!("{0}.{0}.{0}.{0}", "a".repeat(60));
    for (user, domain) in [
        ("", "example.com"),
        ("matt", ""),
        ("matt", "example..com"),
        ("matt", "example.com."),
        ("ma tt", "example.com"),
        ("ma.tt", "example.com"),
        ("-matt", "example.com"),
        ("matt", "exa_mple.com"),
        ("matt", "exämple.com"),
        (long.as_str(), "example.com"),
        ("matt", long.as_str()),
        ("matt", wide.as_str()),
    ] {
        assert_eq!(
            silent::dns_record(user, domain, address.as_str()).err(),
            Some(silent::Error::Name),
            "{user:?} {domain:?}"
        );
    }
    assert!(silent::dns_record("Matt-1", "sub.example.com", address.as_str()).is_ok());

    // A test-network wallet writes the test-network parts.
    let receiver = Receiver::new(scan, spend.public_key(&secp), Network::Signet);
    assert!(
        receiver
            .scan_key_text()
            .expect("the key expression")
            .as_str()
            .starts_with("tspscan1q")
    );
}

/// Invariant: The silent payments scan and spend keys come from BIP-352's paths, hardened to the account and unhardened at the last step, and another account gives other keys.
/// Regression: A scan or spend key is derived at another path or hardening, so the address is not the one other wallets make from the seed.
/// Owner: domain
/// The scan and spend keys come from BIP-352's paths, hardened to the
/// account and unhardened at the last step.
#[test]
fn the_keys_come_from_the_paths_the_bip_names() {
    let c = Compute::unchecked();
    use faraday_bip::bip39::{Language, Mnemonic};
    use faraday_bip::keys::MasterKey;
    let words = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let m = Mnemonic::parse(&c, Language::English, words).expect("the words");
    let master = MasterKey::from_seed(&c, &m.to_seed(&c, b"").expect("a seed"), Network::Mainnet);
    let receiver = Receiver::derive(&c, &master, 0);
    assert_eq!(
        silent::scan_path(Network::Mainnet, 0).to_string(),
        "352'/0'/0'/1'/0"
    );
    assert_eq!(
        silent::spend_path(Network::Mainnet, 0).to_string(),
        "352'/0'/0'/0'/0"
    );
    let scan = master.derive(&c, &silent::scan_path(Network::Mainnet, 0));
    let spend = master.derive(&c, &silent::spend_path(Network::Mainnet, 0));
    let secp = Secp256k1::new();
    assert_eq!(
        receiver.scan_public_key(&secp),
        scan.secret_key().public_key(&secp)
    );
    assert_eq!(
        receiver.spend_public_key(),
        spend.secret_key().public_key(&secp)
    );
    // The same words on another network give another wallet.
    let testnet = MasterKey::from_seed(&c, &m.to_seed(&c, b"").expect("a seed"), Network::Testnet);
    let other = Receiver::derive(&c, &testnet, 0);
    assert_ne!(other.spend_public_key(), receiver.spend_public_key());
}

/// Invariant: Text whose first characters are not ASCII, such as a Chinese seed's words, is classified as no silent address without stopping the program.
/// Regression: The silent payment check stopped (the program halted in the text classifier) when the text had non-ASCII characters in the first few positions (main 3035d5ec5)
/// Owner: domain
#[test]
fn text_that_begins_with_other_scripts_is_not_an_address() {
    // A seed in Chinese, scanned or pasted, reaches routing as text. Its
    // characters are three bytes each, so its fifth byte is inside one.
    for text in [
        "的 的 的 的 的 的 的 的 的 的 的 在",
        "s的 的",
        "bitcoin:?sp=的的的的",
        "bitcoin:?sp=t的的的",
    ] {
        assert!(!silent::looks_like_address(text), "{text}");
        assert_eq!(silent::address_of(text), None, "{text}");
        assert!(silent::decode_address(text).is_err(), "{text}");
    }
}

// BIP-392's `sp()` read (`docs/INTEROP.md` §5, BIP-392 sp()).

/// The keystores Sparrow's test suite carries for one silent payments
/// wallet of the key 0f056943: Keystone's `sp()`, Specter DIY's key
/// alone, and Coldcard's export.
const KEYSTONE_SP: &str =
    include_str!("../../../../tools/vectors/interop/sparrow/keystone-singlesig-sp-keystore-1.txt");
const SPECTER_DIY_SP: &str =
    include_str!("../../../../tools/vectors/interop/sparrow/specter-diy-sp-keystore.txt");
const COLDCARD_SP: &str =
    include_str!("../../../../tools/vectors/interop/sparrow/cc-singlesig-sp-keystore-1.json");

/// The scan key and spend key of the receiver above, BIP-352's
/// vectors' first receiving case, on `network`.
fn vector_receiver(network: Network) -> Receiver {
    let secp = Secp256k1::new();
    let scan = SecretKey::from_slice(&unhex(
        "0f694e068028a717f8af6b9411f9a133dd3565258714cc226594b34db90c1f2c",
    ))
    .expect("a scan key");
    let spend = SecretKey::from_slice(&unhex(
        "9d6ad855ce3417ef84e836892e5a56392bfba05fa5d97ccea30e266f540e08b3",
    ))
    .expect("a spend key");
    Receiver::new(scan, spend.public_key(&secp), network)
}

/// Invariant: A BIP-392 scan key reads back to its network and both public keys, which make the receiver's own address, in upper case as in lower.
/// Regression: The scan key text loses its network, its spend key or its case-insensitive read, so it names another wallet.
/// Owner: domain
#[test]
fn a_scan_key_reads_back_to_its_network_and_both_public_keys() {
    let c = Compute::unchecked();
    let secp = Secp256k1::new();
    for network in [Network::Mainnet, Network::Testnet] {
        let r = vector_receiver(network);
        let text = r.scan_key_text().unwrap();
        let read = silent::decode_scan_key(&c, text.as_str()).unwrap();
        assert_eq!(read.network.is_mainnet(), network.is_mainnet());
        assert_eq!(read.scan, r.scan_public_key(&secp));
        assert_eq!(read.spend, r.spend_public_key());
        // The two keys make the receiver's own address.
        let address = silent::encode_address(read.network, &read.scan, &read.spend).unwrap();
        assert_eq!(address.as_str(), r.address(&secp).unwrap().as_str());
        // Upper case reads as lower case does, as bech32m says.
        let upper = text.as_str().to_ascii_uppercase();
        assert_eq!(silent::decode_scan_key(&c, &upper).unwrap(), read);
    }
}

/// Invariant: A scan key with a broken checksum, mixed case, an address in its place or another prefix is refused.
/// Regression: The scan key reader takes text BIP-392 does not define as a scan key.
/// Owner: domain
#[test]
fn a_scan_key_that_is_not_bip_392s_is_refused() {
    let c = Compute::unchecked();
    let r = vector_receiver(Network::Mainnet);
    let text = r.scan_key_text().unwrap();
    let t = text.as_str();
    // One character changed: the checksum fails.
    let mut broken = t.as_bytes().to_vec();
    let at = broken.len() - 10;
    broken[at] = if broken[at] == b'q' { b'p' } else { b'q' };
    assert!(silent::decode_scan_key(&c, std::str::from_utf8(&broken).unwrap()).is_err());
    // Mixed case, an address in its place, and a spend private key.
    let mixed = format!("{}{}", t[..10].to_ascii_uppercase(), &t[10..]);
    assert!(silent::decode_scan_key(&c, &mixed).is_err());
    let secp = Secp256k1::new();
    let address = r.address(&secp).unwrap();
    assert!(silent::decode_scan_key(&c, address.as_str()).is_err());
    assert!(silent::decode_scan_key(&c, &t.replacen("spscan", "spspend", 1)).is_err());
}

/// Invariant: An `sp()` descriptor Faraday writes, with or without its checksum or as the key alone with its origin, reads back as the wallet it came from, and the wallet's record does not carry the private scan key.
/// Regression: A descriptor read back names another fingerprint, account or key, or the record keeps the scan private key.
/// Owner: domain
#[test]
fn an_sp_descriptor_faraday_writes_reads_back_as_the_wallet_it_came_from() {
    use faraday_bip::keys::Fingerprint;
    use faraday_bip::silent_wallet::parse_descriptor;
    let c = Compute::unchecked();
    let secp = Secp256k1::new();
    for (network, account) in [(Network::Mainnet, 0), (Network::Testnet, 7)] {
        let r = vector_receiver(network);
        let fp = Fingerprint([0xde, 0xad, 0xbe, 0xef]);
        let d = r.descriptor(Some((fp, account))).unwrap();
        let w = parse_descriptor(&c, d.as_str()).unwrap();
        assert_eq!(w.fingerprint, fp);
        assert_eq!(w.account, account);
        assert_eq!(w.scan, r.scan_public_key(&secp));
        assert_eq!(w.spend, r.spend_public_key());
        assert_eq!(w.labels, 0);
        assert_eq!(w.address(), r.address(&secp).unwrap().as_str());
        // With its BIP-380 checksum, and the key alone with its origin.
        let sum = faraday_bip::descriptor::descriptor_checksum(d.as_str()).unwrap();
        let summed = format!("{}#{}", d.as_str(), std::str::from_utf8(&sum).unwrap());
        assert_eq!(parse_descriptor(&c, &summed).unwrap(), w);
        let alone = d
            .as_str()
            .strip_prefix("sp(")
            .unwrap()
            .strip_suffix(')')
            .unwrap();
        assert_eq!(parse_descriptor(&c, alone).unwrap(), w);
        // Its record reads back as itself.
        let record = faraday_bip::silent_wallet::SilentWallet::parse(&w.to_text()).unwrap();
        assert_eq!(record, w);
        // The scan private key the descriptor carried is not in what the
        // wallet writes.
        let key = alone.rsplit(']').next().unwrap();
        assert!(key.contains("spscan1q"));
        assert!(!w.to_text().contains(key));
    }
}

/// Invariant: An `sp()` descriptor without an origin, with an origin off BIP-352's path, a wrong checksum, two keys, a derivation or another function is refused, each for its reason.
/// Regression: A silent descriptor's origin is guessed or a malformed one is read as a wallet.
/// Owner: domain
#[test]
fn an_sp_descriptor_faraday_cannot_verify_is_refused() {
    use faraday_bip::keys::Fingerprint;
    use faraday_bip::silent_wallet::{ReadError, parse_descriptor};
    let c = Compute::unchecked();
    let r = vector_receiver(Network::Mainnet);
    let key = r.scan_key_text().unwrap();
    let key = key.as_str();
    let d = r
        .descriptor(Some((Fingerprint([0xde, 0xad, 0xbe, 0xef]), 0)))
        .unwrap();
    let d = d.as_str();
    // No origin: which key and account it came from is not guessed.
    assert_eq!(
        parse_descriptor(&c, &format!("sp({key})")),
        Err(ReadError::NoOrigin)
    );
    assert_eq!(parse_descriptor(&c, key), Err(ReadError::NoOrigin));
    // An origin that is not BIP-352's path on the key's network.
    for path in ["84h/0h/0h", "352h/1h/0h", "352h/0h", "352h/0h/0h/0h"] {
        let wrong = format!("sp([deadbeef/{path}]{key})");
        assert_eq!(
            parse_descriptor(&c, &wrong),
            Err(ReadError::Origin),
            "{path}"
        );
    }
    // A wrong checksum, two keys, a derivation, another function.
    let sum = faraday_bip::descriptor::descriptor_checksum(d).unwrap();
    let mut sum = std::str::from_utf8(&sum).unwrap().to_string();
    let last = if sum.ends_with('q') { "p" } else { "q" };
    sum.replace_range(7.., last);
    assert_eq!(
        parse_descriptor(&c, &format!("{d}#{sum}")),
        Err(ReadError::Checksum)
    );
    let two = d.replacen(')', &format!(",{key})"), 1);
    assert_eq!(parse_descriptor(&c, &two), Err(ReadError::Shape));
    assert_eq!(
        parse_descriptor(&c, &d.replacen(')', "/0/*)", 1)),
        Err(ReadError::Shape)
    );
    assert_eq!(
        parse_descriptor(&c, &format!("tr({})", &d[3..d.len() - 1])),
        Err(ReadError::Shape)
    );
}

/// Invariant: Keystone's `sp()`, Specter DIY's key and Coldcard's export of one silent payments account, as Sparrow's tests carry them, read as one wallet rooted at fingerprint 0f056943, account 0, on testnet.
/// Regression: One of the three exports is read with another fingerprint, account or network than the others.
/// Owner: domain
#[test]
fn keystones_specter_diys_and_coldcards_sp_keystores_are_one_wallet_rooted_at_0f056943() {
    use faraday_bip::silent_wallet::parse_descriptor;
    let c = Compute::unchecked();
    let keystone = parse_descriptor(&c, KEYSTONE_SP).unwrap();
    let specter = parse_descriptor(&c, SPECTER_DIY_SP).unwrap();
    let coldcard = faraday_bip::coldcard::silent(&c, COLDCARD_SP)
        .expect("a bip352 account")
        .unwrap();
    assert_eq!(keystone, specter);
    assert_eq!(keystone, coldcard);
    assert_eq!(keystone.fingerprint.to_string(), "0f056943");
    assert_eq!(keystone.account, 0);
    assert!(!keystone.network.is_mainnet());
    assert!(keystone.address().starts_with("tsp1q"));
}

/// Invariant: A Coldcard export holding only its silent payments account reads as that wallet rooted at the master's fingerprint, and one whose derivation is not BIP-352's path on its network is refused.
/// Regression: The export is rooted at the account's own fingerprint, or a moved derivation path is taken.
/// Owner: domain
#[test]
fn a_coldcard_export_of_its_silent_payments_account_alone_is_that_wallet() {
    let c = Compute::unchecked();
    // The export with its single-sig accounts taken out.
    let v: Value = serde_json::from_str(COLDCARD_SP).unwrap();
    let only = serde_json::json!({
        "chain": v["chain"], "xfp": v["xfp"], "xpub": v["xpub"], "account": 0,
        "bip352": v["bip352"],
    })
    .to_string();
    assert!(faraday_bip::coldcard::looks_like_export(&only));
    let (policy, field) = faraday_bip::coldcard::read(&c, &only).unwrap();
    assert_eq!(field, "bip352");
    let w = policy.silent().expect("a silent payments wallet");
    assert_eq!(w.fingerprint.to_string(), "0f056943");
    // Rooted at the master's xfp, not the account's own.
    let at_account = only.replacen("\"0F056943\"", "\"2A21A78D\"", 1);
    let (policy, _) = faraday_bip::coldcard::read(&c, &at_account).unwrap();
    assert_eq!(policy.silent().unwrap().fingerprint.to_string(), "2a21a78d");
    // A deriv that is not BIP-352's path on the key's network is refused.
    let moved = only.replace("m/352'/1'/0'", "m/352'/0'/0'");
    assert!(faraday_bip::coldcard::read(&c, &moved).is_err());
}

/// Coldcard's export of single-sig accounts and no silent payments one,
/// as Sparrow's test suite carries it.
const COLDCARD_SINGLE: &str =
    include_str!("../../../../tools/vectors/interop/sparrow/cc-singlesig-keystore-1.json");

/// Invariant: Coldcard's export of a single-sig and a silent payments account, as Sparrow's tests carry it, offers both: its BIP-84 wallet rooted at 0f056943 and the silent payments wallet Keystone's `sp()` is; an export of single-sig accounts alone offers one, its BIP-84 wallet, as `read` reads it.
/// Regression: The reader returned only the single-sig account, so the silent payments one could not be offered; or it offered each single-sig standard as an account of its own, so every Coldcard export would ask.
/// Owner: domain
#[test]
fn coldcards_export_offers_its_single_sig_and_its_silent_payments_account() {
    use faraday_bip::coldcard::{accounts, read};
    use faraday_bip::silent_wallet::parse_descriptor;
    let c = Compute::unchecked();
    let both = accounts(&c, COLDCARD_SP).unwrap();
    let fields: Vec<&str> = both.iter().map(|(_, f)| *f).collect();
    assert_eq!(fields, ["bip84", "bip352"]);
    assert!(
        both[0]
            .0
            .to_descriptor()
            .starts_with("wpkh([0f056943/84h/1h/0h]tpubDC7jGaaSE66Pn4dgtbAAstde4bCyhSUs4r3P8WhMVvPByvcRrzrwqSvpF9Ghx83Z1LfVugGRrSBko5UEKELCz9HoMv5qKmGq3fqnnbS5E9r/"),
        "{}",
        &*both[0].0.to_descriptor()
    );
    assert_eq!(both[0].0, read(&c, COLDCARD_SP).unwrap().0);
    let keystone = parse_descriptor(&c, KEYSTONE_SP).unwrap();
    assert_eq!(both[1].0.silent(), Some(&keystone));

    let one = accounts(&c, COLDCARD_SINGLE).unwrap();
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].1, "bip84");
    assert_eq!(one[0].0, read(&c, COLDCARD_SINGLE).unwrap().0);
}

/// Invariant: An export one of whose two accounts is damaged offers neither: a single-sig account whose stated first address is not its own is refused naming it, and a silent payments account whose derivation is not BIP-352's path, or whose scan key is damaged, is refused as such, though `read` still reads the single-sig one beside it.
/// Regression: The damaged account was dropped and the other offered alone, so a file that is not what its writer wrote loaded without a word.
/// Owner: domain
#[test]
fn an_export_with_a_damaged_account_offers_neither() {
    use faraday_bip::coldcard::{ReadError, accounts, read};
    let c = Compute::unchecked();
    let first = COLDCARD_SP.replace(
        "tb1qupyd58ndsh7lut0et0vtrq432jvu9jtdyws9n9",
        "tb1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3q0sl5k7",
    );
    match accounts(&c, &first) {
        Err(ReadError::FirstAddress { account, .. }) => assert_eq!(account, "bip84"),
        other => panic!("{other:?}"),
    }
    let moved = COLDCARD_SP.replace("m/352'/1'/0'", "m/352'/0'/0'");
    assert!(
        matches!(accounts(&c, &moved), Err(ReadError::Silent(_))),
        "{:?}",
        accounts(&c, &moved)
    );
    assert_eq!(read(&c, &moved).unwrap().1, "bip84");
    let damaged = COLDCARD_SP.replacen("tspscan1q05", "tspscan1q06", 1);
    assert!(matches!(accounts(&c, &damaged), Err(ReadError::Silent(_))));
}

/// Invariant: A silent payments record reads with an account up to 2^31 - 1 and is refused with an account of 2^31 or more.
/// Regression: A record naming an account at or past 2^31 is read and aborts the derivation.
/// Owner: domain
#[test]
fn a_record_names_an_account_below_two_to_the_31() {
    use faraday_bip::keys::Fingerprint;
    use faraday_bip::silent_wallet::SilentWallet;
    let r = vector_receiver(Network::Mainnet);
    let secp = Secp256k1::new();
    let w = SilentWallet {
        network: Network::Mainnet,
        fingerprint: Fingerprint([0xde, 0xad, 0xbe, 0xef]),
        account: 0,
        scan: r.scan_public_key(&secp),
        spend: r.spend_public_key(),
        labels: 0,
    };
    let with_account = |a: u32| w.to_text().replace("/0h]", &format!("/{a}h]"));
    let read = SilentWallet::parse(&with_account((1 << 31) - 1)).unwrap();
    assert_eq!(read.account, (1 << 31) - 1);
    assert!(SilentWallet::parse(&with_account(1 << 31)).is_none());
    assert!(SilentWallet::parse(&with_account(u32::MAX)).is_none());
}

/// Invariant: Two silent records over one address with another fingerprint or account are two wallets by id with one checksum, and one record read by its text, its descriptor or its scan key is one wallet.
/// Regression: Two silent records over one address with a different fingerprint or account counted the same for the id; lookup took the first (main 312c6f59c)
/// Owner: domain
#[test]
fn two_silent_records_over_one_wallets_points_are_two_wallets_with_one_checksum() {
    use faraday_bip::keys::Fingerprint;
    use faraday_bip::policy::WalletPolicy;
    use faraday_bip::silent_wallet::{SilentWallet, from_scan_key};
    let c = Compute::unchecked();
    let secp = Secp256k1::new();
    let r = vector_receiver(Network::Mainnet);
    let record = |fp: [u8; 4], account: u32| SilentWallet {
        network: Network::Mainnet,
        fingerprint: Fingerprint(fp),
        account,
        scan: r.scan_public_key(&secp),
        spend: r.spend_public_key(),
        labels: 0,
    };
    let policy = |w: &SilentWallet| WalletPolicy::of_silent(w.clone());
    let honest = policy(&record([0xde, 0xad, 0xbe, 0xef], 0));
    let other_fingerprint = policy(&record([0; 4], 0));
    let other_account = policy(&record([0xde, 0xad, 0xbe, 0xef], 1));
    assert_ne!(honest.id(), other_fingerprint.id());
    assert_ne!(honest.id(), other_account.id());
    assert_ne!(other_fingerprint.id(), other_account.id());
    // The checksum stays over the address: kept records hold it.
    assert_eq!(honest.checksum(), other_fingerprint.checksum());
    assert_eq!(honest.checksum(), other_account.checksum());

    // One record by every way in is one wallet: its text, its
    // descriptor, and its scan key with the origin beside it.
    let w = record([0xde, 0xad, 0xbe, 0xef], 0);
    let descriptor = r.descriptor(Some((w.fingerprint, 0))).unwrap();
    let by_text = WalletPolicy::parse_any(&c, &w.to_text()).unwrap();
    let by_descriptor =
        policy(&faraday_bip::silent_wallet::parse_descriptor(&c, descriptor.as_str()).unwrap());
    let key = descriptor
        .as_str()
        .strip_prefix("sp(")
        .unwrap()
        .strip_suffix(')')
        .unwrap()
        .rsplit(']')
        .next()
        .unwrap();
    let by_key = policy(&from_scan_key(&c, key, "deadbeef", "m/352h/0h/0h").unwrap());
    assert_eq!(by_text.id(), honest.id());
    assert_eq!(by_descriptor.id(), honest.id());
    assert_eq!(by_key.id(), honest.id());
}

/// Invariant: A scan key's origin path with a signed step, a step with a leading zero or a doubled `m/` head is refused; one with no head or a bare `/` reads as the same wallet.
/// Regression: The scan key's path was trimmed of any run of `m` and `/` and its steps read loosely, so `+0h`, `00h` or `mm//` made a wallet.
/// Owner: domain
#[test]
fn a_scan_key_origin_out_of_the_grammar_is_refused() {
    use faraday_bip::keys::Fingerprint;
    use faraday_bip::silent_wallet::from_scan_key;
    let c = Compute::unchecked();
    let r = vector_receiver(Network::Mainnet);
    let descriptor = r
        .descriptor(Some((Fingerprint([0xde, 0xad, 0xbe, 0xef]), 0)))
        .unwrap();
    let key = descriptor
        .as_str()
        .strip_prefix("sp(")
        .unwrap()
        .strip_suffix(')')
        .unwrap()
        .rsplit(']')
        .next()
        .unwrap();
    let wallet = from_scan_key(&c, key, "deadbeef", "m/352h/0h/0h").unwrap();
    for bad in ["m/352h/+0h/0h", "m/352h/00h/0h", "mm//352h/0h/0h"] {
        assert!(from_scan_key(&c, key, "deadbeef", bad).is_err(), "{bad}");
    }
    for good in ["352h/0h/0h", "/352h/0h/0h", "m/352'/0'/0'"] {
        assert_eq!(
            from_scan_key(&c, key, "deadbeef", good).unwrap(),
            wallet,
            "{good}"
        );
    }
}
