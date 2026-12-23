//! The secrets part: what a text or a file holds that may not leave as it is, and the sheet that
//! sends a secret where the person says.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_kernel::session::{self, FileKind};
use faraday_kernel::{
    AnyChange, AtLock, ChangeFor, ChangeReply, Done, FileId, KeyId, Message, vaults,
};
use faraday_port::bytes::Bytes;
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::field;

use crate::{
    Answer, Exposure, Finished, InVault, MAX_TEXT, Msg, Press, SecretKind, SecretOut, State,
    TextCheck, Then, check, classify, exposure, may_be_secret, update,
};

/// BIP 39's first test vector.
const WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                     abandon abandon about";
/// BIP 32's first test vector, the master private key.
const XPRV: &str = "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
/// A WIF private key from the Bitcoin wiki.
const WIF: &str = "5HueCGU8rMjxEXxiPuD5BDku4MkFqeZyd4dZ1jvhTVqvbTLvyTJ";

fn checked(text: &str) -> TextCheck {
    check(test_compute(), text)
}

/// Invariant: Bare hex of the length of a seed's entropy or of a BIP-32 seed is refused, with or without 0x; 64 digits, which a hash or a transaction id has, are not, nor is an empty text.
/// Regression: Send text refuses a transaction id, or lets out a seed written as hex.
/// Owner: app
#[test]
fn hex_of_a_seeds_length_is_refused_and_a_hash_is_not() {
    let hex = |bytes: usize| "ab".repeat(bytes);
    for bytes in [20, 24, 28, 64] {
        assert_eq!(checked(&hex(bytes)), TextCheck::SeedHex, "{bytes} bytes");
    }
    // 32 digits alone are as many bytes as a 24-word CompactSeedQR too: refused as one.
    assert_ne!(checked(&hex(16)), TextCheck::Fine);
    assert_eq!(checked(&format!("0x{}", hex(16))), TextCheck::SeedHex);
    assert_eq!(checked(&hex(32)), TextCheck::Fine);
    assert_eq!(checked("  \n "), TextCheck::Fine);
}

/// Invariant: An extended private key with other words after it and an armoured private key are found inside the text, not taken for the whole text.
/// Regression: A key is sent along with a sentence about it, or a private key's armour is not looked for.
/// Owner: app
#[test]
fn a_key_among_other_words_is_inside_the_text() {
    assert_eq!(
        checked(&format!("{XPRV} and more")),
        TextCheck::Inside(SecretKind::Xprv)
    );
    // Written in pieces: the armour's own words are what a secret scan looks for.
    let armoured = format!("-----{} OPENSSH {} KEY-----\nabc\n", "BEGIN", "PRIVATE");
    assert_eq!(checked(&armoured), TextCheck::Inside(SecretKind::Wif));
}

/// Invariant: A text over the most is too long, tested before any secret scan, so an over-long secret is too long and never read; zero-width characters do not hide a seed.
/// Regression: A long text is scanned for ever, or a seed with a zero-width space inside its words passes.
/// Owner: app
#[test]
fn an_over_long_text_is_too_long_and_invisible_characters_hide_nothing() {
    let long = format!("{WORDS} {}", "x".repeat(MAX_TEXT));
    assert_eq!(checked(&long), TextCheck::TooLong);
    let hidden = WORDS.replace("ab", "a\u{200B}b");
    assert_eq!(checked(&hidden), TextCheck::Secret(SecretKind::SeedWords));
}

