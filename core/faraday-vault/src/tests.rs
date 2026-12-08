use alloc::vec;

use super::records::{Fault, Record, field, kind};
use super::*;

/// A token for the tests' key work (`docs/COMPUTE.md` §3), counting
/// nothing: faraday-core's `testkit::compute` is out of this crate's
/// reach. Cheap.
#[expect(
    clippy::disallowed_methods,
    reason = "a mint: faraday-vault's tests, which cannot reach faraday-core's testkit"
)]
pub(crate) fn compute() -> faraday_crypto::work::Compute {
    faraday_crypto::work::Compute::new(faraday_crypto::work::Hooks {
        count: |_| {},
        stop: || false,
        progress: |_, _| {},
    })
}

fn abandon() -> faraday_bip::bip39::Mnemonic {
    faraday_bip::bip39::Mnemonic::parse(
        &compute(),
        faraday_bip::bip39::Language::English,
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
    )
    .unwrap()
}

/// Invariant: a record of any listed type is accepted, and its words, load-at-unlock flag and text read back as put in.
/// Regression: a record type was refused or read back changed, so a vault lost or altered what it held.
/// Owner: domain
///
/// Records of every type the rules list are accepted, and what is read
/// from them (words, the load-at-unlock flag, text) is what was put in.
#[test]
fn records_of_every_type_are_accepted_and_read_back() {
    let words = abandon();
    let sheet = crate::layouts::sheet_payload(b"wpkh(...)", b"Savings", b"").unwrap();
    let all = vec![
        Record::new(kind::SLOT_LABEL).with(field::LABEL, b"Main"),
        Record::new(kind::KEY)
            .with(field::KEY, &records::words_payload(&words))
            .with(field::KEY_LABEL, b"Test")
            .with(field::KEY_FLAGS, &[records::NO_LOAD_AT_UNLOCK]),
        Record::new(kind::WALLET)
            .with(field::WALLET, b"wpkh(@0/**)")
            .with(field::WALLET_NAME, b"Spending")
            .with(field::WALLET_FLAGS, &[records::NO_LOAD_AT_UNLOCK]),
        Record::new(kind::NOTE).with(field::NOTE, "Recovery codes · ünïcode".as_bytes()),
        Record::new(kind::SHEET).with(field::SHEET, &sheet),
        Record::new(kind::ENTRY)
            .with(field::TITLE, b"Email")
            .with(field::TOTP, b"otpauth://totp/x?secret=AB"),
        Record::new(kind::GPG)
            .with(1, &[1; 32])
            .with(2, &[0; 4])
            .with(5, b"A <a@b>")
            .with(5, b"B <b@c>"),
        Record::new(kind::SECURE_BOOT)
            .with(1, &[2; 16])
            .with(3, &[0x30, 0]),
        Record::new(kind::ROUND)
            .with(1, &[2])
            .with(2, &[3; 32])
            .with(3, &[4; 4])
            .with(4, &[5; 10]),
        Record::new(kind::AMOUNTS)
            .with(1, &[6; 32])
            .with(2, &[0; 8])
            .with(2, &[1; 8]),
    ];
    for r in &all {
        assert_eq!(r.check(), Ok(()), "type {}", r.kind);
    }
    assert_eq!(records::words_of(&all[1]).unwrap().word_count(), 12);
    // A key and a wallet set not to load at unlock read back so; one
    // with no flags loads.
    assert!(!records::loads_at_unlock(&all[1]));
    assert!(!records::loads_at_unlock(&all[2]));
    let mut wallet = all[2].duplicate();
    records::set_loads_at_unlock(&mut wallet, true);
    assert!(wallet.field(field::WALLET_FLAGS).is_none());
    assert!(records::loads_at_unlock(&wallet));
    assert_eq!(all[3].text(field::NOTE), Some("Recovery codes · ünïcode"));
    assert_eq!(all[6].fields.iter().filter(|f| f.number == 5).count(), 2);
}

