//! The secrets part: what a text or a file holds that may not leave as it is, and the sheet that
//! sends a secret where the person says.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_kernel::session::FileKind;
use faraday_kernel::{AtLock, Message};
use faraday_port::bytes::Bytes;
use faraday_text::Text;

use crate::update::{outbox_step, removed_step};
use crate::{
    Answer, Exposure, Finished, MAX_TEXT, Msg, Press, SecretKind, SecretOut, State, TextCheck,
    Then, check, classify, exposure, update,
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

/// Invariant: A text that is a seed's words, an extended private key or a private key is refused and named by its kind; an ordinary line, an empty text and a 64-digit hash are not refused.
/// Regression: Transfer's Send text or My seed's Compare lets a seed or a key out, or refuses a transaction id.
/// Owner: app
#[test]
fn a_text_that_is_a_secret_is_refused_and_named_by_its_kind() {
    assert_eq!(checked(WORDS), TextCheck::Secret(SecretKind::SeedWords));
    assert_eq!(checked(XPRV), TextCheck::Secret(SecretKind::Xprv));
    assert_eq!(checked(WIF), TextCheck::Secret(SecretKind::Wif));
    assert_eq!(checked(""), TextCheck::Fine);
    assert_eq!(checked("  \n "), TextCheck::Fine);
    assert_eq!(
        checked("lunch at noon, send it to the bakery"),
        TextCheck::Fine
    );
    assert_eq!(checked(&"ab".repeat(32)), TextCheck::Fine);
    assert_eq!(checked(&"ab".repeat(20)), TextCheck::SeedHex);
}

/// Invariant: A secret inside other text is found: a key after a label, a seed among words, an armoured private key; the key among other words is inside the text, not the text.
/// Regression: A seed or a key is sent along with a sentence about it.
/// Owner: app
#[test]
fn a_secret_inside_other_text_is_found() {
    let seed = format!("my backup: {WORDS} keep it safe");
    assert!(matches!(
        checked(&seed),
        TextCheck::Secret(SecretKind::SeedWords) | TextCheck::Inside(SecretKind::SeedWords)
    ));
    assert!(matches!(
        checked(&format!("key = {WIF}")),
        TextCheck::Secret(_) | TextCheck::Inside(_)
    ));
    assert_eq!(
        checked(&format!("{XPRV} and more")),
        TextCheck::Inside(SecretKind::Xprv)
    );
    // Written in pieces: the armour's own words are what a secret scan looks for.
    let armoured = format!("-----{} OPENSSH {} KEY-----\nabc\n", "BEGIN", "PRIVATE");
    assert_eq!(checked(&armoured), TextCheck::Inside(SecretKind::Wif));
}

/// Invariant: A text over the most is too long, tested before any secret scan, so an over-long secret is too long and never read; zero-width characters do not hide a seed.
/// Regression: A long text is scanned for ever, or a seed with a zero-width space between its words passes.
/// Owner: app
#[test]
fn an_over_long_text_is_too_long_and_invisible_characters_hide_nothing() {
    let long = format!("{WORDS} {}", "x".repeat(MAX_TEXT));
    assert_eq!(checked(&long), TextCheck::TooLong);
    let hidden = WORDS.replace(' ', " \u{200B}");
    assert_eq!(checked(&hidden), TextCheck::Secret(SecretKind::SeedWords));
}

/// Invariant: Each file kind keeps its exposure: a vault, a KeePass database and a Krux code are sealed; words, entries, a seed part, a key line, a wallet with secrets and a Core wallet are secret; the rest are public.
/// Regression: A secret file kind is listed public and goes out plain, or a public one is held back.
/// Owner: app
#[test]
fn each_file_kind_keeps_its_exposure() {
    use FileKind as F;
    for kind in [F::Vault, F::Kdbx, F::KdbxOther, F::KruxCode] {
        assert_eq!(exposure(kind), Exposure::Sealed, "{kind:?}");
    }
    for kind in [
        F::Entries,
        F::Words,
        F::SeedPart,
        F::KeyLine,
        F::SecretWallet,
        F::KeyWithSecret,
        F::CoreWallet,
    ] {
        assert_eq!(exposure(kind), Exposure::Secret, "{kind:?}");
    }
    for kind in [
        F::Psbt,
        F::Wallet,
        F::Transaction,
        F::Sheet,
        F::Message,
        F::Key,
        F::Share,
        F::EfiImage,
        F::Pdf,
        F::Text,
        F::Gpg,
        F::Other,
    ] {
        assert_eq!(exposure(kind), Exposure::Public, "{kind:?}");
    }
}

/// Invariant: A file holding a seed's words or an extended private key classifies as a secret kind wherever it sits; plain text, a PDF, a Core wallet database and an EFI image classify as what they are.
/// Regression: A seed in a note file is listed as plain text and saved unprotected without the warning.
/// Owner: app
#[test]
fn a_file_with_a_secret_is_classified_as_one() {
    let c = test_compute();
    assert_eq!(classify(c, "a.txt", WORDS.as_bytes()), FileKind::Words);
    assert_eq!(
        classify(c, "a.txt", format!("{WORDS}\n").as_bytes()),
        FileKind::Words
    );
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

/// Invariant: A secret goes to the Outbox as a plain file only after the hold: nothing is sent without the ask, the ask names the files, a hold for another feature's ask hands it over with the secret still waiting, and a Cancel drops the secret and says which plan to undo.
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
    assert_eq!(state.answer(), Some(Answer::NoVaultOpen));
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

/// Invariant: A save of several files is all or nothing: when one write is refused, the files this save already wrote are removed, the secret stays on the sheet, the refusal is said, and the sheet is never finished as saved.
/// Regression: A refused PutOutbox is dropped after the secret left the sheet, or a partly refused save leaves its first files in the Outbox as plain files that nothing reports.
/// Owner: app
#[test]
fn a_refused_outbox_write_keeps_the_secret_and_removes_what_was_written() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = State::new();
    let mut out = secret();
    out.also = vec![(Text::of("seed-2.txt"), Bytes::new(b"two".to_vec()))];
    let _ = seen(update(&mut state, Msg::Offer(out), &cx));
    // The two writes the hold sent are waiting for their answers (the kernel's changes are not
    // served yet, so the hold's own effects cannot be run here).
    state.pending = Some(crate::state::Pending {
        names: vec![Text::of("seed.txt"), Text::of("seed-2.txt")],
        waiting: 2,
        refused: false,
        old: Vec::new(),
        written: Vec::new(),
        fresh: Vec::new(),
        removing: None,
        old_stays: false,
    });
    // The first is in; the second is refused.
    let first = faraday_kernel::FileId::minted(1);
    assert!(outbox_step(&mut state, Some(first), false).is_empty());
    assert!(state.take_finished().is_none());
    // The one file written is removed again; nothing is left from this save.
    assert_eq!(outbox_step(&mut state, None, false), vec![first]);
    assert!(state.out().is_some());
    assert_eq!(state.answer(), Some(Answer::OutboxRefused));
    assert!(state.take_finished().is_none());
}

/// Invariant: A refused save removes only the files it newly made: not the file an earlier save made, which a repeat put was answered with, and not the file of a put that replaced one; the earlier file stays and the sheet shows the refusal.
/// Regression: A refused later put of a save removes every id written, including the earlier unprotected save's `seed.txt`, so no copy of it is left in the Outbox.
/// Owner: app
#[test]
fn a_refused_save_keeps_the_file_an_earlier_save_made() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = State::new();
    let mut out = secret();
    out.also = vec![(Text::of("seed-2.txt"), Bytes::new(b"two".to_vec()))];
    let _ = seen(update(&mut state, Msg::Offer(out), &cx));
    let (repeat, replacing, fresh) = (
        faraday_kernel::FileId::minted(7),
        faraday_kernel::FileId::minted(8),
        faraday_kernel::FileId::minted(9),
    );
    state.pending = Some(crate::state::Pending {
        names: vec![
            Text::of("seed.txt"),
            Text::of("a.txt"),
            Text::of("seed-2.txt"),
            Text::of("c.txt"),
        ],
        waiting: 4,
        refused: false,
        old: vec![repeat],
        written: Vec::new(),
        fresh: Vec::new(),
        removing: None,
        old_stays: false,
    });
    // The repeat put is answered with the earlier file; the replacing put with a new file in
    // place of an earlier one (the session already removed that one); the third is new; the
    // fourth is refused.
    assert!(outbox_step(&mut state, Some(repeat), true).is_empty());
    assert!(outbox_step(&mut state, Some(replacing), true).is_empty());
    assert!(outbox_step(&mut state, Some(fresh), false).is_empty());
    assert_eq!(outbox_step(&mut state, None, false), vec![fresh]);
    assert!(state.out().is_some());
    assert_eq!(state.answer(), Some(Answer::OutboxRefused));
    assert!(state.take_finished().is_none());
}

