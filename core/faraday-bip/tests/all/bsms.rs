//! BIP 129's own records, read out of the specification text under
//! `tools/vectors/bip129/`, plus the two things a device does with
//! them: writing its own key record, and reading a wallet that arrives
//! as a BSMS descriptor record rather than as a coordinator config.

use faraday_bip::bip39::{Language, Mnemonic};
use faraday_bip::bsms::{self, DescriptorRecord, SignerRecord};
use faraday_bip::keys::{MasterKey, MultisigScriptType, Network};
use faraday_bip::multisig_config;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;

const BIP129: &str = include_str!("../../../../tools/vectors/bip129/bip-0129.mediawiki");

/// Every `<pre>` block of the specification, which is where it writes
/// its example files.
fn blocks() -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = BIP129;
    while let Some(start) = rest.find("<pre>") {
        let after = &rest[start + 5..];
        let Some(end) = after.find("</pre>") else {
            break;
        };
        out.push(after[..end].to_string());
        rest = &after[end + 6..];
    }
    out
}

/// The records of one round: the example files with that many lines.
fn records(lines: usize) -> Vec<String> {
    blocks()
        .into_iter()
        .filter(|b| b.starts_with("BSMS 1.0") && b.lines().count() == lines)
        .collect()
}

/// Invariant: Every BIP 129 key record the specification writes over an extended key is read, its signature holds and it is written back as it was.
/// Regression: The signed message is built from other lines than BIP 129 names, so a genuine record fails or a changed one passes.
/// Owner: domain
/// The specification's nine key records: one pair made with plain
/// public keys, and seven made with extended keys.
#[test]
fn every_key_record_the_bip_writes_is_read_and_its_signature_holds() {
    let records = records(5);
    assert_eq!(records.len(), 9, "the BIP writes nine key records");
    let mut verified = 0;
    for text in &records {
        let key = text.lines().nth(2).unwrap();
        // A record whose key is a plain public key names no extended
        // key, so it is not a wallet this device can derive from.
        if !key.contains("xpub") {
            assert_eq!(SignerRecord::parse(text), Err(bsms::Error::Key), "{key}");
            continue;
        }
        let record = SignerRecord::parse(text).expect(text);
        record.verify().expect(text);
        assert_eq!(record.to_text().as_str(), *text);
        assert!(record.description.ends_with(" key"));
        verified += 1;
    }
    assert_eq!(verified, 7);
}

/// Invariant: A BIP 129 key record whose description, token or key changed after it was signed does not verify.
/// Regression: The signature is checked over part of the record, so a record with another key keeps a valid signature.
/// Owner: domain
/// A signature of anything but these exact four lines does not hold:
/// the description, the token and the key are all inside it.
#[test]
fn a_key_record_changed_after_signing_does_not_verify() {
    let text = records(5)
        .into_iter()
        .find(|t| t.contains("xpub"))
        .expect("an extended-key record");
    for (from, to) in [
        ("Signer 1 key", "Signer 2 key"),
        ("Signer 2 key", "Signer 1 key"),
        ("\n00\n", "\na54044308ceac9b7\n"),
    ] {
        if !text.contains(from) {
            continue;
        }
        let record = SignerRecord::parse(&text.replace(from, to)).expect("still a record");
        assert_eq!(record.verify(), Err(bsms::Error::Signature));
    }
}

/// Invariant: Every BIP 129 descriptor record the specification writes over extended keys reads as its wallet, on mainnet, with its stated first receive address.
/// Regression: A descriptor record is read with other chains or another network, so its wallet is not the one its address belongs to.
/// Owner: domain
/// The specification's four descriptor records: one over plain public
/// keys, three over extended keys. Each states its wallet's own first
/// receive address, which is the check the BIP is built around.
#[test]
fn every_descriptor_record_the_bip_writes_is_its_wallet_and_its_first_address() {
    let c = Compute::unchecked();
    let records = records(4);
    assert_eq!(records.len(), 4, "the BIP writes four descriptor records");
    let mut read = 0;
    for text in &records {
        let descriptor = text.lines().nth(1).unwrap();
        if !descriptor.contains("xpub") {
            assert!(DescriptorRecord::parse(&c, text).is_err(), "{descriptor}");
            continue;
        }
        let record = DescriptorRecord::parse(&c, text).expect(text);
        assert_eq!(record.network, Network::Mainnet);
        assert_eq!(record.paths, ["/0/*", "/1/*"]);
        // The BIP writes a hardened step `'`; the wallet writes `h`.
        assert_eq!(record.to_text().as_str(), text.replace('\'', "h"));
        assert!(record.holds(&record.policy.keys()[0]));
        read += 1;
    }
    assert_eq!(read, 3);
}

