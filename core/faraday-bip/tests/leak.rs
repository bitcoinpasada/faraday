//! The wipe of faraday-bip's secret types, under the leak allocator (07 §6.2, F336). A type kept
//! private to the crate (the SLIP-39 points, the AEZ key schedule, the MuSig2 secret scalar, the
//! padded word, the codex32 decoder's damaged string and changes) is tested beside it, in the
//! crate's own `leak` modules; the BIP-85 derived bytes are held by the public types here.
#![allow(
    clippy::disallowed_methods,
    reason = "a leak test copies the secret it plants, to name the form it looks for"
)]

use faraday_bip::bip39::{Language, Mnemonic, Typed, last_word_candidates};
use faraday_bip::bip85;
use faraday_bip::codex32::{
    ChecksumWorksheet, Codex32, Length, Scheme, TranslationWorksheet, charval, correct, fresh_set,
};
use faraday_bip::keys::{MasterKey, Network, WifAscii};
use faraday_bip::musig::SecNonce;
use faraday_bip::silent::Receiver;
use faraday_bip::slip39::{self, SecretBytes, Share};
use faraday_bip::vanity;
use faraday_crypto::work::Compute;
use faraday_leak_scan::Leak;

use bitcoin::bip32::DerivationPath;
use bitcoin::secp256k1::{Secp256k1, SecretKey};

#[global_allocator]
static LEAK: Leak = Leak::new();

const ABANDON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

fn master() -> MasterKey {
    let c = Compute::unchecked();
    let m = Mnemonic::parse(&c, Language::English, ABANDON).expect("the words");
    MasterKey::from_seed(&c, &m.to_seed(&c, b"").expect("a seed"), Network::Mainnet)
}

/// Builds the value once to learn the form it holds, then builds it again and checks its wipe.
fn wipes<T>(build: impl Fn() -> T, form: impl Fn(&T) -> Vec<u8>) -> bool {
    let planted = form(&build());
    Leak::wiped(&planted, build)
}

fn le16(words: &[u16]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

const SK: [u8; 32] = [
    0x4c, 0x1d, 0x93, 0x2a, 0xe7, 0x55, 0x08, 0xb1, 0x6f, 0x3e, 0xa2, 0x71, 0xd4, 0x19, 0x86, 0xc3,
    0x0b, 0x7a, 0x5d, 0xe2, 0x38, 0x91, 0xf4, 0x26, 0xad, 0x60, 0x17, 0xcb, 0x84, 0x3f, 0x52, 0x9e,
];

/// Invariant: a `Typed` word wipes the keys typed into it when it drops.
/// Regression: `Typed`'s `Drop` stopped zeroizing, so a typed seed word stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_typed_word_wipes_its_keys() {
    let keys = ['z', 'e', 'b', 'r', 'a'];
    let form: Vec<u8> = keys
        .iter()
        .flat_map(|c| (*c as u32).to_le_bytes())
        .collect();
    assert!(Leak::wiped(&form, || {
        let mut t = Typed::new();
        for c in keys {
            assert!(t.push(c));
        }
        t
    }));
}

/// Invariant: a `Mnemonic` wipes its word indices when it drops.
/// Regression: `Mnemonic`'s `Drop` stopped zeroizing, so a dropped seed's words stayed in their block.
/// Owner: domain
#[test]
fn a_dropped_mnemonic_wipes_its_words() {
    let entropy = [
        0x5au8, 0x13, 0xc7, 0x88, 0x21, 0xfe, 0x40, 0x9d, 0x6b, 0x02, 0xe5, 0x77, 0x34, 0xa9, 0x1c,
        0xd0,
    ];
    let make = || Mnemonic::from_entropy(Language::English, &entropy).expect("a mnemonic");
    assert!(wipes(make, |m| le16(m.indices())));
}

/// Invariant: a `LastWordCandidates` wipes the entropy prefix of the words it was given when it drops.
/// Regression: `LastWordCandidates`'s `Drop` stopped zeroizing, so the first eleven words stayed in their block.
/// Owner: domain
#[test]
fn dropped_last_word_candidates_are_wiped() {
    let words: [u16; 11] = [1507, 312, 1990, 77, 845, 1203, 1666, 29, 1111, 530, 1888];
    let mut packed = [0u8; 16];
    for (i, w) in words.iter().enumerate() {
        for b in 0..11 {
            let bit = 11 * i + b;
            if (w >> (10 - b)) & 1 == 1 {
                packed[bit / 8] |= 1 << (7 - bit % 8);
            }
        }
    }
    assert!(Leak::wiped(&packed[..15], || last_word_candidates(&words)
        .expect("candidates")));
}

/// Invariant: a `MasterKey` wipes its extended private key when it drops.
/// Regression: `MasterKey` stopped holding its key on a page that wipes, so a dropped master key stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_master_key_wipes_its_private_key() {
    let c = Compute::unchecked();
    let at_master = DerivationPath::master();
    let form = master().derive(&c, &at_master).secret_key().secret_bytes();
    assert!(Leak::wiped(&form, master));
}

