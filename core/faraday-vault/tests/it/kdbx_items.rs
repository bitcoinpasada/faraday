//! Faraday's items in a KDBX document (`faraday_vault::kdbx::items`,
//! `docs/VAULT.md` §7): a vault holding one item of each kind is written
//! and read back to the same records; each damaged item opens Unreadable,
//! naming its field and fault, with the others read and its entry written
//! back as it was; pykeepass's file opens with its entry; a person's
//! entry keeps the fields Faraday does not read; an item moved to another
//! group keeps its kind.

use std::sync::Arc;

use faraday_crypto::work::{Compute, Work};
use faraday_vault::child::ChildOf;
use faraday_vault::codex32::{SetFacts, State, set_payload};
use faraday_vault::kdbx::items::{
    self, Body, Damage, Extra, Fault, Format, GpgKey, Place, Read, Related, Unwritable,
};
use faraday_vault::kdbx::xml::{Document, Entry, Group};
use faraday_vault::records::{BACKUP_PENDING, NO_LOAD_AT_UNLOCK, field, kind};
use faraday_vault::totp::NotTotp;
use faraday_vault::{Record, layouts};
use zeroize::Zeroizing;

const KEY: &[u8] = &[9; 64];
const XPUB: &str = "[73c5da0a/84h/0h/0h]xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V";
const WORDS: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const SHARE_A: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
const SHARE_C: &str = "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn";
const FP: [u8; 4] = [0x73, 0xc5, 0xda, 0x0a];
const DER: &[u8] = &[0x30, 0x03, 0x02, 0x01, 0x01];
/// An armor's kind, built so that no whole armor line of a secret key is
/// written in the source.
const SECRET: &str = "PRIVATE";

fn gpg_key() -> String {
    format!(
        "-----BEGIN PGP {SECRET} KEY BLOCK-----\n\nxVgEZ0\n-----END PGP {SECRET} KEY BLOCK-----\n"
    )
}
const GPG_PUBLIC: &str =
    "-----BEGIN PGP PUBLIC KEY BLOCK-----\n\nxjME\n-----END PGP PUBLIC KEY BLOCK-----\n";

#[expect(
    clippy::disallowed_methods,
    reason = "a mint: faraday-vault's tests, which cannot reach faraday-core's testkit"
)]
fn compute() -> Compute {
    Compute::new(faraday_crypto::work::Hooks {
        count: |_: Work| {},
        stop: || false,
        progress: |_, _| {},
    })
}

fn uuid(n: u8) -> [u8; 16] {
    [n; 16]
}

fn fields(r: &Record) -> Vec<(u8, Vec<u8>)> {
    let mut v: Vec<(u8, Vec<u8>)> = r
        .fields
        .iter()
        .map(|f| (f.number, f.bytes.to_vec()))
        .collect();
    v.sort();
    v
}

fn words_payload() -> Zeroizing<Vec<u8>> {
    let m = faraday_bip::bip39::Mnemonic::parse(
        &compute(),
        faraday_bip::bip39::Language::English,
        WORDS,
    )
    .unwrap();
    layouts::words_payload(&m)
}

fn seed_record() -> Record {
    let facts = SetFacts {
        threshold: 2,
        identifier: *b"name",
        length: 48,
        unknown: 1,
        strings: vec![(b'a', State::Placed), (b'c', State::Made)],
    };
    let child = ChildOf {
        parent: [1, 2, 3, 4],
        language: 0,
        words: 12,
        index: 7,
    };
    let split = faraday_vault::xor::XorFacts {
        parts: vec![[0x0a, 0x0b, 0x0c, 0x0d], [0x1a, 0x1b, 0x1c, 0x1d]],
    };
    let shares = faraday_vault::slip39::Slip39Facts {
        identifier: 0x1234,
        exponent: 1,
        threshold: 1,
        groups: vec![faraday_vault::slip39::Group {
            threshold: 2,
            count: 3,
            made: 0b011,
        }],
        prints: Vec::new(),
    };
    Record::new(kind::KEY)
        .with(field::KEY, &words_payload())
        .with(field::KEY_LABEL, b"Savings")
        .with(field::KEY_FLAGS, &[NO_LOAD_AT_UNLOCK | BACKUP_PENDING])
        .with(field::KEY_PASSPHRASE, b"extra words")
        .with(field::KEY_CODEX32, &set_payload(&facts).unwrap())
        .with(
            field::KEY_CHILD,
            &faraday_vault::child::payload(&child).unwrap(),
        )
        .with(
            field::KEY_XOR,
            &faraday_vault::xor::payload(&split).unwrap(),
        )
        .with(
            field::KEY_SLIP39,
            &faraday_vault::slip39::payload(&shares).unwrap(),
        )
}

fn records() -> Vec<(Record, &'static str, &'static str)> {
    let policy = format!("wpkh(@0/**)\n{XPUB}");
    let descriptor = format!("wpkh({XPUB}/<0;1>/*)");
    let seed_hex =
        Record::new(kind::KEY).with(field::KEY, &layouts::seed_payload(&[0x5a; 32]).unwrap());
    let sheet = layouts::sheet_payload(descriptor.as_bytes(), b"Spending", b"in the safe").unwrap();
    let mut sb = Record::new(kind::SECURE_BOOT).with(1, &[0x11; 16]);
    for n in 2..=7 {
        sb.push(n, DER);
    }
    vec![
        (seed_record(), "Bitcoin keys", "Key 73c5da0a"),
        (seed_hex, "Bitcoin keys", "Key 01020304"),
        (
            Record::new(kind::WALLET)
                .with(field::WALLET, policy.as_bytes())
                .with(field::WALLET_NAME, b"Spending")
                .with(field::WALLET_FLAGS, &[NO_LOAD_AT_UNLOCK]),
            "Wallets",
            "",
        ),
        (
            Record::new(kind::WALLET).with(field::WALLET, descriptor.as_bytes()),
            "Wallets",
            "",
        ),
        (
            Record::new(kind::NOTE).with(field::NOTE, b"the safe's code is in the drawer"),
            "Notes",
            "Note",
        ),
        (
            Record::new(kind::SHEET).with(field::SHEET, &sheet),
            "Recovery sheets",
            "",
        ),
        (sb, "Secure Boot", "Secure Boot keys"),
        (
            Record::new(kind::WALLET_SHARE)
                .with(field::SHARE, b"share text")
                .with(field::SHARE_WALLET_NAME, b"Family")
                .with(field::SHARE_NUMBER, &[1])
                .with(field::SHARE_OF, &[3])
                .with(field::SHARE_WALLET, descriptor.as_bytes()),
            "Wallet shares",
            "",
        ),
        (
            Record::new(kind::PASSPHRASE)
                .with(field::PASSPHRASE_KEY, &FP)
                .with(field::PASSPHRASE, b"correct horse"),
            "Passphrases",
            "Passphrase for 73c5da0a",
        ),
        (
            Record::new(kind::CODEX32_SHARE)
                .with(field::CODEX32_STRING, SHARE_A.as_bytes())
                .with(field::CODEX32_KEY, &FP),
            "Codex32 shares",
            "Codex32 share for 73c5da0a",
        ),
        (
            Record::new(kind::ENTRY)
                .with(field::TITLE, b"Mail")
                .with(field::USERNAME, b"alice")
                .with(field::PASSWORD, b"hunter2")
                .with(field::URL, b"https://mail.example/")
                .with(field::NOTES, b"two lines\nof notes")
                .with(
                    field::TOTP,
                    b"otpauth://totp/Example:alice?secret=JBSWY3DPEHPK3PXP&issuer=Example",
                ),
            "",
            "",
        ),
        (
            Record::new(kind::WALLET)
                .with(field::WALLET, policy.as_bytes())
                .with(field::WALLET_CHECKED, b"2,3"),
            "Wallets",
            "",
        ),
    ]
}

fn gpg() -> GpgKey {
    GpgKey {
        title: faraday_text::Text::of("Alice <alice@example.org>"),
        key: faraday_text::Text::of(&gpg_key()),
        public: Some(faraday_text::Text::of(GPG_PUBLIC)),
        revocation: Some(faraday_text::Text::of(GPG_PUBLIC)),
        revoked: Some(faraday_text::Text::of("2026-10-28T14:02:00Z")),
    }
}

fn place<'a>(n: u8, group: &'a str, title: &'a str) -> Place<'a> {
    Place {
        uuid: uuid(n),
        group,
        group_uuid: [n.wrapping_add(100); 16],
        title,
        now: Some(1_800_000_000),
    }
}

/// A Faraday vault holding one item of each kind (and a plan and signed
/// amounts), the UUIDs from 1.
fn full() -> Document {
    let c = compute();
    let mut doc = Document::new([0xee; 16], "Vault");
    items::stamp(&mut doc, 3, Some("2026-10-28T14:02:00Z")).unwrap();
    for (i, (r, group, title)) in records().into_iter().enumerate() {
        items::put(
            &c,
            &mut doc,
            &place(i as u8 + 1, group, title),
            &Body::Record(r),
        )
        .unwrap();
    }
    items::put(&c, &mut doc, &place(50, "GPG keys", ""), &Body::Gpg(gpg())).unwrap();
    items::put_plan(&mut doc, 1, &plan()).unwrap();
    items::put_signed(&mut doc, &signed()).unwrap();
    doc
}

