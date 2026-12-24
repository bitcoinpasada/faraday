//! The store of open vaults: what a vault's records give and to which reveal,
//! what an edit changes and a seal writes, when either is refused, and the
//! keys a vault loads into the session with their marks.
//!
//! Slow: each opening and each seal is an Argon2id run and a whole file's
//! encryption in the debug build, so a test that seals and opens again takes
//! seconds. The vaults are of the smallest size and the lowest cost.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples mint their own work token and keys; library code does not"
)]

use faraday_bip::bip39::{Language, Mnemonic};
use faraday_bip::keys::Network;
use faraday_crypto::work::Compute;
use faraday_keys::Keys;
use faraday_keys::vault::{self, OpenVaults, SEAL_RANDOM_LEN, gpg_field};
use faraday_keys::{Part, Reveal};
use faraday_text::secret::SecretText;
use faraday_vault::file::STEPS_KIB;

/// The plaintext the tests that seal by hand use.
const SMALL: usize = 65_536;
use faraday_vault::kdbx::items::{self, Body, Place};
use faraday_vault::kdbx::xml::Document;
use faraday_vault::kdbx::{self};
use faraday_vault::records::{field, kind};
use faraday_vault::{Cost, Record};

const ABANDON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// A token for the tests' key work, counting nothing (`docs/COMPUTE.md`
/// §3). Cheap.
#[expect(
    clippy::disallowed_methods,
    reason = "a mint: faraday-keys' tests, which cannot reach faraday-core's testkit"
)]
fn compute() -> Compute {
    Compute::new(faraday_crypto::work::Hooks {
        count: |_| {},
        stop: || false,
        progress: |_, _| {},
    })
}

/// The cheapest cost the tests create a vault at: 8 MiB, one pass, one
/// lane.
const COST: Cost = Cost {
    memory_kib: 8192,
    passes: 1,
    lanes: 1,
};

/// A vault with no record, of the smallest size, under `passphrase`.
fn empty(c: &Compute, passphrase: &str) -> Vec<u8> {
    vault::create(
        c,
        [7u8; 16],
        "Test",
        COST,
        passphrase,
        &[7u8; SEAL_RANDOM_LEN],
        None,
    )
    .expect("a vault")
}

/// The file open vault `id` seals to, with the vault closed by it, its
/// new entries' UUIDs from `salt`. Costs the seal's own Argon2id run.
fn seal_with(store: &mut OpenVaults, c: &Compute, id: vault::VaultId, salt: u8) -> Vec<u8> {
    let uuids = uuids_of(store, id, salt);
    let file = store
        .seal_job(id, &[9u8; SEAL_RANDOM_LEN], &uuids, Some(1_780_000_000))
        .expect("a job")
        .run(c)
        .into_file()
        .expect("sealed");
    store.seal_ended(id, true);
    file
}

/// Invariant: A key record identical to one the vault holds is not added again; another key, and a note repeated, are.
/// Regression: The comparison skips a field or counts every kind, so a key is kept twice, or a key with another label or a second equal note is lost.
/// Owner: domain
#[test]
fn a_key_record_identical_to_one_held_is_not_added_again() {
    let c = compute();
    let key = || {
        Record::new(kind::KEY)
            .with(field::KEY_LABEL, b"Main")
            .with(field::KEY_FLAGS, &[1])
    };
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, empty(&c, "pass"), "pass").expect("opens");
    let before = store.records(id).len();
    store.insert(id, key()).expect("kept");
    assert!(store.insert(id, key()).is_none(), "the same key again");
    assert_eq!(store.records(id).len(), before + 1);
    // Another key, and a note repeated, are added.
    store
        .insert(id, Record::new(kind::KEY).with(field::KEY_LABEL, b"Other"))
        .expect("another key");
    let note = || Record::new(kind::NOTE).with(field::NOTE, b"n");
    store.insert(id, note()).expect("kept");
    store.insert(id, note()).expect("a note may repeat");
    assert_eq!(store.records(id).len(), before + 4);
}

/// Invariant: A vault takes no edit and no second seal while it is being sealed, and one whose seal fails stays open with its changes, which the next seal writes.
/// Regression: A failed seal closes the vault or leaves it marked as sealing, so what was typed is lost.
/// Owner: domain
#[test]
fn a_seal_that_fails_leaves_the_vault_open_with_its_changes() {
    let c = compute();
    let note = |n: u8| Record::new(kind::NOTE).with(field::NOTE, &[n]);
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, empty(&c, "pass"), "pass").expect("opens");
    store.insert(id, note(1)).expect("kept");
    let len = store.records(id).len();
    let uuids = uuids_of(&store, id, 0x10);
    let job = store
        .seal_job(id, &[9u8; SEAL_RANDOM_LEN], &uuids, None)
        .expect("a job");
    assert!(
        store.insert(id, note(2)).is_none(),
        "edits refuse while sealing"
    );
    assert!(
        store
            .seal_job(id, &[9u8; SEAL_RANDOM_LEN], &uuids, None)
            .is_none()
    );
    drop(job);
    store.seal_ended(id, false);
    assert_eq!(store.records(id).len(), len, "the changes are kept");
    store.insert(id, note(2)).expect("edits work again");
    let file = seal(&mut store, &c, id);
    let (id, _) = store.unlock(&c, file, "pass").expect("opens");
    assert_eq!(store.records(id).len(), len + 1);
}

fn seal(store: &mut OpenVaults, c: &Compute, id: vault::VaultId) -> Vec<u8> {
    seal_with(store, c, id, 0x10)
}

/// `uuids` for a seal of `id`, each of its 16-byte chunks different.
fn uuids_of(store: &OpenVaults, id: vault::VaultId, salt: u8) -> Vec<u8> {
    let n = store.uuid_bytes(id).expect("held");
    (0..n).map(|i| salt + (i / 16) as u8).collect()
}

/// A vault of the smallest size holding `records`, under `passphrase`.
fn made_with(c: &Compute, passphrase: &str, records: Vec<Record>) -> Vec<u8> {
    let file = empty(c, passphrase);
    if records.is_empty() {
        return file;
    }
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(c, file, passphrase).expect("opens");
    for r in records {
        store.insert(id, r).expect("kept");
    }
    seal_with(&mut store, c, id, 0x80)
}

/// A vault holding one key record of the "abandon" words under
/// `passphrase`.
fn made(c: &Compute, passphrase: &str) -> Vec<u8> {
    let m = Mnemonic::parse(c, Language::English, ABANDON).expect("the words");
    made_with(
        c,
        passphrase,
        vec![
            Record::new(kind::KEY)
                .with(field::KEY, &faraday_vault::records::words_payload(&m))
                .with(field::KEY_LABEL, b"Test"),
        ],
    )
}

/// The place of the first record of kind `k` in open vault `id`.
fn first(store: &OpenVaults, id: vault::VaultId, k: u8) -> usize {
    store.records(id).of(k).next().expect("a record of it").0
}

/// Where the first record after the vault's label is, in a vault opened
/// from a file with one entry or key or a store's first insert.
const AT: usize = 1;

fn entry() -> Record {
    Record::new(kind::ENTRY)
        .with(field::TITLE, b"Mail")
        .with(field::USERNAME, b"me")
        .with(field::PASSWORD, b"hunter2")
        .with(field::NOTES, b"recovery code 1234")
}

/// Invariant: A record read gives its public fields' text, and of a secret field only that it is there and its length.
/// Regression: A read of a public field stops asking whether the field is secret, so a password is readable with no reveal.
/// Owner: domain
#[test]
fn a_record_shows_its_public_fields_and_only_the_length_of_a_secret_one() {
    let c = compute();
    let file = made_with(&c, "pass", vec![entry()]);
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file, "pass").expect("opens");
    let r = store.records(id).get(AT).expect("the entry");
    assert_eq!(r.public_text(field::TITLE), Some("Mail"));
    assert_eq!(r.public_text(field::USERNAME), Some("me"));
    assert_eq!(r.public(field::PASSWORD), None);
    assert!(r.has(field::PASSWORD));
    assert_eq!(r.len(field::PASSWORD), Some(7));
    assert_eq!(r.public_all(field::NOTES).count(), 0);
}

/// Invariant: A secret field of a vault's record is given only to a reveal that names its own part: an entry's password and notes, a key's words.
/// Regression: A field's part is not compared or two are swapped, so a reveal of one secret shows another.
/// Owner: domain
#[test]
fn a_secret_leaves_a_record_only_through_a_reveal_that_names_it() {
    let c = compute();
    let m = Mnemonic::parse(&c, Language::English, ABANDON).expect("the words");
    let key = Record::new(kind::KEY).with(field::KEY, &faraday_vault::records::words_payload(&m));
    let file = made_with(&c, "pass", vec![entry(), key]);
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file, "pass").expect("opens");
    let key = first(&store, id, kind::KEY);
    let words = |part| {
        store
            .reveal(&c, id, key, field::KEY, Reveal::VaultEntry(part))
            .to_string()
    };
    assert_eq!(words(Part::Words), ABANDON);
    assert_eq!(words(Part::Passphrase), "", "another part is not the words");
    let shown = |why| store.reveal(&c, id, AT, field::PASSWORD, why).to_string();
    assert_eq!(shown(Reveal::VaultEntry(Part::Password)), "hunter2");
    assert_eq!(
        shown(Reveal::VaultEntry(Part::EntryNotes)),
        "",
        "another part is not the password"
    );
    assert_eq!(
        &*store.reveal(
            &c,
            id,
            AT,
            field::NOTES,
            Reveal::VaultEntry(Part::EntryNotes)
        ),
        "recovery code 1234"
    );
    assert_eq!(
        &*store.reveal(&c, id, AT, field::TITLE, Reveal::VaultEntry(Part::Password)),
        "",
        "a public field is read as public"
    );
}

/// Invariant: A stored secret is lent for drawing only for the lent reason that names its own field's part; every other reason, part, field or record gives an empty text, a key's words included, and no other reveal takes the lent reason.
/// Regression: The lent reveal gives an entry's password for another part or a public field, or a reveal of a session key, a vault's words or a revocation file answers the lent reason.
/// Owner: domain
#[test]
fn a_lent_reveal_gives_a_secret_field_only_for_its_own_part() {
    let c = compute();
    let m = Mnemonic::parse(&c, Language::English, ABANDON).expect("the words");
    let records = vec![
        entry(),
        Record::new(kind::KEY)
            .with(field::KEY, &faraday_vault::records::words_payload(&m))
            .with(field::KEY_PASSPHRASE, b"extra"),
        Record::new(kind::NOTE).with(field::NOTE, b"a note"),
        Record::new(kind::PASSPHRASE)
            .with(field::PASSPHRASE_KEY, &[1, 2, 3, 4])
            .with(field::PASSPHRASE, b"phrase"),
        Record::new(kind::ENTRY)
            .with(field::TITLE, b"Codes")
            .with(field::TOTP, b"JBSWY3DPEHPK3PXP"),
        gpg_key(),
    ];
    let file = made_with(&c, "pass", records);
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file, "pass").expect("opens");
    let key = first(&store, id, kind::KEY);
    let gpg = first(&store, id, kind::GPG);
    let note = first(&store, id, kind::NOTE);
    let phrase = first(&store, id, kind::PASSPHRASE);
    let totp = store
        .records(id)
        .of(kind::ENTRY)
        .nth(1)
        .expect("the second entry")
        .0;
    let lent = |i, number, why| store.lend(id, i, number, why).to_string();
    let own = Reveal::VaultLent;
    assert_eq!(lent(AT, field::PASSWORD, own(Part::Password)), "hunter2");
    assert_eq!(
        lent(AT, field::NOTES, own(Part::EntryNotes)),
        "recovery code 1234"
    );
    assert_eq!(lent(totp, field::TOTP, own(Part::Totp)), "JBSWY3DPEHPK3PXP");
    assert_eq!(lent(note, field::NOTE, own(Part::Note)), "a note");
    assert_eq!(
        lent(phrase, field::PASSPHRASE, own(Part::Passphrase)),
        "phrase"
    );
    assert_eq!(
        lent(key, field::KEY_PASSPHRASE, own(Part::Passphrase)),
        "extra"
    );
    assert_eq!(
        lent(key, field::KEY, own(Part::Words)),
        "",
        "words cost a parse"
    );
    assert_eq!(
        lent(AT, field::PASSWORD, own(Part::EntryNotes)),
        "",
        "another part is not the password"
    );
    assert_eq!(
        lent(AT, field::PASSWORD, Reveal::VaultEntry(Part::Password)),
        "",
        "the entry reveal is not the lent one"
    );
    assert_eq!(
        lent(AT, field::TITLE, own(Part::Password)),
        "",
        "a public field is read as public"
    );
    assert_eq!(
        lent(AT + 40, field::PASSWORD, own(Part::Password)),
        "",
        "a record that is not there"
    );

    // No other reveal takes the lent reason.
    let mut keys = Keys::on(Network::Mainnet, true);
    keys.add_mnemonic(&c, &m, "pp", "k", None).expect("loads");
    assert_eq!(&*keys.reveal(0, own(Part::Words)), "");
    assert_eq!(
        &*store.reveal(&c, id, key, field::KEY, own(Part::Words)),
        ""
    );
    assert!(
        store
            .words_of(
                &c,
                store.records(id).get(key).expect("key"),
                own(Part::Words)
            )
            .is_none()
    );
    assert!(
        store
            .gpg_new_revocation_file(
                id,
                gpg,
                0,
                faraday_pgp::Reason::Unspecified,
                "",
                own(Part::Revocation)
            )
            .is_none()
    );
}

/// A GPG key made at 1,780,000,000 with no revocation kept yet, as a key
/// made before revocations were kept.
fn gpg_key() -> Record {
    let at = 1_780_000_000u32.to_le_bytes();
    Record::new(kind::GPG)
        .with(gpg_field::PRIMARY, &[1; 32])
        .with(gpg_field::CREATED, &at)
        .with(gpg_field::SUBKEY, &[2; 32])
        .with(gpg_field::SUBKEY_CREATED, &at)
        .with(gpg_field::USER_ID, b"Faraday test")
}

