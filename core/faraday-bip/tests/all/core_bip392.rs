//! BIP-392's key expressions and descriptor, and the strings BIP-321 and
//! BIP-353 wrap a silent payment address in (`tools/vectors/bip392/`).
//! BIP-392's "Test Vectors" section reads "TBD" and its examples elide the
//! payload, so what is read from the texts is the human-readable parts,
//! the descriptor and URI forms and the owner name, written over a key
//! and an address of the BIP-352 vectors.

use faraday_bip::bitcoin::secp256k1::{Secp256k1, SecretKey};
use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::silent::{self, Receiver};

const BIP392: &str = include_str!("../../../../tools/vectors/bip392/bip-0392.mediawiki");
const BIP321: &str = include_str!("../../../../tools/vectors/bip392/bip-0321.mediawiki");
const BIP353: &str = include_str!("../../../../tools/vectors/bip392/bip-0353.mediawiki");

/// What the section `title` of a mediawiki file holds, to the next
/// section.
fn section<'a>(text: &'a str, title: &str) -> &'a str {
    let head = format!("=={title}==");
    let from = text.find(&head).unwrap_or_else(|| panic!("{title}")) + head.len();
    let rest = &text[from..];
    rest.find("\n==").map_or(rest, |end| &rest[..end]).trim()
}

fn hex_key(hex: &str) -> [u8; 32] {
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap();
    }
    out
}

/// Invariant: A scan key, a descriptor, a URI and a record are written as BIP-392, BIP-321 and BIP-353 write them, and BIP-392 still publishes no test vectors.
/// Regression: A human-readable part, a key origin or an owner name written differently from the BIP's; a vector newly published in BIP-392 going unread.
/// Owner: domain
#[test]
fn silent_payment_strings_are_written_as_the_bips_write_them() {
    assert_eq!(
        section(BIP392, "Test Vectors"),
        "TBD",
        "BIP-392 now publishes test vectors: read them here"
    );
    // The human-readable part the BIP names for the scan key on
    // mainnet, and the example forms of the descriptor.
    assert!(
        BIP392.contains("The human-readable part \"spscan\" for mainnet, \"tspscan\" for testnets")
    );
    let secp = Secp256k1::new();
    let scan = SecretKey::from_slice(&hex_key(
        "0f694e068028a717f8af6b9411f9a133dd3565258714cc226594b34db90c1f2c",
    ))
    .unwrap();
    let spend = SecretKey::from_slice(&hex_key(
        "9d6ad855ce3417ef84e836892e5a56392bfba05fa5d97ccea30e266f540e08b3",
    ))
    .unwrap();
    let receiver = Receiver::new(scan, spend.public_key(&secp), Network::Mainnet);
    let key = receiver.scan_key_text().unwrap();
    assert!(key.as_str().starts_with("spscan1q"));
    let testnet = Receiver::new(scan, spend.public_key(&secp), Network::Testnet);
    assert!(
        testnet
            .scan_key_text()
            .unwrap()
            .as_str()
            .starts_with("tspscan1q")
    );

    let plain = "<tt>sp(spscan1q...)</tt>";
    let origin = "<tt>sp([deadbeef/352h/0h/0h]spscan1q...)</tt>";
    assert!(BIP392.contains(&format!(
        "* {plain} - Using spscan encoded key (watch-only)"
    )));
    assert!(BIP392.contains(&format!("* {origin} - With key origin")));
    let template = |form: &str| {
        form.trim_start_matches("<tt>")
            .trim_end_matches("</tt>")
            .replace("spscan1q...", key.as_str())
    };
    assert_eq!(receiver.descriptor(None).unwrap().as_str(), template(plain));
    assert_eq!(
        receiver
            .descriptor(Some((Fingerprint([0xde, 0xad, 0xbe, 0xef]), 0)))
            .unwrap()
            .as_str(),
        template(origin)
    );

    // BIP-321's `sp` parameter, over a real address in place of the
    // BIP's placeholder.
    let address = receiver.address(&secp).unwrap();
    let example = "bitcoin:?sp=sp1qsilentpayment";
    assert!(BIP321.lines().any(|l| l.trim() == example));
    assert_eq!(
        silent::uri(address.as_str()).unwrap().as_str(),
        example.replace("sp1qsilentpayment", address.as_str())
    );

    // BIP-353's owner name, `user.user._bitcoin-payment.domain`.
    assert!(BIP353.contains("</code>.user._bitcoin-payment.<code>domain</code>"));
    let record = silent::dns_record("matt", "example.com", address.as_str()).unwrap();
    assert!(
        record
            .as_str()
            .starts_with("matt.user._bitcoin-payment.example.com. ")
    );
    assert!(
        record
            .as_str()
            .ends_with(&format!("\"bitcoin:?sp={}\"", address.as_str()))
    );
}
