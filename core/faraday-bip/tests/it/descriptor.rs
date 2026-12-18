//! A descriptor text's checksum verdict (BIP-380's published cases are in
//! `core_addresses`) and the facts read from its keys.

use faraday_bip::descriptor::{descriptor_checksum, verify_checksum};

fn checksum(desc: &str) -> String {
    String::from_utf8(descriptor_checksum(desc).unwrap().to_vec()).unwrap()
}

/// Invariant: A descriptor text with a second `#` is no descriptor, even when the checksum after the last one is the right one for all before it.
/// Regression: The checksum is split off at the first `#`, so a text with a second one is taken where Bitcoin Core refuses it.
/// Owner: domain
#[test]
fn a_descriptor_with_a_second_hash_sign_is_refused() {
    // Bitcoin Core: "Multiple '#' symbols".
    let junk = "raw(deadbeef)#junk";
    let sum = descriptor_checksum(junk).expect("`#` is in the charset");
    let text = format!("{junk}#{}", String::from_utf8(sum.to_vec()).expect("ascii"));
    assert!(!verify_checksum(&text));
}

/// Invariant: A descriptor's keys are counted by whether each states where it comes from (a master key being its own origin) and by network, and a text that is no descriptor has no facts.
/// Regression: The master-key test or the network count is dropped, so a master key reads as a key of unknown origin or a test key as a main one.
/// Owner: domain
/// What `key_facts` says of a descriptor's keys: Bitcoin Core writes a
/// master key's descriptor with no brackets, and that key is its own origin.
#[test]
fn key_facts_say_which_keys_have_an_origin_and_of_which_network() {
    use faraday_bip::descriptor::key_facts;
    use faraday_crypto::work::Compute;
    let c = Compute::unchecked();
    let tpub = "tpubDDdxeK56gpJTxGcCbxZFWUrM9YMqGsW9xJCNxozZBATiW2ConR2Cf7EzxHA2SyN5Eb9wZxqcphbaYWyQLsa1nogJu3zeYehQJcivKjWevAP";
    let master = "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";

    let with = key_facts(&c, &format!("wpkh([17746d02/84h/1h/0h]{tpub}/0/*)")).unwrap();
    assert_eq!(
        (with.keys, with.without_origin, with.main, with.test),
        (1, 0, 0, 1)
    );
    let without = key_facts(&c, &format!("wpkh({tpub}/0/*)")).unwrap();
    assert_eq!((without.keys, without.without_origin), (1, 1));
    let top = key_facts(&c, &format!("wpkh({master}/0/*)")).unwrap();
    assert_eq!(
        (top.keys, top.without_origin, top.main, top.test),
        (1, 0, 1, 0)
    );
    assert!(key_facts(&c, "wpkh(nothing)").is_none());
}

/// Invariant: A depth-0 key with a parent fingerprint or a child number counts as a key with no origin.
/// Regression: A master key is told by its depth alone, so BIP 32's invalid depth-0 keys read as their own origin.
/// Owner: domain
/// BIP 32 test vector 5 says a depth-0 key with a parent fingerprint or a
/// child number is invalid: such a key is not a master key and carries no
/// origin of its own.
#[test]
fn a_depth_zero_key_with_a_parent_or_an_index_has_no_origin() {
    use faraday_bip::descriptor::key_facts;
    use faraday_crypto::work::Compute;
    let c = Compute::unchecked();
    let invalid = include_str!("../../../../tools/vectors/bip32/invalid-keys.txt");
    let mut seen = 0;
    for line in invalid.lines().filter(|l| l.starts_with("xpub")) {
        let (key, why) = line.split_once(' ').expect("key then reason");
        if !why.starts_with("zero depth") {
            continue;
        }
        let facts = key_facts(&c, &format!("wpkh({key}/0/*)")).expect("reads");
        assert_eq!(facts.without_origin, 1, "{why}");
        seen += 1;
    }
    assert_eq!(seen, 2);
}

/// Invariant: A descriptor whose checksum starts with the letters of a private key still reads as a descriptor.
/// Regression: The private-key screen looks at the whole text, checksum included, and refuses a public descriptor.
/// Owner: domain
/// A wallet's descriptor whose checksum happens to start with the letters
/// of a private key still reads: only its body is looked at for one.
#[test]
fn a_checksum_starting_like_a_private_key_still_reads() {
    use faraday_bip::descriptor::reads_as_descriptor;
    use faraday_crypto::work::Compute;
    let body = "wpkh([73c5da0a/84h/0h/1256090h]xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/<0;1>/*)";
    assert_eq!(checksum(body), "tprvgjmv");
    assert!(reads_as_descriptor(
        &Compute::unchecked(),
        &format!("{body}#tprvgjmv")
    ));
}