/// Invariant: A GPG key keeps one revocation certificate, read only as its date, which leaves only as a .rev file asked for by name; a new one made does not replace it.
/// Regression: The kept certificate is readable as a public field, leaves for another part's reason, or is written over by a second one.
/// Owner: domain
///
/// Whoever has a key's revocation certificate can revoke it (F32).
#[test]
fn a_kept_revocation_leaves_only_as_a_rev_file_asked_for_by_name() {
    let c = compute();
    let file = made_with(&c, "pass", vec![gpg_key()]);
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file, "pass").expect("opens");
    let rev = Reveal::OutboxFile(Part::Revocation);
    assert!(
        store.gpg_revocation_file(id, AT, rev).is_none(),
        "none kept yet"
    );
    assert_eq!(
        store.gpg_keep_revocation(&c, id, AT, 1_780_000_100),
        Ok(true)
    );
    assert_eq!(
        store.gpg_keep_revocation(&c, id, AT, 1_780_000_200),
        Ok(false),
        "one is kept"
    );
    let r = store.records(id).get(AT).expect("the key");
    assert!(r.has(gpg_field::REVOCATION));
    assert_eq!(r.public(gpg_field::REVOCATION), None);
    assert_eq!(vault::gpg_revocation_kept_at(r), Some(1_780_000_100));
    assert!(
        store
            .gpg_revocation_file(id, AT, Reveal::OutboxFile(Part::Words))
            .is_none(),
        "another part is not the revocation"
    );
    let kept = store
        .gpg_revocation_file(id, AT, rev)
        .expect("the kept one");
    assert!(kept.starts_with("This is a revocation certificate for the OpenPGP key:"));
    let new = store
        .gpg_new_revocation_file(
            id,
            AT,
            1_780_000_300,
            faraday_pgp::Reason::Superseded,
            "",
            rev,
        )
        .expect("a new one");
    assert_ne!(**new, **kept);
    assert_eq!(
        vault::gpg_revocation_kept_at(store.records(id).get(AT).expect("the key")),
        Some(1_780_000_100),
        "a new one does not replace the kept one"
    );
}

/// Invariant: A secret field is written only by the calls that take a secret and a public one only by those that take public text; a refused write changes nothing.
/// Regression: One of the public setters stops asking whether the field is secret, so a secret passes through a call whose caller does not wipe it.
/// Owner: domain
#[test]
fn a_secret_field_is_written_as_secret_and_a_public_one_as_public() {
    let c = compute();
    let file = made_with(&c, "pass", vec![entry()]);
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file, "pass").expect("opens");
    assert!(!store.set_public(id, AT, field::PASSWORD, b"x"));
    assert!(!store.set_secret(
        id,
        AT,
        field::TITLE,
        &zeroize::Zeroizing::new(b"x".to_vec())
    ));
    assert!(
        store
            .set_publics_in(&c, id, AT, &[(field::TITLE, b"x"), (field::PASSWORD, b"x")])
            .is_err()
    );
    assert!(
        store
            .set_public_all_in(&c, id, &[AT], field::PASSWORD, &[b"x"])
            .is_err()
    );
    assert_eq!(
        store.records(id).get(AT).unwrap().public_text(field::TITLE),
        Some("Mail"),
        "refused whole"
    );
    assert!(store.set_public(id, AT, field::TITLE, b"Work"));
    assert!(store.set_secret(
        id,
        AT,
        field::PASSWORD,
        &zeroize::Zeroizing::new(b"correct horse".to_vec())
    ));
    assert_eq!(
        store.records(id).get(AT).unwrap().public_text(field::TITLE),
        Some("Work")
    );
    assert_eq!(
        &*store.reveal(
            &c,
            id,
            AT,
            field::PASSWORD,
            Reveal::VaultEntry(Part::Password)
        ),
        "correct horse"
    );
}

/// Invariant: Every edit of a vault's records moves its version, which a lock reads to tell whether there is a change to seal.
/// Regression: An edit leaves the version as it was, so a lock closes the vault without writing the change.
/// Owner: domain
#[test]
fn every_edit_moves_the_version() {
    let c = compute();
    let m = Mnemonic::parse(&c, Language::English, ABANDON).expect("the words");
    let key = Record::new(kind::KEY).with(field::KEY, &faraday_vault::records::words_payload(&m));
    let file = made_with(&c, "pass", vec![entry(), key, ticked_wallet(b"")]);
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file, "pass").expect("opens");
    let at = |k| first(&store, id, k);
    let (mail, key, wallet) = (at(kind::ENTRY), at(kind::KEY), at(kind::WALLET));
    let note = || Record::new(kind::NOTE).with(field::NOTE, b"n");
    let mut last = store.version(id);
    let mut moved = |now: u64, what: &str| {
        assert!(now > last, "{what} is an edit");
        last = now;
    };
    assert!(store.set_public(id, mail, field::TITLE, b"Work"));
    moved(store.version(id), "a public field");
    let secret = zeroize::Zeroizing::new(b"x".to_vec());
    assert!(store.set_secret(id, mail, field::PASSWORD, &secret));
    moved(store.version(id), "a secret field");
    store
        .set_publics_in(&c, id, mail, &[(field::TITLE, b"Home")])
        .expect("fits");
    moved(store.version(id), "public fields that fit");
    store
        .set_fields(&c, id, Some(mail), kind::ENTRY, &[(field::TITLE, b"Mail")])
        .expect("fits");
    moved(store.version(id), "a form");
    let new = store
        .set_fields(&c, id, None, kind::NOTE, &[(field::NOTE, b"new")])
        .expect("fits");
    moved(store.version(id), "a new form");
    assert!(store.set_loads_at_unlock(id, key, true));
    moved(store.version(id), "loading at unlock");
    assert!(store.set_keys_checked(id, wallet, &[0]));
    moved(store.version(id), "a key ticked");
    assert!(store.replace(id, new, note()));
    moved(store.version(id), "a record replaced");
    store.insert(id, note()).expect("kept");
    moved(store.version(id), "a record added");
    assert!(store.insert_at(id, AT, note()));
    moved(store.version(id), "a record put between");
    assert!(store.remove(id, AT));
    moved(store.version(id), "a record taken out");
    assert_eq!(store.remove_where(id, |r| r.kind() == kind::NOTE), 2);
    moved(store.version(id), "records taken out");
}

/// Invariant: A key record's words, an entry's TOTP code and a GPG key's paperkey each leave only for a reason that names them.
/// Regression: One of the three stops reading the reason, so a screen that asks for another secret is given it.
/// Owner: domain
#[test]
fn the_words_the_totp_code_and_the_paperkey_come_only_for_their_own_reason() {
    let c = compute();
    let m = Mnemonic::parse(&c, Language::English, ABANDON).expect("12 words");
    let file = made_with(
        &c,
        "pass",
        vec![Record::new(kind::KEY).with(field::KEY, &faraday_vault::records::words_payload(&m))],
    );
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file, "pass").expect("opens");
    let key = store.records(id).get(AT).unwrap();
    assert!(store.words_of(&c, key, Reveal::Words).is_some());
    assert!(store.words_of(&c, key, Reveal::SeedQr).is_some());
    assert!(store.words_of(&c, key, Reveal::GpgPaperkey).is_none());
    assert!(
        store
            .words_of(&c, key, Reveal::OutboxFile(Part::Passphrase))
            .is_none()
    );

    let doc = with_entries(&entry_xml(
        9,
        &[
            ("Title", "Mail"),
            ("TimeOtp-Secret-Base32", "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"),
        ],
    ));
    let (id, _) = store.unlock(&c, file_of(&c, &doc), "pass").expect("opens");
    let at = first(&store, id, kind::ENTRY);
    assert!(
        store
            .totp(id, at, Some(59), Reveal::VaultEntry(Part::Totp))
            .is_some()
    );
    assert!(
        store
            .totp(id, at, Some(59), Reveal::VaultEntry(Part::Password))
            .is_none()
    );

    let made = gpg_made();
    let (store, [a, _]) = with_made(&c, &made);
    let gpg = store.records(a).get(AT).unwrap();
    assert!(store.gpg_paperkey(gpg, Reveal::GpgPaperkey).is_some());
    assert!(store.gpg_paperkey(gpg, Reveal::Words).is_none());
}

/// Invariant: What is remembered of a key record's words follows its record: a key replaced is read again, and one whose place moves keeps its own.
/// Regression: A record added or taken out shifts the records but not what is remembered of them, or an edit leaves the old words' count and identity.
/// Owner: domain
#[test]
fn the_words_of_an_edited_key_are_judged_by_the_new_value_and_a_shifted_place_keeps_its_own() {
    let c = compute();
    let parse = |t: &str| Mnemonic::parse(&c, Language::English, t).expect("words");
    let legal = "legal winner thank year wave sausage worth useful legal winner thank yellow";
    let zoo24 = format!("{} vote", ["zoo"; 23].join(" "));
    let key = |t: &str| {
        Record::new(kind::KEY).with(
            field::KEY,
            &faraday_vault::records::words_payload(&parse(t)),
        )
    };
    let file = made_with(&c, "pass", vec![key(ABANDON), key(&zoo24), key(legal)]);
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file, "pass").expect("opens");
    let (a, b, k) = (AT, AT + 1, AT + 2);
    store.warm(&c, id);
    let words = |s: &OpenVaults, i: usize| s.word_count(&c, id, i);
    let tell = |s: &OpenVaults, i: usize| s.words_id(&c, id, i).copied();
    let (id_abandon, id_zoo, id_legal) = (tell(&store, a), tell(&store, b), tell(&store, k));
    assert_eq!(
        [words(&store, a), words(&store, b), words(&store, k)],
        [Some(12), Some(24), Some(12)]
    );
    assert!(id_abandon != id_zoo && id_zoo != id_legal && id_abandon != id_legal);

    // The 24 words are replaced by 12: the count and the id are the new
    // words', the neighbours' are as they were.
    store.replace(id, b, key(ABANDON));
    assert_eq!(words(&store, b), Some(12));
    assert_eq!(tell(&store, b), id_abandon);
    assert_eq!((words(&store, a), tell(&store, a)), (Some(12), id_abandon));
    assert_eq!((words(&store, k), tell(&store, k)), (Some(12), id_legal));

    // Edited again, and then another field of it changed.
    store.replace(id, b, key(&zoo24));
    assert_eq!((words(&store, b), tell(&store, b)), (Some(24), id_zoo));
    store.set_public(id, b, field::TITLE, b"Work");
    assert_eq!((words(&store, b), tell(&store, b)), (Some(24), id_zoo));

    // A record put in before them: each place answers for its own record.
    assert!(store.insert_at(id, AT, Record::new(kind::NOTE).with(field::NOTE, b"n")));
    assert_eq!(words(&store, AT), None);
    assert_eq!(
        (words(&store, a + 1), tell(&store, a + 1)),
        (Some(12), id_abandon)
    );
    assert_eq!(
        (words(&store, b + 1), tell(&store, b + 1)),
        (Some(24), id_zoo)
    );
    assert_eq!(
        (words(&store, k + 1), tell(&store, k + 1)),
        (Some(12), id_legal)
    );

    // A record taken out before them, the note and then the first key.
    assert!(store.remove(id, AT));
    let mut gone = true;
    let abandon = |r: vault::RecordView<'_>| r.kind() == kind::KEY && std::mem::take(&mut gone);
    assert_eq!(store.remove_where(id, abandon), 1);
    assert_eq!((words(&store, a), tell(&store, a)), (Some(24), id_zoo));
    assert_eq!((words(&store, b), tell(&store, b)), (Some(12), id_legal));
    assert_eq!(words(&store, k), None);
}

/// Invariant: A key record copied into another open vault loads there as the key the BIPs publish for its words, and a copy asked to leave a field out lacks it.
/// Regression: The copy loses or changes a field of the key, or keeps the field it was asked to leave out.
/// Owner: domain
#[test]
fn a_key_record_copied_between_vaults_is_the_same_key_there() {
    let c = compute();
    let from = made(&c, "first");
    let to = made_with(&c, "second", Vec::new());
    let mut store = OpenVaults::default();
    let (a, _) = store.unlock(&c, from, "first").expect("opens");
    let (b, _) = store.unlock(&c, to, "second").expect("opens");
    assert_eq!(store.records(b).len(), AT, "only the label");
    store.copy_record(a, AT, b, &[], false).expect("copied");
    assert_eq!(store.records(b).len(), AT + 1);
    let mut keys = Keys::on(Network::Mainnet, true);
    let loaded = store.load_from_vault(
        &c,
        &mut keys,
        b,
        &[AT].into_iter().collect(),
        &Default::default(),
    );
    assert_eq!(loaded[0].0, [0x73, 0xc5, 0xda, 0x0a]);
    let bare = store.copy_out(a, AT, &[field::KEY_LABEL]).expect("a copy");
    assert!(
        !bare.view().has(field::KEY_LABEL),
        "lacking the field asked"
    );
}

// ---- A GPG key restored from its paperkey (docs/GPG-PAPERKEY.md §8) ----

const MADE: u32 = 1_780_000_000;
const YEAR: u32 = 31_536_000;

/// A key as Make makes one, with seeds that start with zero bytes (a
/// shorter secret MPI).
fn gpg_made() -> faraday_keys::gpg::Made {
    let mut primary = zeroize::Zeroizing::new([0x31u8; 32]);
    primary[0] = 0;
    let mut subkey = zeroize::Zeroizing::new([0x42u8; 32]);
    subkey[..2].fill(0);
    faraday_keys::gpg::create(
        &primary,
        &subkey,
        MADE,
        faraday_text::Text::of("Test Person <test@example.com>"),
        2 * YEAR,
    )
}

/// The certificate armoured, read for a restore.
fn read_cert(packets: &[u8]) -> faraday_pgp::Certificate {
    let text = faraday_pgp::armor(faraday_pgp::Armor::PublicKey, packets);
    faraday_pgp::Certificate::read(text.as_bytes()).expect("a certificate of Faraday's shape")
}

/// Two vaults opened from one empty file, Make's key in the first: the
/// store, their ids, and the key's paperkey as its page shows it.
fn with_made(c: &Compute, made: &faraday_keys::gpg::Made) -> (OpenVaults, [vault::VaultId; 2]) {
    let file = made_with(c, "pass", Vec::new());
    let mut store = OpenVaults::default();
    let (a, _) = store.unlock(c, file.clone(), "pass").expect("opens");
    let (b, _) = store.unlock(c, file, "pass").expect("opens");
    store.insert(a, &made.key).expect("kept");
    (store, [a, b])
}

/// The lines typed back, one at a time, as printed: number, colon, bytes
/// and CRC.
fn typed_back(restore: &mut faraday_keys::gpg::Restore, paperkey: &str) {
    for (i, l) in paperkey.lines().enumerate() {
        assert_eq!(restore.next(), i as u32 + 1);
        restore.line(i as u32 + 1, l).expect("each line is taken");
    }
    assert!(restore.complete());
}

