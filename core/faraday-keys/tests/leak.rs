//! The wipe of faraday-keys' secret composites, under the leak allocator (07 §6.2, F336).
#![allow(
    clippy::disallowed_methods,
    reason = "a leak test copies the secret it plants, to name the form it looks for"
)]

use faraday_bip::bip39::Language;
use faraday_bip::codex32::{Codex32, Length, Scheme};
use faraday_bip::keys::Network;
use faraday_crypto::work::Compute;
use std::sync::Arc;

use faraday_keys::job::StretchJob;
use faraday_keys::kef::{Envelope, OpenJob, Progress, SealJob, Sealing};
use faraday_keys::vault::SEAL_RANDOM_LEN;
use faraday_keys::{Keys, Reveal, WorkSet, gpg, hsm_node};
use faraday_leak_scan::Leak;
use faraday_text::secret::SecretText;
use zeroize::Zeroizing;

#[global_allocator]
static LEAK: Leak = Leak::new();

const ABANDON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// A distinctive, non-repeating run of `n` bytes.
fn bytes(n: usize) -> Vec<u8> {
    (0..n)
        .map(|i| u8::try_from((i * 37 + 11) % 251).unwrap_or(0))
        .collect()
}

/// Invariant: a `Node` wipes its private key when it drops.
/// Regression: `Node`'s private key stopped being a wiping buffer, so a Lightning node key stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_node_wipes_its_private_key() {
    let c = Compute::unchecked();
    let make = || hsm_node::node_from_words(&c, Language::English, ABANDON, "").expect("a node");
    let hex = make().private_hex(Reveal::LightningKey).expect("the key");
    let form: Vec<u8> = (0..16)
        .map(|i| u8::from_str_radix(&hex.as_str()[2 * i..2 * i + 2], 16).expect("hex"))
        .collect();
    assert!(Leak::wiped(&form, make));
}

/// Invariant: an `AezeedJob` wipes the word indices it was given when it drops.
/// Regression: `AezeedJob`'s words stopped being a wiping buffer, so a node's aezeed stayed in the job's block.
/// Owner: domain
#[test]
fn a_dropped_aezeed_job_wipes_its_words() {
    let keys = Keys::on(Network::Mainnet, true);
    let mut words = [0u16; 24];
    for (i, w) in words.iter_mut().enumerate() {
        *w = u16::try_from(1000 + i * 71).unwrap_or(0);
    }
    let form: Vec<u8> = words[..8].iter().flat_map(|w| w.to_le_bytes()).collect();
    assert!(Leak::wiped(&form, || keys.aezeed_job(&words, SecretText::of("pass"))));
}

/// Invariant: an `HsmJob` wipes the file's bytes it was given when it drops.
/// Regression: `HsmJob`'s bytes stopped being a wiping buffer, so a Core Lightning hsm_secret stayed in the job's block.
/// Owner: domain
#[test]
fn a_dropped_hsm_job_wipes_its_file() {
    let keys = Keys::on(Network::Mainnet, true);
    let file = bytes(73);
    assert!(Leak::wiped(&file[8..40], || keys
        .hsm_job(Zeroizing::new(file.clone()), SecretText::of("pass"))));
}

/// Invariant: a codex32 `WorkSet` and the `CodexKey` taken from it wipe the secret they carry when they drop.
/// Regression: `WorkSet`'s entered symbols or `CodexKey`'s seed stopped being a wiping buffer, so a codex32 set's secret stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_codex_key_wipes_its_seed() {
    let c = Compute::unchecked();
    let scheme = Scheme::new(0, 1, *b"leak", Length::Chars48).expect("a scheme");
    let make = || {
        let mut work = WorkSet::new(&c, scheme).expect("a set");
        for i in 0..26u8 {
            work.push(&c, 0, (i * 7 + 3) % 32).expect("a symbol");
        }
        work
    };
    let work = make();
    let key = work.key().expect("a key");
    drop(key);
    let strings = work.strings(Reveal::PaperForm).expect("strings");
    let secret = Codex32::parse(strings[0].as_str()).expect("a string");
    let seed: faraday_crypto::Secret<_> = secret.to_seed().expect("a seed");
    let form = seed.expose().bytes()[..16].to_vec();
    drop(work);
    assert!(Leak::wiped(&form, || make().key().expect("a key")));
    let entered: Vec<u8> = (0..16u8).map(|i| (i * 7 + 3) % 32).collect();
    assert!(Leak::wiped(&entered, make));
}

