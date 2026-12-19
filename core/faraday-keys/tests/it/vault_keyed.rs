//! A vault that needs a key file (`docs/VAULT.md` §3.2, F208) keeps it
//! while it is open: every seal writes a file that opens with the same one,
//! taking it out is a change the next seal writes, and a seal that fails
//! changes nothing.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples mint their own work token and keys; library code does not"
)]

use faraday_crypto::work::Compute;
use faraday_keys::job::StretchJob;
use faraday_keys::vault::{self, Names, OpenVaults, SEAL_RANDOM_LEN};
use faraday_keys::{Part, Reveal};
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::Cost;
use faraday_vault::kdbx::Components;
use faraday_vault::kdbx::keyfile;
use zeroize::Zeroizing;

const COST: Cost = Cost {
    memory_kib: 8192,
    passes: 1,
    lanes: 1,
};

const PASS: &str = "keyed pass";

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

fn store() -> OpenVaults {
    let mut s = OpenVaults::default();
    let t = |x: &'static str| x;
    s.set_names(Names {
        group_keys: t("Seeds"),
        group_wallets: t("Wallets"),
        group_notes: t("Notes"),
        group_sheets: t("Sheets"),
        group_gpg: t("GPG keys"),
        group_secure_boot: t("Secure Boot"),
        group_wallet_shares: t("Wallet shares"),
        group_passphrases: t("Passphrases"),
        group_shares: t("Codex32 shares"),
        title_key: t("Key {fingerprint}"),
        title_note: t("Note"),
        title_passphrase: t("Passphrase for {for}"),
        title_share: t("Codex32 share for {for}"),
        title_secure_boot: t("Secure Boot keys"),
    });
    s
}

fn key(n: u8) -> Zeroizing<[u8; 32]> {
    Zeroizing::new(std::array::from_fn(|i| (i as u8).wrapping_add(n)))
}

fn with_key() -> Components {
    Components::with_key_file(key(1))
}

/// A vault under `PASS` and `components`, made by `create_holding`.
fn made(c: &Compute, components: Components) -> Vec<u8> {
    faraday_vault::file::create_holding(
        c,
        [7u8; 16],
        "Test",
        COST,
        PASS,
        &components,
        &[7u8; SEAL_RANDOM_LEN],
        None,
        &[],
    )
    .expect("a vault")
}

/// Opens `file` through a stretch job and keeps it.
fn open(
    store: &mut OpenVaults,
    c: &Compute,
    file: &[u8],
    components: Components,
) -> Option<vault::VaultId> {
    let stretched = StretchJob::open(file.to_vec(), SecretText::of(PASS))
        .keyed(components)
        .run(c);
    store.adopt(stretched).ok().map(|(id, _)| id)
}

fn seal(store: &mut OpenVaults, c: &Compute, id: vault::VaultId) -> Vec<u8> {
    let n = store.uuid_bytes(id).expect("held");
    let uuids: Vec<u8> = (0..n).map(|i| 0x10 + (i / 16) as u8).collect();
    let file = store
        .seal_job(id, &[9u8; SEAL_RANDOM_LEN], &uuids, None)
        .expect("a job")
        .run(c)
        .into_file()
        .expect("sealed");
    store.seal_ended(id, true);
    file
}

/// Invariant: A vault opened with a key file is written by its seal under the same key file, with no change counted.
/// Regression: The seal writes only the passphrase the file was opened with, so the saved vault opens without its key file, or the key file counts as a change.
/// Owner: domain
#[test]
fn a_vault_opened_with_a_key_file_seals_with_it() {
    let c = compute();
    let mut store = store();
    let file = made(&c, with_key());
    assert!(
        open(&mut store, &c, &file, Components::none()).is_none(),
        "the passphrase alone does not open it"
    );
    let id = open(&mut store, &c, &file, with_key()).expect("opens with the key file");
    assert_eq!(store.needs(id), Some(true));
    assert!(!store.rekeyed(id));
    let sealed = seal(&mut store, &c, id);
    assert!(open(&mut store, &c, &sealed, Components::none()).is_none());
    assert!(open(&mut store, &c, &sealed, with_key()).is_some());
}