/// Invariant: a `DerivedKey` wipes its private key when it drops.
/// Regression: `DerivedKey`'s `Drop` stopped erasing its key, so a dropped child key stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_derived_key_wipes_its_private_key() {
    let c = Compute::unchecked();
    let m = master();
    let path: DerivationPath = "m/84'/0'/0'/0/0".parse().expect("a path");
    let form = m.derive(&c, &path).secret_key().secret_bytes();
    assert!(Leak::wiped(&form, || m.derive(&c, &path)));
}

/// Invariant: an `XprivAscii` wipes the extended private key text when it drops.
/// Regression: `XprivAscii`'s `Drop` stopped zeroizing, so a shown xprv stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_xpriv_text_wipes_its_text() {
    let m = master();
    assert!(wipes(
        || m.xpriv_ascii(),
        |x| x.as_str().as_bytes().to_vec()
    ));
}

/// Invariant: a `WifAscii` wipes the WIF text when it drops.
/// Regression: `WifAscii`'s `Drop` stopped zeroizing, so a shown private key stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_wif_text_wipes_its_text() {
    let sk = SecretKey::from_slice(&SK).expect("a key");
    assert!(wipes(
        || WifAscii::new(&sk, Network::Mainnet),
        |w| w.as_str().as_bytes().to_vec()
    ));
}

/// Invariant: BIP-85's hex entropy wipes its bytes when it drops.
/// Regression: `HexBytes`'s `Drop` stopped zeroizing, so a derived child's entropy stayed in its block.
/// Owner: domain
#[test]
fn dropped_bip85_hex_bytes_are_wiped() {
    let c = Compute::unchecked();
    let m = master();
    let make = || bip85::child_hex(&c, &m, 32, 0).expect("hex");
    assert!(wipes(make, |h| h.as_bytes().to_vec()));
}

/// Invariant: a BIP-85 `Password` wipes its characters when it drops.
/// Regression: `Password`'s `Drop` stopped zeroizing, so a derived password stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_bip85_password_wipes_its_text() {
    let c = Compute::unchecked();
    let m = master();
    let make = || bip85::child_password_base64(&c, &m, 20, 0).expect("password");
    assert!(wipes(make, |p| p.as_str().as_bytes().to_vec()));
}

/// Invariant: a silent payments `Receiver` wipes its scan key when it drops.
/// Regression: `Receiver`'s `Drop` stopped erasing the scan key, so a wallet's scan key stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_receiver_wipes_its_scan_key() {
    let secp = Secp256k1::new();
    let scan = SecretKey::from_slice(&SK).expect("a key");
    let mut other = SK;
    other.reverse();
    let spend = SecretKey::from_slice(&other)
        .expect("a key")
        .public_key(&secp);
    assert!(Leak::wiped(&SK, || Receiver::new(
        scan,
        spend,
        Network::Mainnet
    )));
}

/// Invariant: the scan key's text wipes itself when it drops.
/// Regression: `StackText`'s `Drop` stopped zeroizing, so an exported scan key stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_scan_key_text_wipes_its_text() {
    let secp = Secp256k1::new();
    let scan = SecretKey::from_slice(&SK).expect("a key");
    let mut other = SK;
    other.reverse();
    let spend = SecretKey::from_slice(&other)
        .expect("a key")
        .public_key(&secp);
    let receiver = Receiver::new(scan, spend, Network::Mainnet);
    let make = || receiver.scan_key_text().expect("a text");
    assert!(wipes(make, |t| t.as_str().as_bytes().to_vec()));
}

/// Invariant: a MuSig2 `SecNonce` wipes its two scalars when it drops.
/// Regression: `SecNonce`'s `Drop` stopped zeroizing, so a signing nonce stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_sec_nonce_wipes_its_scalars() {
    let secp = Secp256k1::new();
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&SK);
    let mut k2 = SK;
    k2.reverse();
    bytes.extend_from_slice(&k2);
    bytes.extend_from_slice(
        &SecretKey::from_slice(&k2)
            .expect("a key")
            .public_key(&secp)
            .serialize(),
    );
    assert!(Leak::wiped(&bytes[..64], || SecNonce::from_bytes(&bytes)
        .expect("a nonce")));
}

/// Invariant: SLIP-39 `SecretBytes` wipe their bytes when they drop.
/// Regression: `SecretBytes`'s `Drop` stopped zeroizing, so a master secret stayed in its block.
/// Owner: domain
#[test]
fn dropped_slip39_secret_bytes_are_wiped() {
    assert!(Leak::wiped(&SK, || SecretBytes::new(&SK).expect("bytes")));
}

/// Invariant: a SLIP-39 `Share` wipes its words and its value when it drops.
/// Regression: `Share`'s `Drop` stopped zeroizing, so a share's words stayed in their block.
/// Owner: domain
#[test]
fn a_dropped_slip39_share_wipes_its_words() {
    let c = Compute::unchecked();
    let share = slip39::one_of_one(&c, &SK[..16]).expect("a share");
    let indices = share.indices().to_vec();
    assert!(Leak::wiped(&le16(&indices), || Share::from_indices(
        &indices
    )
    .expect("a share")));
}