/// Every kind of file, each once: a new kind does not compile until it has its place here.
fn every_kind() -> Vec<FileKind> {
    use FileKind as F;
    let next = |kind| match kind {
        F::Psbt => Some(F::Wallet),
        F::Wallet => Some(F::SecretWallet),
        F::SecretWallet => Some(F::KeyWithSecret),
        F::KeyWithSecret => Some(F::Transaction),
        F::Transaction => Some(F::Sheet),
        F::Sheet => Some(F::Message),
        F::Message => Some(F::Key),
        F::Key => Some(F::Words),
        F::Words => Some(F::Share),
        F::Share => Some(F::Vault),
        F::Vault => Some(F::Entries),
        F::Entries => Some(F::EfiImage),
        F::EfiImage => Some(F::Kdbx),
        F::Kdbx => Some(F::KdbxOther),
        F::KdbxOther => Some(F::Pdf),
        F::Pdf => Some(F::SeedPart),
        F::SeedPart => Some(F::KeyLine),
        F::KeyLine => Some(F::Text),
        F::Text => Some(F::Gpg),
        F::Gpg => Some(F::CoreWallet),
        F::CoreWallet => Some(F::KruxCode),
        F::KruxCode => Some(F::Other),
        F::Other => None,
    };
    std::iter::successors(Some(F::Psbt), |kind| next(*kind)).collect()
}

/// Invariant: Every kind of file anyone can read a secret in is one a lock drops from the Inbox.
/// Regression: A new kind of secret file is told a secret and left out of the kinds a lock drops, so it is still there for the next person.
/// Owner: app
#[test]
fn a_lock_drops_every_kind_of_secret_file() {
    for kind in every_kind() {
        if exposure(kind) == Exposure::Secret {
            assert!(may_be_secret(kind), "{kind:?}");
        }
    }
}

/// Invariant: A file of one extended private key is a key's line, plain text is text, and a PDF, a Core wallet database and an EFI image are told by their first bytes; bytes that are none of them are a file of no known kind.
/// Regression: A private key in a file is listed as plain text and saved unprotected without the warning.
/// Owner: app
#[test]
fn a_file_is_told_by_what_it_holds() {
    let c = test_compute();
    assert_eq!(classify(c, "k.txt", XPRV.as_bytes()), FileKind::KeyLine);
    assert_eq!(classify(c, "n.txt", b"buy milk, call mum"), FileKind::Text);
    assert_eq!(classify(c, "a.pdf", b"%PDF-1.4 ..."), FileKind::Pdf);
    assert_eq!(
        classify(c, "w", b"SQLite format 3\0..."),
        FileKind::CoreWallet
    );
    assert_eq!(classify(c, "BOOT.EFI", b"MZ\0\0"), FileKind::EfiImage);
    assert_eq!(classify(c, "x.bin", &[0, 159, 146, 150]), FileKind::Other);
}

fn secret() -> SecretOut {
    SecretOut::new(
        "seed.txt",
        Bytes::new(WORDS.as_bytes().to_vec()),
        "a seed",
        "all of it",
    )
}

/// Invariant: A secret waiting on the sheet is held as typed until a lock, which drops it; a secret for an Inbox file on its way to another stick holds nothing, since the Inbox already holds it.
/// Regression: A lock leaves the secret on the sheet in the app's state, or a stick visit is held open for a copy the Inbox holds.
/// Owner: app
#[test]
fn a_lock_drops_the_secret_waiting_on_the_sheet() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = State::new();
    let _ = seen(update(&mut state, Msg::Offer(secret()), &cx));
    assert!(state.holds().typed && state.out().is_some());
    let _ = seen(update(
        &mut state,
        Msg::UnprotectedOn(Text::of("stick")),
        &cx,
    ));
    assert!(state.plain().is_some());
    state.at_lock();
    assert!(!state.holds().typed && state.out().is_none() && state.plain().is_none());

    let mut visit = secret();
    visit.to_visit = true;
    let _ = seen(update(&mut state, Msg::Offer(visit), &cx));
    assert!(!state.holds().typed);
}

