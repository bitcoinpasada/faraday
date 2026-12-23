//! What a line of scanned text is when it is a secret: the BIP-39 vectors'
//! words and extended private keys against public keys and addresses.

use crate::common::{bip39_english, bip39_rows, interop};
use faraday_intake::{TextSecret, secret_text};
use faraday_text::secret::SecretText;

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

/// Invariant: An extended public key, alone, after its origin or in a descriptor of public keys, is not a secret.
/// Regression: Any extended key or long base58 text is named a secret, so a wallet's public file is held back.
/// Owner: domain
#[test]
fn an_extended_public_key_is_not_a_secret() {
    let c = crate::common::compute();
    let xpub = "xpub6CqWTnie1ut9ZDD9xDeCn1VXk83VdAPSm8ZPfPNbb8w5z1e7jyy8zuX721uKj8u4GNxXqAevgEZjciUansnyz6ZhnSKyQWZwx2dpAxuCuDe";
    for text in [xpub, &format!("[086ee178/84h/0h/0h]{xpub}")] {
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

/// Invariant: Twelve list words that fail the checksum are not a secret.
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

/// Invariant: Every phrase of the BIP-39 vectors in each of BIP-39's lists other than English is a secret of words.
/// Regression: The words are parsed in English alone, or a list's words stop counting toward trying it, so a seed in another language is filed as plain text.
/// Owner: domain
#[test]
fn every_phrase_of_the_other_bip39_lists_is_a_secret_of_words() {
    let c = crate::common::compute();
    for list in [
        "chinese_simplified",
        "chinese_traditional",
        "czech",
        "french",
        "italian",
        "japanese",
        "korean",
        "portuguese",
        "spanish",
    ] {
        for [_, words, _, _] in bip39_rows(list) {
            assert_eq!(
                secret_text(&c, &words),
                Some(TextSecret::Words),
                "{list}: {words}"
            );
        }
    }
}

/// Invariant: A typed secret's debug text holds none of what was typed.
/// Regression: SecretText's Debug prints its text, so a log or a panic message shows a seed.
/// Owner: domain
/// Belongs in faraday-text, which has no test of it.
#[test]
fn a_secret_never_prints_what_it_holds() {
    let t = SecretText::of("abandon abandon about");
    let shown = format!("{t:?}");
    assert!(!shown.contains("abandon"), "{shown}");
}

/// Invariant: A line beside public keys that is a private key, or has one in it after a label, is a secret in every form a reader names, and a line of public things is none: an account key, a transaction id, a public Nostr key, a name.
/// Regression: A Nostr private key under an account key was no secret to the classifier, so the file was held as a public key and a lock kept it.
/// Owner: domain
#[test]
fn a_line_beside_a_public_key_is_known_for_a_secret() {
    use faraday_intake::secret_piece;
    let c = crate::common::compute();
    let nsec = "nsec1vl029mgpspedva04g90vltkh6fvh240zqtv9k0t9af8935ke9laqsnlfe5";
    let wif = "L1aW4aubDFB7yfras2S1mN3bqg9nwySY8nkoLmJebSLD5BWv3ENZ";
    for secret in [
        nsec,
        &nsec.to_uppercase(),
        wif,
        &"0123".repeat(12),
        "-----BEGIN PGP PRIVATE KEY BLOCK-----",
        "ur:crypto-seed/oeadgdstaslplabghydrpfmkbggufgludprfgmaotpiecffltnlpqdenos",
    ] {
        assert!(secret_piece(&c, secret), "{secret}");
        assert!(secret_piece(&c, &format!("key: {secret}")), "{secret}");
    }
    for public in [
        "npub10elfcs4fr0l0r8af98jlmgdh9c8tcxjvz9qkw038js35mp4dma8qzvjptg",
        "f4184fc596403b9d638783cf57adfe4c75c605f6356fbc91338530e9831e9e16",
        "nsec1 is my other key",
        "Savings",
    ] {
        assert!(!secret_piece(&c, public), "{public}");
    }
}

/// Invariant: Twelve words in a row of one list are a seed's, over however many lines and whatever their checksum, and eleven are not.
/// Regression: An Electrum seed, an aezeed or a seed with a word wrong beside an account key was read past, and the file held as public.
/// Owner: domain
#[test]
fn twelve_words_of_a_list_in_a_row_are_a_seeds() {
    use faraday_intake::seed_run;
    let words =
        "wild father tree among universe such mobile favorite target dynamic credit identify";
    assert!(seed_run(core::iter::once(words)));
    assert!(seed_run(words.split(' ')));
    assert!(!seed_run(words.split(' ').skip(1)));
}