/// Invariant: Taking the key file out is a change the next seal writes: the vault then opens with the passphrase alone.
/// Regression: A removal is not taken as a change, or the seal writes the key file it was opened with.
/// Owner: domain
#[test]
fn taking_the_key_file_out_is_written_at_the_next_seal() {
    let c = compute();
    let mut store = store();
    let id = open(&mut store, &c, &made(&c, with_key()), with_key()).expect("opens");
    assert!(store.set_key_file(id, None));
    assert!(store.rekeyed(id));
    assert_eq!(store.needs(id), Some(false));
    let sealed = seal(&mut store, &c, id);
    assert!(open(&mut store, &c, &sealed, with_key()).is_none());
    assert!(open(&mut store, &c, &sealed, Components::none()).is_some());
}

const OUTBOX: Reveal = Reveal::OutboxFile(Part::KeyFile);

/// Invariant: A drawn key file's document is handed out once, and another key drawn gives another.
/// Regression: The taken mark is not set or not cleared by a new draw, so a key file leaves twice or a new one never does.
/// Owner: domain
#[test]
fn a_made_key_file_document_is_handed_out_once() {
    let c = compute();
    let mut store = store();
    let id = open(
        &mut store,
        &c,
        &made(&c, Components::none()),
        Components::none(),
    )
    .expect("opens");
    assert!(store.make_key_file(id, &key(9)));
    assert!(store.key_file_document(id, OUTBOX).is_some());
    assert!(store.key_file_document(id, OUTBOX).is_none(), "taken");
    // Another key made is another document.
    assert!(store.make_key_file(id, &key(8)));
    assert!(store.key_file_document(id, OUTBOX).is_some());
}
/// Invariant: A drawn key file whose document was not kept is taken back, a chosen one is not, and the next seal writes the key file the vault had.
/// Regression: Taking back clears a chosen key or leaves the drawn one pending, so the vault is sealed under a key file nobody has.
/// Owner: domain
#[test]
fn a_made_key_file_that_could_not_be_kept_is_taken_back() {
    let c = compute();
    let mut store = store();
    let id = open(&mut store, &c, &made(&c, with_key()), with_key()).expect("opens");
    assert!(store.set_key_file(id, Some(key(2))));
    assert!(!store.unmake_key_file(id), "a chosen key is not a made one");
    assert!(store.make_key_file(id, &key(9)));
    assert!(store.key_file_document(id, OUTBOX).is_some());
    assert!(store.unmake_key_file(id));
    assert!(store.key_file_document(id, OUTBOX).is_none());
    // The vault keeps the key file it has.
    assert_eq!(store.needs(id), Some(true));
    assert!(!store.rekeyed(id));
    // A seal writes the key file it had, and not the one made.
    let sealed = seal(&mut store, &c, id);
    assert!(open(&mut store, &c, &sealed, with_key()).is_some());
    let made_key = Components::with_key_file(key(9));
    assert!(open(&mut store, &c, &sealed, made_key).is_none());
}

/// Invariant: A drawn key file whose document was taken stays taken through a failed seal, and the next seal writes it.
/// Regression: A failed seal resets the taken mark or drops the pending key, so its document leaves twice or the vault keeps the old key file.
/// Owner: domain
#[test]
fn a_made_key_file_through_a_failed_seal_is_not_handed_out_twice_and_a_later_seal_writes_it() {
    use faraday_vault::Record;
    use faraday_vault::records::kind;
    let c = compute();
    let mut store = store();
    let id = open(&mut store, &c, &made(&c, with_key()), with_key()).expect("opens");
    assert!(store.make_key_file(id, &key(9)));
    let document = store.key_file_document(id, OUTBOX).expect("the document");
    let read = keyfile::read(&document).expect("reads back");
    let at = store.insert(id, Record::new(kind::ROUND)).expect("kept");
    let n = store.uuid_bytes(id).expect("held");
    let uuids = vec![3u8; n];
    let err = store
        .seal_job(id, &[9u8; SEAL_RANDOM_LEN], &uuids, None)
        .expect("a job")
        .run(&c)
        .error();
    assert!(err.is_some(), "the seal failed");
    store.seal_ended(id, false);
    assert!(store.key_file_document(id, OUTBOX).is_none());
    assert!(store.rekeyed(id));
    assert!(store.remove(id, at));
    let sealed = seal(&mut store, &c, id);
    let new = Components::with_key_file(read);
    assert!(open(&mut store, &c, &sealed, new).is_some());
    assert!(open(&mut store, &c, &sealed, with_key()).is_none());
}

