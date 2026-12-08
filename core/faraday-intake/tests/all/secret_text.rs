//! What a line of scanned text is when it is a secret: the BIP-39 vectors'
//! words and extended private keys against public keys and addresses.

use crate::common::{bip39_english, interop};
use faraday_intake::{TextSecret, secret_text};

/// Invariant: Every phrase of the English BIP-39 vectors, with or without spaces around it, is a secret of words.
/// Regression: Surrounding whitespace stops a phrase being found, so a scanned seed is filed as plain text.
/// Owner: domain
#[test]
fn every_english_bip39_vector_phrase_is_a_secret_of_words() {
    let c = crate::common::compute();
    let rows = bip39_english();
    assert!(!rows.is_empty());
    for [_, words, _, _] in rows {
        assert_eq!(secret_text(&c, &words), Some(TextSecret::Words), "{words}");
        assert_eq!(
            secret_text(&c, &format!("  {words}\n")),
            Some(TextSecret::Words)
        );
    }
}

/// Invariant: Every master key of the BIP-39 vectors is a secret extended private key, alone or after a descriptor's origin.
/// Regression: An extended private key is found only at the start of a line, so one after its origin is filed as ordinary.
/// Owner: domain
#[test]
fn every_bip39_vector_master_key_is_a_secret_extended_private_key() {
    let c = crate::common::compute();
    for [_, _, _, xprv] in bip39_english() {
        assert!(xprv.starts_with("xprv"));
        assert_eq!(secret_text(&c, &xprv), Some(TextSecret::ExtendedPrivateKey));
        // With the origin a descriptor writes before it.
        assert_eq!(
            secret_text(&c, &format!("[c55257c3/0h]{xprv}")),
            Some(TextSecret::ExtendedPrivateKey)
        );
    }
}

/// Invariant: A public key, an address, an empty line or a descriptor of public keys is not a secret.
/// Regression: Any extended key or long base58 text is named a secret, so a wallet's public file is held back.
/// Owner: domain
#[test]
fn a_public_key_or_an_address_is_not_a_secret() {
    let c = crate::common::compute();
    let xpub = "xpub6CqWTnie1ut9ZDD9xDeCn1VXk83VdAPSm8ZPfPNbb8w5z1e7jyy8zuX721uKj8u4GNxXqAevgEZjciUansnyz6ZhnSKyQWZwx2dpAxuCuDe";
    for text in [
        xpub,
        &format!("[086ee178/84h/0h/0h]{xpub}"),
        "bc1q5y4r767v5fzx74ez4nw36hjqrhr4ayeyut5px6",
        "3HJiAohE25FFBLPLZGVDwv7ZbSXVsSiZH7",
        "",
    ] {
        assert_eq!(secret_text(&c, text), None, "{text}");
    }
    // A descriptor with public keys only.
    let wallet = interop("bluewallet/coldcardmk4-descriptor.txt");
    assert_eq!(secret_text(&c, &wallet), None);
}

/// Invariant: An extended private key inside a descriptor with no origin is a secret.
/// Regression: An extended private key is found only after an origin in brackets, so one written straight into a descriptor is filed as ordinary (main 59f8b56bc).
/// Owner: domain
#[test]
fn an_extended_private_key_in_a_descriptor_without_an_origin_is_a_secret() {
    let c = crate::common::compute();
    for [_, _, _, xprv] in bip39_english() {
        assert_eq!(
            secret_text(&c, &format!("wpkh({xprv}/<0;1>/*)")),
            Some(TextSecret::ExtendedPrivateKey)
        );
    }
}

/// Invariant: Twelve words that fail the checksum, or eleven words, are not a secret.
/// Regression: Any run of list words is named a seed, so an ordinary note of words is held back.
/// Owner: domain
#[test]
fn twelve_words_that_are_not_a_valid_seed_are_not_a_secret() {
    let c = crate::common::compute();
    // The last word of the all-zero vector replaced: the checksum fails.
    let rows = bip39_english();
    let words = &rows[0][1];
    let bad = words.replace("about", "abandon");
    assert_eq!(secret_text(&c, &bad), None);
    let eleven = words.rsplit_once(' ').unwrap().0;
    assert_eq!(secret_text(&c, eleven), None);
}

/// Invariant: A WIF private key is a secret and one with a changed character is not.
/// Regression: A WIF key's checksum is not checked, so any base58 text of its length is named a secret.
/// Owner: domain
#[test]
fn a_wif_private_key_is_a_secret_and_a_changed_one_is_not() {
    let c = crate::common::compute();
    let wif = "L1aW4aubDFB7yfras2S1mN3bqg9nwySY8nkoLmJebSLD5BWv3ENZ";
    assert_eq!(secret_text(&c, wif), Some(TextSecret::Wif));
    let bad = wif.replace("ENZ", "ENY");
    assert_eq!(secret_text(&c, &bad), None);
}