/// Invariant: A BIP 129 descriptor record whose first address is not its wallet's is refused.
/// Regression: The record's address is not derived and compared, so a record pairing one wallet with another's address is read.
/// Owner: domain
/// The wallet's first address is what a person compares out loud, so a
/// record carrying any other address is refused.
#[test]
fn a_descriptor_record_stating_another_address_is_refused() {
    let c = Compute::unchecked();
    let text = records(4)
        .into_iter()
        .find(|t| t.contains("/0/*,/1/*"))
        .expect("a template record");
    let address = text.lines().nth(3).unwrap();
    let other = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4";
    assert_eq!(
        DescriptorRecord::parse(&c, &text.replace(address, other)),
        Err(bsms::Error::FirstAddress)
    );
    assert_eq!(
        DescriptorRecord::parse(&c, &text.replace(address, "not an address")),
        Err(bsms::Error::Address)
    );
}

/// Invariant: An encrypted BIP 129 record is refused as encrypted, not as malformed.
/// Regression: The encrypted form is read as plain text and refused for another reason.
/// Owner: domain
/// The encrypted form is hex of a MAC and a ciphertext. The device
/// cannot decrypt it, and says which thing it is rather than calling it
/// malformed.
#[test]
fn an_encrypted_record_is_refused_as_encrypted() {
    let c = Compute::unchecked();
    let blob = blocks()
        .into_iter()
        .find(|b| b.len() > 400 && b.bytes().all(|c| c.is_ascii_hexdigit()))
        .expect("an encrypted example file");
    assert_eq!(SignerRecord::parse(&blob), Err(bsms::Error::Encrypted));
    assert_eq!(
        DescriptorRecord::parse(&c, &blob),
        Err(bsms::Error::Encrypted)
    );
}

/// Invariant: A BSMS record of any version but 1.0 is refused, and only a record's own shape is taken for a record.
/// Regression: The version line is not checked, so a record of another version is read by 1.0's rules.
/// Owner: domain
#[test]
fn a_record_of_another_version_is_refused() {
    let text = records(5).into_iter().next().unwrap();
    assert_eq!(
        SignerRecord::parse(&text.replace("BSMS 1.0", "BSMS 2.0")),
        Err(bsms::Error::Version)
    );
    assert!(!bsms::looks_like_record("Name: Demo\nPolicy: 2 of 2\n"));
    assert!(bsms::is_signer_record(&text));
    assert!(!bsms::is_signer_record(
        &records(4).into_iter().next().unwrap()
    ));
}

const KEYS: [&str; 3] = [
    "xpub6ErVmcYYHmavsMgxEcTZyzN5sqth1ZyRpFNJC26ij1wYGC2SBKYrgt9yariSbn7HLRoZUvhUhmPfsRTPrdhhGFscpPZzmch6UTdmRP1aZUj",
    "xpub6Du5Jn6eYZE96ccmAc1ZTFPzdnzrvqfG4mpamDun2qZYKywoiQJMCbS3kWWMr6U3XW6s125RLsaPABWgv2yA749ieaMe67FxkTjMsbcxCch",
    "xpub6Ex81KopPkEt9hJiWHabYy8LNsSR4A7sUQoFBk9dR8XxHrr4p9HrYWN3NCf5uwfopHnQkCG7FYnZMztKbtRtbh6tzZC4xtHPbmVVxRSN7ic",
];
const FINGERPRINTS: [&str; 3] = ["793cc70b", "b3118e52", "842bd2ed"];