/// Invariant: A secret goes to the Outbox as a plain file only after the hold: nothing is sent without the ask or without a hold held to its end, the ask names the files, a hold for another feature's ask hands it over with the secret still waiting, and a Cancel drops the secret and says which plan to undo.
/// Regression: A secret reaches the Outbox unprotected without the hold, or a Cancel leaves it waiting.
/// Owner: app
#[test]
fn a_secret_goes_out_unprotected_only_past_the_hold() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = State::new();
    let _ = seen(update(&mut state, Msg::Offer(secret()), &cx));
    // Without the ask nothing is sent.
    let fx = seen(update(&mut state, Msg::Press(Press::Hold), &cx));
    assert!(fx.changes.is_empty() && state.out().is_some());
    let _ = seen(update(
        &mut state,
        Msg::UnprotectedOn(Text::of("stick")),
        &cx,
    ));
    assert_eq!(state.plain().map(|p| p.then), Some(Then::Secret));
    assert_eq!(
        state.plain().map(|p| p.name.as_str().to_string()),
        Some("seed.txt".to_string())
    );
    // The hold's press with no hold held to its end sends nothing, and the ask stays.
    let fx = seen(update(&mut state, Msg::Press(Press::Hold), &cx));
    assert!(fx.changes.is_empty() && state.out().is_some());
    assert_eq!(state.plain().map(|p| p.then), Some(Then::Secret));

    // A hold for another feature's ask is handed to its owner with the secret still waiting.
    let _ = seen(update(
        &mut state,
        Msg::AskPlain(crate::Plain {
            name: Text::of("plan"),
            on: Text::of("stick"),
            keep: Text::of("stick"),
            then: Then::Lock,
        }),
        &cx,
    ));
    let fx = seen(update(&mut state, Msg::Press(Press::Hold), &cx));
    assert!(fx.changes.is_empty() && state.out().is_some());
    assert_eq!(state.take_finished(), Some(Finished::Held(Then::Lock)));

    let _ = seen(update(&mut state, Msg::Offer(secret()), &cx));
    let _ = seen(update(
        &mut state,
        Msg::AskPlain(crate::Plain {
            name: Text::of("plan"),
            on: Text::of("stick"),
            keep: Text::of("stick"),
            then: Then::Plan,
        }),
        &cx,
    ));
    let _ = seen(update(&mut state, Msg::Press(Press::Cancel), &cx));
    assert!(state.out().is_none() && state.plain().is_none());
    assert_eq!(
        state.take_finished(),
        Some(Finished::Cancelled(Some(Then::Plan)))
    );
}

/// Invariant: A secret for another stick's visit is ticked on the visit and goes nowhere else; with no vault open a press on the vault changes nothing and leaves the secret waiting.
/// Regression: A visit's file reaches the Outbox, or a press with no vault open drops the secret.
/// Owner: app
#[test]
fn a_visit_file_is_ticked_and_no_vault_leaves_the_secret_waiting() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = State::new();
    let mut visit = secret();
    visit.to_visit = true;
    let _ = seen(update(&mut state, Msg::Offer(visit), &cx));
    let _ = seen(update(
        &mut state,
        Msg::UnprotectedOn(Text::of("stick")),
        &cx,
    ));
    let fx = seen(update(
        &mut state,
        Msg::Press(Press::Hold),
        &view.ctx_holding(&faraday_app_test::hold_done()),
    ));
    assert!(fx.changes.is_empty());
    assert_eq!(
        state.take_finished(),
        Some(Finished::ToVisit {
            name: Text::of("seed.txt")
        })
    );

    let _ = seen(update(&mut state, Msg::Offer(secret()), &cx));
    let fx = seen(update(&mut state, Msg::Press(Press::Vault), &cx));
    assert!(fx.changes.is_empty() && state.out().is_some());
    assert_eq!(state.answer(), Some(&Answer::NoVaultOpen));
}

/// Invariant: A message that carries a secret is withheld from the log, and the sheet's state never prints the secret.
/// Regression: The offered secret's bytes reach a log line through a message's Debug.
/// Owner: app
#[test]
fn the_offered_secret_is_withheld_from_the_log() {
    let msg = Msg::Offer(secret());
    assert!(msg.public().is_none());
    assert!(!format!("{msg:?}").contains("abandon"));
}

/// Offers a secret of files of these names and holds "save without encryption" to its end: the
/// writes the Outbox is asked for, in their order.
fn held_save(state: &mut State, view: &TestView, names: &[&str]) -> Vec<ChangeFor<Msg>> {
    let cx = view.ctx();
    let mut out = secret();
    out.name = Text::of(names[0]);
    out.also = names[1..]
        .iter()
        .map(|n| (Text::of(n), Bytes::new(n.as_bytes().to_vec())))
        .collect();
    let _ = seen(update(state, Msg::Offer(out), &cx));
    let _ = seen(update(state, Msg::UnprotectedOn(Text::of("stick")), &cx));
    let hold = faraday_app_test::hold_done();
    let fx = seen(update(
        state,
        Msg::Press(Press::Hold),
        &view.ctx_holding(&hold),
    ));
    assert_eq!(fx.changes.len(), names.len(), "a write for each file");
    fx.changes
}