/// Invariant: A GPG key restored from the paperkey Faraday shows and its certificate is the record Make wrote, byte for byte, the kept revocation included.
/// Regression: The restore drops or rewrites a field (the expiry, a seed's leading zeros, the revocation), so the key restored is not the one backed up.
/// Owner: domain
#[test]
fn a_key_restored_from_its_paperkey_is_the_record_make_wrote() {
    let c = compute();
    let made = gpg_made();
    let (mut store, [a, b]) = with_made(&c, &made);
    let shown = store
        .gpg_paperkey(store.records(a).get(AT).unwrap(), Reveal::GpgPaperkey)
        .expect("the paperkey");
    let mut restore = faraday_keys::gpg::Restore::new(read_cert(&made.certificate));
    assert_eq!(restore.lines(), None, "the count waits for the lengths");
    typed_back(&mut restore, &shown);
    assert_eq!(restore.lines(), Some(7));
    assert_eq!(
        restore.fingerprints(),
        &[made.facts.fingerprint, made.facts.subkey_fingerprint]
    );
    let restored = restore.finish(&c).expect("restored");
    assert_eq!(restored.set_aside, 0);
    assert_eq!(restored.revoked, None);
    assert_eq!(restored.made.certificate, made.certificate);
    assert_eq!(restored.made.facts.fingerprint, made.facts.fingerprint);
    assert_eq!(restored.made.facts.expiry, made.facts.expiry);
    store.insert(b, &restored.made.key).expect("kept");
    // The two vaults, sealed under one random, are the same bytes: every
    // field of the two records, secret ones included, is the same.
    assert_eq!(seal(&mut store, &c, a), seal(&mut store, &c, b));
}

/// Invariant: A paperkey line mistyped, or not the next one, is refused with nothing of it kept; a line typed again clears those after it, and a wipe forgets every line.
/// Regression: A refused line moves the count or leaves its bytes, or a wipe leaves the secret's lines.
/// Owner: domain
#[test]
fn a_mistyped_line_is_refused_and_typed_again() {
    let c = compute();
    let made = gpg_made();
    let (store, [a, _]) = with_made(&c, &made);
    let shown = store
        .gpg_paperkey(store.records(a).get(AT).unwrap(), Reveal::GpgPaperkey)
        .expect("the paperkey");
    let lines: Vec<&str> = shown.lines().collect();
    let mut restore = faraday_keys::gpg::Restore::new(read_cert(&made.certificate));
    restore.line(1, lines[0]).expect("line 1");
    let wrong = lines[1].replacen(": 00 ", ": 01 ", 1);
    assert_eq!(
        restore.line(2, &wrong),
        Err(faraday_keys::gpg::LineRefused::Line(
            faraday_pgp::paperkey::LineError::Crc
        ))
    );
    assert_eq!(restore.next(), 2, "nothing of it is kept");
    assert_eq!(
        restore.line(3, lines[2]),
        Err(faraday_keys::gpg::LineRefused::Line(
            faraday_pgp::paperkey::LineError::Number { typed: 3 }
        ))
    );
    assert_eq!(
        restore.line(2, &lines[1].replacen("  2:", "  4:", 1)),
        Err(faraday_keys::gpg::LineRefused::Line(
            faraday_pgp::paperkey::LineError::Number { typed: 4 }
        ))
    );
    for (i, l) in lines.iter().enumerate().skip(1) {
        restore.line(i as u32 + 1, l).expect("taken");
    }
    assert!(restore.complete());
    restore.again(3);
    assert!(!restore.complete());
    assert_eq!(restore.next(), 3);
    for (i, l) in lines.iter().enumerate().skip(2) {
        restore.line(i as u32 + 1, l).expect("taken again");
    }
    assert!(restore.finish(&c).is_ok());
    // A lock: every line forgotten, the certificate kept.
    restore.wipe();
    assert_eq!(restore.next(), 1);
    assert_eq!(restore.checked(), 0);
    assert_eq!(restore.certificate().fingerprint(), made.facts.fingerprint);
    assert!(restore.finish(&c).is_err(), "nothing to restore from");
}

/// `gpg --verify` of `sig` over `data` with `cert` imported, at `now`.
/// Fails when gpg is missing.
fn gnupg_verifies(cert: &[u8], data: &[u8], sig: &str, now: u32) -> Option<String> {
    let dir = std::env::temp_dir().join(format!("faraday-keys-restore-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let gpg = |args: &[&str]| {
        std::process::Command::new("gpg")
            .arg("--homedir")
            .arg(&dir)
            .args(["--batch", "--no-tty", "--status-fd", "1"])
            .arg("--faked-system-time")
            .arg(format!("{now}!"))
            .args(args)
            .output()
    };
    let files = [
        ("cert.asc", cert),
        ("data.txt", data),
        ("data.txt.asc", sig.as_bytes()),
    ];
    for (name, bytes) in files {
        std::fs::write(dir.join(name), bytes).unwrap();
    }
    let path = |n: &str| dir.join(n).to_str().unwrap().to_string();
    let out = match gpg(&["--import", &path("cert.asc")]) {
        Ok(o) => o,
        Err(e) => panic!("gpg is not installed ({e}); see docs/DEVELOPING.md"),
    };
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let out = gpg(&["--verify", &path("data.txt.asc"), &path("data.txt")]).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Invariant: A GPG key restored from its paperkey signs a file as Make's does, which GnuPG verifies, and its renewed certificate and new revocation are Make's.
/// Regression: The vault's record is turned back into a key with another subkey or date, so GnuPG refuses its signatures.
/// Owner: domain
#[test]
fn a_restored_key_signs_renews_and_revokes_as_makes_does() {
    let c = compute();
    let made = gpg_made();
    let (mut store, [a, b]) = with_made(&c, &made);
    let shown = store
        .gpg_paperkey(store.records(a).get(AT).unwrap(), Reveal::GpgPaperkey)
        .expect("the paperkey");
    let mut restore = faraday_keys::gpg::Restore::new(read_cert(&made.certificate));
    typed_back(&mut restore, &shown);
    let restored = restore.finish(&c).expect("restored");
    store.insert(b, &restored.made.key).expect("kept");

    let data = b"A file signed after a restore.\n";
    let at = MADE + 600;
    let mine = store.gpg_sign_armored(a, AT, data, at).expect("signs");
    let theirs = store.gpg_sign_armored(b, AT, data, at).expect("signs");
    assert_eq!(mine, theirs);
    let cert = faraday_pgp::armor(faraday_pgp::Armor::PublicKey, &restored.made.certificate);
    if let Some(said) = gnupg_verifies(cert.as_bytes(), data, &theirs, at + 60) {
        assert!(
            said.contains("GOODSIG") && said.contains("VALIDSIG"),
            "{said}"
        );
    }

    let renewed = MADE + YEAR;
    let expiry = Some(renewed - MADE + 2 * YEAR);
    assert_eq!(
        store.gpg_certificate(a, AT, renewed, expiry),
        store.gpg_certificate(b, AT, renewed, expiry)
    );
    let rev = Reveal::OutboxFile(Part::Revocation);
    let (mine, theirs) = (
        store
            .gpg_new_revocation_file(a, AT, renewed, faraday_pgp::Reason::Retired, "Gone", rev)
            .expect("a revocation"),
        store
            .gpg_new_revocation_file(b, AT, renewed, faraday_pgp::Reason::Retired, "Gone", rev)
            .expect("a revocation"),
    );
    assert_eq!(**mine, **theirs);
}

/// Invariant: A certificate with the key's own revocation in it restores a record marked revoked at the revocation's time.
/// Regression: The record is made without the mark, so a revoked key is offered for signing.
/// Owner: domain
#[test]
fn a_revoked_certificate_restores_a_record_marked_revoked() {
    let c = compute();
    let made = gpg_made();
    let (store, [a, _]) = with_made(&c, &made);
    let shown = store
        .gpg_paperkey(store.records(a).get(AT).unwrap(), Reveal::GpgPaperkey)
        .expect("the paperkey");
    let when = MADE + 900;
    let rev = store
        .gpg_new_revocation_file(
            a,
            AT,
            when,
            faraday_pgp::Reason::Compromised,
            "",
            Reveal::OutboxFile(Part::Revocation),
        )
        .expect("a revocation");
    // The revocation's packets, from the armour after the file's colon.
    let armoured = rev.split_once("\n:").expect("the colon").1;
    // Where OpenPGP puts it: straight after the primary key's packet.
    let cert = &made.certificate;
    let primary_end = 2 + usize::from(cert[1]);
    let mut both = cert[..primary_end].to_vec();
    both.extend(packets_of(armoured));
    both.extend_from_slice(&cert[primary_end..]);
    let mut restore = faraday_keys::gpg::Restore::new(read_cert(&both));
    typed_back(&mut restore, &shown);
    let restored = restore.finish(&c).expect("restored");
    assert_eq!(restored.revoked, Some(when));
    assert_eq!(
        restored.made.key.view().public(gpg_field::REVOKED),
        Some(&when.to_le_bytes()[..])
    );
}

/// The packets of one armoured block.
fn packets_of(armoured: &str) -> Vec<u8> {
    let body: String = armoured
        .lines()
        .skip_while(|l| !l.is_empty())
        .skip(1)
        .take_while(|l| !l.starts_with('='))
        .collect();
    let mut out = Vec::new();
    let mut acc = 0u32;
    let mut bits = 0;
    for ch in body.bytes() {
        let v = match ch {
            b'A'..=b'Z' => ch - b'A',
            b'a'..=b'z' => ch - b'a' + 26,
            b'0'..=b'9' => ch - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        acc = acc << 6 | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    out
}

/// paperkey 1.6's output for the key of [`paper_made`]: its base16 lines,
/// comment header and all, and its raw form
/// (`tools/vectors/paperkey/README.md`).
const PRINTED: &str = include_str!("../../../../tools/vectors/paperkey/faraday-key.txt");
const RAW: &[u8] = include_bytes!("../../../../tools/vectors/paperkey/faraday-key.raw");

/// The key paperkey printed [`PRINTED`] and [`RAW`] from, as Make makes it
/// (`faraday-pgp`'s example `paperkey_inputs`).
fn paper_made() -> faraday_keys::gpg::Made {
    let mut primary = zeroize::Zeroizing::new([0x11u8; 32]);
    primary[0] = 0;
    let mut subkey = zeroize::Zeroizing::new([0x22u8; 32]);
    subkey[..2].fill(0);
    faraday_keys::gpg::create(
        &primary,
        &subkey,
        MADE,
        faraday_text::Text::of("Test Person <test@example.com>"),
        2 * YEAR,
    )
}

/// The base16 lines of [`PRINTED`], its comments left out.
fn printed_lines() -> Vec<&'static str> {
    PRINTED
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .collect()
}

/// Invariant: A code holding paperkey 1.6's own output, its base16 lines with their comments or its raw form, restores the key it was printed from.
/// Regression: The comment lines or the raw form stop being read, so a paperkey made with paperkey cannot be scanned.
/// Owner: domain
#[test]
fn a_paperkey_code_in_either_of_paperkeys_forms_restores_the_key() {
    let c = compute();
    let made = paper_made();
    for code in [PRINTED.as_bytes(), RAW] {
        let mut r = faraday_keys::gpg::Restore::new(read_cert(&made.certificate));
        r.paperkey_code(code).expect("the code is taken");
        assert!(r.complete());
        assert_eq!(
            r.fingerprints(),
            &[made.facts.fingerprint, made.facts.subkey_fingerprint]
        );
        let restored = r.finish(&c).expect("restored from the code");
        assert_eq!(restored.made.certificate, made.certificate);
    }
}

/// Invariant: A paperkey code that is damaged, short, too long, another key's or no paperkey is refused by what is wrong with it, and the lines typed before it stay.
/// Regression: A refused code is taken in part, or clears the lines typed.
/// Owner: domain
#[test]
fn a_paperkey_code_that_does_not_hold_is_refused_and_keeps_the_lines_typed() {
    use faraday_keys::gpg::{CodeRefused, LineRefused};
    use faraday_pgp::Refusal;
    use faraday_pgp::paperkey::LineError;
    let made = paper_made();
    let mut r = faraday_keys::gpg::Restore::new(read_cert(&made.certificate));
    r.line(1, printed_lines()[0]).expect("line 1");
    // A digit changed on line 3: refused at line 3, as paperkey refuses it.
    let wrong = PRINTED.replacen("  3: 11", "  3: 12", 1);
    assert_eq!(
        r.paperkey_code(wrong.as_bytes()),
        Err(CodeRefused::Line(3, LineRefused::Line(LineError::Crc)))
    );
    // A byte of the raw form changed: its CRC does not match.
    let mut raw = RAW.to_vec();
    raw[30] ^= 1;
    assert_eq!(
        r.paperkey_code(&raw),
        Err(CodeRefused::Paperkey(Refusal::Crc))
    );
    // The lines without the whole data's CRC.
    let cut: String = printed_lines()[..6]
        .iter()
        .map(|l| format!("{l}\n"))
        .collect();
    assert_eq!(r.paperkey_code(cut.as_bytes()), Err(CodeRefused::Short));
    // Something after the whole data's CRC.
    let more = format!("{PRINTED}  8: 00 000000\n");
    assert_eq!(r.paperkey_code(more.as_bytes()), Err(CodeRefused::After(8)));
    // Something else entirely.
    assert_eq!(
        r.paperkey_code(b"cHNidP8BAH0CAAAAAQ"),
        Err(CodeRefused::NotPaperkey)
    );
    // Another key's paperkey: refused at line 1.
    let other = gpg_made();
    let mut theirs = faraday_keys::gpg::Restore::new(read_cert(&other.certificate));
    assert!(matches!(
        theirs.paperkey_code(PRINTED.as_bytes()),
        Err(CodeRefused::Line(
            1,
            LineRefused::Paperkey(Refusal::OtherKey(_))
        ))
    ));
    assert!(matches!(
        theirs.paperkey_code(RAW),
        Err(CodeRefused::Paperkey(Refusal::OtherKey(_)))
    ));
    // Line 1 typed before is still there.
    assert_eq!(r.checked(), 1);
    assert_eq!(r.next(), 2);
}

// ---- Files built here, and what the store does to them ----

/// A document of an empty vault, as a seal leaves one.
fn fresh_doc() -> Document {
    let mut doc = Document::new([7u8; 16], "Test");
    items::stamp(&mut doc, 1, None).expect("stamped");
    doc
}

/// The file of `doc` at the smallest size, at the tests' cost, under
/// "pass".
fn file_of(c: &Compute, doc: &Document) -> Vec<u8> {
    let random = [5u8; kdbx::RANDOM_LEN];
    let xml = doc.write(kdbx::inner_key_of(&random));
    let contents = kdbx::Contents {
        document: &xml,
        binaries: faraday_vault::kdbx::Binaries::all(&[]),
        public_custom_data: None,
    };
    kdbx::seal(c, "pass", COST, &random, &contents, SMALL).expect("sealed")
}

/// Puts `body` in `doc` as the entry `[n; 16]`, in group `group`.
fn put(c: &Compute, doc: &mut Document, n: u8, group: &str, body: &Body) {
    let place = Place {
        uuid: [n; 16],
        group,
        group_uuid: [0xa0; 16],
        title: "Title",
        now: None,
    };
    items::put(c, doc, &place, body).expect("put");
}

fn titled(title: &str) -> Body {
    Body::Record(Record::new(kind::ENTRY).with(field::TITLE, title.as_bytes()))
}

fn sealed_open(file: &[u8]) -> faraday_vault::file::Opened {
    faraday_vault::file::open(&compute(), file, "pass").expect("opens")
}

/// Invariant: A change of one entry is sealed into that entry, and every other entry of the file stays as it was.
/// Regression: The place a record was read from slips by one, so the change is written over another entry or makes a new one.
/// Owner: domain
#[test]
fn a_change_by_place_is_a_change_of_that_entry_alone() {
    let c = compute();
    let mut doc = fresh_doc();
    put(&c, &mut doc, 1, "", &titled("Mail"));
    put(&c, &mut doc, 2, "", &titled("Bank"));
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file_of(&c, &doc), "pass").expect("opens");
    let bank = store
        .records(id)
        .iter()
        .find(|(_, r)| r.public_text(field::TITLE) == Some("Bank"))
        .expect("the bank")
        .0;
    assert!(store.set_public(id, bank, field::TITLE, b"Work"));
    let sealed = seal(&mut store, &c, id);
    let (again, _) = store.unlock(&c, sealed.clone(), "pass").expect("opens");
    let mut titles: Vec<String> = store
        .records(again)
        .of(kind::ENTRY)
        .map(|(_, r)| r.public_text(field::TITLE).unwrap_or("").to_string())
        .collect();
    titles.sort();
    assert_eq!(titles, ["Mail", "Work"]);
    let mut uuids: Vec<[u8; 16]> = sealed_open(&sealed)
        .read()
        .items
        .iter()
        .map(|i| i.uuid)
        .collect();
    uuids.sort();
    assert_eq!(uuids, [[1; 16], [2; 16]], "the same two entries");
}

/// Invariant: A vault past its ceiling that is asked whether it has room and then how full it is counts its document once.
/// Regression: The count made for the first answer is not kept, so each frame that shows the size copies the whole document.
/// Owner: domain
#[test]
fn a_vault_past_its_ceiling_is_counted_once() {
    let c = compute();
    let mut store = OpenVaults::default();
    store.lower_limit(0);
    let (id, _) = store.unlock(&c, empty(&c, "pass"), "pass").expect("opens");
    let none: [&Record; 0] = [];
    let before = faraday_vault::kdbx::xml::writes();
    assert!(!store.fits(&c, id, &[], &none), "past a limit of nothing");
    let counted = faraday_vault::kdbx::xml::writes();
    assert!(counted > before, "the room was counted from a document");
    let used = store.records(id).counted(&c).expect("counted");
    assert!(used > 0);
    assert_eq!(
        faraday_vault::kdbx::xml::writes(),
        counted,
        "the count was made again"
    );
}

/// Invariant: An edit of a vault nowhere near its ceiling writes no document.
/// Regression: The room is always counted exactly, so each edit costs a write of the whole vault.
/// Owner: domain
#[test]
fn an_edit_under_the_ceiling_writes_no_document() {
    let c = compute();
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, empty(&c, "pass"), "pass").expect("opens");
    let before = faraday_vault::kdbx::xml::writes();
    let first = store
        .set_fields(&c, id, None, kind::NOTE, &note_of(b"first"))
        .expect("added");
    store
        .set_fields(&c, id, Some(first), kind::NOTE, &note_of(b"first, edited"))
        .expect("edited");
    let extra = Record::new(kind::NOTE).with(field::NOTE, b"more");
    assert!(store.fits(&c, id, &[], &[&extra]));
    assert_eq!(
        faraday_vault::kdbx::xml::writes(),
        before,
        "the edits wrote a document"
    );
}

/// Invariant: Whether records fit is answered to the byte: at the size the vault takes with them in they fit, and one step over they do not, a key whose title is worked out at the seal included.
/// Regression: The records asked about are counted otherwise than records held (a title, a group or a UUID left out), so one let in does not fit at the seal.
/// Owner: domain
#[test]
fn fits_says_what_the_vault_takes_once_the_records_are_in() {
    const N: usize = 30_000;
    let c = compute();
    let m = Mnemonic::parse(&c, Language::English, ABANDON).expect("the words");
    let key = Record::new(kind::KEY).with(field::KEY, &faraday_vault::records::words_payload(&m));
    let note = |n: usize| Record::new(kind::NOTE).with(field::NOTE, &vec![b'x'; n]);
    let file = empty(&c, "pass");
    let limit = {
        let mut store = OpenVaults::default();
        let (id, _) = store.unlock(&c, file.clone(), "pass").expect("opens");
        store.insert(id, key.duplicate()).expect("kept");
        store.insert(id, note(N)).expect("kept");
        // Past a limit of nothing the size is counted, not bounded.
        store.lower_limit(0);
        store.records(id).used(&c)
    };
    let mut store = OpenVaults::default();
    store.lower_limit(limit);
    let (id, _) = store.unlock(&c, file, "pass").expect("opens");
    assert!(store.fits(&c, id, &[], &[&key, &note(N)]));
    // A note is written Base64 (4 bytes for 3), so three bytes more is at
    // least four over.
    assert!(!store.fits(&c, id, &[], &[&key, &note(N + 3)]));
}

/// Invariant: Where the count of a vault takes a copy that free memory does not hold, the answer is that memory is short, with no size given, and the store says once that a count was not made; told of more room, the next count is made.
/// Regression: A count that could not be made is taken as one that fits or as a full vault, or the store never says that the memory is worth reading again.
/// Owner: domain
#[test]
fn a_vault_too_large_to_count_in_free_memory_is_short_and_neither_full_nor_fits() {
    let c = compute();
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, empty(&c, "pass"), "pass").expect("opens");
    store.lower_limit(0);
    let none: [&Record; 0] = [];
    store.set_copy_room(Some(0));
    assert!(matches!(
        store.fit(&c, id, &[], &none),
        vault::Room::Short(n) if n > 0
    ));
    assert_eq!(store.records(id).counted(&c), None);
    assert_eq!(store.held_exact(&c, id), None);
    assert!(store.take_copy_short() && !store.take_copy_short());
    store.set_copy_room(Some(usize::MAX - 1));
    assert_eq!(store.fit(&c, id, &[], &none), vault::Room::Full);
    assert!(!store.take_copy_short());
}