/// Invariant: A drawn key file's document is given only for the Outbox's key file, reads back to the drawn key, and only once it is taken does the vault need the key file.
/// Regression: The document is written from another key than the one drawn, or given for another reason, or the vault needs the key before its document has left.
/// Owner: domain
#[test]
fn a_key_file_made_gives_its_document_for_the_outbox_alone() {
    let c = compute();
    let mut store = store();
    let id = open(
        &mut store,
        &c,
        &made(&c, Components::none()),
        Components::none(),
    )
    .expect("opens");
    assert_eq!(store.needs(id), Some(false));
    assert!(store.key_file_document(id, OUTBOX).is_none());
    assert!(store.make_key_file(id, &key(9)));
    assert_eq!(store.needs(id), Some(false), "not taken yet");
    assert!(store.key_file_document(id, Reveal::Words).is_none());
    assert_eq!(store.needs(id), Some(false), "wrong reason");
    let document = store.key_file_document(id, OUTBOX).expect("the document");
    assert_eq!(store.needs(id), Some(true));
    let read = keyfile::read(&document).expect("reads back");
    assert_eq!(*read, *key(9));
}

/// Invariant: No document is given of a key file chosen or opened with, and a key chosen after a drawn one takes its document away.
/// Regression: A chosen key leaves the drawn mark set, so a key file the person chose is written to a stick.
/// Owner: domain
#[test]
fn a_key_file_chosen_or_opened_with_gives_no_document() {
    let c = compute();
    let mut store = store();
    let id = open(&mut store, &c, &made(&c, with_key()), with_key()).expect("opens");
    assert!(store.key_file_document(id, OUTBOX).is_none(), "opened with");
    assert!(store.set_key_file(id, Some(key(2))));
    assert!(store.key_file_document(id, OUTBOX).is_none(), "chosen");
    // A chosen key after a made one takes the document away.
    assert!(store.make_key_file(id, &key(3)));
    assert!(store.key_file_document(id, OUTBOX).is_some());
    assert!(store.set_key_file(id, Some(key(4))));
    assert!(store.key_file_document(id, OUTBOX).is_none());
}

/// Invariant: A new vault made with a drawn key file gives its document for the Outbox's key file alone, and the vault opens with that document and not without it.
/// Regression: The document is written from another key than the one the vault is sealed under, or given for another reason.
/// Owner: domain
#[test]
fn a_make_draws_a_key_file_and_gives_its_document() {
    let c = compute();
    let stretched = StretchJob::make(
        [7u8; 16],
        Text::of("Test"),
        COST,
        SecretText::of(PASS),
        Zeroizing::new([7u8; SEAL_RANDOM_LEN]),
        None,
    )
    .making_key_file(&key(5))
    .run(&c);
    let document = stretched.key_file_document(OUTBOX).expect("the document");
    assert!(stretched.key_file_document(Reveal::Words).is_none());
    let read = keyfile::read(&document).expect("reads back");
    let file = stretched.into_made().expect("a vault");
    let mut store = store();
    assert!(open(&mut store, &c, &file, Components::none()).is_none());
    assert!(open(&mut store, &c, &file, Components::with_key_file(read)).is_some());
}
/// A vault that Faraday opens read-only (a newer format), under `with_key()`.
fn read_only_file(c: &Compute) -> Vec<u8> {
    use faraday_vault::kdbx::xml::Document;
    use faraday_vault::kdbx::{self, Binaries, Contents, items};
    let mut doc = Document::new([7u8; 16], "Test");
    items::stamp(&mut doc, 1, None).expect("stamped");
    doc.custom_mut().set("faraday.format", "2").expect("set");
    let random = [5u8; kdbx::RANDOM_LEN];
    let xml = doc.write(kdbx::inner_key_of(&random));
    let contents = Contents {
        document: &xml,
        binaries: Binaries::all(&[]),
        public_custom_data: None,
    };
    kdbx::seal_with(c, PASS, &with_key(), COST, &random, &contents, 65_536).expect("sealed")
}