/// Invariant: A wallet arriving as a coordinator config and as a BSMS descriptor record is one wallet, with one descriptor and one checksum.
/// Regression: The two readers write the wallet differently, so a person comparing two devices set up by different routes sees two wallets.
/// Owner: domain
/// The same 2-of-3 arriving as a coordinator config and as a BSMS
/// descriptor record is one wallet: the same keys, the same descriptor
/// and the same checksum, so a person comparing two devices that were
/// set up by different routes sees one thing.
#[test]
fn a_bsms_wallet_is_the_same_wallet_as_its_coordinator_config_twin() {
    let c = Compute::unchecked();
    let mut config =
        String::from("Name: Demo\nPolicy: 2 of 3\nFormat: P2WSH\nDerivation: m/48'/0'/0'/1'\n\n");
    for (fp, key) in FINGERPRINTS.iter().zip(KEYS) {
        config.push_str(&format!("{fp}: {key}\n"));
    }
    let from_config = multisig_config::parse(&c, &config).expect("the coordinator's config");

    let address = from_config
        .address_at(&c, Network::Mainnet, false, 0)
        .unwrap();
    let record = format!(
        "BSMS 1.0\n{}\n/0/*,/1/*\n{address}",
        &*from_config.to_descriptor_template()
    );
    let from_bsms = DescriptorRecord::parse(&c, &record).expect("the coordinator's BSMS record");

    assert_eq!(from_bsms.policy, from_config);
    assert_eq!(from_bsms.policy.to_text(), from_config.to_text());
    assert_eq!(from_bsms.policy.checksum(), from_config.checksum());
    assert_eq!(from_bsms.to_text().as_str(), record);
}

/// Invariant: A BSMS descriptor record whose paths line disagrees with its descriptor is refused, and a template with no path restrictions reads as the receive and change chains.
/// Regression: The paths line is not compared with the descriptor, so a record stating two different wallets is read as one of them.
/// Owner: domain
/// A descriptor with no template that names derivation paths states
/// two different wallets and is refused, as are paths other than the
/// receive and change chains. A template (`/**` on every key) that says
/// it has no path restrictions, which the BIP does not define, is read
/// as the receive and change chains, as Sparrow writes and reads it: the
/// owner's decision (`docs/DECISIONS.md` F64), where upstream refused it.
#[test]
fn a_descriptor_record_whose_paths_and_template_disagree_is_refused() {
    let c = Compute::unchecked();
    let text = records(4)
        .into_iter()
        .find(|t| t.contains("/0/*,/1/*"))
        .expect("a template record");
    let read = DescriptorRecord::parse(&c, &text).unwrap();
    let unrestricted =
        DescriptorRecord::parse(&c, &text.replace("/0/*,/1/*", "No path restrictions")).unwrap();
    assert_eq!(unrestricted, read);
    let template = text.lines().nth(1).unwrap();
    let untemplated = text.replace(template, &read.policy.to_descriptor());
    assert!(
        DescriptorRecord::parse(
            &c,
            &untemplated.replace("/0/*,/1/*", "No path restrictions")
        )
        .is_ok()
    );
    assert_eq!(
        DescriptorRecord::parse(&c, &untemplated),
        Err(bsms::Error::Paths)
    );
    assert_eq!(
        DescriptorRecord::parse(&c, &text.replace("/0/*,/1/*", "/0/*,/1/*,/2/*")),
        Err(bsms::Error::Paths)
    );
}