/// Invariant: A vault that is read-only takes no edit by any call, has no room and is not sealed.
/// Regression: One of the calls that edit stops asking whether the vault may be changed, so a file of a newer Faraday is written over.
/// Owner: domain
#[test]
fn every_edit_is_refused_on_a_read_only_vault() {
    let c = compute();
    let mut newer = fresh_doc();
    put(&c, &mut newer, 1, "", &titled("Mail"));
    newer.custom_mut().set("faraday.format", "2").expect("set");
    let mut store = OpenVaults::default();
    let (w, _) = store.unlock(&c, made(&c, "pass"), "pass").expect("opens");
    let (id, _) = store
        .unlock(&c, file_of(&c, &newer), "pass")
        .expect("opens");
    assert!(store.read_only(id).is_some());
    let len = store.records(id).len();
    // The vault's name: the one record a newer file still gives.
    let i = first(&store, id, kind::SLOT_LABEL);
    let note = Record::new(kind::NOTE).with(field::NOTE, b"n");
    assert!(!store.set_public(id, i, field::LABEL, b"x"));
    assert!(!store.replace(id, i, note.duplicate()));
    assert!(!store.remove(id, i));
    assert_eq!(store.remove_where(id, |_| true), 0);
    assert!(!store.insert_at(id, i, note.duplicate()));
    assert!(store.insert(id, note.duplicate()).is_none());
    assert!(store.copy_record(w, AT, id, &[], false).is_none());
    assert!(
        store
            .set_fields(&c, id, None, kind::NOTE, &[(field::NOTE, b"n")])
            .is_err()
    );
    assert!(
        store
            .set_publics_in(&c, id, i, &[(field::LABEL, b"x")])
            .is_err()
    );
    assert!(
        store
            .set_public_all_in(&c, id, &[i], field::LABEL, &[b"x"])
            .is_err()
    );
    assert!(!store.fits(&c, id, &[], &[] as &[&Record]));
    assert!(
        store
            .seal_job(id, &[9u8; SEAL_RANDOM_LEN], &[0u8; 64], None)
            .is_none()
    );
    assert_eq!(store.records(id).len(), len);
    assert_eq!(store.version(id), 0, "nothing was edited");
}

/// The entry of a person's other app as that app wrote it.
fn entry_xml(n: u8, fields: &[(&str, &str)]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let u = [n; 16];
    let mut id = String::new();
    for ch in u.chunks(3) {
        let v = (u32::from(ch[0]) << 16)
            | (u32::from(*ch.get(1).unwrap_or(&0)) << 8)
            | u32::from(*ch.get(2).unwrap_or(&0));
        for k in 0..4 {
            if k <= ch.len() {
                id.push(A[((v >> (18 - 6 * k)) & 63) as usize] as char);
            } else {
                id.push('=');
            }
        }
    }
    let f: String = fields
        .iter()
        .map(|(k, v)| format!("<String><Key>{k}</Key><Value>{v}</Value></String>"))
        .collect();
    format!("<Entry><UUID>{id}</UUID>{f}</Entry>")
}

fn with_entries(xml: &str) -> Document {
    let mut text = String::from_utf8(fresh_doc().write(&[0; 64]).to_vec()).expect("text");
    let at = text.rfind("</Group></Root>").expect("the root's end");
    text.insert_str(at, xml);
    Document::read(text.as_bytes(), &[0; 64]).expect("reads")
}

/// Invariant: An entry of another app that was not changed keeps every field as that app wrote it when the vault is sealed after another change.
/// Regression: A seal writes every entry again in Faraday's form, so a field or the form of a TOTP secret is lost to the app that made it.
/// Owner: domain
#[test]
fn a_persons_entry_that_was_not_changed_keeps_the_fields_its_app_wrote() {
    let c = compute();
    let doc = with_entries(&entry_xml(
        9,
        &[
            ("Title", "Mail"),
            ("UserName", "me"),
            ("Custom Thing", "kept"),
            ("TimeOtp-Secret-Base32", "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"),
        ],
    ));
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file_of(&c, &doc), "pass").expect("opens");
    store.insert(
        id,
        Record::new(kind::NOTE).with(field::NOTE, b"another change"),
    );
    let sealed = seal(&mut store, &c, id);
    let opened = sealed_open(&sealed);
    let item = opened
        .read()
        .items
        .iter()
        .find(|i| i.uuid == [9; 16])
        .expect("the entry");
    let names: Vec<&str> = item.extra.iter().map(|e| e.name.as_str()).collect();
    assert!(names.contains(&"Custom Thing"), "{names:?}");
    assert!(names.contains(&"TimeOtp-Secret-Base32"), "{names:?}");
    assert!(!names.contains(&"otp"), "not turned into another form");
}

/// Invariant: A GPG key not in Faraday's own shape is listed as unreadable, gives no record, and is written back as it was read.
/// Regression: A key that does not read is dropped from both lists, or is taken out of the file at the next seal.
/// Owner: domain
#[test]
fn a_gpg_key_that_is_not_faradays_own_is_unreadable_and_written_back_as_read() {
    use faraday_vault::kdbx::items::GpgKey;
    let c = compute();
    let key = |seed: u8| faraday_pgp::Key {
        primary_seed: [seed; 32],
        created: MADE,
        subkey_seed: [seed + 1; 32],
        subkey_created: MADE,
        user_ids: vec![faraday_text::Text::of("Test Person <test@example.com>")],
        expiry: YEAR,
    };
    let k = key(0x11);
    let foreign = GpgKey {
        title: faraday_text::Text::of("Foreign"),
        key: faraday_text::Text::from_utf8_lossy(&faraday_pgp::armor_secret(&k, MADE)),
        // Another key's certificate: not the key's own.
        public: Some(faraday_pgp::armor(
            faraday_pgp::Armor::PublicKey,
            &key(0x33).certificate(MADE),
        )),
        revocation: None,
        revoked: None,
    };
    let mut doc = fresh_doc();
    put(&c, &mut doc, 4, "GPG keys", &Body::Gpg(foreign));
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file_of(&c, &doc), "pass").expect("opens");
    assert_eq!(
        store.records(id).of(kind::GPG).count(),
        0,
        "no record of it"
    );
    let lost = store.unreadable(id);
    assert_eq!(lost.len(), 1);
    assert_eq!(lost[0].title, "Foreign");
    assert_eq!(lost[0].uuid, Some([4; 16]));
    store.insert(
        id,
        Record::new(kind::NOTE).with(field::NOTE, b"another change"),
    );
    let sealed = seal(&mut store, &c, id);
    let before = sealed_open(&file_of(&c, &doc));
    let after = sealed_open(&sealed);
    let gpg = |o: &faraday_vault::file::Opened| {
        o.read()
            .items
            .iter()
            .find(|i| i.uuid == [4; 16])
            .and_then(|i| match &i.body {
                Body::Gpg(g) => Some((g.title.clone(), g.key.to_string(), g.public.clone())),
                Body::Record(_) => None,
            })
            .expect("the key")
    };
    assert_eq!(gpg(&after), gpg(&before), "written back as it was read");
}