/// Invariant: a record of a type no build knows, or without a required field, is refused.
/// Regression: an unknown type (the retired 12 among them) or a record missing a field was accepted into a vault.
/// Owner: domain
///
/// A type no build knows is refused, the retired type 12 (an APK signing
/// key) among them, and so is a record without a required field.
#[test]
fn an_unknown_type_and_a_missing_field_are_refused() {
    assert_eq!(
        Record::new(42).with(1, &[1]).check(),
        Err(Fault::UnknownType(42))
    );
    assert_eq!(
        Record::new(12).with(1, &[1]).check(),
        Err(Fault::UnknownType(12))
    );
    assert_eq!(
        Record::new(kind::ENTRY)
            .with(field::USERNAME, b"me")
            .check(),
        Err(Fault::Missing(kind::ENTRY, 1))
    );
}

/// Invariant: a wallet share record without its text is refused.
/// Regression: a wallet share with no text was accepted and a backup held nothing to restore.
/// Owner: domain
///
/// A wallet share (type 13) holds every field; one without its text is
/// refused (`docs/BACKUP-FLOW.md` §15.6).
#[test]
fn a_wallet_share_without_its_text_is_refused() {
    let whole = Record::new(kind::WALLET_SHARE)
        .with(field::SHARE, b"wsh(sortedmulti(2,A,B))")
        .with(field::SHARE_WALLET_NAME, b"Savings")
        .with(field::SHARE_NUMBER, &[1])
        .with(field::SHARE_OF, &[3])
        .with(field::SHARE_WALLET, b"wsh(sortedmulti(2,A,B,C))");
    assert_eq!(whole.check(), Ok(()));
    let no_text = Record::new(kind::WALLET_SHARE)
        .with(field::SHARE_NUMBER, &[1])
        .with(field::SHARE_OF, &[3]);
    assert_eq!(no_text.check(), Err(Fault::Missing(kind::WALLET_SHARE, 1)));
}

/// Invariant: a passphrase record without its passphrase is refused.
/// Regression: a passphrase record with no passphrase was accepted and a restore asked for one that was never kept.
/// Owner: domain
///
/// A passphrase kept on its own (type 14) holds the fingerprint of its
/// key and the passphrase; one without its passphrase, or with a
/// fingerprint of another length, is refused (`docs/BACKUP-FLOW.md`
/// §17.12 item 4).
#[test]
fn a_passphrase_record_without_its_passphrase_is_refused() {
    let whole = Record::new(kind::PASSPHRASE)
        .with(field::PASSPHRASE_KEY, &[0x9a, 0x6a, 0x25, 0x80])
        .with(field::PASSPHRASE, b"TREZOR");
    assert_eq!(whole.check(), Ok(()));
    let none = Record::new(kind::PASSPHRASE).with(field::PASSPHRASE_KEY, &[1, 2, 3, 4]);
    assert_eq!(none.check(), Err(Fault::Missing(kind::PASSPHRASE, 2)));
    let short = Record::new(kind::PASSPHRASE)
        .with(field::PASSPHRASE_KEY, &[1, 2, 3])
        .with(field::PASSPHRASE, b"x");
    assert!(short.check().is_err());
}