/// Invariant: A vault opened read-only takes no change of its key file, and still needs the one it has.
/// Regression: The read-only check is dropped from the key file's change, so a newer vault is rewritten in Faraday's older form.
/// Owner: domain
#[test]
fn a_read_only_vault_refuses_a_change_of_its_components() {
    let c = compute();
    let mut store = store();
    let id = open(&mut store, &c, &read_only_file(&c), with_key()).expect("opens");
    assert!(store.read_only(id).is_some());
    assert!(!store.set_key_file(id, Some(key(2))));
    assert!(!store.rekeyed(id));
    assert_eq!(store.needs(id), Some(true));
}

/// Invariant: Taking out the key file of a vault that has none is refused and counts as no change.
/// Regression: The removal is taken whatever the vault has, so a lock seals a change that is none.
/// Owner: domain
#[test]
fn a_vault_without_a_key_file_cannot_lose_one() {
    let c = compute();
    let mut store = store();
    let id = open(
        &mut store,
        &c,
        &made(&c, Components::none()),
        Components::none(),
    )
    .expect("opens");
    assert!(!store.set_key_file(id, None), "no key file to take out");
    assert!(!store.rekeyed(id));
}

/// Invariant: A seal that fails keeps the changed key file pending, and the next seal writes it: the vault opens with the new key file and not the old.
/// Regression: A failed seal drops the pending key file or takes it as the vault's own, so the vault is written under the old key file or a key file is lost.
/// Owner: domain
#[test]
fn a_seal_that_fails_keeps_the_components_and_the_change() {
    use faraday_vault::Record;
    use faraday_vault::records::kind;
    let c = compute();
    let mut store = store();
    let id = open(&mut store, &c, &made(&c, with_key()), with_key()).expect("opens");
    assert!(store.set_key_file(id, Some(key(2))));
    // A record the seal cannot write makes the seal fail.
    let at = store.insert(id, Record::new(kind::ROUND)).expect("kept");
    let n = store.uuid_bytes(id).expect("held");
    let uuids = vec![3u8; n];
    let err = store
        .seal_job(id, &[9u8; SEAL_RANDOM_LEN], &uuids, None)
        .expect("a job")
        .run(&c)
        .error();
    assert!(err.is_some(), "the seal failed");
    store.seal_ended(id, false);
    assert!(store.rekeyed(id));
    assert_eq!(store.needs(id), Some(true));
    assert!(store.remove(id, at));
    let sealed = seal(&mut store, &c, id);
    assert!(open(&mut store, &c, &sealed, Components::with_key_file(key(2))).is_some());
    assert!(open(&mut store, &c, &sealed, with_key()).is_none());
}

/// Invariant: While a vault is being sealed, no key file document leaves and no change of its key file is taken.
/// Regression: The sealing mark is not checked, so a document leaves of a key the running seal does not write, or a change is lost with the seal.
/// Owner: domain
#[test]
fn a_vault_being_sealed_refuses_a_change_of_its_components() {
    let c = compute();
    let mut store = store();
    let id = open(&mut store, &c, &made(&c, with_key()), with_key()).expect("opens");
    let n = store.uuid_bytes(id).expect("held");
    assert!(store.make_key_file(id, &key(5)));
    let _job = store.seal_job(id, &[9u8; SEAL_RANDOM_LEN], &vec![3u8; n], None);
    assert!(store.key_file_document(id, OUTBOX).is_none());
    assert!(!store.set_key_file(id, Some(key(2))));
    assert!(!store.rekeyed(id));
}