/// Answers one write with the file it made, or a refusal: the files asked to be removed now, each
/// with its reply.
/// The answer a write refused by [`answered`] leaves, with the session's own reason.
fn no_room() -> Answer {
    Answer::OutboxRefused(Box::new(faraday_keys::Refusal::Words(Text::of("no room"))))
}

fn answered(
    state: &mut State,
    view: &TestView,
    write: ChangeFor<Msg>,
    made: Option<FileId>,
) -> Vec<(FileId, ChangeReply<Msg>)> {
    let made = made.ok_or_else(|| faraday_keys::Refusal::Words(Text::of("no room")));
    let msg = faraday_app_test::done(write, Done::Session(session::Done::PutOutbox(made)));
    seen(update(state, msg, &view.ctx()))
        .changes
        .into_iter()
        .map(|change| match faraday_app_test::changed(change) {
            (AnyChange::Session(session::Change::RemoveFile(r)), reply) => (r.0, reply),
            _ => panic!("only a removal follows a write"),
        })
        .collect()
}

/// The files of `removals`.
fn ids(removals: &[(FileId, ChangeReply<Msg>)]) -> Vec<FileId> {
    removals.iter().map(|(id, _)| *id).collect()
}

/// The handle of the Outbox's file named `name`.
fn in_outbox(view: &TestView, name: &str) -> FileId {
    let cx = view.ctx();
    let file = cx.view.session.outbox().iter().find(|f| f.name == name);
    file.expect("in the Outbox").id
}

/// Invariant: A save of several files is all or nothing: when one write is refused, the files this save already wrote are removed, the secret stays on the sheet, the refusal is said, and the sheet is never finished as saved.
/// Regression: A refused PutOutbox is dropped after the secret left the sheet, or a partly refused save leaves its first files in the Outbox as plain files that nothing reports.
/// Owner: app
#[test]
fn a_refused_outbox_write_keeps_the_secret_and_removes_what_was_written() {
    let view = TestView::device();
    let mut state = State::new();
    let mut writes = held_save(&mut state, &view, &["seed.txt", "seed-2.txt"]).into_iter();
    let first = FileId::minted(70);
    let mut next = || writes.next().expect("a write");
    assert!(answered(&mut state, &view, next(), Some(first)).is_empty());
    assert!(state.take_finished().is_none());
    let removed = answered(&mut state, &view, next(), None);
    assert_eq!(ids(&removed), [first]);
    assert!(state.out().is_some());
    assert_eq!(state.answer(), Some(&no_room()));
    assert!(state.take_finished().is_none());
}

/// Invariant: A refused save removes only the files it newly made: not the file an earlier save made, which a repeat put was answered with, and not the file of a put that replaced one, whatever the case of its name; the earlier file stays and the sheet shows the refusal.
/// Regression: A refused later put of a save removes every id written, including the earlier unprotected save's `seed.txt`, or the new file that replaced `KEY.txt` when `key.txt` was saved, so no copy of it is left in the Outbox.
/// Owner: app
#[test]
fn a_refused_save_keeps_the_file_an_earlier_save_made() {
    let view = TestView::device()
        .with_outbox_named("seed.txt")
        .with_outbox_named("KEY.txt");
    let mut state = State::new();
    let names = ["seed.txt", "key.txt", "seed-2.txt", "c.txt"];
    let mut writes = held_save(&mut state, &view, &names).into_iter();
    let mut next = || writes.next().expect("a write");
    // The repeat put is answered with the earlier file; the replacing put with a new file in
    // place of an earlier one (the session already removed that one); the third is new; the
    // fourth is refused.
    let repeat = in_outbox(&view, "seed.txt");
    let (replacing, fresh) = (FileId::minted(78), FileId::minted(79));
    for made in [repeat, replacing, fresh] {
        assert!(answered(&mut state, &view, next(), Some(made)).is_empty());
    }
    let removed = answered(&mut state, &view, next(), None);
    assert_eq!(ids(&removed), [fresh]);
    assert!(state.out().is_some());
    assert_eq!(state.answer(), Some(&no_room()));
    assert!(state.take_finished().is_none());
}