const ABANDON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// Invariant: The BIP 129 key record this device writes for its multisig account parses back, verifies and names the account's key.
/// Regression: The record is signed with another key than the account node's, so the coordinator refuses it.
/// Owner: domain
/// The record this device writes for one of its own multisig account
/// keys is a record the other side reads: it parses back, its signature
/// holds against the key it names, and that key is the account's.
#[test]
fn the_record_this_device_writes_parses_back_and_verifies() {
    let c = Compute::unchecked();
    let mnemonic = Mnemonic::parse(&c, Language::English, ABANDON).unwrap();
    let master = MasterKey::from_seed(&c, &mnemonic.to_seed(&c, b"").unwrap(), Network::Mainnet);
    let account = master
        .multisig_account_xpub(&c, MultisigScriptType::NativeSegwit, 0)
        .unwrap();
    let derived = master.derive(&c, account.path());

    let written = bsms::signer_record(
        master.secp(),
        &account,
        derived.secret_key(),
        bsms::NO_ENCRYPTION,
        "Faraday key",
    )
    .expect("a record for this account");

    let text = written.to_text();
    assert!(
        text.starts_with("BSMS 1.0\n00\n[73c5da0a/48h/0h/0h/2h]xpub"),
        "{}",
        text.as_str()
    );
    let read = SignerRecord::parse(&text).expect("what it wrote");
    assert_eq!(read, written);
    read.verify().expect("its own signature");
    assert_eq!(read.key.xpub(), account.xpub());

    // The coordinator puts that key into the wallet, and the wallet
    // that comes back names this key whole.
    let policy =
        WalletPolicy::from_parts(&c, "wsh(sortedmulti(1,@0/**))", &[&read.key.key_text()]).unwrap();
    let address = policy.address_at(&c, Network::Mainnet, false, 0).unwrap();
    let back = DescriptorRecord::parse(
        &c,
        &format!(
            "BSMS 1.0\n{}\n/0/*,/1/*\n{address}",
            &*policy.to_descriptor_template()
        ),
    )
    .expect("the descriptor record");
    assert!(back.holds(&read.key));
}

/// Invariant: A multisig account at BIP-87's path writes a BIP 129 key record of its own: it names the account's origin at m/87h/0h/account h, parses back, and its signature holds against that key.
/// Regression: A multisig wallet at BIP-87's path gave no signed BIP 129 key record (main 7299afb3b).
/// Owner: domain
#[test]
fn a_record_is_written_for_an_account_at_bip_87s_path() {
    let c = Compute::unchecked();
    let mnemonic = Mnemonic::parse(&c, Language::English, ABANDON).unwrap();
    let master = MasterKey::from_seed(&c, &mnemonic.to_seed(&c, b"").unwrap(), Network::Mainnet);
    let written = master
        .with_multisig_account_secret_at(
            &c,
            MultisigScriptType::NativeSegwit,
            0,
            true,
            |secret, view| {
                bsms::signer_record(
                    master.secp(),
                    view,
                    secret,
                    bsms::NO_ENCRYPTION,
                    "Faraday key",
                )
            },
        )
        .expect("the account")
        .expect("a record for this account");
    let text = written.to_text();
    assert!(
        text.starts_with("BSMS 1.0\n00\n[73c5da0a/87h/0h/0h]xpub"),
        "{}",
        text.as_str()
    );
    let read = SignerRecord::parse(&text).expect("what it wrote");
    read.verify().expect("its own signature");
}

/// Invariant: A BIP 129 key record with a description over eighty characters, or a token that is neither `00` nor a nonce, is refused when written and when read.
/// Regression: A limit is checked on reading alone, so this device writes a record other devices refuse.
/// Owner: domain
/// A description longer than the eighty characters the BIP allows, and
/// a token that is neither `00` nor a nonce, are refused on the way in
/// and on the way out.
#[test]
fn a_record_outside_the_bips_limits_is_refused() {
    let c = Compute::unchecked();
    let mnemonic = Mnemonic::parse(&c, Language::English, ABANDON).unwrap();
    let master = MasterKey::from_seed(&c, &mnemonic.to_seed(&c, b"").unwrap(), Network::Mainnet);
    let account = master
        .multisig_account_xpub(&c, MultisigScriptType::NativeSegwit, 0)
        .unwrap();
    let derived = master.derive(&c, account.path());
    let write = |token: &str, description: &str| {
        bsms::signer_record(
            master.secp(),
            &account,
            derived.secret_key(),
            token,
            description,
        )
    };
    assert_eq!(write("0", "fine"), Err(bsms::Error::Token));
    assert_eq!(write("zz", "fine"), Err(bsms::Error::Token));
    assert_eq!(
        write("a54044308ceac9b7", "fine").map(|r| r.token),
        Ok(faraday_text::Text::of("a54044308ceac9b7"))
    );
    assert_eq!(write("00", &"x".repeat(81)), Err(bsms::Error::Description));

    let text = records(5)
        .into_iter()
        .find(|t| t.contains("xpub"))
        .expect("an extended-key record");
    let long = text.replace("Signer 1 key", &"x".repeat(81));
    assert_eq!(SignerRecord::parse(&long), Err(bsms::Error::Description));
}