/// Invariant: Signed amounts changed to another transaction's are sealed under that transaction alone.
/// Regression: The old transaction's key stays in the file beside the new one.
/// Owner: domain
#[test]
fn an_edited_transactions_amounts_leave_no_trace_of_the_old_transaction() {
    let c = compute();
    let amounts = |tx: u8| {
        Record::new(kind::AMOUNTS)
            .with(field::AMOUNTS_TX, &[tx; 32])
            .with(field::AMOUNTS_INPUT, &5u64.to_le_bytes())
    };
    let mut doc = fresh_doc();
    items::put_signed(&mut doc, &amounts(1)).expect("put");
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file_of(&c, &doc), "pass").expect("opens");
    let at = first(&store, id, kind::AMOUNTS);
    assert!(store.replace(id, at, amounts(2)));
    let sealed = seal(&mut store, &c, id);
    let opened = sealed_open(&sealed);
    let keys: Vec<&str> = opened
        .read()
        .custom
        .iter()
        .map(|k| k.key.as_str())
        .collect();
    assert_eq!(keys, [format!("faraday.signed.{}", "02".repeat(32))]);
}

fn amounts_of(tx: u8) -> Record {
    Record::new(kind::AMOUNTS)
        .with(field::AMOUNTS_TX, &[tx; 32])
        .with(field::AMOUNTS_INPUT, &5u64.to_le_bytes())
}

fn custom_keys(file: &[u8]) -> Vec<String> {
    sealed_open(file)
        .read()
        .custom
        .iter()
        .map(|k| String::from(&*k.key))
        .collect()
}

/// Invariant: Signed amounts taken out and added again are in the sealed file.
/// Regression: The seal writes what was added before it takes out what was removed, so the amounts are lost.
/// Owner: domain
#[test]
fn amounts_removed_and_added_again_are_still_there_after_a_seal() {
    let c = compute();
    let mut doc = fresh_doc();
    items::put_signed(&mut doc, &amounts_of(1)).expect("put");
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file_of(&c, &doc), "pass").expect("opens");
    let at = first(&store, id, kind::AMOUNTS);
    assert!(store.remove(id, at));
    store.insert(id, amounts_of(1)).expect("added");
    let sealed = seal(&mut store, &c, id);
    assert_eq!(
        custom_keys(&sealed),
        [format!("faraday.signed.{}", "01".repeat(32))]
    );
}

/// Invariant: A MuSig2 nonce record added is sealed under its transaction, and one replaced by another transaction's leaves nothing of the first.
/// Regression: A nonce record has no place in the file, or the spent transaction's stays beside the new one.
/// Owner: domain
#[test]
fn a_nonce_record_inserted_is_written_and_one_replaced_leaves_no_old_key() {
    let c = compute();
    let nonces = |tx: u8, msg: u8| {
        Record::new(kind::NONCES)
            .with(field::NONCES_TX, &[tx; 32])
            .with(
                field::NONCES_ENTRY,
                &[[1u8; 32], [2u8; 32], [msg; 32]].concat(),
            )
    };
    let mut store = OpenVaults::default();
    let (id, _) = store
        .unlock(&c, file_of(&c, &fresh_doc()), "pass")
        .expect("opens");
    store.insert(id, nonces(3, 4)).expect("added");
    let sealed = seal(&mut store, &c, id);
    assert_eq!(
        custom_keys(&sealed),
        [format!("faraday.nonces.{}", "03".repeat(32))]
    );
    let (id, _) = store.unlock(&c, sealed, "pass").expect("opens again");
    let at = first(&store, id, kind::NONCES);
    assert!(store.replace(id, at, nonces(5, 6)));
    let sealed = seal(&mut store, &c, id);
    assert_eq!(
        custom_keys(&sealed),
        [format!("faraday.nonces.{}", "05".repeat(32))]
    );
}

/// Seals open vault `id` and says why it gave no file; the vault stays
/// open with its changes.
fn refused(store: &mut OpenVaults, c: &Compute, id: vault::VaultId) -> faraday_vault::file::Error {
    let uuids = uuids_of(store, id, 0x10);
    let err = store
        .seal_job(id, &[9u8; SEAL_RANDOM_LEN], &uuids, None)
        .expect("a job")
        .run(c)
        .error()
        .expect("refused");
    store.seal_ended(id, false);
    err
}

/// Invariant: A record the seal cannot write refuses the seal, as the room check says beforehand, and the vault stays open with its changes.
/// Regression: The seal leaves the record out and says it succeeded, so the change is lost unseen.
/// Owner: domain
#[test]
fn a_change_the_seal_cannot_write_refuses_the_seal_and_keeps_the_vault_open() {
    let c = compute();
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, empty(&c, "pass"), "pass").expect("opens");
    let before = store.records(id).len();
    let round = Record::new(kind::ROUND);
    assert!(!store.fits(&c, id, &[], &[&round]), "fits agrees");
    store.insert(id, round).expect("kept");
    assert!(matches!(
        refused(&mut store, &c, id),
        faraday_vault::file::Error::Unwritable(_)
    ));
    assert_eq!(store.records(id).len(), before + 1, "the changes are kept");
}

/// Invariant: A vault whose last plan number is taken refuses a new plan, at the check and at the seal, and takes and seals every other change.
/// Regression: Finding the next number fails for any change, so such a vault can never be sealed again.
/// Owner: domain
#[test]
fn a_new_plan_with_no_number_left_refuses_the_seal_but_other_changes_seal() {
    let c = compute();
    let plan = Record::new(kind::PLAN)
        .with(field::PLAN_WALLET, b"Wallet")
        .with(field::PLAN_PLACE, b"Home");
    let mut doc = fresh_doc();
    items::put_plan(&mut doc, u32::MAX, &plan).expect("put");
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file_of(&c, &doc), "pass").expect("opens");
    let note = Record::new(kind::NOTE).with(field::NOTE, b"n");
    assert!(store.fits(&c, id, &[], &[&note]), "no new plan, no number");
    assert!(!store.fits(&c, id, &[], &[&plan]));
    store.insert(id, plan.duplicate()).expect("kept");
    assert!(matches!(
        refused(&mut store, &c, id),
        faraday_vault::file::Error::Unwritable(_)
    ));
    let at = store.records(id).len() - 1;
    assert!(store.remove(id, at));
    store.insert(id, note).expect("kept");
    let sealed = seal(&mut store, &c, id);
    assert_eq!(custom_keys(&sealed), ["faraday.plan.4294967295"]);
}

/// Invariant: Of two new plans where the file has one number left, the second is refused when it is added, as the seal would refuse it.
/// Regression: The check passes over a plan added before and hands its number out again, so the refusal comes only at the seal.
/// Owner: domain
#[test]
fn a_second_new_plan_with_one_number_left_is_refused_where_the_first_fits() {
    let c = compute();
    let plan = Record::new(kind::PLAN)
        .with(field::PLAN_WALLET, b"Wallet")
        .with(field::PLAN_PLACE, b"Home");
    let mut doc = fresh_doc();
    items::put_plan(&mut doc, u32::MAX - 1, &plan).expect("put");
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file_of(&c, &doc), "pass").expect("opens");
    assert!(store.fits(&c, id, &[], &[&plan]), "the last number");
    store.insert(id, plan.duplicate()).expect("kept");
    assert!(!store.fits(&c, id, &[], &[&plan]), "none left");
}

/// Invariant: A record put in with no check that the seal refuses is found by the next room check, and edits are taken again once it is out.
/// Regression: The check looks at the new change alone, so a vault is edited on that can no longer be sealed.
/// Owner: domain
#[test]
fn a_record_put_unchecked_that_the_seal_refuses_makes_the_next_edit_refused() {
    let c = compute();
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, empty(&c, "pass"), "pass").expect("opens");
    let note = Record::new(kind::NOTE).with(field::NOTE, b"n");
    assert!(store.fits(&c, id, &[], &[&note]));
    let junk = Record::new(kind::SHEET).with(field::SHEET, b"junk");
    let at = store.insert(id, junk).expect("kept");
    assert!(!store.fits(&c, id, &[], &[&note]));
    assert!(matches!(
        refused(&mut store, &c, id),
        faraday_vault::file::Error::Unwritable(_)
    ));
    assert!(store.remove(id, at));
    assert!(store.fits(&c, id, &[], &[&note]));
}

/// Invariant: Asking whether a vault fits without a record the seal refuses does not count that record as checked: it is still found afterwards.
/// Regression: The check marks every record as passed, the one it left out included.
/// Owner: domain
#[test]
fn asking_to_fit_without_a_record_does_not_clear_it_of_the_seals_refusal() {
    let c = compute();
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, empty(&c, "pass"), "pass").expect("opens");
    let note = Record::new(kind::NOTE).with(field::NOTE, b"n");
    let junk = Record::new(kind::SHEET).with(field::SHEET, b"junk");
    let at = store.insert(id, junk).expect("kept");
    assert!(store.fits(&c, id, &[at], &[&note]), "without it, it fits");
    assert!(!store.fits(&c, id, &[], &[&note]), "but it is still there");
}

/// Invariant: A file whose entry has the UUID the checks count from still takes new records.
/// Regression: The stand-in UUIDs are not compared with the file's, so a crafted file makes every new record collide.
/// Owner: domain
#[test]
fn an_entry_with_a_counting_uuid_does_not_make_every_new_record_refused() {
    let c = compute();
    let entry = "<Entry><UUID>AQAAAAAAAAAAAAAAAAAAAA==</UUID>\
        <String><Key>Title</Key><Value>a</Value></String>\
        <String><Key>Title</Key><Value>b</Value></String></Entry>";
    let doc = with_entries(entry);
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file_of(&c, &doc), "pass").expect("opens");
    let note = Record::new(kind::NOTE).with(field::NOTE, b"n");
    assert!(store.fits(&c, id, &[], &[&note]));
}

/// Invariant: A note whose text is cleared and an entry whose title is cleared stay records, with their other fields, and are sealed.
/// Regression: Clearing a required field takes it out, so the record no longer reads and the vault cannot be sealed.
/// Owner: domain
#[test]
fn a_note_and_an_entry_with_nothing_typed_stay_editable_and_seal() {
    let c = compute();
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, empty(&c, "pass"), "pass").expect("opens");
    let n = store
        .set_fields(&c, id, None, kind::NOTE, &[(field::NOTE, b"text")])
        .expect("a note");
    store
        .set_fields(&c, id, Some(n), kind::NOTE, &[(field::NOTE, b"")])
        .expect("the text cleared is not a full vault");
    let e = store
        .set_fields(&c, id, None, kind::ENTRY, &[(1, b"Mail"), (2, b"me")])
        .expect("an entry");
    assert!(store.set_public(id, e, 1, b""), "the title cleared");
    let sealed = seal(&mut store, &c, id);
    let (id, _) = store.unlock(&c, sealed, "pass").expect("opens");
    assert_eq!(store.records(id).of(kind::NOTE).count(), 1);
    let (_, entry) = store.records(id).of(kind::ENTRY).next().expect("the entry");
    assert_eq!(entry.public(2), Some(&b"me"[..]), "its other fields stay");
}

/// Invariant: An entry whose TOTP secret another app wrote in its own fields still gives its code after another field is edited.
/// Regression: An edited entry is read for its code from Faraday's own field alone, which that app never wrote.
/// Owner: domain
#[test]
fn an_edit_of_an_entry_keeps_its_totp_code() {
    let c = compute();
    let doc = with_entries(&entry_xml(
        9,
        &[
            ("Title", "Mail"),
            ("UserName", "me"),
            ("TimeOtp-Secret-Base32", "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"),
        ],
    ));
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file_of(&c, &doc), "pass").expect("opens");
    let at = first(&store, id, kind::ENTRY);
    assert!(store.set_public(id, at, 2, b"you"));
    let t = store
        .totp(id, at, Some(59), Reveal::VaultEntry(Part::Totp))
        .expect("still a TOTP entry");
    assert_eq!(
        t.code
            .expect("reads")
            .expect("a code")
            .grouped
            .replace(' ', ""),
        "287082"
    );
}

/// Invariant: An entry whose TOTP field is cleared gives no code.
/// Regression: The code is still worked out from the entry as the file was read.
/// Owner: domain
#[test]
fn an_otp_field_cleared_shows_no_code() {
    let c = compute();
    let doc = with_entries(&entry_xml(
        9,
        &[
            ("Title", "Mail"),
            ("UserName", "me"),
            (
                "otp",
                "otpauth://totp/Mail:me?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ",
            ),
        ],
    ));
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file_of(&c, &doc), "pass").expect("opens");
    let at = first(&store, id, kind::ENTRY);
    let reason = Reveal::VaultEntry(Part::Totp);
    assert!(store.totp(id, at, Some(59), reason).is_some(), "a code");
    assert!(store.set_secret(id, at, field::TOTP, &zeroize::Zeroizing::new(Vec::new())));
    assert!(
        store.totp(id, at, Some(59), reason).is_none(),
        "no code once the field is cleared"
    );
}

/// Invariant: A vault's name taken out is empty in the sealed file.
/// Regression: A name removed leaves nothing for the seal to write, so the old name comes back.
/// Owner: domain
#[test]
fn a_vault_name_taken_out_is_gone_after_a_seal() {
    let c = compute();
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, empty(&c, "pass"), "pass").expect("opens");
    let at = first(&store, id, kind::SLOT_LABEL);
    assert!(store.remove(id, at));
    let sealed = seal(&mut store, &c, id);
    assert_eq!(sealed_open(&sealed).read().label, "");
}

/// Invariant: A vault holding two different strings of one codex32 index keeps both, labels them 1 and 2 of 2, and still loads the key its other strings make.
/// Regression: Only the first string of an index is tried, or one is dropped as a repeat, so the key no longer loads.
/// Owner: domain
#[test]
fn two_strings_of_one_index_do_not_stop_the_key_loading() {
    let c = compute();
    let seed: Vec<u8> = (1..=16).collect();
    let mut owner = Keys::on(Network::Mainnet, true);
    owner.add_seed(&c, &seed, "").expect("a key");
    let fp = owner.info(0).expect("info").fingerprint.0;
    // The same four bytes after a share's own draw the same identifier:
    // two sets of one header, their strings differing.
    let need = faraday_bip::codex32::symbols_for(16);
    let split = |random: u8| -> Vec<String> {
        let mut bytes = vec![random; need + 4];
        bytes[need..].fill(7);
        owner
            .codex32_shares(0, 2, 3, &bytes, Reveal::PaperForm)
            .expect("shares")
            .iter()
            .map(|s| s.as_str().to_string())
            .collect()
    };
    let (right, other) = (split(1), split(2));
    let ident = |s: &str| {
        faraday_bip::codex32::Codex32::parse(s)
            .expect("parses")
            .identifier()
    };
    assert_eq!(ident(&right[0]), ident(&other[0]), "one set header");
    assert_ne!(right[0], other[0]);
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, empty(&c, "pass"), "pass").expect("opens");
    // The wrong string of an index comes first.
    for s in [&other[0], &right[0], &right[1]] {
        store
            .insert(
                id,
                Record::new(kind::CODEX32_SHARE)
                    .with(field::CODEX32_STRING, s.as_bytes())
                    .with(field::CODEX32_KEY, &fp),
            )
            .expect("kept");
    }
    let places: Vec<Option<(usize, usize)>> = store
        .records(id)
        .of(kind::CODEX32_SHARE)
        .map(|(i, _)| store.related(id, i).map(|r| (r.place, r.of)))
        .collect();
    assert_eq!(
        places,
        [Some((1, 2)), Some((2, 2)), None],
        "all kept, the two of one index told apart"
    );
    let mut keys = Keys::on(Network::Mainnet, true);
    assert_eq!(
        store.gather_codex32(&c, &mut keys).len(),
        1,
        "the key loads"
    );
}