/// Invariant: An unprotected save finishes only once the earlier same-name files are removed, and says if one stays.
/// Regression: The sheet finishes before the removals are answered, so a refused removal is never worded.
/// Owner: app
#[test]
fn an_unprotected_save_says_when_an_old_file_stays() {
    let view = TestView::device().with_outbox_named("seed.txt");
    let old = in_outbox(&view, "seed.txt");
    for (removed, stays) in [
        (Ok(()), false),
        (Err(faraday_keys::Refusal::Words(Text::of("busy"))), true),
    ] {
        let mut state = State::new();
        let write = held_save(&mut state, &view, &["seed.txt"]).remove(0);
        let mut removals = answered(&mut state, &view, write, Some(FileId::minted(78)));
        assert_eq!(ids(&removals), [old]);
        assert!(state.out().is_some() && state.take_finished().is_none());
        let (_, reply) = removals.remove(0);
        let (msg, _) = reply(Done::Session(session::Done::RemoveFile(removed)));
        let _ = seen(update(&mut state, msg, &view.ctx()));
        assert!(state.out().is_none());
        assert_eq!(
            state.take_finished(),
            Some(Finished::Unprotected {
                names: vec![Text::of("seed.txt")],
                old_stays: stays
            })
        );
    }
}

/// Invariant: An unprotected save of the same name and bytes again, which the session answers with the file already there, leaves that file and says saved.
/// Regression: The save removes the same-name file it was just answered with, so a second unprotected save empties the Outbox.
/// Owner: app
#[test]
fn a_repeated_unprotected_save_keeps_its_file() {
    let view = TestView::device().with_outbox_named("seed.txt");
    let mut state = State::new();
    let write = held_save(&mut state, &view, &["seed.txt"]).remove(0);
    let same = in_outbox(&view, "seed.txt");
    assert!(answered(&mut state, &view, write, Some(same)).is_empty());
    assert!(state.out().is_none());
    assert_eq!(
        state.take_finished(),
        Some(Finished::Unprotected {
            names: vec![Text::of("seed.txt")],
            old_stays: false
        })
    );
}

/// The view with an empty vault open, or one of `records`.
fn with_vault(view: TestView, records: Vec<Record>) -> TestView {
    let (store, id) = faraday_testkit::open_vault_of(records).expect("a vault");
    view.with_vaults(Box::new(Shelf(store, id)))
}

/// Offers the session's key `key` on the sheet.
fn offer_key(state: &mut State, view: &TestView, key: KeyId) {
    let cx = view.ctx();
    let fp = cx.view.session.key(key).expect("the key").fingerprint;
    let mut out = secret();
    out.keep = faraday_kernel::Keep::Key {
        key,
        fp,
        left: Vec::new(),
    };
    let _ = seen(update(state, Msg::Offer(out), &cx));
}

/// The record the sheet's `press` puts into the open vault.
fn put_by(state: &mut State, view: &TestView, press: Press) -> Record {
    let mut fx = seen(update(state, Msg::Press(press), &view.ctx()));
    assert_eq!(fx.changes.len(), 1, "one record put");
    match faraday_app_test::changed(fx.changes.remove(0)).0 {
        AnyChange::Vaults(vaults::Change::Put(put)) => put.record,
        _ => panic!("a record put into the vault"),
    }
}