/// The symbols a codex32 string's data part holds, which is what its value keeps.
fn symbols(text: &str) -> Vec<u8> {
    text[3..]
        .bytes()
        .map(|b| charval(b).expect("a codex32 character"))
        .collect()
}

fn codex(seed: &[u8]) -> Codex32 {
    Codex32::from_seed(0, *b"test", seed).expect("a codex32 string")
}

/// Invariant: a `Codex32` string wipes its symbols when it drops.
/// Regression: `Codex32`'s wipe on drop was removed, so a codex32 string stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_codex32_string_wipes_its_symbols() {
    let text = codex(&SK[..16]).encode().as_str().to_string();
    assert!(Leak::wiped(&symbols(&text), || Codex32::parse(&text).expect("a string")));
}

/// Invariant: a `Codex32Ascii` wipes its text when it drops.
/// Regression: `Codex32Ascii`'s wipe on drop was removed, so an encoded codex32 string stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_codex32_text_wipes_its_text() {
    let code = codex(&SK[..16]);
    assert!(wipes(|| code.encode(), |t| t.as_str().as_bytes().to_vec()));
}

/// Invariant: the master seed of a codex32 string wipes when it drops.
/// Regression: `MasterSeed`'s wipe on drop was removed, so a recovered seed stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_codex32_master_seed_wipes_its_bytes() {
    let code = codex(&SK[..16]);
    assert!(Leak::wiped(&SK[..16], || code.to_seed().expect("a seed")));
}

/// Invariant: a checksum worksheet wipes the symbols of the string it was filled from when it drops.
/// Regression: `ChecksumWorksheet`'s wipe on drop was removed, so the worksheet's boxes stayed in their block.
/// Owner: domain
#[test]
fn a_dropped_checksum_worksheet_wipes_its_boxes() {
    let c = Compute::unchecked();
    let code = codex(&SK[..16]);
    let text = code.encode().as_str().to_string();
    assert!(Leak::wiped(&symbols(&text), || ChecksumWorksheet::of(
        &c, &code
    )));
}

/// Invariant: a translation worksheet wipes the symbols of the strings it was filled from when it drops.
/// Regression: `TranslationWorksheet`'s wipe on drop was removed, so the worksheet's boxes stayed in their block.
/// Owner: domain
#[test]
fn a_dropped_translation_worksheet_wipes_its_boxes() {
    let c = Compute::unchecked();
    let secret = codex(&SK[..16]);
    let fresh: Vec<u8> = SK.to_vec();
    let shares = secret.split(2, 3, &fresh).expect("shares");
    let pair = [
        shares[0].encode().as_str().to_string(),
        shares[1].encode().as_str().to_string(),
    ];
    let strings: Vec<Codex32> = pair
        .iter()
        .map(|t| Codex32::parse(t).expect("a share"))
        .collect();
    assert!(Leak::wiped(&symbols(&pair[0]), || {
        TranslationWorksheet::of(&c, &strings, b's').expect("a worksheet")
    }));
}

/// Invariant: a codex32 correction proposal wipes the string it proposes when it drops.
/// Regression: `Proposal`'s string stopped being a wiping `Codex32` (kept as text or bytes), so a proposed string stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_codex32_proposal_wipes_its_string() {
    let c = Compute::unchecked();
    let good = codex(&SK[..16]).encode().as_str().to_string();
    let mut bad = good.clone().into_bytes();
    bad[12] = if bad[12] == b'q' { b'p' } else { b'q' };
    let bad = String::from_utf8(bad).expect("ascii");
    assert!(Leak::wiped(&symbols(&good), || correct(&c, &bad, None)
        .expect("a proposal")));
}

/// Invariant: a vanity `Counter` wipes its text when it drops.
/// Regression: `Counter`'s `Drop` stopped zeroizing, so a passphrase counter stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_vanity_counter_wipes_its_text() {
    let make = || vanity::counter_text(987_654_321_012).expect("a counter");
    assert!(wipes(make, |k| k.as_bytes().to_vec()));
}

/// Invariant: a fresh codex32 set wipes its shares and its secret when it drops.
/// Regression: a `FreshSet` field stopped being a wiping string, so a fresh set's shares stayed in their blocks.
/// Owner: domain
#[test]
fn a_dropped_fresh_codex32_set_wipes_its_strings() {
    let c = Compute::unchecked();
    let scheme = Scheme::new(2, 3, *b"leak", Length::Chars48).expect("a scheme");
    let n = Length::Chars48.data_len();
    let a: Vec<u8> = (0..n)
        .map(|i| u8::try_from((i * 11 + 5) % 32).unwrap_or(0))
        .collect();
    let b: Vec<u8> = (0..n)
        .map(|i| u8::try_from((i * 17 + 9) % 32).unwrap_or(0))
        .collect();
    let make = || fresh_set(&c, &scheme, &[&a, &b]).expect("a set");
    let secret = symbols(make().secret().encode().as_str());
    assert!(Leak::wiped(&a[..16], make));
    assert!(Leak::wiped(&secret[8..24], make));
}