/// Invariant: A share typed makes its key with the vault's shares where the vault holds a wrong string of an index before the right one, and the two count as one share.
/// Regression: The first string of the index is taken and the seed is refused, or both are counted as shares in hand.
/// Owner: domain
#[test]
fn a_typed_share_finds_its_seed_where_the_vault_holds_two_strings_of_an_index() {
    let c = compute();
    let seed: Vec<u8> = (1..=16).collect();
    let mut owner = Keys::on(Network::Mainnet, true);
    owner.add_seed(&c, &seed, "").expect("a key");
    let fp = owner.info(0).expect("info").fingerprint.0;
    // The same four bytes after a share's own draw the same identifier:
    // two sets of one header, their strings differing.
    let need = faraday_bip::codex32::symbols_for(16);
    let split = |random: u8| -> Vec<String> {
        let mut bytes = vec![random; need + 4];
        bytes[need..].fill(7);
        owner
            .codex32_shares(0, 2, 3, &bytes, Reveal::PaperForm)
            .expect("shares")
            .iter()
            .map(|s| s.as_str().to_string())
            .collect()
    };
    let (right, other) = (split(1), split(2));
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, empty(&c, "pass"), "pass").expect("opens");
    // The wrong string of index 0 comes first.
    for s in [&other[0], &right[0]] {
        store
            .insert(
                id,
                Record::new(kind::CODEX32_SHARE)
                    .with(field::CODEX32_STRING, s.as_bytes())
                    .with(field::CODEX32_KEY, &fp),
            )
            .expect("kept");
    }
    let typed = [faraday_bip::codex32::Codex32::parse(&right[1]).expect("parses")];
    assert_eq!(store.codex32_count(&typed), 1, "one more index is here");
    let mut keys = Keys::on(Network::Mainnet, true);
    let got = store.codex32_with_typed(&c, &mut keys, &typed, "typed");
    assert_eq!(
        got.expect("enough are in").expect("the seed comes back"),
        owner.info(0).expect("info").fingerprint
    );
}

/// Invariant: A new passphrase and memory step count as a change and are what the next seal writes, also after a seal that failed; an empty passphrase and a step not offered are refused.
/// Regression: A failed seal drops the new passphrase, so the retry writes the vault under the old one while the person believes it changed.
/// Owner: domain
#[test]
fn a_new_passphrase_and_step_are_sealed_and_a_failed_seal_keeps_them() {
    let c = compute();
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, empty(&c, "old"), "old").expect("opens");
    let v0 = store.version(id);
    assert!(!store.rekeyed(id));
    assert!(
        !store.set_passphrase(id, SecretText::new()),
        "an empty one is refused"
    );
    assert!(
        store.set_step(id, 100_000).is_none(),
        "a step not offered is refused"
    );
    assert_eq!(store.version(id), v0);
    assert!(store.set_passphrase(id, SecretText::of("new")));
    assert_eq!(store.set_step(id, STEPS_KIB[1]), Some(true));
    assert!(store.rekeyed(id));
    assert!(store.version(id) > v0, "it counts as a change");
    assert_eq!(
        store.next_cost(id).map(|k| k.memory_kib),
        Some(STEPS_KIB[1])
    );
    // A seal that fails is retried with the same change.
    let uuids = uuids_of(&store, id, 0x10);
    drop(store.seal_job(id, &[9u8; SEAL_RANDOM_LEN], &uuids, None));
    store.seal_ended(id, false);
    assert!(store.rekeyed(id));
    let file = seal(&mut store, &c, id);
    assert!(store.unlock(&c, file.clone(), "old").is_err());
    let (id, facts) = store.unlock(&c, file, "new").expect("opens under the new");
    assert_eq!(facts.header.cost.memory_kib, STEPS_KIB[1]);
    assert!(!store.rekeyed(id));
}

/// Invariant: A vault being sealed takes no new passphrase and no new memory step.
/// Regression: The change is taken while the running seal does not write it, and goes when the seal ends.
/// Owner: domain
#[test]
fn a_vault_being_sealed_refuses_a_new_passphrase_and_step() {
    let c = compute();
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, empty(&c, "old"), "old").expect("opens");
    let uuids = uuids_of(&store, id, 1);
    let _job = store
        .seal_job(id, &[9u8; SEAL_RANDOM_LEN], &uuids, None)
        .expect("a job");
    assert!(!store.set_passphrase(id, SecretText::of("new")));
    assert_eq!(store.set_step(id, STEPS_KIB[1]), None);
    assert!(!store.rekeyed(id));
}

/// Invariant: A key record is not written to a KeePass file for another app.
/// Regression: The export stops asking for a person's entry, so a seed leaves the vault.
/// Owner: domain
#[test]
fn a_key_record_gets_no_keepass_export() {
    let c = compute();
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, made(&c, "first"), "first").expect("opens");
    let at = first(&store, id, kind::KEY);
    let job = store.kdbx_job(
        (id, at),
        "Seed",
        ([1; 16], "Export", None),
        SecretText::of("export"),
        COST,
        zeroize::Zeroizing::new([3u8; SEAL_RANDOM_LEN]),
        [5; 32],
    );
    assert!(job.is_none(), "a key stays in the vault");
}

fn note_of(text: &[u8]) -> [(u8, &[u8]); 1] {
    [(field::NOTE, text)]
}

/// Invariant: A note that would take the vault past what a seal may write is refused, added or made longer, and the vault keeps what it had.
/// Regression: An edit in place is not counted or is made before it is refused, so a vault no seal can write is left open.
/// Owner: domain
#[test]
fn a_note_past_what_a_seal_may_take_is_refused_and_the_vault_keeps_its_notes() {
    let c = compute();
    let file = empty(&c, "pass");
    let filler = vec![b'x'; 30_000];
    let used = {
        let mut store = OpenVaults::default();
        let (id, _) = store.unlock(&c, file.clone(), "pass").expect("opens");
        store
            .set_fields(&c, id, None, kind::NOTE, &note_of(&filler))
            .expect("added");
        // Past a limit of nothing the size is counted, not bounded.
        store.lower_limit(0);
        store.records(id).used(&c)
    };
    let mut store = OpenVaults::default();
    store.lower_limit(used);
    let (id, _) = store.unlock(&c, file, "pass").expect("opens");
    let first = store
        .set_fields(&c, id, None, kind::NOTE, &note_of(&filler))
        .expect("the note that fits is added");
    let longer = vec![b'x'; 30_100];
    assert_eq!(
        store.set_fields(&c, id, None, kind::NOTE, &note_of(&longer)),
        Err(vault::NotSet::Full)
    );
    assert_eq!(
        store.set_fields(&c, id, Some(first), kind::NOTE, &note_of(&longer)),
        Err(vault::NotSet::Full)
    );
    assert_eq!(store.records(id).of(kind::NOTE).count(), 1);
    let shorter = vec![b'y'; 100];
    store
        .set_fields(&c, id, Some(first), kind::NOTE, &note_of(&shorter))
        .expect("a shorter note still fits");
}

/// Invariant: One more edit is checked as the one change it makes, however many came before it.
/// Regression: Every record changed since the vault opened is checked again at each edit, so typing slows as the vault is used.
/// Owner: domain
#[test]
fn an_edit_is_checked_as_one_change_however_many_came_before() {
    let c = compute();
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, empty(&c, "pass"), "pass").expect("opens");
    let mut last = 0;
    for n in 0..3u32 {
        let text = format!("note {n}");
        last = store
            .set_fields(&c, id, None, kind::NOTE, &note_of(text.as_bytes()))
            .expect("added");
    }
    let before = faraday_vault::file::checked();
    store
        .set_fields(&c, id, Some(last), kind::NOTE, &note_of(b"changed"))
        .expect("edited");
    assert_eq!(faraday_vault::file::checked() - before, 1);
}

/// Invariant: An entry edited after others were added, moved and taken out is the one a person chose, and the sealed file holds exactly what is left.
/// Regression: The lists kept beside the records shift apart, so an edit is written over another entry or a removed one comes back.
/// Owner: domain
#[test]
fn an_entry_edited_after_adds_moves_and_deletes_is_the_one_chosen() {
    let c = compute();
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, empty(&c, "pass"), "pass").expect("opens");
    let note = |t: &str| Record::new(kind::NOTE).with(field::NOTE, t.as_bytes());
    let places: Vec<usize> = ["a", "b", "c", "d"]
        .iter()
        .map(|t| store.insert(id, note(t)).expect("kept"))
        .collect();
    // "b" is taken out, so the places after it move down; "e" goes in front
    // of everything, so every place moves up.
    assert!(store.remove(id, places[1]));
    assert!(store.insert_at(id, 0, note("e")));
    let at = |t: &str| {
        let sought = Record::new(kind::NOTE).with(field::NOTE, t.as_bytes());
        store
            .records(id)
            .of(kind::NOTE)
            .find(|(_, r)| r.same_fields(&sought))
            .map(|(i, _)| i)
            .expect("there")
    };
    let (c_at, e_at) = (at("c"), at("e"));
    store
        .set_fields(&c, id, Some(c_at), kind::NOTE, &note_of(b"c, edited"))
        .expect("edited");
    store
        .set_fields(&c, id, Some(e_at), kind::NOTE, &note_of(b"e, edited"))
        .expect("edited");
    let file = seal_with(&mut store, &c, id, 1);
    let opened = kdbx::open(&c, &file, "pass").expect("opens");
    let doc = Document::read(&opened.document, &opened.inner_key).expect("reads");
    fn values(g: &faraday_vault::kdbx::xml::Group, out: &mut Vec<String>) {
        for e in g.entries() {
            out.extend(e.fields().map(|p| p.value().to_string()));
        }
        for s in g.groups() {
            values(s, out);
        }
    }
    let mut texts = Vec::new();
    values(doc.root(), &mut texts);
    texts.retain(|v| ["a", "c, edited", "d", "e, edited", "b", "c", "e"].contains(&v.as_str()));
    texts.sort();
    assert_eq!(texts, ["a", "c, edited", "d", "e, edited"]);
}

/// A vault of a seed alone, the same seed with a passphrase, and the
/// first seed kept again under another label.
fn made_keys(c: &Compute) -> Vec<u8> {
    let key = |words: &str| {
        let m = Mnemonic::parse(c, Language::English, words).expect("the words");
        Record::new(kind::KEY).with(field::KEY, &faraday_vault::records::words_payload(&m))
    };
    let zoo = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";
    made_with(
        c,
        "pass",
        vec![
            key(ABANDON),
            key(ABANDON).with(field::KEY_PASSPHRASE, b"extra"),
            key(zoo),
            key(ABANDON).with(field::KEY_LABEL, b"Again"),
        ],
    )
}

/// Invariant: An open asked for its keys' identities gives each different key's fingerprint and master identity on the network asked, once, in the records' order.
/// Regression: A key kept twice is given twice, its stored passphrase is left out, or the identity is worked out on another network.
/// Owner: domain
#[test]
fn an_open_asked_for_identities_gives_each_keys_fingerprint_and_master_id_once() {
    use faraday_keys::job::StretchJob;
    let c = compute();
    let file = made_keys(&c);
    // Not the network a missing choice would fall back to.
    let network = Network::Testnet;
    let stretched = StretchJob::open(file, SecretText::of("pass"))
        .with_identities(network)
        .run(&c);
    let found = stretched.identities().to_vec();
    let mut store = OpenVaults::default();
    let (id, _) = store.adopt(stretched).expect("opens");
    let mut want: Vec<faraday_keys::job::KeyIdentity> = Vec::new();
    for (_, r) in store.records(id).of(kind::KEY) {
        let rid = vault::key_record_id(r).expect("an id");
        if want.iter().any(|(k, ..)| *k == rid) {
            continue;
        }
        let (fp, mid) = vault::key_identity(&c, network, r).expect("a key");
        want.push((rid, fp, mid));
    }
    assert_eq!(want.len(), 3, "four records, three keys");
    assert_eq!(found, want, "the same as worked out fresh");
}