/// Invariant: A write is marked as over an earlier file when the Outbox holds one whose name differs only in letter case, and not for another name.
/// Regression: The check compares names exactly, so a refused save removes the new file that replaced `SEED.txt` when `seed.txt` was saved, and no copy is left.
/// Owner: app
#[test]
fn a_name_in_another_case_counts_as_an_earlier_file() {
    use faraday_kernel::session::FileView;
    let held = [FileView {
        id: faraday_kernel::FileId::minted(3),
        name: Text::of("SEED.txt"),
        kind: FileKind::Wallet,
        secret: true,
    }];
    assert!(crate::update::held_before(&held, "seed.txt"));
    assert!(!crate::update::held_before(&held, "other.txt"));
}

/// Invariant: An unprotected save finishes only once the earlier same-name files are removed, and says if one stays; with none to remove it finishes at the last write.
/// Regression: The sheet finishes before the removals are answered, so a refused removal is never worded.
/// Owner: app
#[test]
fn an_unprotected_save_says_when_an_old_file_stays() {
    let view = TestView::device();
    let cx = view.ctx();
    for (removed_ok, stays) in [(true, false), (false, true)] {
        let mut state = State::new();
        let _ = seen(update(&mut state, Msg::Offer(secret()), &cx));
        state.pending = Some(crate::state::Pending {
            names: vec![Text::of("seed.txt")],
            waiting: 1,
            refused: false,
            old: vec![faraday_kernel::FileId::minted(7)],
            written: Vec::new(),
            fresh: Vec::new(),
            removing: None,
            old_stays: false,
        });
        let old = outbox_step(&mut state, Some(faraday_kernel::FileId::minted(8)), false);
        assert_eq!(old, vec![faraday_kernel::FileId::minted(7)]);
        assert!(state.out().is_some() && state.take_finished().is_none());
        removed_step(&mut state, removed_ok);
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
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = State::new();
    let _ = seen(update(&mut state, Msg::Offer(secret()), &cx));
    let id = faraday_kernel::FileId::minted(7);
    state.pending = Some(crate::state::Pending {
        names: vec![Text::of("seed.txt")],
        waiting: 1,
        refused: false,
        old: vec![id],
        written: Vec::new(),
        fresh: Vec::new(),
        removing: None,
        old_stays: false,
    });
    assert!(outbox_step(&mut state, Some(id), true).is_empty());
    assert!(state.out().is_none());
    assert_eq!(
        state.take_finished(),
        Some(Finished::Unprotected {
            names: vec![Text::of("seed.txt")],
            old_stays: false
        })
    );
}

/// Invariant: A key's vault record is marked written on an online computer when the key was made online or the app's mode is online, and carries its pending backup mark while the key is held.
/// Regression: A seed picked into the vault in Faraday Demo loses the mark that it was handled on an online computer, because only the key's own fact was read.
/// Owner: app
#[test]
fn a_key_record_is_marked_online_when_the_app_runs_online() {
    use faraday_vault::records::{BACKUP_PENDING, MADE_ONLINE};
    let demo = TestView::demo();
    let device = TestView::device();
    let (online, offline) = (demo.ctx().view.mode, device.ctx().view.mode);
    let flags = faraday_kernel::session::key_record_flags;
    assert_eq!(flags(false, false, online), Some(MADE_ONLINE));
    assert_eq!(
        flags(true, false, online),
        Some(BACKUP_PENDING | MADE_ONLINE)
    );
    assert_eq!(flags(false, true, offline), Some(MADE_ONLINE));
    assert_eq!(flags(true, false, offline), Some(BACKUP_PENDING));
    assert_eq!(flags(false, false, offline), None);
}

/// Invariant: A private key inside a payment link is found wherever the check runs, as the link's address, its query value or a request parameter; a link of public text is not refused.
/// Regression: The check did not cut a token at `?` and `&`, so a key in front of or after a link's query passed as one long unknown token.
/// Owner: app
#[test]
fn a_private_key_in_a_payment_link_is_found() {
    for key in [WIF, XPRV] {
        for link in [
            format!("bitcoin:{key}?amount=1"),
            format!("bitcoin:{key}?req-x=1"),
            format!("bitcoin:1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2?label={key}&amount=1"),
        ] {
            assert!(
                matches!(checked(&link), TextCheck::Secret(_) | TextCheck::Inside(_)),
                "{link}"
            );
        }
    }
    for link in [
        "bitcoin:1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2",
        "bitcoin:1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2?amount=1&label=rent",
        "bitcoin:bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq?amount=0.01",
    ] {
        assert_eq!(checked(link), TextCheck::Fine, "{link}");
    }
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
        format!("{addr}?label=%C2%A0{WIF}"),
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

/// Invariant: A vault's refusal of the secret is kept as the reason it gave (full, holding the key, unwritable, short), so the sheet's owner words a full vault and a vault holding the key differently; none open is the no-vault answer.
/// Regression: Every refusal of the vault's Put was kept as one general answer, so the owner could say only that the vault refused.
/// Owner: app
#[test]
fn a_vault_refusal_of_the_secret_is_kept_with_its_reason() {
    use faraday_kernel::vaults::PutRefusal;
    let view = TestView::device();
    let cx = view.ctx();
    for why in [
        PutRefusal::NoRoom,
        PutRefusal::Holds,
        PutRefusal::Unwritable,
        PutRefusal::Short(300),
    ] {
        let mut state = State::new();
        let _ = seen(update(&mut state, Msg::Offer(secret()), &cx));
        let _ = seen(update(&mut state, Msg::Put(Err(why)), &cx));
        assert_eq!(state.answer(), Some(Answer::VaultRefused(why)));
        assert!(state.out().is_some(), "the secret stays on the sheet");
    }
    let mut state = State::new();
    let _ = seen(update(&mut state, Msg::Offer(secret()), &cx));
    let _ = seen(update(&mut state, Msg::Put(Err(PutRefusal::NoVault)), &cx));
    assert_eq!(state.answer(), Some(Answer::NoVaultOpen));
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
    use faraday_kernel::shared::AnyChange;
    use faraday_kernel::vaults::Change as VaultChange;
    use faraday_vault::records::field;
    let (store, id) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
    let view = TestView::device()
        .with_electrum_key(SEGWIT, EXTENSION)
        .with_vaults(Box::new(Shelf(store, id)));
    let cx = view.ctx();
    let key = faraday_kernel::KeyId::minted(0);
    let fp = cx.view.session.key(key).expect("the key").fingerprint;
    // The record the sheet's press puts into the open vault.
    let saved = |press: Press| {
        let mut state = State::new();
        let mut out = secret();
        out.keep = faraday_kernel::Keep::Key {
            key,
            fp,
            left: Vec::new(),
        };
        let _ = seen(update(&mut state, Msg::Offer(out), &cx));
        let mut fx = seen(update(&mut state, Msg::Press(press), &cx));
        assert_eq!(fx.changes.len(), 1, "one record put");
        match faraday_app_test::changed(fx.changes.remove(0)).0 {
            AnyChange::Vaults(VaultChange::Put(put)) => put.record,
            _ => panic!("a record put into the vault"),
        }
    };
    let with = saved(Press::VaultWithPassphrase);
    assert_eq!(with.text(field::KEY_ELECTRUM), Some(SEGWIT));
    assert_eq!(with.text(field::KEY_EXTENSION), Some(EXTENSION));
    let without = saved(Press::Vault);
    assert_eq!(without.text(field::KEY_ELECTRUM), None);
    assert_eq!(without.text(field::KEY_EXTENSION), None);
}

/// Invariant: what the sheet says the open vault holds of the key on it is what that vault's records keep: nothing of a key it lacks, the key alone where a record keeps no passphrase or extension, and the whole key once a record keeps it; a secret that is no key is never said to be held.
/// Regression: the sheet offered to save a key the vault already held, or, with its passphrase or extension still to be kept, offered nothing (main 04fe34ba7) (main 0cd32bb13).
/// Owner: app
#[test]
fn the_sheet_knows_what_the_vault_holds_of_its_key() {
    use crate::InVault;
    use faraday_kernel::shared::AnyChange;
    use faraday_kernel::vaults::Change as VaultChange;
    use faraday_vault::Record;
    let keys: [fn(TestView) -> TestView; 2] = [
        |v| v.with_electrum_key(SEGWIT, EXTENSION),
        |v| {
            v.with_key(faraday_testkit::test_seeds()[0])
                .with_passphrase_key(0, "a passphrase")
        },
    ];
    for with_key in keys {
        let mut records: Vec<Record> = Vec::new();
        for (save, held) in [
            (Some(Press::Vault), InVault::default()),
            (
                Some(Press::VaultWithPassphrase),
                InVault {
                    key: true,
                    whole: false,
                },
            ),
            (
                None,
                InVault {
                    key: true,
                    whole: true,
                },
            ),
        ] {
            let kept = records.iter().map(Record::duplicate).collect();
            let (store, id) = faraday_testkit::open_vault_of(kept).expect("a vault");
            let view = with_key(TestView::device()).with_vaults(Box::new(Shelf(store, id)));
            let cx = view.ctx();
            let key = cx.view.session.key_ids().pop().expect("a key");
            let fp = cx.view.session.key(key).expect("the key").fingerprint;
            let mut state = State::new();
            let mut out = secret();
            out.keep = faraday_kernel::Keep::Key {
                key,
                fp,
                left: Vec::new(),
            };
            let _ = seen(update(&mut state, Msg::Offer(out), &cx));
            assert!(state.read().held() == held, "{} records", records.len());
            if let Some(save) = save {
                let mut fx = seen(update(&mut state, Msg::Press(save), &cx));
                match faraday_app_test::changed(fx.changes.remove(0)).0 {
                    AnyChange::Vaults(VaultChange::Put(put)) => records.push(put.record),
                    _ => panic!("a record put into the vault"),
                }
            }
            let _ = seen(update(&mut state, Msg::Offer(secret()), &cx));
            assert!(state.read().held() == InVault::default());
        }
    }
}