/// Invariant: A key saved into the vault is marked written on an online computer when the key was made online or the app runs online, and marked waiting for its backup while the key is held; a key with neither carries no mark.
/// Regression: A seed picked into the vault in Faraday Demo loses the mark that it was handled on an online computer, because only the key's own fact was read.
/// Owner: app
#[test]
fn a_saved_key_carries_its_online_and_backup_marks() {
    // Over 0.1 s: each case derives the seed's key and seals an empty vault.
    use faraday_vault::records::{BACKUP_PENDING, MADE_ONLINE};
    let seed = faraday_testkit::test_seeds()[0];
    let device = || TestView::device().with_key(seed);
    for (view, marks) in [
        (device(), None),
        (device().with_held_key(), Some(BACKUP_PENDING)),
        (device().with_published_key(false, true), Some(MADE_ONLINE)),
        (
            TestView::demo().with_key(seed).with_held_key(),
            Some(BACKUP_PENDING | MADE_ONLINE),
        ),
    ] {
        let view = with_vault(view, Vec::new());
        let session = view.ctx().view.session;
        let key = session.published_pending().unwrap_or(KeyId::minted(0));
        let mut state = State::new();
        offer_key(&mut state, &view, key);
        let record = put_by(&mut state, &view, Press::Vault);
        assert_eq!(
            record.field(field::KEY_FLAGS),
            marks.as_ref().map(std::slice::from_ref)
        );
    }
}

/// Invariant: A private key inside a payment link is found wherever the check runs, as the link's address or its query's value; a link of public text is not refused.
/// Regression: The check did not cut a token at `?` and `&`, so a key in front of or after a link's query passed as one long unknown token.
/// Owner: app
#[test]
fn a_private_key_in_a_payment_link_is_found() {
    for key in [WIF, XPRV] {
        for link in [
            format!("bitcoin:{key}?amount=1"),
            format!("bitcoin:1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2?label={key}&amount=1"),
        ] {
            assert!(
                matches!(checked(&link), TextCheck::Secret(_) | TextCheck::Inside(_)),
                "{link}"
            );
        }
    }
    assert_eq!(
        checked("bitcoin:1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2?amount=1&label=rent"),
        TextCheck::Fine
    );
}

/// Invariant: A private key next to or inside a percent escape of a payment link (an escape above ASCII included), after a `+` for a space in a link's query, or before a `#` or a malformed `%`, is found; a public link with escapes is not refused.
/// Regression: `sweep%20<key>` and `label=%20<key>` stayed one piece with the escape's digits, an escaped first character hid the key, `<key>#x` was one piece, and an escape above ASCII (`%E2%80%9C<key>`) or a `+` stayed glued to the key.
/// Owner: app
#[test]
fn a_private_key_beside_a_percent_escape_is_found() {
    let addr = "bitcoin:1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2";
    let escaped_first = format!("%35{}", &WIF[1..]);
    for link in [
        format!("{addr}?message=sweep%20{WIF}&amount=1"),
        format!("{addr}?label=%20{WIF}"),
        format!("bitcoin:{escaped_first}?amount=1"),
        format!("{addr}?label={WIF}#x"),
        format!("{addr}?label={WIF}%zz"),
        format!("{addr}?message=sweep%20%E2%80%9C{WIF}%E2%80%9D"),
        format!("{addr}?message=sweep+{WIF}"),
    ] {
        assert!(
            matches!(checked(&link), TextCheck::Secret(_) | TextCheck::Inside(_)),
            "{link}"
        );
    }
    assert_eq!(
        checked(&format!("{addr}?message=hello%20world&amount=1")),
        TextCheck::Fine
    );
    assert_eq!(
        checked(&format!("{addr}?message=hello+world%E2%80%9C&amount=1")),
        TextCheck::Fine
    );
}

/// Invariant: A vault's refusal of the secret leaves it on the sheet, with the reason the vault gave; a vault closed meanwhile is the no-vault answer.
/// Regression: The secret left the sheet before the vault had taken it, or every refusal was kept as one general answer.
/// Owner: app
#[test]
fn a_vault_refusal_of_the_secret_is_kept_with_its_reason() {
    use faraday_kernel::vaults::PutRefusal;
    let view = TestView::device();
    let cx = view.ctx();
    for (why, answer) in [
        (
            PutRefusal::Short(300),
            Answer::VaultRefused(PutRefusal::Short(300)),
        ),
        (PutRefusal::NoVault, Answer::NoVaultOpen),
    ] {
        let mut state = State::new();
        let _ = seen(update(&mut state, Msg::Offer(secret()), &cx));
        let _ = seen(update(&mut state, Msg::Put(Err(why)), &cx));
        assert_eq!(state.answer(), Some(&answer));
        assert!(state.out().is_some(), "the secret stays on the sheet");
    }
}