/// Invariant: The keys a vault loads, with the passphrase stored beside each or the one chosen of those the vault keeps for it, are the keys adding their words and seeds by hand gives, in the records' order, and one held already is not added again.
/// Regression: The job pairs a key with another's passphrase or label, or ignores the passphrase chosen, so another wallet opens.
/// Owner: domain
#[test]
fn keys_loaded_through_the_job_give_the_session_the_same_keys_as_adding_them() {
    let c = compute();
    let words = |w: &str| {
        let m = Mnemonic::parse(&c, Language::English, w).expect("the words");
        faraday_vault::records::words_payload(&m)
    };
    let zoo = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";
    let seed = [7u8; 32];
    let mut probe = Keys::on(Network::Mainnet, true);
    let kept_fp = probe
        .add_words_with(&c, ABANDON, "kept", "", None)
        .expect("a key")
        .0;
    let second_fp = probe
        .add_words_with(&c, ABANDON, "second", "", None)
        .expect("a key")
        .0;
    let passphrase = |fp: [u8; 4], text: &[u8]| {
        Record::new(kind::PASSPHRASE)
            .with(field::PASSPHRASE_KEY, &fp)
            .with(field::PASSPHRASE, text)
    };
    let file = made_with(
        &c,
        "pass",
        vec![
            Record::new(kind::KEY)
                .with(field::KEY, &words(ABANDON))
                .with(field::KEY_LABEL, b"Plain"),
            Record::new(kind::KEY)
                .with(field::KEY, &words(zoo))
                .with(field::KEY_PASSPHRASE, b"extra")
                .with(field::KEY_LABEL, b"Own"),
            Record::new(kind::KEY).with(field::KEY, &words(ABANDON)),
            Record::new(kind::KEY)
                .with(
                    field::KEY,
                    &faraday_vault::layouts::seed_payload(&seed).expect("a seed"),
                )
                .with(field::KEY_LABEL, b"Seed"),
            passphrase(kept_fp, b"kept"),
            passphrase(second_fp, b"second"),
        ],
    );
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file, "pass").expect("opens");
    let places: Vec<usize> = store.records(id).of(kind::KEY).map(|(i, _)| i).collect();
    let all: std::collections::BTreeSet<usize> = places.iter().copied().collect();

    for (chosen, passphrase) in [(0usize, "kept"), (1, "second")] {
        let choice = places.iter().map(|&p| (p, chosen)).collect();
        let mut by_job = Keys::on(Network::Mainnet, true);
        let job = store.load_job(&c, Network::Mainnet, id, &all, &choice);
        assert!(!job.is_empty());
        let loaded = by_job.adopt_loaded(&c, job.run(&c));

        let mut by_hand = Keys::on(Network::Mainnet, true);
        let want = [
            by_hand.add_words_with(&c, ABANDON, passphrase, "Plain", None),
            by_hand.add_words_with(&c, zoo, "extra", "Own", None),
            by_hand.add_seed(&c, &seed, "Seed"),
        ];
        assert_eq!(
            loaded,
            want.iter()
                .map(|r| *r.as_ref().expect("added"))
                .collect::<Vec<_>>(),
            "the same fingerprints, in the order they are added, the key kept again left out"
        );
        assert_eq!(by_job.len(), by_hand.len());
        for i in 0..by_hand.len() {
            assert_eq!(by_job.info(i), by_hand.info(i), "key {i} is the same");
        }

        // What the session already holds is not added again.
        let again = store.load_job(&c, Network::Mainnet, id, &all, &choice);
        assert!(by_job.adopt_loaded(&c, again.run(&c)).is_empty());
        assert_eq!(by_job.len(), 3);
    }

    // One record loaded alone takes the first passphrase kept for it too.
    let mut one = Keys::on(Network::Mainnet, true);
    let fp = store.load_key_record(&c, &mut one, id, places[0]);
    assert_eq!(fp.and_then(Result::ok).map(|f| f.0), Some(kept_fp));
}

/// Invariant: Keys worked out of a vault while a stick was attached are not added to the session.
/// Regression: The stick is asked about only when the load starts, so a stick put in meanwhile is there with the keys.
/// Owner: domain
#[test]
fn a_load_with_a_stick_attached_adds_no_key() {
    let c = compute();
    let file = made(&c, "first passphrase");
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file, "first passphrase").expect("opens");
    let all = store.records(id).of(kind::KEY).map(|(i, _)| i).collect();
    let mut keys = Keys::on(Network::Mainnet, true);
    let job = store.load_job(&c, Network::Mainnet, id, &all, &Default::default());
    // The stick went on while the job ran.
    keys.set_stick_attached(Some("stick"));
    assert!(keys.adopt_loaded(&c, job.run(&c)).is_empty());
    assert!(keys.is_empty());
}

/// Invariant: Keys worked out of a vault for another network than the session's are not added.
/// Regression: The network of the answer is not compared, so a key of the network just left joins the session.
/// Owner: domain
#[test]
fn a_load_worked_out_on_another_network_adds_no_key() {
    let c = compute();
    let file = made(&c, "first passphrase");
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file, "first passphrase").expect("opens");
    let all = store.records(id).of(kind::KEY).map(|(i, _)| i).collect();
    let mut keys = Keys::on(Network::Testnet, true);
    let job = store.load_job(&c, Network::Mainnet, id, &all, &Default::default());
    assert!(keys.adopt_loaded(&c, job.run(&c)).is_empty());
    assert!(keys.is_empty());
}

/// Invariant: A key loaded from a record marked as written on an online computer is marked in the session, by each way a vault loads one and when the key is held already; one from an unmarked record is not.
/// Regression: One of the loaders drops the record's mark, so a key made online is used with no caution.
/// Owner: domain
#[test]
fn every_loader_notes_a_key_a_vault_says_was_written_online() {
    let c = compute();
    let m = Mnemonic::parse(&c, Language::English, ABANDON).expect("words");
    let mut flagged =
        Record::new(kind::KEY).with(field::KEY, &faraday_vault::records::words_payload(&m));
    faraday_vault::records::mark_made_online(&mut flagged);
    let plain = Record::new(kind::KEY).with(field::KEY, &faraday_vault::records::words_payload(&m));
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, empty(&c, "pass"), "pass").expect("opens");
    let marked = store.insert(id, flagged).expect("kept");
    let unmarked = store.insert(id, plain).expect("kept");
    for (at, want) in [(marked, true), (unmarked, false)] {
        let mut keys = Keys::on(Network::Mainnet, true);
        let fp = store
            .load_key_record(&c, &mut keys, id, at)
            .expect("a key record")
            .expect("loads");
        assert_eq!(keys.made_online(fp), want, "load_key_record at {at}");
        let mut keys = Keys::on(Network::Mainnet, true);
        let Some(vault::KeyLoad::Done(Ok(fp))) =
            store.load_key_with_passphrase(&c, &mut keys, (id, at), "", None)
        else {
            panic!("loads with a passphrase");
        };
        assert_eq!(keys.made_online(fp), want, "with a passphrase at {at}");
        let mut keys = Keys::on(Network::Mainnet, true);
        let one = [at].into_iter().collect();
        let loaded = store.load_from_vault(&c, &mut keys, id, &one, &Default::default());
        assert_eq!(loaded, [fp]);
        assert_eq!(keys.made_online(fp), want, "the unlock's load at {at}");
    }
    // A key held already is not added again, and takes the mark.
    let load = |keys: &mut Keys, at| store.load_key_record(&c, keys, id, at).expect("a key");
    let mut keys = Keys::on(Network::Mainnet, true);
    let fp = load(&mut keys, unmarked).expect("loads");
    assert_eq!(
        load(&mut keys, marked),
        Err(faraday_keys::Refusal::Duplicate(fp))
    );
    assert!(keys.made_online(fp), "held already");
}

/// Invariant: A key put together from a vault's codex32 shares is marked as written online when the shares' records are.
/// Regression: Only key records' marks are read, so a key made of shares made online shows no caution.
/// Owner: domain
#[test]
fn a_set_of_shares_written_online_loads_its_key_marked() {
    let c = compute();
    let seed: Vec<u8> = (1..=16).collect();
    let mut owner = Keys::on(Network::Mainnet, true);
    owner.add_seed(&c, &seed, "").expect("a key");
    let fp = owner.info(0).expect("info").fingerprint.0;
    let need = faraday_bip::codex32::symbols_for(16);
    let mut bytes = vec![3u8; need + 4];
    bytes[need..].fill(7);
    let shares = owner
        .codex32_shares(0, 2, 3, &bytes, Reveal::PaperForm)
        .expect("shares");
    for online in [true, false] {
        let mut store = OpenVaults::default();
        let (id, _) = store.unlock(&c, empty(&c, "pass"), "pass").expect("opens");
        for s in &shares[..2] {
            let mut r = Record::new(kind::CODEX32_SHARE)
                .with(field::CODEX32_STRING, s.as_str().as_bytes())
                .with(field::CODEX32_KEY, &fp);
            if online {
                faraday_vault::records::mark_made_online(&mut r);
            }
            store.insert(id, r).expect("kept");
        }
        let mut keys = Keys::on(Network::Mainnet, true);
        assert_eq!(store.gather_codex32(&c, &mut keys).len(), 1);
        assert_eq!(keys.made_online(faraday_bip::keys::Fingerprint(fp)), online);
    }
}

/// Invariant: A key held already takes the mark of a codex32 share record that names it, with no share gathered.
/// Regression: The mark is given only when shares are put together, so a key typed before the unlock stays unmarked.
/// Owner: domain
#[test]
fn a_key_held_already_takes_the_mark_of_a_share_record_without_any_share_gathered() {
    let c = compute();
    let seed: Vec<u8> = (1..=16).collect();
    let mut keys = Keys::on(Network::Mainnet, true);
    let fp = keys.add_seed(&c, &seed, "").expect("a key");
    for online in [false, true] {
        let mut store = OpenVaults::default();
        let (id, _) = store.unlock(&c, empty(&c, "pass"), "pass").expect("opens");
        // A threshold-0 share is the secret itself: no other share is needed,
        // and the pass here gathers nothing.
        let mut r = Record::new(kind::CODEX32_SHARE)
            .with(
                field::CODEX32_STRING,
                b"ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw",
            )
            .with(field::CODEX32_KEY, &fp.0);
        if online {
            faraday_vault::records::mark_made_online(&mut r);
        }
        store.insert(id, r).expect("kept");
        store.note_made_online_keys(&c, &mut keys);
        assert_eq!(keys.made_online(fp), online);
    }
}

/// Invariant: A BIP-85 child of a key marked as written online is marked when it is noted as its child.
/// Regression: The child is not asked about its parent, so a seed derived from one made online shows no caution.
/// Owner: domain
#[test]
fn a_child_of_a_key_written_online_is_written_online_too() {
    let c = compute();
    let seed: Vec<u8> = (1..=16).collect();
    let mut keys = Keys::on(Network::Mainnet, true);
    let parent = keys.add_seed(&c, &seed, "").expect("a key");
    let child = keys.add_seed(&c, &[9; 16], "").expect("a key");
    keys.note_child(parent, child);
    assert!(!keys.made_online(child));
    keys.note_made_online(parent);
    keys.note_child(parent, child);
    assert!(keys.made_online(child));
}

/// A store with one key record of `ABANDON`'s words, marked made online.
fn marked_abandon_store(c: &Compute) -> OpenVaults {
    let m = Mnemonic::parse(c, Language::English, ABANDON).expect("words");
    let mut r = Record::new(kind::KEY).with(field::KEY, &faraday_vault::records::words_payload(&m));
    faraday_vault::records::mark_made_online(&mut r);
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(c, empty(c, "pass"), "pass").expect("opens");
    store.insert(id, r).expect("kept");
    store
}

/// Invariant: A key held as a bare seed takes the mark of a vault's record of the words it comes from.
/// Regression: Keys are matched by their words alone, and a key with none is passed over.
/// Owner: domain
#[test]
fn a_key_held_from_a_seed_takes_the_mark_of_the_record_of_its_words() {
    let c = compute();
    let m = Mnemonic::parse(&c, Language::English, ABANDON).expect("words");
    let seed = m.to_seed(&c, b"").expect("seed");
    let mut keys = Keys::on(Network::Mainnet, true);
    let fp = keys.add_seed(&c, seed.expose(), "").expect("a key");
    assert!(!keys.made_online(fp));
    marked_abandon_store(&c).note_made_online_keys(&c, &mut keys);
    assert!(keys.made_online(fp));
}

/// Invariant: A mark given to a key held marks every key held with the same words, whatever its passphrase.
/// Regression: The mark is kept for the one fingerprint, so the same words made online go unmarked under a passphrase.
/// Owner: domain
#[test]
fn the_same_words_held_under_another_passphrase_take_a_mark() {
    let c = compute();
    let mut keys = Keys::on(Network::Mainnet, true);
    let plain = keys
        .add_words_with(&c, ABANDON, "", "", None)
        .expect("a key");
    let other = keys
        .add_words_with(&c, ABANDON, "other", "", None)
        .expect("a key");
    keys.note_made_online(plain);
    assert!(
        keys.made_online(other),
        "the same words, another passphrase"
    );
}

/// Invariant: A key added after the unlock is marked when an open vault's record of its seed is, though no key was held when the vault was read.
/// Regression: The mark is given only to keys held at the unlock.
/// Owner: domain
#[test]
fn a_seed_a_vault_marked_and_no_key_held_is_marked_when_added_later() {
    let c = compute();
    let seed: Vec<u8> = (1..=16).collect();
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, empty(&c, "pass"), "pass").expect("opens");
    let mut r = Record::new(kind::KEY).with(
        field::KEY,
        &faraday_vault::layouts::seed_payload(&seed).expect("a seed"),
    );
    faraday_vault::records::mark_made_online(&mut r);
    store.insert(id, r).expect("kept");
    let mut keys = Keys::on(Network::Mainnet, true);
    store.note_made_online_keys(&c, &mut keys);
    let fp = keys.add_seed(&c, &seed, "").expect("a key");
    assert!(keys.made_online(fp));
}

/// Invariant: Words added after the unlock take the mark of a vault's record of them, under any passphrase; removing every key keeps the mark and Lock forgets it.
/// Regression: Keys added later are not matched to the open vaults, or the mark goes with the key and a seed made online is added again with no caution.
/// Owner: domain
#[test]
fn words_added_after_the_unlock_take_the_mark_under_any_passphrase_and_a_clear_forgets_it() {
    let c = compute();
    let store = marked_abandon_store(&c);
    let mut keys = Keys::on(Network::Mainnet, true);
    store.note_made_online_keys(&c, &mut keys);
    let other = keys
        .add_words_with(&c, ABANDON, "other", "", None)
        .expect("a key");
    assert!(!keys.made_online(other), "not matched until the words are");
    let added = keys.take_added();
    store.note_made_online_added(&c, &mut keys, &added);
    assert!(keys.made_online(other));
    // Remove all keys keeps the mark; Lock drops it.
    keys.remove_all();
    assert!(keys.made_online(other));
    keys.clear();
    assert!(!keys.made_online(other));
}

/// Invariant: A key a vault records as a BIP-85 child of a public sample is a sample itself: refused on Mainnet and taken on Testnet.
/// Regression: The parent link is kept for show only, so a seed anyone can derive holds real money.
/// Owner: domain
#[test]
fn a_child_a_vault_records_under_a_public_sample_is_refused_on_mainnet_as_the_sample_is() {
    let c = compute();
    let mut keys = Keys::on(Network::Mainnet, true);
    let child = keys
        .add_words(
            &c,
            "letter advice cage absurd amount doctor acoustic avoid letter advice cage above",
            "",
            None,
        )
        .expect("a key");
    assert!(
        !keys.is_sample(child),
        "no sample's child before the record"
    );
    // BIP-39's first vector, a public sample: its child at index 7.
    let of = faraday_vault::child::ChildOf {
        parent: [0x73, 0xc5, 0xda, 0x0a],
        language: 0,
        words: 12,
        index: 7,
    };
    assert!(keys.set_child_of(0, Some(of)));
    assert!(keys.is_sample(child));
    assert_eq!(keys.published_pending(), Some(child));
    // Testnet does not refuse it.
    let mut test = Keys::on(Network::Testnet, true);
    test.add_words(
        &c,
        "letter advice cage absurd amount doctor acoustic avoid letter advice cage above",
        "",
        None,
    )
    .expect("a key");
    assert!(test.set_child_of(0, Some(of)));
    assert_eq!(test.published_pending(), None);
}

