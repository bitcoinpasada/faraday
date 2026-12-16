//! Files' **Add to vault**, once its sheet said yes, reaching the vault owner: the file is read
//! and kept in the open vault as a note or a key, or nothing is kept and the owner says why.

use faraday_app_test::{TestView, seen};
use faraday_bip::bip39::Language;
use faraday_kernel::feature::VaultAsk;
use faraday_kernel::session::FileKind;
use faraday_kernel::{Ctx, Feature, FileId};
use faraday_port::bytes::Bytes;
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::tests::{opened_of, start};
use crate::{Msg, State, Vaults};

/// `a.kdbx` unlocked from file 1, its contents left for the list.
fn with_a_open(view: &TestView) -> State {
    let cx = view.ctx();
    let mut state = start(view);
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Opened(Box::new(opened_of("a.kdbx", 7, 1))),
        &cx,
    ));
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Contents(faraday_vault_contents::Msg::Press(
            faraday_vault_contents::Press::Back,
        )),
        &cx,
    ));
    state
}

/// The session's answer for the Inbox's first file (`FileId::minted(100)`), named `name`: whether
/// the owner said something.
fn read(state: &mut State, cx: &Ctx<'_>, name: &str, body: &[u8]) -> bool {
    let fx = seen(Vaults::update(
        state,
        Msg::FileRead(
            FileId::minted(100),
            Text::of(name),
            Ok(Bytes::new(body.to_vec())),
        ),
        cx,
    ));
    !fx.notes.is_empty()
}

/// How many records of `k` the open vault holds.
fn count(state: &State, k: u8) -> usize {
    let id = state.open.each()[0].id;
    state.open.store.records(id).of(k).count()
}

/// Invariant: Add to vault of an Inbox file asks the session for the file; a text file's words are kept in the open vault as one note whose first line is the file's name without its extension; a words file holding a seed, in any word list the device imports, is kept as one key labelled with that name; a words file that is no seed, and a file gone from the Inbox, keep nothing; each says so.
/// Regression: Add to vault reached no owner, so the confirmed press kept nothing and said nothing (main's `vault_add_file`); a seed file of a list other than English was not read, and nothing said why (main 26e99da90).
/// Owner: app
#[test]
fn add_to_vault_keeps_a_text_file_as_a_note_and_a_seed_as_a_key() {
    let text = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("hello.txt", FileKind::Text);
    let cx = text.ctx();
    let mut state = with_a_open(&text);
    let fx = seen(Vaults::update(
        &mut state,
        Msg::FileAsked(FileId::minted(100), Text::of("hello.txt"), VaultAsk::Add),
        &cx,
    ));
    assert_eq!(fx.changes.len(), 1, "the file is asked of the session");
    assert!(read(&mut state, &cx, "hello.txt", b"hi there\n"));
    assert_eq!(count(&state, kind::NOTE), 1);
    let id = state.open.each()[0].id;
    let records = state.open.store.records(id);
    let (_, note) = records.of(kind::NOTE).next().expect("the note");
    assert_eq!(note.len(field::NOTE), Some("hello\nhi there".len()));

    let words = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("cold.txt", FileKind::Words);
    let cx = words.ctx();
    let mut state = with_a_open(&words);
    let seed = faraday_testkit::test_words("bacon");
    assert!(read(&mut state, &cx, "cold.txt", seed.as_bytes()));
    assert_eq!(count(&state, kind::KEY), 1);
    let id = state.open.each()[0].id;
    let records = state.open.store.records(id);
    let (_, key) = records.of(kind::KEY).next().expect("the key");
    assert_eq!(key.public_text(field::KEY_LABEL), Some("cold"));

    for list in Language::ALL {
        // The published vector of sixteen zero bytes: the list's first word eleven times, its fourth.
        let seed = [[list.word(0); 11].join(" "), list.word(3).to_owned()].join(" ");
        let mut state = with_a_open(&words);
        assert!(read(&mut state, &cx, "cold.txt", seed.as_bytes()));
        assert_eq!(count(&state, kind::KEY), 1, "{}", list.name());
    }

    let mut state = with_a_open(&words);
    assert!(read(&mut state, &cx, "cold.txt", b"not a seed at all"));
    assert_eq!(count(&state, kind::KEY), 0);

    let none = TestView::device().with_selftest_passed();
    let cx = none.ctx();
    let mut state = with_a_open(&none);
    assert!(read(&mut state, &cx, "hello.txt", b"hi"));
    assert_eq!(count(&state, kind::NOTE), 0);
}

/// Invariant: Add to vault of a file that holds a secret (a part of a split seed, a secret wallet's file) keeps nothing and says so, even though Files does not offer it; the same text file added twice is kept once.
/// Regression: The owner returned without a word for any kind it does not keep, and kept a note of the same text again for each press (`main`'s `vault_add_file`).
/// Owner: app
#[test]
fn a_secret_file_is_refused_and_a_file_already_held_is_kept_once() {
    for kind_of in [FileKind::SeedPart, FileKind::SecretWallet] {
        let view = TestView::device()
            .with_selftest_passed()
            .with_inbox_file("part.txt", kind_of);
        let cx = view.ctx();
        let mut state = with_a_open(&view);
        assert!(read(&mut state, &cx, "part.txt", b"ms1secretpart"));
        assert_eq!(count(&state, kind::NOTE), 0);
        assert_eq!(count(&state, kind::KEY), 0);
    }
    let view = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("hello.txt", FileKind::Text);
    let cx = view.ctx();
    let mut state = with_a_open(&view);
    assert!(read(&mut state, &cx, "hello.txt", b"hi there\n"));
    assert!(read(&mut state, &cx, "hello.txt", b"hi there\n"));
    assert_eq!(count(&state, kind::NOTE), 1, "the same file is kept once");
    assert!(read(&mut state, &cx, "hello.txt", b"hi there again\n"));
    assert_eq!(count(&state, kind::NOTE), 2, "another text is another note");
}

/// Invariant: every file Files calls seed words gives Add to vault its seed: a signed message's from its body, and a seed written several words to a line whole, its first lines never taken for an address and a signature.
/// Regression: a signed message whose body is a seed was refused as not a valid seed, its address and signature read as words (main 2e42e13f1, d54044d4e).
/// Owner: app
#[test]
fn add_to_vault_reads_the_seed_files_called_seed_words() {
    let seed = faraday_testkit::test_words("bacon");
    let words: Vec<&str> = seed.split_whitespace().collect();
    let signed = format!(
        "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq\nH{}=\n{seed}\n",
        "A".repeat(86)
    );
    let in_lines = words.chunks(4).map(|l| l.join(" ")).collect::<Vec<_>>();
    for body in [signed, in_lines.join("\n")] {
        let view = TestView::device()
            .with_selftest_passed()
            .with_inbox_file("cold.txt", FileKind::Words);
        let cx = view.ctx();
        assert_eq!(
            faraday_scan_part::classify(cx.compute, "cold.txt", body.as_bytes()),
            FileKind::Words
        );
        let mut state = with_a_open(&view);
        assert!(read(&mut state, &cx, "cold.txt", body.as_bytes()));
        let id = state.open.each()[0].id;
        let records = state.open.store.records(id);
        let (_, key) = records.of(kind::KEY).next().expect("the key");
        let whole =
            faraday_keys::words::parse(cx.compute, Language::English, &seed).expect("a seed");
        assert!(
            key.same_fields(
                &Record::new(kind::KEY)
                    .with(field::KEY, &faraday_vault::records::words_payload(&whole))
                    .with(field::KEY_LABEL, b"cold")
            )
        );
    }
}
