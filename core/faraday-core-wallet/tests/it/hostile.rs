//! The sweep of the reader of Bitcoin Core's records (07 §7.4), beside its fuzz target. The one of
//! a descriptor's normal form is beside that code: a damaged text seldom passes its checksum here.

use faraday_bip::keys::Network;
use faraday_core_wallet::read;
use faraday_test_support::sweep;

use super::{REGTEST, Record, c, kind, records};

/// Records as the fuzz target takes them: a flags byte (the passphrase, two bits of the mode's
/// network, the application id as written), the application id, then each record's key length, its
/// value's length, the key and the value.
fn input(records: &[Record]) -> Vec<u8> {
    let mut out = vec![0b1110];
    out.extend(REGTEST.to_le_bytes());
    for (key, value) in records {
        out.push(u8::try_from(key.len()).expect("a short key"));
        out.extend(
            u16::try_from(value.len())
                .expect("a short value")
                .to_le_bytes(),
        );
        out.extend(key);
        out.extend(value);
    }
    out
}

/// The input read back as the fuzz target reads it, with one difference: no passphrase is given,
/// as each one tried costs the wallet's rounds of SHA-512, up to ten million.
fn read_input(data: &[u8]) {
    let Some((&flags, rest)) = data.split_first() else {
        return;
    };
    let Some((id, mut rest)) = rest.split_first_chunk::<4>() else {
        return;
    };
    let mode = [
        Network::Mainnet,
        Network::Testnet,
        Network::Signet,
        Network::Regtest,
    ][usize::from(flags >> 1) & 3];
    let mut records = Vec::new();
    while let Some((head, tail)) = rest.split_first_chunk::<3>() {
        let key = usize::from(head[0]);
        let value = usize::from(u16::from_le_bytes([head[1], head[2]]));
        let Some((record, tail)) = tail.split_at_checked(key + value) else {
            break;
        };
        records.push((record[..key].to_vec(), record[key..].to_vec()));
        rest = tail;
    }
    let _ = read(&c(), u32::from_le_bytes(*id), &records, mode, None);
}

/// The first descriptor of the wallet `name` with every record that names it, and one record of
/// each other type: a wallet of one descriptor, small enough to sweep.
fn small(name: &str) -> Vec<u8> {
    let all = records(name);
    let at = all.iter().position(|(k, _)| kind(k) == "walletdescriptor");
    let id = all[at.expect("a descriptor")].0[17..].to_vec();
    let mut seen = Vec::new();
    let few: Vec<Record> = all
        .into_iter()
        .filter(|(k, _)| {
            let own = kind(k).to_string();
            if own.starts_with("walletdescriptor") {
                return own != "walletdescriptorcache" && k.windows(32).any(|w| w == id);
            }
            let new = !seen.contains(&own);
            seen.push(own);
            new
        })
        .collect();
    input(&few)
}

/// Invariant: No damaged records of a Bitcoin Core wallet make its reader panic or hang.
/// Regression: A length or a count a record states is taken without checking what is left of the record.
/// Owner: domain
#[test]
fn hostile_core_wallet_records() {
    let seeds = ["labels", "encrypted"].map(small);
    sweep("core_wallet_records", &[&seeds[0], &seeds[1]], read_input);
}