/// A wallet record of one key, with its checked ticks as typed.
fn ticked_wallet(ticks: &[u8]) -> Record {
    let mut r = Record::new(kind::WALLET).with(
        field::WALLET,
        b"wpkh([73c5da0a/84h/0h/0h]xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/<0;1>/*)",
    );
    if !ticks.is_empty() {
        r.push(field::WALLET_CHECKED, ticks);
    }
    r
}

/// Invariant: The keys ticked as checked in a wallet are the ones set, also after a seal, and none are once they are cleared; a record that is no wallet takes none.
/// Regression: Ticking a key does not count its record as changed, so the tick is gone when the vault opens again.
/// Owner: domain
#[test]
fn a_wallets_ticked_keys_are_set_and_sealed() {
    let c = compute();
    let file = made_with(&c, "pass", vec![ticked_wallet(b"2,3")]);
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file, "pass").expect("opens");
    let ticks = |s: &OpenVaults, id| s.records(id).get(AT).expect("the wallet").keys_checked();
    assert_eq!(ticks(&store, id), [1, 2]);
    assert!(store.set_keys_checked(id, AT, &[0]));
    let sealed = seal(&mut store, &c, id);
    let (id, _) = store.unlock(&c, sealed, "pass").expect("opens");
    assert_eq!(ticks(&store, id), [0]);
    assert!(store.set_keys_checked(id, AT, &[]));
    assert!(ticks(&store, id).is_empty());
    assert!(!store.set_keys_checked(id, 0, &[0]), "the label");
}

/// What a person sees once a vault's marked words and a key meet: the
/// matching a press does at unlock and after every key added, and the job
/// that fingerprints the marked words records (run to its end here).
fn match_marks(
    c: &Compute,
    store: &OpenVaults,
    keys: &mut Keys,
    added: &[faraday_bip::keys::Fingerprint],
) {
    store.note_made_online_added(c, keys, added);
    if let Some(job) = store.made_online_job(c, keys) {
        store.note_made_online_done(keys, job.run(c));
    }
}

/// Invariant: A bare seed added after the unlock takes the mark of a vault's record of its words, and the caution waits for it.
/// Regression: A key with no words asks for no job, so its fingerprint is never compared with the marked records.
/// Owner: domain
#[test]
fn a_seed_without_words_added_after_the_unlock_takes_the_mark_of_its_words() {
    let c = compute();
    let store = marked_abandon_store(&c);
    let m = Mnemonic::parse(&c, Language::English, ABANDON).expect("words");
    let seed = m.to_seed(&c, b"").expect("seed");
    let mut keys = Keys::on(Network::Mainnet, true);
    store.note_made_online_keys(&c, &mut keys);
    let fp = keys.add_seed(&c, seed.expose(), "").expect("a key");
    let added = keys.take_added();
    match_marks(&c, &store, &mut keys, &added);
    assert!(keys.made_online(fp));
    assert_eq!(keys.published_pending(), Some(fp));
}

/// Invariant: The marked records' words are fingerprinted once for a set of open vaults, only when a key needs it, and a child of them held nowhere is marked, whether loaded before or after; a key of other words is not.
/// Regression: The job runs at every key added or never, or its answer is not kept for a child loaded later.
/// Owner: domain
#[test]
fn the_marked_words_are_fingerprinted_once_and_a_child_loaded_after_is_marked() {
    let c = compute();
    let store = marked_abandon_store(&c);
    let parent = Keys::on(Network::Mainnet, true)
        .add_words_with(&c, ABANDON, "", "", None)
        .expect("a key");
    let mut keys = Keys::on(Network::Mainnet, true);
    assert!(store.made_online_job(&c, &keys).is_none(), "no key asks");
    let held = keys
        .add_words_with(
            &c,
            "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong",
            "",
            "",
            None,
        )
        .expect("a key");
    assert!(
        store.made_online_job(&c, &keys).is_none(),
        "a key with words and no parent named"
    );
    let of = faraday_vault::child::ChildOf {
        parent: parent.0,
        language: 0,
        words: 12,
        index: 3,
    };
    let child = keys
        .add_words_with(
            &c,
            "legal winner thank year wave sausage worth useful legal winner thank yellow",
            "",
            "",
            None,
        )
        .expect("a key");
    assert!(keys.set_child_of(1, Some(of)));
    let job = store.made_online_job(&c, &keys).expect("a job");
    assert!(store.made_online_job(&c, &keys).is_none(), "once per set");
    store.note_made_online_done(&mut keys, job.run(&c));
    assert!(keys.made_online(child));
    assert!(!keys.made_online(held));
    // A child loaded after the job ends is marked as it is loaded.
    let later = keys
        .add_words_with(
            &c,
            "letter advice cage absurd amount doctor acoustic avoid letter advice cage above",
            "",
            "",
            None,
        )
        .expect("a key");
    assert!(keys.set_child_of(2, Some(of)));
    assert!(keys.made_online(later));
}

/// Invariant: A key's BIP-85 origin is taken off its record and nothing else is: never the words, and not once the vault changed since the person was asked.
/// Regression: The call takes any field or an old answer, so a hold meant for one record takes the words out of another.
/// Owner: domain
#[test]
fn a_keys_child_origin_is_taken_off_alone_and_only_for_the_vault_as_it_was_asked() {
    let c = compute();
    let m = Mnemonic::parse(&c, Language::English, ABANDON).expect("the words");
    let of = faraday_vault::child::ChildOf {
        parent: [1; 4],
        language: 0,
        words: 12,
        index: 3,
    };
    let key = Record::new(kind::KEY)
        .with(field::KEY, &faraday_vault::records::words_payload(&m))
        .with(
            field::KEY_CHILD,
            &faraday_vault::child::payload(&of).expect("a child"),
        );
    let file = made_with(&c, "pass", vec![key]);
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(&c, file, "pass").expect("opens");
    let asked = store.version(id);
    assert!(
        !store.drop_custom(id, AT, field::KEY, asked),
        "never the words"
    );
    store
        .insert(id, Record::new(kind::NOTE).with(field::NOTE, b"n"))
        .expect("kept");
    assert!(
        !store.drop_custom(id, AT, field::KEY_CHILD, asked),
        "changed since it was asked"
    );
    let now = store.version(id);
    assert!(store.drop_custom(id, AT, field::KEY_CHILD, now));
    let sealed = seal(&mut store, &c, id);
    let (id, _) = store.unlock(&c, sealed, "pass").expect("opens");
    let r = store.records(id).get(AT).expect("the key");
    assert!(!r.has(field::KEY_CHILD));
    assert_eq!(store.word_count(&c, id, AT), Some(12), "the words stay");
}

// ---- An Electrum seed's key in a vault (docs/VAULT.md §7, KEY-FORMS §8.4) ----

/// Electrum's `test_electrum_seed_segwit` words.
const ELECTRUM_SEGWIT: &str =
    "bitter grass shiver impose acquire brush forget axis eager alone wine silver";

/// Electrum's `UNICODE_HORROR` extension, which `test_electrum_seed_segwit_passphrase` types.
const HORROR: &str =
    "₿ 😀 😈     う けたま わる w͢͢͝h͡o͢͡ ̸͢k̵͟n̴͘ǫw̸̛s͘ ̀́w͘͢ḩ̵a҉̡͢t ̧̕h́o̵r͏̵rors̡ ̶͡͠lį̶e͟͟ ̶͝in͢ ͏t̕h̷̡͟e ͟͟d̛a͜r̕͡k̢̨ ͡h̴e͏a̷̢̡rt́͏ ̴̷͠ò̵̶f̸ u̧͘ní̛͜c͢͏o̷͏d̸͢e̡͝?͞";

/// The key of Electrum's segwit words with `extension`, saved in a new vault as Save writes it,
/// the extension kept when `kept`; the vault sealed and opened again. The key's fingerprint, the
/// store and the vault.
fn electrum_saved(
    c: &Compute,
    extension: &str,
    kept: bool,
) -> (faraday_bip::keys::Fingerprint, OpenVaults, vault::VaultId) {
    let mut keys = Keys::on(Network::Mainnet, true);
    let fp = keys
        .add_electrum(c, ELECTRUM_SEGWIT, extension, "Electrum")
        .expect("an Electrum seed");
    let record = keys
        .key_record(c, 0, None, kept, &[], Reveal::VaultEntry(Part::Words))
        .expect("a record")
        .release();
    let file = made_with(c, "vault passphrase", vec![record]);
    let mut store = OpenVaults::default();
    let (id, _) = store.unlock(c, file, "vault passphrase").expect("opens");
    (fp, store, id)
}

/// Invariant: An Electrum seed's key saved in a vault with its extension kept, sealed, opened and loaded, by the unlock's load and by loading the one record, is the same key with its Electrum words, its extension as typed and its seed type.
/// Regression: The vault keeps only the master seed, so the key loaded from it has no Electrum words to write down or check and no seed type to offer its Electrum wallet by.
/// Owner: domain
#[test]
fn an_electrum_key_in_a_vault_loads_with_its_words_extension_and_type() {
    let c = compute();
    for extension in ["", HORROR] {
        let (fp, store, id) = electrum_saved(&c, extension, true);
        let at = first(&store, id, kind::KEY);
        let mut unlocked = Keys::on(Network::Mainnet, true);
        let loaded = store.load_from_vault(
            &c,
            &mut unlocked,
            id,
            &[at].into_iter().collect(),
            &Default::default(),
        );
        assert_eq!(loaded, [fp]);
        let mut one = Keys::on(Network::Mainnet, true);
        assert_eq!(store.load_key_record(&c, &mut one, id, at), Some(Ok(fp)));
        for keys in [&unlocked, &one] {
            assert_eq!(
                keys.electrum_type(0),
                Some(faraday_bip::electrum::SeedType::Segwit)
            );
            assert_eq!(&*keys.electrum_words(0, Reveal::PaperForm), ELECTRUM_SEGWIT);
            assert_eq!(&*keys.electrum_extension(0, Reveal::PaperForm), extension);
        }
    }
}

/// Invariant: A vault's record of an Electrum key's master seed alone is the key but does not hold its extension; one with the extension holds both.
/// Regression: Only a BIP-39 passphrase was asked for, so a backup that keeps the extension in the vault wrote nothing where the seed alone was there.
/// Owner: domain
#[test]
fn a_record_without_the_extension_does_not_hold_it() {
    let c = compute();
    let mut keys = Keys::on(Network::Mainnet, true);
    keys.add_electrum(&c, ELECTRUM_SEGWIT, HORROR, "Electrum")
        .expect("an Electrum seed");
    for kept in [false, true] {
        let (_, store, id) = electrum_saved(&c, HORROR, kept);
        let r = store.records(id).of(kind::KEY).next().expect("the key");
        assert!(store.key_record_holds(&c, &keys, id, r, 0, false));
        assert_eq!(store.key_record_holds(&c, &keys, id, r, 0, true), kept);
        // Loaded from either, it is the same key, so neither leaves the key nowhere else.
        assert!(store.key_record_is(&c, &keys, id, r, 0));
    }
}

/// Invariant: The keys an open vault's file holds are those of the file as it was opened: a key put in since is not among them, and one whose record was noted on, given a passphrase or taken out since still is.
/// Regression: A key saved into an open vault and not yet sealed was said to be in the vault's file, and a change of mode then lost it.
/// Owner: domain
#[test]
fn the_keys_of_a_vaults_file_are_those_it_was_opened_with() {
    let c = compute();
    let mut keys = Keys::on(Network::Mainnet, true);
    let other = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";
    for (words, passphrase) in [(ABANDON, ""), (ABANDON, "p"), (other, "")] {
        let m = Mnemonic::parse(&c, Language::English, words).expect("the words");
        keys.add_mnemonic(&c, &m, passphrase, "k", None)
            .expect("loads");
    }
    let mut store = OpenVaults::default();
    let (id, _) = store
        .unlock(&c, made(&c, "vault passphrase"), "vault passphrase")
        .expect("opens");
    assert_eq!(store.file_keys(&c, &keys, id), [0]);
    let put = keys
        .key_record(&c, 2, None, false, &[], Reveal::VaultEntry(Part::Words))
        .expect("a record")
        .release();
    let put = store.insert(id, put).expect("room");
    let is = |store: &OpenVaults, i: usize, k: usize| {
        let r = store.records(id).get(i).expect("the record");
        store.key_record_is(&c, &keys, id, (i, r), k)
    };
    assert!(is(&store, put, 2), "the vault holds it now");
    assert_eq!(store.file_keys(&c, &keys, id), [0], "its file does not");
    let at = first(&store, id, kind::KEY);
    assert!(store.set_public(id, at, field::KEY_LABEL, b"Renamed"));
    assert!(store.set_secret(
        id,
        at,
        field::KEY_PASSPHRASE,
        &zeroize::Zeroizing::new(b"p".to_vec())
    ));
    assert!(is(&store, at, 1), "the record is another key now");
    assert_eq!(store.file_keys(&c, &keys, id), [0]);
    assert!(store.remove(id, at));
    assert_eq!(store.file_keys(&c, &keys, id), [0]);
}

/// Invariant: An Electrum key's extension is saved only when the person keeps it; a key whose extension is not kept is saved as its master seed alone, which loads as the same key with no Electrum words, since its words without the extension make another seed.
/// Regression: The extension is written to the vault though the person chose not to keep it, or the words are saved without it and the record no longer reads.
/// Owner: domain
#[test]
fn an_electrum_extension_is_saved_only_when_kept() {
    let c = compute();
    let (fp, store, id) = electrum_saved(&c, HORROR, false);
    let (at, r) = store.records(id).of(kind::KEY).next().expect("the key");
    assert!(!r.has(field::KEY_EXTENSION) && !r.has(field::KEY_ELECTRUM));
    let mut keys = Keys::on(Network::Mainnet, true);
    assert_eq!(store.load_key_record(&c, &mut keys, id, at), Some(Ok(fp)));
    assert_eq!(keys.electrum_type(0), None);
    let (_, store, id) = electrum_saved(&c, "", false);
    let (_, r) = store.records(id).of(kind::KEY).next().expect("the key");
    assert!(r.has(field::KEY_ELECTRUM) && !r.has(field::KEY_EXTENSION));
}