/// Invariant: A drawn key file is written by a seal only once its document is taken: before, the vault is sealed under the components it had and no change is counted.
/// Regression: A seal writes the drawn key before its document has left, so the vault needs a key file nobody holds.
/// Owner: domain
#[test]
fn a_key_drawn_is_written_only_after_its_document_is_taken() {
    let c = compute();
    let mut store = store();
    let id = open(
        &mut store,
        &c,
        &made(&c, Components::none()),
        Components::none(),
    )
    .expect("opens");
    assert!(store.make_key_file(id, &key(9)));
    // A lock before the document is taken has nothing to seal.
    assert!(!store.rekeyed(id));
    let sealed = seal(&mut store, &c, id);
    assert!(open(&mut store, &c, &sealed, Components::none()).is_some());
    assert!(open(&mut store, &c, &sealed, Components::with_key_file(key(9))).is_none());
    // After it is taken, the seal writes the new key.
    let id = open(&mut store, &c, &sealed, Components::none()).expect("opens");
    assert!(store.make_key_file(id, &key(9)));
    assert!(store.key_file_document(id, OUTBOX).is_some());
    let sealed = seal(&mut store, &c, id);
    assert!(open(&mut store, &c, &sealed, Components::none()).is_none());
    assert!(open(&mut store, &c, &sealed, Components::with_key_file(key(9))).is_some());
}

/// Invariant: A second key drawn before its document leaves resets the taken mark: the seal writes the key file the vault had, neither drawn one.
/// Regression: A new draw keeps the first draw's taken mark, so the vault is sealed under a key whose document never left.
/// Owner: domain
#[test]
fn a_second_draw_before_its_document_leaves_the_file_under_the_key_it_had() {
    let c = compute();
    let mut store = store();
    let id = open(&mut store, &c, &made(&c, with_key()), with_key()).expect("opens");
    assert!(store.make_key_file(id, &key(8)));
    assert!(store.key_file_document(id, OUTBOX).is_some());
    assert!(store.make_key_file(id, &key(9)));
    let sealed = seal(&mut store, &c, id);
    assert!(open(&mut store, &c, &sealed, with_key()).is_some());
    assert!(open(&mut store, &c, &sealed, Components::with_key_file(key(9))).is_none());
    assert!(open(&mut store, &c, &sealed, Components::with_key_file(key(8))).is_none());
}

/// Invariant: A make gives no key file document when other components replace the drawn key, nor when the make fails.
/// Regression: The document is kept when the components change, or given from a failed make, so a key file leaves that no vault needs.
/// Owner: domain
#[test]
fn a_make_gives_a_key_file_document_only_for_the_draw_that_made_the_key() {
    let c = compute();
    let make = || {
        StretchJob::make(
            [7u8; 16],
            Text::of("Test"),
            COST,
            SecretText::of(PASS),
            Zeroizing::new([7u8; SEAL_RANDOM_LEN]),
            None,
        )
    };
    let chosen = make()
        .making_key_file(&key(5))
        .keyed(Components::with_key_file(key(6)))
        .run(&c);
    assert!(chosen.key_file_document(OUTBOX).is_none());
    // A make that fails gives no document.
    let failed = StretchJob::make(
        [7u8; 16],
        Text::of("Test"),
        COST,
        SecretText::of(""),
        Zeroizing::new([7u8; SEAL_RANDOM_LEN]),
        None,
    )
    .making_key_file(&key(5))
    .run(&c);
    assert!(failed.error().is_some(), "an empty passphrase fails");
    assert!(failed.key_file_document(OUTBOX).is_none());
}