/// Invariant: a child seed record that does not fit its key (words, application, index, seed) is refused.
/// Regression: a child seed record of the wrong length, application or index was accepted and derived a different child.
/// Owner: domain
///
/// A child seed record is accepted when it fits its key and refused when
/// it does not: 24 words recorded for a key of 12, another application,
/// an index past BIP-85's, a seed in place of words.
#[test]
fn a_child_seed_record_that_does_not_fit_its_key_is_refused() {
    use crate::child::{self, ChildOf};
    let words = abandon();
    let of = ChildOf {
        parent: [0x73, 0xc5, 0xda, 0x0a],
        language: 0,
        words: 12,
        index: 7,
    };
    let key = |bytes: &[u8]| {
        Record::new(kind::KEY)
            .with(field::KEY, &records::words_payload(&words))
            .with(field::KEY_CHILD, bytes)
    };
    let fits = key(&child::payload(&of).unwrap());
    assert_eq!(fits.check(), Ok(()));
    assert_eq!(
        fits.field(field::KEY_CHILD).and_then(child::child_of),
        Some(of)
    );
    let refused = |b: &[u8]| {
        assert_eq!(
            key(b).check(),
            Err(Fault::Value(kind::KEY, field::KEY_CHILD))
        );
    };
    refused(&child::payload(&ChildOf { words: 24, ..of }).unwrap());
    let mut other = child::payload(&of).unwrap();
    other[4] = 32;
    refused(&other);
    other = child::payload(&of).unwrap();
    other[10..].copy_from_slice(&0x8000_0000u32.to_le_bytes());
    refused(&other);
    let seed = Record::new(kind::KEY)
        .with(field::KEY, &crate::layouts::seed_payload(&[1; 32]).unwrap())
        .with(field::KEY_CHILD, &child::payload(&of).unwrap());
    assert!(seed.check().is_err());
}

/// Invariant: a vault is sealed only if its document reads back as written.
/// Regression: a document that read back differently was sealed and the vault held other text than was put in (main adc81817d)
/// Owner: domain
///
/// The document a seal writes is read back before the file is made: an
/// ordinary one passes, and a leading mark twice, a document cut short and
/// one whose value would be written differently are each refused.
#[test]
fn a_seal_refuses_a_document_that_does_not_read_back_as_written() {
    use crate::kdbx::Error as K;
    use crate::kdbx::xml::Document;
    const KEY: &[u8] = &[7; 64];
    let xml = Document::new([1; 16], "Vault").write(KEY);
    let refused = |bytes: &[u8]| {
        matches!(
            file::read_back(bytes, KEY),
            Err(file::Error::Kdbx(K::ReadBack))
        )
    };

    assert!(file::read_back(&xml, KEY).is_ok());

    let twice = [b"\xEF\xBB\xBF\xEF\xBB\xBF".as_slice(), &xml].concat();
    assert!(refused(&twice));

    assert!(refused(&xml[..xml.len() / 2]));

    // A protected value written under a stream other than the file's.
    let mut secret = b"secret".to_vec();
    crate::kdbx::InnerStream::new(&[8; 64]).apply(&mut secret);
    let value = <base64ct::Base64 as base64ct::Encoding>::encode_string(&secret);
    let text = core::str::from_utf8(&xml).unwrap();
    let with = text.replacen(
        "</Group>",
        &alloc::format!(
            "<Entry><UUID>AgICAgICAgICAgICAgICAg==</UUID><String><Key>Password</Key><Value Protected=\"True\">{value}</Value></String></Entry></Group>"
        ),
        1,
    );
    let written = Document::read(with.as_bytes(), &[8; 64])
        .unwrap()
        .write(&[8; 64]);
    assert!(file::read_back(&written, &[8; 64]).is_ok());
    assert!(refused(&written));
}

/// Invariant: the name a vault's key file is put under is `{stem}.keyx`, numbered `-2`, `-3` past any file of the Outbox or Files that has it in any case, so a pending key file is never replaced.
/// Regression: a vault made with a key file named it after the vault alone, and replaced a `.keyx` a Make had left pending, so the key written into the vault had no file.
/// Owner: domain
#[test]
fn a_key_file_takes_a_free_name() {
    let held = |names: &'static [&'static str]| {
        move |n: &str| names.iter().any(|f| f.eq_ignore_ascii_case(n))
    };
    assert_eq!(file::free_keyx("a.kdbx", held(&[])).as_str(), "a.keyx");
    assert_eq!(
        file::free_keyx("a.kdbx", held(&["A.KEYX", "a-2.keyx"])).as_str(),
        "a-3.keyx"
    );
}