fn plan() -> Record {
    Record::new(kind::PLAN)
        .with(
            field::PLAN_WALLET,
            format!("wpkh({XPUB}/<0;1>/*)").as_bytes(),
        )
        .with(field::PLAN_ANSWERS, b"seeds 1\nplaces 2")
        .with(field::PLAN_PLACE, b"Home")
}

fn signed() -> Record {
    Record::new(kind::AMOUNTS)
        .with(field::AMOUNTS_TX, &[0xab; 32])
        .with(field::AMOUNTS_INPUT, &5000u64.to_le_bytes())
        .with(field::AMOUNTS_INPUT, &0u64.to_le_bytes())
}

fn again(doc: &Document) -> Document {
    Document::read(&doc.write(KEY), KEY).expect("reads")
}

fn read(doc: &Document) -> Read {
    items::read(&compute(), &again(doc))
}

fn record_of(read: &Read, n: u8) -> &Record {
    match &read
        .items
        .iter()
        .find(|i| i.uuid == uuid(n))
        .expect("the item")
        .body
    {
        Body::Record(r) => r,
        Body::Gpg(_) => panic!("a GPG key"),
    }
}

/// Invariant: An item of every kind, a plan and signed amounts read back from a vault to the records they were made from, in their groups, with the vault's name, seal count and time.
/// Regression: A field of one kind was written and not read, so it was gone at the next seal.
/// Owner: domain
#[test]
fn a_vault_of_every_kind_reads_back_to_the_same_records() {
    let read = read(&full());
    assert_eq!(read.format, Format::Faraday);
    assert_eq!((read.seals, read.next_seal()), (3, 4));
    assert_eq!(read.sealed.as_deref(), Some("2026-10-28T14:02:00Z"));
    assert_eq!(read.label, "Vault");
    assert!(read.unreadable.is_empty(), "{:?}", read.unreadable);
    assert!(!read.read_only());
    for (i, (r, group, _)) in records().into_iter().enumerate() {
        let n = i as u8 + 1;
        assert_eq!(fields(record_of(&read, n)), fields(&r), "item {n}");
        let item = read.items.iter().find(|i| i.uuid == uuid(n)).unwrap();
        let path: Vec<&str> = item.path.iter().map(|n| n.as_str()).collect();
        let want: Vec<&str> = if group.is_empty() {
            vec![]
        } else {
            vec![group]
        };
        assert_eq!(path, want, "item {n}");
    }
    let g = read.items.iter().find(|i| i.uuid == uuid(50)).unwrap();
    let Body::Gpg(k) = &g.body else { panic!() };
    let want = gpg();
    assert_eq!(
        (
            &k.title,
            k.key.as_str(),
            &k.public,
            k.revocation.as_deref(),
            &k.revoked
        ),
        (
            &want.title,
            want.key.as_str(),
            &want.public,
            want.revocation.as_deref(),
            &want.revoked
        )
    );
    let keys: Vec<String> = read.custom.iter().map(|c| String::from(&*c.key)).collect();
    assert_eq!(
        keys,
        [
            "faraday.plan.1".to_string(),
            format!("faraday.signed.{}", "ab".repeat(32))
        ]
    );
    assert_eq!(fields(&read.custom[0].record), fields(&plan()));
    assert_eq!(fields(&read.custom[1].record), fields(&signed()));
}

// --- Damage ---------------------------------------------------------------

fn bad(n: u8, kind_name: Option<&str>, f: &[(&str, &str, bool)], cd: &[(&str, &str)]) -> Entry {
    let mut e = Entry::new(uuid(n));
    e.set_field("Title", &format!("bad {n}"), false).unwrap();
    for (k, v, p) in f {
        e.set_field(k, v, *p).unwrap();
    }
    if let Some(k) = kind_name {
        e.custom_mut().set("faraday.kind", k).unwrap();
    }
    for (k, v) in cd {
        e.custom_mut().set(k, v).unwrap();
    }
    e
}

/// A seed of 16 bytes in hex.
const SEED_HEX: &str = "000102030405060708090a0b0c0d0e0f";

fn damaged() -> Vec<(Entry, &'static str, Fault)> {
    vec![
        (
            bad(60, Some("rocket"), &[], &[]),
            "faraday.kind",
            Fault::UnknownKind,
        ),
        (
            bad(
                61,
                Some("note"),
                &[("Notes", "n", false), ("Password", "x", true)],
                &[],
            ),
            "Password",
            Fault::UnknownField,
        ),
        (
            bad(
                62,
                Some("note"),
                &[("Notes", "n", false)],
                &[("faraday.load", "false")],
            ),
            "faraday.load",
            Fault::UnknownField,
        ),
        (
            bad(63, Some("passphrase"), &[("Password", "p", true)], &[]),
            "for",
            Fault::Missing,
        ),
        (
            bad(
                64,
                Some("seed"),
                &[("Password", "abandon abandon", true)],
                &[],
            ),
            "Password",
            Fault::Value,
        ),
        (
            bad(
                65,
                Some("seed"),
                &[("Password", WORDS, true), ("hex", "00", true)],
                &[],
            ),
            "hex",
            Fault::Twice,
        ),
        (
            bad(
                66,
                Some("seed"),
                &[("Password", WORDS, true)],
                &[("faraday.codex32", "{k = 1}")],
            ),
            "faraday.codex32",
            Fault::Value,
        ),
        (
            bad(
                90,
                Some("seed"),
                &[("Password", WORDS, true)],
                &[("faraday.online", "maybe")],
            ),
            "faraday.online",
            Fault::Value,
        ),
        (
            bad(
                67,
                Some("seed"),
                &[("Password", WORDS, true)],
                &[("faraday.child", "nonsense")],
            ),
            "faraday.child",
            Fault::Value,
        ),
        (
            bad(
                69,
                Some("secure_boot"),
                &[
                    ("owner", "11111111-1111-1111-1111-111111111111", false),
                    (
                        "pk_key",
                        "-----BEGIN CERTIFICATE-----\nMAMCAQE=\n-----END CERTIFICATE-----\n",
                        true,
                    ),
                ],
                &[],
            ),
            "pk_key",
            Fault::Value,
        ),
        (
            bad(
                71,
                Some("share"),
                &[
                    ("Password", "ms12nameaxxxx", true),
                    ("for", "73c5da0a", false),
                ],
                &[],
            ),
            "Password",
            Fault::Value,
        ),
        (
            bad(72, Some("gpg"), &[("key", GPG_PUBLIC, true)], &[]),
            "key",
            Fault::Value,
        ),
        (
            bad(
                77,
                Some("wallet_share"),
                &[("Password", "s", true), ("index", "01", false)],
                &[],
            ),
            "index",
            Fault::Value,
        ),
        (
            bad(
                68,
                Some("seed"),
                &[("Password", WORDS, true), ("list", "klingon", false)],
                &[],
            ),
            "list",
            Fault::Value,
        ),
        (
            bad(
                70,
                Some("seed"),
                &[("hex", SEED_HEX, true), ("list", "french", false)],
                &[],
            ),
            "list",
            Fault::UnknownField,
        ),
        (
            bad(73, Some("seed"), &[("hex", &SEED_HEX[1..], true)], &[]),
            "hex",
            Fault::Value,
        ),
        (
            bad(
                74,
                Some("passphrase"),
                &[("Password", "p", true), ("for", "73C5DA0A", false)],
                &[],
            ),
            "for",
            Fault::Value,
        ),
        (
            bad(75, Some("sheet"), &[("descriptor", "wpkh()", false)], &[]),
            "descriptor",
            Fault::Value,
        ),
        (
            bad(
                76,
                Some("secure_boot"),
                &[("owner", "11111111-1111-1111-1111-11111111111", false)],
                &[],
            ),
            "owner",
            Fault::Value,
        ),
        (
            bad(
                78,
                Some("gpg"),
                &[("key", &gpg_key(), true), ("public", "not armor", false)],
                &[],
            ),
            "public",
            Fault::Value,
        ),
        (
            bad(
                79,
                Some("gpg"),
                &[("key", &gpg_key(), true), ("revocation", "not armor", true)],
                &[],
            ),
            "revocation",
            Fault::Value,
        ),
        (
            bad(
                80,
                Some("gpg"),
                &[("key", &gpg_key(), true), ("revoked", "yesterday", false)],
                &[],
            ),
            "revoked",
            Fault::Value,
        ),
    ]
}