/// Electrum's own test words of a segwit seed, and the extension they are tested with.
const SEGWIT: &str = "bitter grass shiver impose acquire brush forget axis eager alone wine silver";
const EXTENSION: &str = "Did you ever hear the tragedy of Darth Plagueis the Wise?";

/// One open vault, the one a save goes to.
struct Shelf(
    faraday_keys::vault::OpenVaults,
    faraday_keys::vault::VaultId,
);
impl faraday_kernel::vaults::Read for Shelf {
    fn open(&self) -> &faraday_keys::vault::OpenVaults {
        &self.0
    }
    fn current(&self) -> Option<faraday_keys::vault::VaultId> {
        Some(self.1)
    }
    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }
}

/// Invariant: An Electrum key with an extension, saved into the open vault with Save with its passphrase, is written with its words and its extension; saved with Save, it is written as its seed alone, with neither, since its words without the extension make another seed.
/// Regression: The person's choice to keep the extension is dropped, so the key read back from the vault is a hex seed's key, its words and extension lost; or Save writes the extension the person did not choose to keep (the two presses swapped); or the words are written without the extension, a record that loads another key.
/// Owner: app
#[test]
fn an_electrum_extension_is_saved_only_by_its_choice() {
    let view = TestView::device().with_electrum_key(SEGWIT, EXTENSION);
    let view = with_vault(view, Vec::new());
    let saved = |press: Press| {
        let mut state = State::new();
        offer_key(&mut state, &view, KeyId::minted(0));
        put_by(&mut state, &view, press)
    };
    let with = saved(Press::VaultWithPassphrase);
    assert_eq!(with.text(field::KEY_ELECTRUM), Some(SEGWIT));
    assert_eq!(with.text(field::KEY_EXTENSION), Some(EXTENSION));
    let without = saved(Press::Vault);
    assert_eq!(without.text(field::KEY_ELECTRUM), None);
    assert_eq!(without.text(field::KEY_EXTENSION), None);
}

/// Invariant: what the sheet says the open vault holds of the key on it is what that vault's records keep: nothing of a key it lacks, the key alone where a record keeps no passphrase or extension, and the whole key once a record keeps it; a secret that is no key is never said to be held.
/// Regression: the sheet offered to save a key the vault already held, or, with its passphrase or extension still to be kept, offered nothing (main 04fe34ba7, 0cd32bb13).
/// Owner: app
#[test]
fn the_sheet_knows_what_the_vault_holds_of_its_key() {
    // Over 0.1 s: each step derives its key and seals a vault.
    let keys: [fn(TestView) -> TestView; 2] = [
        |v| v.with_electrum_key(SEGWIT, EXTENSION),
        |v| {
            v.with_key(faraday_testkit::test_seeds()[0])
                .with_passphrase_key(0, "a passphrase")
        },
    ];
    let holds = |key, whole| InVault { key, whole };
    for with_key in keys {
        let mut records: Vec<Record> = Vec::new();
        for (held, save) in [
            (holds(false, false), Some(Press::Vault)),
            (holds(true, false), Some(Press::VaultWithPassphrase)),
            (holds(true, true), None),
        ] {
            let kept = records.iter().map(Record::duplicate).collect();
            let view = with_vault(with_key(TestView::device()), kept);
            let key = view.ctx().view.session.key_ids().pop().expect("a key");
            let mut state = State::new();
            offer_key(&mut state, &view, key);
            assert!(state.read().held() == held, "{} records", records.len());
            if let Some(save) = save {
                records.push(put_by(&mut state, &view, save));
            }
            let _ = seen(update(&mut state, Msg::Offer(secret()), &view.ctx()));
            assert!(state.read().held() == InVault::default());
        }
    }
}