/// Invariant: a KEF seal job wipes the passphrase and the plaintext it was given when it drops.
/// Regression: `SealJob`'s passphrase or plaintext stopped being a wiping buffer, so a code being sealed stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_seal_job_wipes_its_passphrase_and_plaintext() {
    let passphrase = bytes(24);
    let plaintext: Vec<u8> = bytes(80)[40..].to_vec();
    let make = || {
        SealJob::new(
            Zeroizing::new(passphrase.clone()),
            Zeroizing::new(plaintext.clone()),
            &Sealing {
                version: 20,
                id: b"leak",
                count: 100_000,
                iv: &[7; 12],
            },
            Arc::new(Progress::default()),
        )
    };
    assert!(Leak::wiped(&passphrase, make));
    assert!(Leak::wiped(&plaintext, make));
}

/// Invariant: a KEF open job wipes the passphrase it was given when it drops.
/// Regression: `OpenJob`'s passphrase stopped being a wiping buffer, so a typed KEF passphrase stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_open_job_wipes_its_passphrase() {
    let passphrase = bytes(24);
    assert!(Leak::wiped(&passphrase, || OpenJob::new(
        Zeroizing::new(passphrase.clone()),
        Envelope {
            id: b"leak".to_vec(),
            version: 20,
            count: 100_000,
            payload: vec![0; 48],
        },
        Arc::new(Progress::default()),
    )));
}

/// Invariant: a GPG key made here wipes its primary seed when it drops.
/// Regression: `gpg::Made`'s record stopped wiping, so a new GPG key's primary seed stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_made_gpg_key_wipes_its_primary_seed() {
    let primary: [u8; 32] = core::array::from_fn(|i| u8::try_from(i * 7 + 0x30).unwrap_or(0));
    let subkey: [u8; 32] = core::array::from_fn(|i| u8::try_from(i * 5 + 0x90).unwrap_or(0));
    let make = || {
        gpg::create(
            &Zeroizing::new(primary),
            &Zeroizing::new(subkey),
            1_700_000_000,
            faraday_text::Text::of("Leak Test <leak@example.org>"),
            0,
        )
    };
    assert!(Leak::wiped(&primary, make));
}

/// Invariant: a vault's open job wipes the file and the passphrase it was given when it drops.
/// Regression: `StretchJob`'s file or passphrase stopped being wiping, so a vault file being opened stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_stretch_job_wipes_its_file_and_passphrase() {
    let file = bytes(96);
    let make = || StretchJob::open(file.clone(), SecretText::of("qzvkxjwplmrt leak passphrase"));
    assert!(Leak::wiped(&file[16..64], make));
    assert!(Leak::wiped(b"qzvkxjwplmrt leak passphrase", make));
}

/// Invariant: a vault's make job wipes the passphrase, the seal's random bytes and the drawn key file's document it holds when it drops.
/// Regression: `StretchJob`'s make passphrase, seal random or key-file document stopped being wiping, so a new vault's secrets stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_make_job_wipes_its_passphrase_random_and_key_file() {
    let drawn = bytes(SEAL_RANDOM_LEN);
    let random: [u8; SEAL_RANDOM_LEN] = core::array::from_fn(|i| drawn[i]);
    let key: [u8; 32] = core::array::from_fn(|i| u8::try_from(i * 13 + 0xA1).unwrap_or(0));
    let make = || {
        StretchJob::make(
            [3; 16],
            faraday_text::Text::of("Leak"),
            faraday_vault::Cost {
                memory_kib: 64,
                passes: 1,
                lanes: faraday_vault::file::LANES,
            },
            SecretText::of("wqmzvkxjplrt make passphrase"),
            Zeroizing::new(random),
            None,
        )
        .making_key_file(&key)
    };
    // The key file's document holds the key in hex, four bytes to a group.
    let document: Vec<u8> = key[..4]
        .iter()
        .flat_map(|b| format!("{b:02X}").into_bytes())
        .collect();
    assert!(Leak::wiped(b"wqmzvkxjplrt make passphrase", make));
    assert!(Leak::wiped(&random[..48], make));
    assert!(Leak::wiped(&document, make));
}