/// One of Sparrow's BIP 129 records (`tools/vectors/interop/sparrow/bsms/`,
/// from Sparrow's own test suite).
fn sparrow(n: u32) -> String {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tools/vectors/interop/sparrow/bsms"
    );
    std::fs::read_to_string(format!("{dir}/multisig-{n}.bsms")).unwrap()
}

/// Invariant: Sparrow's records with an upper-case bech32 address or a template with no path restrictions read as the wallet of the same record written the BIP's way.
/// Regression: A bech32 address is compared as text, so Sparrow's record of a good wallet is refused.
/// Owner: domain
/// Two records Sparrow writes and reads: an address all in upper case,
/// which BIP 173 has a reader take as the same address, and a template
/// whose paths line says `No path restrictions`, read as the receive and
/// change chains (the owner's decision, `docs/DECISIONS.md` F64). Each is
/// the wallet of the record written the BIP's way, at its first address.
#[test]
fn sparrows_upper_case_and_unrestricted_template_records_are_their_wallet() {
    let c = Compute::unchecked();
    let four = sparrow(4);
    let upper = four.lines().nth(3).unwrap().trim();
    let plain = DescriptorRecord::parse(&c, &four.replace(upper, &upper.to_lowercase())).unwrap();
    for n in [4, 6] {
        let r = DescriptorRecord::parse(&c, &sparrow(n)).unwrap_or_else(|e| panic!("{n}: {e:?}"));
        assert_eq!(r.policy, plain.policy, "{n}");
        assert_eq!(r.paths, ["/0/*", "/1/*"], "{n}");
        assert_eq!(
            r.first_address,
            "bc1qrgc6p3kylfztu06ysl752gwwuekhvtfh9vr7zg43jvu60mutamcsv948ej"
        );
        assert_eq!(r.to_text(), plain.to_text());
    }
    // "No path restrictions" beside a descriptor that is no template
    // stays what the BIP defines.
    let r = DescriptorRecord::parse(&c, &sparrow(6)).unwrap();
    let descriptor = r.policy.to_descriptor();
    let untemplated = format!(
        "BSMS 1.0\n{}\nNo path restrictions\n{}\n",
        &*descriptor,
        r.first_address.as_str()
    );
    assert_eq!(
        DescriptorRecord::parse(&c, &untemplated).map(|r| r.paths),
        Ok(Vec::new())
    );
}

/// Invariant: The BSMS records Sparrow's own tests refuse are refused, each for its reason.
/// Regression: A record Sparrow refuses is read here, so two coordinators disagree on one wallet.
/// Owner: domain
/// What Sparrow itself refuses stays refused, each for its reason.
#[test]
fn the_records_sparrow_refuses_are_refused() {
    let c = Compute::unchecked();
    use bsms::Error::{Address, FirstAddress, Lines, Paths, Policy};
    use faraday_bip::policy::Error::Derivation;
    for (n, why) in [
        (5, Paths),
        (7, Lines),
        (9, Policy(Derivation)),
        (11, Policy(Derivation)),
        (13, Policy(Derivation)),
        (14, Lines),
        (15, FirstAddress),
        (16, Paths),
        (17, Address),
    ] {
        assert_eq!(DescriptorRecord::parse(&c, &sparrow(n)), Err(why), "{n}");
    }
}

/// Invariant: A BSMS descriptor record whose base58 first address is written in another case is refused.
/// Regression: The first address is compared as text folded to one case, so a base58 address of another case passes as the wallet's (main d89080ffc)
/// Owner: domain
/// A base58 address's case is part of it: one written in another case
/// is not the record's address, and the record is refused.
#[test]
fn a_base58_address_in_another_case_is_refused() {
    let c = Compute::unchecked();
    let text = sparrow(3);
    let address = text.lines().nth(3).unwrap().trim();
    assert!(!address.starts_with("bc1"), "{address}");
    let r = DescriptorRecord::parse(&c, &text).unwrap();
    assert_eq!(r.first_address, address);
    for changed in [address.to_uppercase(), address.to_lowercase()] {
        assert!(
            DescriptorRecord::parse(&c, &text.replace(address, &changed)).is_err(),
            "{changed}"
        );
    }
}
