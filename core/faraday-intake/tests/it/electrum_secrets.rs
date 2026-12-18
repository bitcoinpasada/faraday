//! What an Electrum wallet file says of a secret when it names a field twice, and what the
//! single-key reader makes of Coldcard's oldest file for Wasabi.

use crate::common::{interop, parse};
use faraday_intake::single_key;
use faraday_intake::wallet::holds_secret;

const WORDS: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// Invariant: An Electrum file holds a secret when any copy of a secret field is filled, in any keystore the text holds: a field, a keystore or a cosigner named twice, a cosigner beside a single keystore or past a gap in the numbering.
/// Regression: A field named twice makes the secret scan give up on the file, or it reads only the keystores Electrum would, so a file with a seed is called public.
/// Owner: domain
#[test]
fn an_electrum_file_naming_a_field_twice_still_holds_its_secret() {
    let filled = format!(r#"{{"seed":"{WORDS}"}}"#);
    for file in [
        format!(r#"{{"wallet_type":"standard","keystore":{{"seed":"{WORDS}","seed":""}}}}"#),
        format!(r#"{{"wallet_type":"standard","keystore":{filled},"keystore":{{}}}}"#),
        format!(r#"{{"wallet_type":"2of2","x1/":{filled},"x1/":{{}},"x2/":{{}}}}"#),
        format!(r#"{{"wallet_type":"standard","keystore":{{}},"x1/":{filled}}}"#),
        format!(r#"{{"wallet_type":"2of2","x1/":{{}},"x3/":{filled}}}"#),
    ] {
        assert!(holds_secret(&file), "{file}");
    }
}

/// Invariant: Coldcard's file for Wasabi from firmware 2.1.0, or from a firmware that names none, reads with its fingerprint's bytes reversed, as that firmware wrote them.
/// Regression: The reversal is dropped or applied to every firmware, so an old file's wallet is placed under another seed.
/// Owner: domain
#[test]
fn an_old_coldcard_file_for_wasabi_reads_its_fingerprint_reversed() {
    let current = interop("bluewallet/coldcardmk4-wasabi.json");
    let want = single_key::read(&parse(&current)).unwrap().unwrap();
    let reversed = current.replace("086EE178", "78E16E08");
    for old in [
        reversed.replace("\"5.2.2\"", "\"2.1.0\""),
        reversed.replace("\"ColdCardFirmwareVersion\": \"5.2.2\", ", ""),
    ] {
        assert_eq!(
            single_key::read(&parse(&old)).unwrap().unwrap(),
            want,
            "{old}"
        );
    }
}