/// A vault whose damaged entries come first in a group of their own, then
/// the items of `full`.
fn with_damage() -> (Document, Vec<(u8, &'static str, Fault)>) {
    let mut doc = Document::new([0xee; 16], "Vault");
    items::stamp(&mut doc, 1, None).unwrap();
    let mut g = Group::new([0xdd; 16], "Damaged");
    let mut want = Vec::new();
    for (e, at, fault) in damaged() {
        want.push((e.uuid()[0], at, fault));
        g.push_entry(e).unwrap();
    }
    doc.root_mut().push_group(g).unwrap();
    let c = compute();
    for (i, (r, group, title)) in records().into_iter().enumerate() {
        items::put(
            &c,
            &mut doc,
            &place(i as u8 + 1, group, title),
            &Body::Record(r),
        )
        .unwrap();
    }
    (doc, want)
}

/// The written bytes of the entry with this UUID: from its `<Entry>` to
/// its `</Entry>`.
fn entry_bytes(written: &[u8], n: u8) -> Vec<u8> {
    let tag = format!("<UUID>{}</UUID>", base64(&uuid(n)));
    let at = written
        .windows(tag.len())
        .position(|w| w == tag.as_bytes())
        .expect("the entry");
    let start = written[..at]
        .windows(7)
        .rposition(|w| w == b"<Entry>")
        .unwrap();
    let end = at
        + written[at..]
            .windows(8)
            .position(|w| w == b"</Entry>")
            .unwrap()
        + 8;
    written[start..end].to_vec()
}

fn base64(b: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for ch in b.chunks(3) {
        let n = (u32::from(ch[0]) << 16)
            | (u32::from(*ch.get(1).unwrap_or(&0)) << 8)
            | u32::from(*ch.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= ch.len() {
                s.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

/// Invariant: An item with an unknown kind, an unknown, missing or doubled field, or a value not in its published form is Unreadable at that field, by its title, and every other item reads.
/// Regression: One damaged item refused the whole vault, or was read without the part that was damaged.
/// Owner: domain
#[test]
fn a_damaged_item_is_unreadable_and_the_others_read() {
    let (doc, want) = with_damage();
    let read = read(&doc);
    assert_eq!(read.items.len(), records().len());
    let mut got: Vec<(u8, String, Fault)> = read
        .unreadable
        .iter()
        .map(|u| (u.uuid.unwrap()[0], String::from(&*u.what.at), u.what.fault))
        .collect();
    got.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    let mut want: Vec<(u8, String, Fault)> =
        want.into_iter().map(|(n, a, f)| (n, a.into(), f)).collect();
    want.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    assert_eq!(got, want);
    let u = read
        .unreadable
        .iter()
        .find(|u| u.uuid == Some(uuid(60)))
        .unwrap();
    assert_eq!(u.title, "bad 60");
}

/// Invariant: A wallet whose every key reads and that a wallet rule refuses is Unreadable with that rule's reason; one with a key or a checksum that does not read is a bad value.
/// Regression: A wallet that repeats a key, or with an origin an older version wrote, was called damaged with no reason.
/// Owner: domain
#[test]
fn a_wallet_field_is_a_refused_wallet_only_when_it_reads_as_one() {
    use faraday_bip::policy::Error;
    let a = "[793cc70b/48h/0h/0h/2h]xpub6ErVmcYYHmavsMgxEcTZyzN5sqth1ZyRpFNJC26ij1wYGC2SBKYrgt9yariSbn7HLRoZUvhUhmPfsRTPrdhhGFscpPZzmch6UTdmRP1aZUj";
    let k = "[b3118e52/48h/0h/0h/2h]xpub6Du5Jn6eYZE96ccmAc1ZTFPzdnzrvqfG4mpamDun2qZYKywoiQJMCbS3kWWMr6U3XW6s125RLsaPABWgv2yA749ieaMe67FxkTjMsbcxCch";
    let template = "wsh(sortedmulti(2,@0/**,@1/**))";
    let bad_origin = k.replace("[b3118e52/48h", "[b3118e52/m/48h");
    let cases: Vec<(&str, String, Fault)> = vec![
        (
            "policy",
            format!("# a comment\n{template}\n# keys\n{a}\n{a}"),
            Fault::Wallet(Error::RepeatedKey),
        ),
        (
            "policy",
            format!("{template}\n{a}\n{bad_origin}"),
            Fault::Wallet(Error::Key),
        ),
        (
            "policy",
            format!("{template}\n{a}\n{}", k.replace("/48h/0h/0h/2h]", "/]")),
            Fault::Wallet(Error::Key),
        ),
        (
            "descriptor",
            format!("wsh(sortedmulti(2,{a}/<0;1>/*,{}/<0;1>/*))", bad_origin),
            Fault::Wallet(Error::Key),
        ),
        (
            "policy",
            format!("{template}\n{a}\n{}", k.replace("/48h/0h/0h/2h]", "/zz]")),
            Fault::Value,
        ),
        (
            "policy",
            format!(
                "{template}\n{a}\n{}",
                k.replace("[b3118e52/48h", "[b3118e52/m//48h")
            ),
            Fault::Value,
        ),
        (
            "descriptor",
            format!(
                "wsh(sortedmulti(2,{a}/<0;1>/*,{}0/<0;1>/*))",
                &k[..k.len() - 1]
            ),
            Fault::Value,
        ),
        (
            "descriptor",
            format!("wsh(sortedmulti(2,{a}/<0;1>/*,{k}/<0;1>/*))#aaaaaaaa"),
            Fault::Value,
        ),
    ];
    let mut doc = full();
    for (n, (which, text, _)) in cases.iter().enumerate() {
        doc.root_mut()
            .push_entry(bad(
                100 + n as u8,
                Some("wallet"),
                &[(which, text, false)],
                &[],
            ))
            .unwrap();
    }
    let read = read(&doc);
    for (n, (which, _, want)) in cases.iter().enumerate() {
        let u = read
            .unreadable
            .iter()
            .find(|u| u.uuid == Some(uuid(100 + n as u8)))
            .unwrap_or_else(|| panic!("case {n} reads"));
        assert_eq!(
            (u.what.at.as_str(), u.what.fault),
            (*which, *want),
            "case {n}"
        );
    }
}

/// Invariant: Entries that share a UUID are all Unreadable, and neither is written over.
/// Regression: A change by UUID went to the first of two entries.
/// Owner: domain
#[test]
fn entries_sharing_a_uuid_are_unreadable() {
    let mut doc = full();
    doc.root_mut().push_entry(bad(80, None, &[], &[])).unwrap();
    doc.root_mut().push_entry(bad(80, None, &[], &[])).unwrap();
    let read = read(&doc);
    let same: Vec<&Damage> = read.unreadable.iter().map(|u| &u.what).collect();
    assert_eq!(same.len(), 2);
    assert!(same.iter().all(|d| d.fault == Fault::SameUuid));
    let mut doc = again(&doc);
    let r = Record::new(kind::NOTE).with(field::NOTE, b"x");
    assert_eq!(
        items::put(
            &compute(),
            &mut doc,
            &place(80, "Notes", "Note"),
            &Body::Record(r)
        ),
        Err(Unwritable::Unreadable)
    );
}

// --- The vault's own values ------------------------------------------------

/// Invariant: A vault of a newer format is read-only: a person's entries read and Faraday's items are Unreadable for the format.
/// Regression: An older Faraday read a newer vault's items by its own rules and sealed them back without what it did not know.
/// Owner: domain
#[test]
fn a_newer_format_is_read_only_and_its_items_unreadable() {
    let mut doc = full();
    doc.custom_mut().set("faraday.format", "2").unwrap();
    let read = read(&doc);
    assert_eq!(read.format, Format::Newer(faraday_text::Text::of("2")));
    assert!(read.read_only());
    assert_eq!(read.items.len(), 1, "the person's entry reads");
    assert!(
        read.unreadable
            .iter()
            .all(|u| u.what.fault == Fault::Format)
    );
    let mut doc = again(&doc);
    assert_eq!(items::stamp(&mut doc, 4, None), Err(Unwritable::ReadOnly));
}

/// Invariant: A value of the database that does not read, or that Faraday does not know, is named with its fault and written back as it was.
/// Regression: A plan that did not read was left out without a word, and gone at the next seal.
/// Owner: domain
#[test]
fn custom_data_that_does_not_read_is_named_and_kept() {
    let mut doc = full();
    let c = doc.custom_mut();
    c.set("faraday.seals", "three").unwrap();
    c.set("faraday.plan.2", "wallet = 3").unwrap();
    c.set("faraday.signed.00", "1").unwrap();
    c.set("faraday.colour", "blue").unwrap();
    let read = read(&doc);
    assert_eq!((read.seals, read.next_seal()), (0, 1));
    let mut named: Vec<(&str, Fault)> = read
        .unreadable
        .iter()
        .map(|u| (u.what.at.as_str(), u.what.fault))
        .collect();
    named.sort_by_key(|n| n.0);
    assert_eq!(
        named,
        [
            ("faraday.colour", Fault::UnknownField),
            ("faraday.plan.2", Fault::Value),
            ("faraday.seals", Fault::Value),
            ("faraday.signed.00", Fault::Value),
        ]
    );
    assert!(read.unreadable.iter().all(|u| u.uuid.is_none()));
    let written = again(&doc);
    assert_eq!(written.custom().get("faraday.plan.2"), Some("wallet = 3"));
    assert_eq!(written.custom().get("faraday.colour"), Some("blue"));
}

fn nonces(tx: u8, n: u8) -> Record {
    let mut r = Record::new(kind::NONCES).with(field::NONCES_TX, &[tx; 32]);
    for i in 0..n {
        let mut entry = [0u8; 96];
        for (j, part) in entry.chunks_mut(32).enumerate() {
            part.fill(tx.wrapping_add(i * 3 + j as u8));
        }
        r.push(field::NONCES_ENTRY, &entry);
    }
    r
}

/// Invariant: The nonce records of two transactions read back each with its own entries, in order.
/// Regression: The entries of one were read into the other, so a repeated nonce was not seen.
/// Owner: domain
#[test]
fn nonce_records_of_two_transactions_read_back_as_written() {
    let mut doc = full();
    items::put_nonces(&mut doc, &nonces(0x11, 3)).unwrap();
    items::put_nonces(&mut doc, &nonces(0x22, 1)).unwrap();
    let doc = again(&doc);
    let read = items::read(&compute(), &doc);
    assert!(read.unreadable.is_empty(), "{:?}", read.unreadable);
    for (tx, n) in [(0x11u8, 3u8), (0x22, 1)] {
        let key = format!("faraday.nonces.{}", format!("{tx:02x}").repeat(32));
        let c = read
            .custom
            .iter()
            .find(|c| c.key.as_str() == key)
            .expect("read");
        assert_eq!(fields(&c.record), fields(&nonces(tx, n)));
    }
    assert_eq!(read.custom.len(), 4);
}

/// Invariant: A nonce record that does not read is named, written back as it was, and neither replaced nor removed; the rest of the vault reads.
/// Regression: A damaged record was replaced by the next signature's, and the nonces it held were no longer compared.
/// Owner: domain
#[test]
fn a_nonce_value_that_does_not_read_is_named_and_kept_as_written() {
    let good = format!(
        "{}:{}:{}",
        "aa".repeat(32),
        "bb".repeat(32),
        "cc".repeat(32)
    );
    let upper = good.to_uppercase();
    let short = format!(
        "{}:{}:{}",
        "aa".repeat(32),
        "bb".repeat(32),
        "cc".repeat(31)
    );
    let two = format!("{}:{}", "aa".repeat(32), "bb".repeat(32));
    let mut doc = full();
    let cases = [
        ("1", upper),
        ("2", String::new()),
        ("3", short),
        ("4", two),
        ("5", format!("{good},")),
        ("6", format!("{good},,{good}")),
    ];
    for (n, value) in &cases {
        doc.custom_mut()
            .set(&format!("faraday.nonces.{}", n.repeat(64)), value)
            .unwrap();
    }
    // A key whose transaction is not 64 lower-case hex digits.
    let bad_tx = format!("faraday.nonces.{}", "AB".repeat(32));
    doc.custom_mut().set(&bad_tx, &good).unwrap();
    doc.custom_mut()
        .set(&format!("faraday.nonces.{}", "7".repeat(64)), &good)
        .unwrap();
    let read = read(&doc);
    assert_eq!(read.unreadable.len(), cases.len() + 1);
    assert!(read.unreadable.iter().all(|u| u.what.fault == Fault::Value));
    assert!(
        read.unreadable
            .iter()
            .any(|u| bad_tx.starts_with(&*u.title))
    );
    assert!(read.items.len() > 1, "the vault itself reads");
    assert!(!read.read_only());
    assert!(
        read.custom
            .iter()
            .any(|c| c.key.as_str() == format!("faraday.nonces.{}", "7".repeat(64)))
    );
    let written = again(&doc);
    for (n, value) in &cases {
        let key = format!("faraday.nonces.{}", n.repeat(64));
        assert_eq!(written.custom().get(&key), Some(value.as_str()));
    }
    // A value that does not read is neither replaced nor removed.
    let mut doc = written;
    let key = format!("faraday.nonces.{}", "1".repeat(64));
    assert_eq!(
        items::put_nonces(&mut doc, &nonces(0x11, 1)),
        Err(Unwritable::Unreadable)
    );
    assert_eq!(
        items::remove_custom(&mut doc, &key),
        Err(Unwritable::Unreadable)
    );
}

// --- KeePass apps ------------------------------------------------------------

/// Invariant: The fields of a person's entry that Faraday does not read are listed by name and kept, with their protection, when another field is changed.
/// Regression: A changed password wrote the entry from Faraday's own fields, and a PIN kept beside it was gone.
/// Owner: domain
#[test]
fn a_persons_entry_keeps_its_other_fields_across_a_change() {
    let mut doc = Document::new([0xee; 16], "Vault");
    items::stamp(&mut doc, 1, None).unwrap();
    let e = bad(
        90,
        None,
        &[
            ("Password", "old", true),
            ("PIN", "1234", true),
            ("Floor", "3", false),
        ],
        &[],
    );
    doc.root_mut().push_entry(e).unwrap();
    let first = read(&doc);
    assert_eq!(
        first.items[0].extra,
        [
            Extra {
                name: faraday_text::Text::of("PIN"),
                protected: true
            },
            Extra {
                name: faraday_text::Text::of("Floor"),
                protected: false
            },
        ]
    );
    let mut doc = again(&doc);
    let mut r = record_of(&first, 90).duplicate();
    r.set(field::PASSWORD, b"new");
    items::put(&compute(), &mut doc, &place(90, "", ""), &Body::Record(r)).unwrap();
    let doc = again(&doc);
    let e = doc.root().entries().next().unwrap();
    assert_eq!(e.field("Password").unwrap().value(), "new");
    let pin = e.field("PIN").unwrap();
    assert_eq!((pin.value(), pin.protected()), ("1234", true));
    assert_eq!(e.field("Floor").unwrap().value(), "3");
    assert_eq!(read(&doc).items[0].extra.len(), 2);
}

/// Invariant: A password saved unprotected stays so while it is the same, and is written protected once it is changed, by one letter's case too.
/// Regression: Every write kept the old flag, so a new password was stored in the clear.
/// Owner: domain
#[test]
fn a_persons_password_is_protected_only_when_a_write_back_changes_it() {
    let mut doc = Document::new([0xee; 16], "Vault");
    items::stamp(&mut doc, 1, None).unwrap();
    let e = bad(90, None, &[("Password", "hunter2", false)], &[]);
    doc.root_mut().push_entry(e).unwrap();
    let first = read(&doc);
    for (new, protected) in [("hunter2", false), ("hunter3", true), ("Hunter2", true)] {
        let mut doc = again(&doc);
        let mut r = record_of(&first, 90).duplicate();
        r.set(field::PASSWORD, new.as_bytes());
        items::put(&compute(), &mut doc, &place(90, "", ""), &Body::Record(r)).unwrap();
        let doc = again(&doc);
        let e = doc.root().entries().next().unwrap();
        let f = e.field("Password").unwrap();
        assert_eq!((f.value(), f.protected()), (new, protected));
    }
}

/// Invariant: An item moved to another group, or whose group was renamed, in a KeePass app reads as the same record, with its new path.
/// Regression: The kind was taken from the group's name, so a moved seed was no longer a key.
/// Owner: domain
#[test]
fn an_item_moved_or_renamed_in_a_keepass_app_keeps_its_kind() {
    let c = compute();
    let mut doc = Document::new([0xee; 16], "Vault");
    items::stamp(&mut doc, 1, None).unwrap();
    items::put(
        &c,
        &mut doc,
        &place(1, "Bitcoin keys", "Key 73c5da0a"),
        &Body::Record(seed_record()),
    )
    .unwrap();
    // What a KeePass app writes when the entry is dragged into a group of
    // the person's under a renamed group: the XML moved by hand, with
    // KeePassXC's own custom data beside Faraday's.
    let text = String::from_utf8(doc.write(KEY).to_vec()).unwrap();
    let start = text.find("<Entry>").unwrap();
    let end = text.find("</Entry>").unwrap() + "</Entry>".len();
    let entry = &text[start..end];
    let mut moved = text[..start].to_string() + &text[end..];
    moved = moved.replace("<Name>Bitcoin keys</Name>", "<Name>Clés</Name>");
    let inner = format!(
        "<Group><UUID>{}</UUID><Name>Cold</Name><CustomData><Item><Key>KPXC_RANDOM_SLUG</Key><Value>x</Value></Item></CustomData>{entry}</Group>",
        base64(&[0x44; 16])
    );
    let at = moved.find("<Name>Clés</Name>").unwrap();
    let close = at + moved[at..].find("</Group>").unwrap();
    moved.insert_str(close, &inner);
    let doc = Document::read(moved.as_bytes(), KEY).expect("reads");
    let read = items::read(&c, &doc);
    assert!(read.unreadable.is_empty(), "{:?}", read.unreadable);
    assert_eq!(
        &*read.items[0].path,
        ["Clés", "Cold"].map(|n| Arc::new(faraday_text::Text::of(n)))
    );
    assert_eq!(fields(record_of(&read, 1)), fields(&seed_record()));
}

/// Invariant: An entry with two fields of one key, or in a group whose UUID another has, is Unreadable, is neither written nor removed, and stays byte for byte through a change elsewhere.
/// Regression: Such an entry was read by its first field, and a change wrote over the second.
/// Owner: domain
#[test]
fn an_entry_with_two_fields_of_one_key_or_in_a_group_sharing_a_uuid_is_unreadable() {
    let plain = Record::new(kind::ENTRY).with(field::TITLE, b"plain");
    let mut doc = full();
    items::put(
        &compute(),
        &mut doc,
        &place(92, "", ""),
        &Body::Record(plain),
    )
    .unwrap();
    let field = |k: &str, v: &str| format!("<String><Key>{k}</Key><Value>{v}</Value></String>");
    let twice = format!(
        "<Entry><UUID>{}</UUID>{}{}</Entry>",
        base64(&uuid(90)),
        field("Title", "first"),
        field("Title", "second")
    );
    let in_group = format!(
        "<Entry><UUID>{}</UUID>{}</Entry>",
        base64(&uuid(91)),
        field("Title", "grouped")
    );
    let g = base64(&[0x55; 16]);
    let groups = format!(
        "<Group><UUID>{g}</UUID><Name>A</Name>{in_group}</Group><Group><UUID>{g}</UUID><Name>B</Name></Group>"
    );
    let mut text = String::from_utf8(doc.write(KEY).to_vec()).unwrap();
    let at = text.rfind("</Group></Root>").unwrap();
    text.insert_str(at, &format!("{twice}{groups}"));
    let mut doc = Document::read(text.as_bytes(), KEY).expect("reads");
    let read = items::read(&compute(), &doc);
    let mut got: Vec<(u8, Fault)> = read
        .unreadable
        .iter()
        .map(|u| (u.uuid.unwrap()[0], u.what.fault))
        .collect();
    got.sort_by_key(|g| g.0);
    assert_eq!(got, [(90, Fault::SameField), (91, Fault::SameUuid)]);
    // A change elsewhere leaves both as they were read.
    let r = Record::new(kind::ENTRY).with(field::TITLE, b"plain, changed");
    items::put(&compute(), &mut doc, &place(92, "", ""), &Body::Record(r)).unwrap();
    let after = doc.write(KEY);
    for n in [90, 91] {
        assert_eq!(
            entry_bytes(text.as_bytes(), n),
            entry_bytes(&after, n),
            "entry {n}"
        );
    }
    let r = Record::new(kind::ENTRY).with(field::TITLE, b"x");
    assert_eq!(
        items::put(&compute(), &mut doc, &place(90, "", ""), &Body::Record(r)),
        Err(Unwritable::Unreadable)
    );
    // Neither is put or removed, and an entry in a group sharing a UUID
    // (91) is the same.
    let r = Record::new(kind::ENTRY).with(field::TITLE, b"x");
    assert_eq!(
        items::put(&compute(), &mut doc, &place(91, "", ""), &Body::Record(r)),
        Err(Unwritable::Unreadable)
    );
    for n in [90, 91] {
        assert_eq!(
            items::remove(&compute(), &mut doc, &uuid(n)),
            Err(Unwritable::Unreadable)
        );
    }
    assert_eq!(doc.write(KEY).len(), after.len());
}

/// Invariant: An entry the document marks ambiguous is Unreadable with the reason and is not written over, and the vault stays writable.
/// Regression: An entry with two UUIDs was taken by its first, and a change by the second made another entry.
/// Owner: domain
#[test]
fn an_ambiguous_entry_is_unreadable_and_is_not_changed() {
    let doc = full();
    let one = format!(
        "<Entry><UUID>{}</UUID><UUID>{}</UUID><String><Key>Title</Key><Value>t</Value></String></Entry>",
        base64(&uuid(95)),
        base64(&uuid(96))
    );
    let mut text = String::from_utf8(doc.write(KEY).to_vec()).unwrap();
    let at = text.rfind("</Group></Root>").unwrap();
    text.insert_str(at, &one);
    let mut doc = Document::read(text.as_bytes(), KEY).expect("reads");
    let read = items::read(&compute(), &doc);
    let got: Vec<&Damage> = read
        .unreadable
        .iter()
        .filter(|u| u.title == "t")
        .map(|u| &u.what)
        .collect();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].fault, Fault::Ambiguous);
    assert!(!got[0].at.is_empty());
    assert!(!read.read_only());
    let r = Record::new(kind::ENTRY).with(field::TITLE, b"x");
    assert_eq!(
        items::put(&compute(), &mut doc, &place(95, "", ""), &Body::Record(r)),
        Err(Unwritable::Unreadable)
    );
}

/// Invariant: A database whose own values cannot be told apart is read-only: nothing is stamped, planned or signed into it, and the reason is named.
/// Regression: A seal wrote one of two names and dropped the other.
/// Owner: domain
#[test]
fn an_ambiguous_database_keeps_its_values_and_is_read_only() {
    let doc = full();
    let mut text = String::from_utf8(doc.write(KEY).to_vec()).unwrap();
    let at = text.find("</DatabaseName>").unwrap() + "</DatabaseName>".len();
    text.insert_str(at, "<DatabaseName>second</DatabaseName>");
    let mut doc = Document::read(text.as_bytes(), KEY).expect("reads");
    let read = items::read(&compute(), &doc);
    assert!(read.read_only());
    assert!(matches!(read.format, Format::Newer(_)));
    assert!(read.custom.is_empty());
    assert!(
        read.unreadable
            .iter()
            .any(|u| u.uuid.is_none() && u.what.fault == Fault::Ambiguous)
    );
    assert_eq!(items::stamp(&mut doc, 2, None), Err(Unwritable::ReadOnly));
    assert_eq!(
        items::put_plan(&mut doc, 1, &plan()),
        Err(Unwritable::ReadOnly)
    );
    assert_eq!(
        items::put_signed(&mut doc, &signed()),
        Err(Unwritable::ReadOnly)
    );
}

/// Invariant: A new plan takes a number past every plan in the vault, one that does not read included, and none when no number is left.
/// Regression: A new plan took the number of one that did not read and replaced it.
/// Owner: domain
#[test]
fn a_new_plan_takes_a_number_past_every_plan_readable_or_not() {
    let mut doc = Document::new([0xee; 16], "Vault");
    assert_eq!(items::next_plan(&doc), Ok(1));
    items::put_plan(&mut doc, 2, &plan()).unwrap();
    assert_eq!(items::next_plan(&doc), Ok(3));
    doc.custom_mut()
        .set("faraday.plan.3", "not a plan")
        .unwrap();
    assert_eq!(items::next_plan(&doc), Ok(4));
    // No number is left past the largest one.
    doc.custom_mut()
        .set("faraday.plan.4294967295", "not a plan")
        .unwrap();
    assert_eq!(items::next_plan(&doc), Err(Unwritable::Plan));
}

/// An entry written into a document's text, before the last group's end.
fn with_text(doc: &Document, inserted: &str) -> Document {
    let mut text = String::from_utf8(doc.write(KEY).to_vec()).unwrap();
    let at = text.rfind("</Group></Root>").unwrap();
    text.insert_str(at, inserted);
    Document::read(text.as_bytes(), KEY).expect("reads")
}

/// Invariant: An entry in a group the document marks ambiguous is Unreadable, and is neither written nor removed.
/// Regression: Only the entry's own marks were looked at.
/// Owner: domain
#[test]
fn an_entry_in_an_ambiguous_group_is_not_put_or_removed() {
    let field = |k: &str, v: &str| format!("<String><Key>{k}</Key><Value>{v}</Value></String>");
    let group = format!(
        "<Group><UUID>{}</UUID><Name>A</Name><Name>B</Name><Entry><UUID>{}</UUID>{}</Entry></Group>",
        base64(&[0x66; 16]),
        base64(&uuid(97)),
        field("Title", "inside")
    );
    let mut doc = with_text(&full(), &group);
    let read = items::read(&compute(), &doc);
    assert!(
        read.unreadable
            .iter()
            .any(|u| u.uuid == Some(uuid(97)) && u.what.fault == Fault::Ambiguous)
    );
    let r = Record::new(kind::ENTRY).with(field::TITLE, b"x");
    assert_eq!(
        items::put(&compute(), &mut doc, &place(97, "", ""), &Body::Record(r)),
        Err(Unwritable::Unreadable)
    );
    assert_eq!(
        items::remove(&compute(), &mut doc, &uuid(97)),
        Err(Unwritable::Unreadable)
    );
}

/// Invariant: A damaged item is not removed; one that reads is removed, and a second removal says it was not there.
/// Regression: Deleting by UUID took an item Faraday could not read, whose secret was then gone.
/// Owner: domain
#[test]
fn a_damaged_item_is_not_removed_and_a_good_one_is_once() {
    let (mut doc, _) = with_damage();
    let c = compute();
    assert_eq!(
        items::remove(&c, &mut doc, &uuid(66)),
        Err(Unwritable::Unreadable)
    );
    assert_eq!(items::remove(&c, &mut doc, &uuid(1)), Ok(true));
    assert_eq!(items::remove(&c, &mut doc, &uuid(1)), Ok(false));
}

/// Invariant: Where a value of the vault's own comes twice, each of those values is named, every Faraday item is Unreadable, and nothing is written or removed.
/// Regression: The first of two formats was believed.
/// Owner: domain
#[test]
fn two_format_items_make_every_item_unreadable_and_nothing_changes() {
    let doc = full();
    let mut text = String::from_utf8(doc.write(KEY).to_vec()).unwrap();
    let at = text.find("<Key>faraday.format</Key>").expect("format item");
    let end = text[at..].find("</Item>").unwrap() + at + "</Item>".len();
    let item_start = text[..at].rfind("<Item>").unwrap();
    let item = text[item_start..end].to_string();
    text.insert_str(end, &item);
    let mut doc = Document::read(text.as_bytes(), KEY).expect("reads");
    let read = items::read(&compute(), &doc);
    assert!(read.read_only());
    assert!(read.items.iter().all(|i| i.body.kind() == kind::ENTRY));
    assert!(read.unreadable.iter().any(|u| u.uuid.is_some()));
    let values = read.unreadable.iter().filter(|u| u.uuid.is_none());
    let values: Vec<&Damage> = values.map(|u| &u.what).collect();
    assert_eq!(values.len(), doc.custom().items().count());
    assert!(values.iter().all(|d| d.fault == Fault::Ambiguous));
    let r = Record::new(kind::ENTRY).with(field::TITLE, b"x");
    assert_eq!(
        items::put(&compute(), &mut doc, &place(99, "", ""), &Body::Record(r)),
        Err(Unwritable::ReadOnly)
    );
    assert_eq!(
        items::remove_custom(&mut doc, "faraday.plan.1"),
        Err(Unwritable::ReadOnly)
    );
    assert_eq!(
        items::remove(&compute(), &mut doc, &uuid(1)),
        Err(Unwritable::ReadOnly)
    );
}

/// Invariant: A person's entry reads whatever its one-time password is: a key in another program's field gives its code and is listed, a counter-based one is named, and none is none.
/// Regression: An entry with a HOTP key was Unreadable, so its password could not be seen.
/// Owner: domain
#[test]
fn a_persons_entry_reads_with_the_totp_it_holds() {
    let field = |k: &str, v: &str| format!("<String><Key>{k}</Key><Value>{v}</Value></String>");
    let entry = |n: u8, fields: &[(&str, &str)]| {
        let f: String = fields.iter().map(|(k, v)| field(k, v)).collect();
        format!("<Entry><UUID>{}</UUID>{f}</Entry>", base64(&uuid(n)))
    };
    let b32 = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
    let xml = [
        entry(
            80,
            &[
                ("Title", "hotp"),
                ("otp", "otpauth://hotp/x?secret=JBSWY3DPEHPK3PXP"),
            ],
        ),
        entry(82, &[("Title", "kp2"), ("TimeOtp-Secret-Base32", b32)]),
        entry(84, &[("Title", "none")]),
    ]
    .concat();
    let doc = with_text(&full(), &xml);
    let read = items::read(&compute(), &doc);
    assert!(read.unreadable.is_empty(), "{:?}", read.unreadable);
    let totp = |n: u8| &read.items.iter().find(|i| i.uuid == uuid(n)).unwrap().totp;
    assert_eq!(
        totp(80).as_ref().unwrap().as_ref().unwrap_err(),
        &NotTotp::Hotp
    );
    // RFC 6238's SHA-1 vector at 59 s, its last six digits.
    assert_eq!(
        totp(82).as_ref().unwrap().as_ref().unwrap().code(59),
        "287082"
    );
    assert!(totp(84).is_none());
    // The other fields are listed by name.
    let kp2 = read.items.iter().find(|i| i.uuid == uuid(82)).unwrap();
    assert_eq!(kp2.extra[0].name, "TimeOtp-Secret-Base32");
}

fn uuid_of_kind(doc: &Document, k: u8) -> [u8; 16] {
    read(doc)
        .items
        .iter()
        .find(|i| matches!(&i.body, Body::Record(r) if r.kind == k))
        .expect("the item")
        .uuid
}

fn passphrase_for(fp: [u8; 4]) -> Body {
    Body::Record(
        Record::new(kind::PASSPHRASE)
            .with(field::PASSPHRASE_KEY, &fp)
            .with(field::PASSPHRASE, b"x"),
    )
}

fn share_of(string: &str) -> Body {
    Body::Record(
        Record::new(kind::CODEX32_SHARE)
            .with(field::CODEX32_STRING, string.as_bytes())
            .with(field::CODEX32_KEY, &FP),
    )
}

fn related_of(read: &Read, n: u8) -> Option<Related> {
    read.items
        .iter()
        .find(|i| i.uuid == uuid(n))
        .unwrap()
        .related
}

/// Invariant: Two passphrases of one key are both kept and neither is labelled; two codex32 shares of one set, index and key are labelled as first and second of two, and no other share is.
/// Regression: A second passphrase replaced the first, or two copies of one share were counted as two shares.
/// Owner: domain
#[test]
fn another_passphrase_of_a_key_is_kept_unlabelled_and_a_second_share_is_labelled() {
    let c = compute();
    let mut doc = full();
    let at = |n: u8| place(n, "Passphrases", "");
    let before = read(&doc);
    let own = uuid_of_kind(&doc, kind::PASSPHRASE);
    assert!(before.items.iter().all(|i| i.related.is_none()));
    assert_eq!(
        items::put(&c, &mut doc, &at(80), &passphrase_for(FP)),
        Ok(())
    );
    assert_eq!(
        items::put(&c, &mut doc, &at(81), &share_of(SHARE_A)),
        Ok(())
    );
    // Another key and another index are alone.
    assert_eq!(
        items::put(&c, &mut doc, &at(82), &passphrase_for([1, 2, 3, 4])),
        Ok(())
    );
    assert_eq!(
        items::put(&c, &mut doc, &at(83), &share_of(SHARE_C)),
        Ok(())
    );
    let r = read(&doc);
    assert!(r.unreadable.is_empty());
    let label = |u: [u8; 16]| r.items.iter().find(|i| i.uuid == u).unwrap().related;
    let places = |a: Option<Related>, b: Option<Related>| {
        let mut v = [a.unwrap().place, b.unwrap().place];
        v.sort();
        v
    };
    // Two passphrases for one key are each kept, none labelled.
    assert_eq!(label(own), None);
    assert_eq!(related_of(&r, 80), None);
    assert_eq!(related_of(&r, 82), None);
    let held = r
        .items
        .iter()
        .find(|i| i.uuid != uuid(81) && matches!(&i.body, Body::Record(x) if x.kind == kind::CODEX32_SHARE && i.related.is_some()))
        .unwrap()
        .related;
    assert_eq!(places(held, related_of(&r, 81)), [1, 2]);
    assert_eq!(related_of(&r, 83), None);
    // The item itself again is taken, and stays what it was.
    let again_own = Place { uuid: own, ..at(0) };
    assert_eq!(
        items::put(&c, &mut doc, &again_own, &passphrase_for(FP)),
        Ok(())
    );
    assert_eq!(label_in(&doc, own), None);
}

fn label_in(doc: &Document, u: [u8; 16]) -> Option<Related> {
    read(doc)
        .items
        .iter()
        .find(|i| i.uuid == u)
        .unwrap()
        .related
}

/// Invariant: A person's entry with a note longer than a record holds reads, lists the note as another field, and keeps it through a change that gives it no value.
/// Regression: The long note was written back empty.
/// Owner: domain
#[test]
fn a_persons_entry_with_a_field_of_any_length_reads_and_keeps_it() {
    let c = compute();
    let mut doc = Document::new([0xee; 16], "Vault");
    items::stamp(&mut doc, 1, None).unwrap();
    let big = "x".repeat(65_536);
    doc.root_mut()
        .push_entry(bad(
            90,
            None,
            &[("Notes", &big, false), ("Password", "old", true)],
            &[],
        ))
        .unwrap();
    let first = read(&doc);
    assert!(first.unreadable.is_empty());
    assert_eq!(
        first.items[0].extra,
        [Extra {
            name: faraday_text::Text::of("Notes"),
            protected: false
        }]
    );
    assert!(record_of(&first, 90).field(field::NOTES).is_none());
    let mut doc = again(&doc);
    let mut r = record_of(&first, 90).duplicate();
    r.set(field::PASSWORD, b"new");
    items::put(
        &c,
        &mut doc,
        &place(90, "", ""),
        &Body::Record(r.duplicate()),
    )
    .unwrap();
    let doc = again(&doc);
    let e = doc.root().entries().next().unwrap();
    assert_eq!(e.field("Password").unwrap().value(), "new");
    assert_eq!(e.field("Notes").unwrap().value().len(), 65_536);
    // Given a value, the field is replaced.
    let mut doc = doc;
    r.set(field::NOTES, b"short");
    items::put(&c, &mut doc, &place(90, "", ""), &Body::Record(r)).unwrap();
    let e = doc.root().entries().next().unwrap();
    assert_eq!(e.field("Notes").unwrap().value(), "short");
}

/// Invariant: A backup plan or signed amounts that do not read are neither replaced nor removed, and the others are written and removed beside them.
/// Regression: Signing again replaced amounts that did not read, so a changed amount was not seen.
/// Owner: domain
#[test]
fn a_plan_or_signed_amount_that_does_not_read_is_neither_replaced_nor_removed() {
    let mut doc = full();
    let tx = "cd".repeat(32);
    let signed_key = format!("faraday.signed.{tx}");
    doc.custom_mut()
        .set("faraday.plan.2", "not a plan")
        .unwrap();
    doc.custom_mut().set(&signed_key, "x").unwrap();
    assert_eq!(
        items::put_plan(&mut doc, 2, &plan()),
        Err(Unwritable::Unreadable)
    );
    assert_eq!(
        items::remove_custom(&mut doc, "faraday.plan.2"),
        Err(Unwritable::Unreadable)
    );
    let amounts = Record::new(kind::AMOUNTS)
        .with(field::AMOUNTS_TX, &[0xcd; 32])
        .with(field::AMOUNTS_INPUT, &1u64.to_le_bytes());
    assert_eq!(
        items::put_signed(&mut doc, &amounts),
        Err(Unwritable::Unreadable)
    );
    assert_eq!(
        items::remove_custom(&mut doc, &signed_key),
        Err(Unwritable::Unreadable)
    );
    // A new number and a plan that reads are written and removed as before.
    assert_eq!(items::put_plan(&mut doc, 3, &plan()), Ok(()));
    assert_eq!(items::remove_custom(&mut doc, "faraday.plan.1"), Ok(true));
    assert_eq!(read(&doc).unreadable.len(), 2);
}

/// Invariant: A group's name is held once however many entries and groups are in it.
/// Regression: The name was copied for each entry, so a small crafted file with a long name took the device's memory.
/// Owner: domain
#[test]
fn entries_of_one_group_share_its_path_and_groups_below_share_its_names() {
    // A group name is stored once however many entries are in the group
    // (a large name beside many entries must not be copied per entry).
    let c = compute();
    let mut doc = Document::new([0xee; 16], "Vault");
    let mut outer = Group::new([0x10; 16], "Outer");
    let mut inner = Group::new([0x11; 16], "Inner");
    for n in 0..3u8 {
        outer.push_entry(Entry::new([0x20 + n; 16])).unwrap();
        inner.push_entry(Entry::new([0x30 + n; 16])).unwrap();
    }
    outer.push_group(inner).unwrap();
    doc.root_mut().push_group(outer).unwrap();
    let read = items::read(&c, &doc);
    assert_eq!(read.items.len(), 6, "{:?}", read.unreadable);
    let (outer, inner): (Vec<_>, Vec<_>) = read.items.iter().partition(|i| i.path.len() == 1);
    assert_eq!((outer.len(), inner.len()), (3, 3));
    for group in [&outer, &inner] {
        for it in group.iter() {
            assert!(Arc::ptr_eq(&it.path, &group[0].path));
        }
    }
    assert!(Arc::ptr_eq(&outer[0].path[0], &inner[0].path[0]));
    assert_eq!(inner[0].path[1].as_str(), "Inner");
}

/// Invariant: A key and a codex32 share made on an online computer read back with that mark.
/// Regression: The mark was written for one kind and not read for the other, so a key made online passed for one made offline.
/// Owner: domain
#[test]
fn a_key_or_share_made_online_reads_back_marked() {
    use faraday_vault::records::{is_made_online, mark_made_online};
    let c = compute();
    let mut doc = Document::new([0xee; 16], "Vault");
    let share = Record::new(kind::CODEX32_SHARE)
        .with(field::CODEX32_STRING, SHARE_A.as_bytes())
        .with(field::CODEX32_KEY, &FP);
    for (n, mut r) in [(1, share), (2, seed_record())] {
        mark_made_online(&mut r);
        items::put(&c, &mut doc, &place(n, "Keys", "K"), &Body::Record(r)).unwrap();
    }
    let read = read(&doc);
    assert!(read.unreadable.is_empty(), "{:?}", read.unreadable);
    for n in [1, 2] {
        assert!(is_made_online(record_of(&read, n)), "{n}");
    }
}

/// Invariant: A wallet's ticked keys are written as their numbers from 1, and a wallet with none ticked has no such entry.
/// Regression: The places were written from 0, so the tick moved to the key before at the next open.
/// Owner: domain
#[test]
fn a_wallets_ticked_keys_are_one_custom_data_entry_and_none_is_no_entry() {
    let ticked = records().len() as u8;
    let doc = full();
    let entry = |n: u8| {
        doc.root()
            .groups()
            .flat_map(|g| g.entries())
            .find(|e| e.uuid() == uuid(n))
            .unwrap()
    };
    assert_eq!(entry(ticked).custom().get("faraday.checked"), Some("2,3"));
    assert_eq!(entry(4).custom().get("faraday.checked"), None);
}

/// Invariant: A wallet whose ticked keys do not read opens with none ticked.
/// Regression: The wallet was Unreadable for a tick, or a value out of order ticked another key.
/// Owner: domain
#[test]
fn a_ticked_value_that_does_not_read_is_no_tick_and_the_wallet_still_opens() {
    let policy = format!("wpkh(@0/**)\n{XPUB}");
    // Empty, not a number, 0, one past the most, past a number's size, the same twice.
    let values = ["", "a", "0", "65", "99999999999999999999", "1,1"];
    let mut doc = Document::new([0xee; 16], "Vault");
    for (n, v) in values.iter().enumerate() {
        doc.root_mut()
            .push_entry(bad(
                n as u8,
                Some("wallet"),
                &[("policy", &policy, false)],
                &[("faraday.checked", v)],
            ))
            .unwrap();
    }
    let read = read(&doc);
    assert!(read.unreadable.is_empty(), "{:?}", read.unreadable);
    for (n, v) in values.iter().enumerate() {
        let r = record_of(&read, n as u8);
        assert!(r.field(field::WALLET_CHECKED).is_none(), "{v:?}");
    }
}

/// Invariant: A wallet's ticked keys are kept in order, each once and none past the most a wallet has, read back as given, and clearing them removes the field.
/// Regression: The tenth key and later were written with one digit, so another key was ticked.
/// Owner: domain
#[test]
fn ticked_keys_are_kept_in_order_each_once() {
    use faraday_vault::records::{keys_checked, set_keys_checked};
    let mut r = Record::new(kind::WALLET).with(field::WALLET, b"wpkh(@0/**)");
    set_keys_checked(&mut r, &[63, 9, 1, 9, 64]);
    assert_eq!(r.field(field::WALLET_CHECKED), Some(&b"2,10,64"[..]));
    assert_eq!(keys_checked(&r), [1, 9, 63]);
    set_keys_checked(&mut r, &[]);
    assert!(r.field(field::WALLET_CHECKED).is_none());
}
// ---- A silent payments wallet's record ----

fn silent_wallet(labels: u32) -> faraday_bip::silent_wallet::SilentWallet {
    use faraday_bip::bitcoin::secp256k1::{Secp256k1, SecretKey};
    let secp = Secp256k1::new();
    let key = |b: u8| SecretKey::from_slice(&[b; 32]).unwrap().public_key(&secp);
    faraday_bip::silent_wallet::SilentWallet {
        network: faraday_bip::keys::Network::Mainnet,
        fingerprint: faraday_bip::keys::Fingerprint(FP),
        account: 0,
        scan: key(0x11),
        spend: key(0x22),
        labels,
    }
}

fn silent_record(text: &str) -> Record {
    Record::new(kind::WALLET)
        .with(field::WALLET, text.as_bytes())
        .with(field::WALLET_NAME, b"Silent")
}

/// Invariant: A silent payments wallet is written in its own field, and in no other, and reads back as its text and name.
/// Regression: It was written as a descriptor, which no reader takes, so the wallet was Unreadable at the next open.
/// Owner: domain
#[test]
fn a_silent_payments_record_is_kept_in_its_own_field_and_reads_back_after_a_reopen() {
    let text = silent_wallet(3).to_text();
    let mut doc = Document::new([0xee; 16], "Vault");
    let body = Body::Record(silent_record(&text));
    items::put(&compute(), &mut doc, &place(1, "Wallets", "Silent"), &body).unwrap();
    let doc = again(&doc);
    let entry = doc
        .root()
        .groups()
        .next()
        .unwrap()
        .entries()
        .next()
        .unwrap();
    assert_eq!(entry.field("silent").unwrap().value(), text.as_str());
    assert!(entry.field("descriptor").is_none() && entry.field("policy").is_none());
    let read = read(&doc);
    assert_eq!(fields(record_of(&read, 1)), fields(&silent_record(&text)));
}

/// A document holding `entries` as wallet entries numbered from 1, each
/// with the fields given.
fn silent_doc(entries: &[Vec<(&str, &str)>]) -> Document {
    let mut doc = Document::new([0xee; 16], "Vault");
    items::stamp(&mut doc, 1, None).unwrap();
    for (n, fields) in entries.iter().enumerate() {
        let f: Vec<(&str, &str, bool)> = fields.iter().map(|(k, v)| (*k, *v, false)).collect();
        doc.root_mut()
            .push_entry(bad(n as u8 + 1, Some("wallet"), &f, &[]))
            .unwrap();
    }
    doc
}

/// Invariant: A silent payments field that does not read, or is not spelled as Faraday writes it, is a bad value.
/// Regression: A record with a comment was read, and written back without it.
/// Owner: domain
#[test]
fn a_silent_field_that_is_not_the_one_exact_record_is_damaged_with_a_bad_value() {
    let good = silent_wallet(2).to_text();
    let address = silent_wallet(2).address();
    let mut wrong_sum = address.clone();
    wrong_sum.pop();
    wrong_sum.push('q');
    let cases: Vec<(&str, String)> = vec![
        ("a comment line", format!("# kept\n{good}")),
        (
            "an address that does not read",
            good.replace(&address, &wrong_sum),
        ),
    ];
    let entries: Vec<Vec<(&str, &str)>> = cases
        .iter()
        .map(|(_, t)| vec![("silent", t.as_str())])
        .collect();
    let read = read(&silent_doc(&entries));
    assert!(read.items.is_empty());
    for (n, (what, _)) in cases.iter().enumerate() {
        let u = read
            .unreadable
            .iter()
            .find(|u| u.uuid == Some(uuid(n as u8 + 1)))
            .unwrap_or_else(|| panic!("{what} reads"));
        assert_eq!(
            (u.what.at.as_str(), u.what.fault),
            ("silent", Fault::Value),
            "{what}"
        );
    }
}

/// Invariant: A wallet entry with none or two of its policy, descriptor and silent payments record is Unreadable at the missing or the second one, and one kind of text in another's field is a bad value.
/// Regression: The first of two was read, and the wallet opened was not the one the other names.
/// Owner: domain
#[test]
fn a_wallet_entry_has_exactly_one_of_policy_descriptor_and_silent() {
    let silent = silent_wallet(0).to_text();
    let policy = format!("wpkh(@0/**)\n{XPUB}");
    let descriptor = format!("wpkh({XPUB}/<0;1>/*)");
    type Case<'a> = (Vec<(&'a str, &'a str)>, &'a str, Fault);
    let cases: Vec<Case> = vec![
        (vec![], "policy", Fault::Missing),
        (
            vec![("silent", &silent), ("descriptor", &descriptor)],
            "silent",
            Fault::Twice,
        ),
        (
            vec![("policy", &policy), ("descriptor", &descriptor)],
            "descriptor",
            Fault::Twice,
        ),
        (vec![("descriptor", &silent)], "descriptor", Fault::Value),
    ];
    let entries: Vec<_> = cases.iter().map(|(f, _, _)| f.clone()).collect();
    let read = read(&silent_doc(&entries));
    assert!(read.items.is_empty());
    for (n, (_, at, fault)) in cases.iter().enumerate() {
        let u = read
            .unreadable
            .iter()
            .find(|u| u.uuid == Some(uuid(n as u8 + 1)))
            .unwrap_or_else(|| panic!("case {n} reads"));
        assert_eq!(
            (u.what.at.as_str(), u.what.fault),
            (*at, *fault),
            "case {n}"
        );
    }
}

// --- An Electrum seed's words (docs/VAULT.md §7) ---------------------------

/// Electrum's `test_electrum_seed_segwit` words.
const ELECTRUM_SEGWIT: &str =
    "bitter grass shiver impose acquire brush forget axis eager alone wine silver";

fn hex_of(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The hex of the seed Electrum stretches `words` and `extension` to.
fn electrum_hex(words: &str, extension: &str) -> String {
    hex_of(faraday_bip::electrum::seed(&compute(), words, extension).expose())
}

/// A vault of the one entry `e`, written and read back.
fn read_one(e: Entry) -> Read {
    let mut doc = Document::new([0xee; 16], "Vault");
    items::stamp(&mut doc, 1, None).unwrap();
    let mut g = Group::new([0xdd; 16], "Seeds");
    g.push_entry(e).unwrap();
    doc.root_mut().push_group(g).unwrap();
    read(&doc)
}

/// What one entry read as: its record, or the field and fault it is
/// Unreadable at.
fn one_seed(f: &[(&str, &str, bool)]) -> Result<Record, (String, Fault)> {
    let read = read_one(bad(90, Some("seed"), f, &[]));
    match (read.items.first(), read.unreadable.first()) {
        (Some(item), None) => match &item.body {
            Body::Record(r) => Ok(r.duplicate()),
            Body::Gpg(_) => panic!("a GPG key"),
        },
        (None, Some(u)) => Err((String::from(&*u.what.at), u.what.fault)),
        _ => panic!("one item or one Unreadable"),
    }
}

/// Invariant: A seed item kept with Electrum's words and its extension writes them protected and reads back to the same record: the master seed, the words and the extension as typed.
/// Regression: A vault drops Electrum's words or its extension on a seal, or writes them where a KeePass app shows them in the clear.
/// Owner: domain
#[test]
fn electrums_words_and_extension_read_back_with_their_seed() {
    let c = compute();
    let extension = "Satoshi Nakamoto";
    let seed = faraday_bip::electrum::seed(&c, ELECTRUM_SEGWIT, extension);
    let r = Record::new(kind::KEY)
        .with(field::KEY, &layouts::seed_payload(seed.expose()).unwrap())
        .with(field::KEY_LABEL, b"Electrum")
        .with(field::KEY_ELECTRUM, ELECTRUM_SEGWIT.as_bytes())
        .with(field::KEY_EXTENSION, extension.as_bytes());
    let mut doc = Document::new([0xee; 16], "Vault");
    items::stamp(&mut doc, 1, None).unwrap();
    items::put(
        &c,
        &mut doc,
        &place(1, "Seeds", ""),
        &Body::Record(r.duplicate()),
    )
    .unwrap();
    let written = again(&doc);
    let seed = written
        .root()
        .groups()
        .find(|g| g.name() == "Seeds")
        .unwrap()
        .entries()
        .next()
        .unwrap();
    for (name, value) in [("electrum", ELECTRUM_SEGWIT), ("extension", extension)] {
        let f = seed.field(name).expect(name);
        assert_eq!((f.value(), f.protected()), (value, true), "{name}");
    }
    let read = read(&doc);
    assert!(read.unreadable.is_empty());
    assert_eq!(fields(record_of(&read, 1)), fields(&r));
}

/// Invariant: A seed item whose Electrum words, with its extension or none, do not stretch to its master seed is Unreadable, named at its words: words with the extension left out, words that are no standard or segwit seed, and words beside BIP-39 words; an extension with no words is Unreadable too.
/// Regression: An edited or damaged item loads a key whose Electrum words, written down or checked, are not the key's.
/// Owner: domain
#[test]
fn electrum_words_that_do_not_make_the_seed_are_unreadable() {
    let with_horror = electrum_hex(ELECTRUM_SEGWIT, "horror");
    let not_electrum = electrum_hex(WORDS, "");
    for (hex, words, why) in [
        (&with_horror, ELECTRUM_SEGWIT, "extension left out"),
        (&not_electrum, WORDS, "no Electrum seed"),
    ] {
        assert_eq!(
            one_seed(&[("hex", hex, true), ("electrum", words, true)]).err(),
            Some(("electrum".to_owned(), Fault::Value)),
            "{why}"
        );
    }
    assert_eq!(
        one_seed(&[
            ("Password", WORDS, true),
            ("electrum", ELECTRUM_SEGWIT, true)
        ])
        .err(),
        Some(("electrum".to_owned(), Fault::Value)),
        "beside BIP-39 words"
    );
    let plain = electrum_hex(ELECTRUM_SEGWIT, "");
    assert_eq!(
        one_seed(&[("hex", &plain, true), ("extension", "horror", true)]).err(),
        Some(("extension".to_owned(), Fault::Value))
    );
    assert!(one_seed(&[("hex", &plain, true), ("electrum", ELECTRUM_SEGWIT, true)]).is_ok());
}

/// Invariant: A seed item holding a field this Faraday does not know is Unreadable at that field, never read as its words or seed alone: as an older Faraday reads an item a newer one wrote with more of the seed in it.
/// Regression: An item with Electrum's words is read by an older Faraday as its master seed alone, or its words as BIP-39's, and saved back without them.
/// Owner: domain
#[test]
fn a_seed_item_with_a_field_this_faraday_does_not_know_is_unreadable() {
    let f = [("Password", WORDS, true), ("seed_type", "segwit", true)];
    assert_eq!(
        one_seed(&f).err(),
        Some(("seed_type".to_owned(), Fault::UnknownField))
    );
}
