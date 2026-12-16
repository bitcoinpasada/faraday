//! The Found panel's Load of a seed several Inbox files make only together: a words file with its
//! passphrase file, or the parts of a split seed, each file read in turn and then one key asked of
//! the session.

use faraday_app_test::{TestView, changed, seen};
use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{self, FileKind, Found, FoundSeed};
use faraday_kernel::shared::{AnyChange, Done};
use faraday_kernel::{AtLock, Carried, Ctx, Feature, FileId, route};
use faraday_port::bytes::Bytes;

use super::{Fx, Giving, WORDS, inbox, refused, said};
use crate::{Files, FilesPress, Msg, Offer, Out, Press, State};

/// What the session lists: one seed of `files`, named `label`.
fn found(label: &str, files: Vec<FileId>, loaded: bool) -> Found {
    Found {
        wallets: Vec::new(),
        seeds: vec![FoundSeed {
            fingerprint: Fingerprint([10, 11, 12, 13]),
            label: faraday_text::Text::of(label),
            files,
            loaded,
        }],
        xpubs: Vec::new(),
        waiting: Vec::new(),
        to_sign: Vec::new(),
    }
}

fn sent(state: &mut State, cx: &Ctx<'_>, msg: Msg) -> Fx {
    seen(route::<Files>(state, msg, cx))
}

fn found_press(offer: Offer) -> Msg {
    Msg::Press(Press::Files(FilesPress::Found(offer)))
}

/// The one read the effects ask for, answered with `text`: the file read and what came of it.
fn read_as(mut fx: Fx, text: &str) -> (FileId, Msg) {
    assert_eq!(fx.changes.len(), 1, "one file is read at a time");
    let (any, reply) = changed(fx.changes.remove(0));
    let AnyChange::Session(session::Change::ReadFile(read)) = any else {
        panic!("a file is read");
    };
    let bytes = Bytes::new(text.as_bytes().to_vec());
    (
        read.0,
        reply(Done::Session(session::Done::ReadFile(Ok(bytes)))).0,
    )
}

/// Invariant: The Found panel's row of a words file with the passphrase file kept beside it draws Load; its press goes up as the offer, and the load the device routes back reads the words file, then the passphrase file, and asks the session for one key of the words (notes and places dropped) with the passphrase (its one line end dropped), then says the seed's name as loaded.
/// Regression: The panel listed a words file with its passphrase file and offered nothing, so the seed they make together could not be loaded from Files, and the words file alone would have loaded the key without its passphrase.
/// Owner: app
#[test]
fn a_words_file_and_its_passphrase_file_load_as_one_key() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("words.txt", FileKind::Words)
        .with_inbox_file("passphrase-0a0b0c0d.txt", FileKind::Text);
    let ids = inbox(&view);
    let (words, pass) = (ids[0], ids[1]);
    let giving = Giving {
        inner: view.ctx().view.session,
        found: found("words", vec![words, pass], false),
    };
    let mut cx = view.ctx();
    cx.view.session = &giving;
    let mut state = Files::start(&mut Carried::empty(), &cx).0;
    let rows = crate::panel::rows(&cx.view);
    assert_eq!(rows[0].offer, Some(Offer::LoadTogether(words)));
    let fx = sent(&mut state, &cx, found_press(Offer::LoadTogether(words)));
    assert!(!refused(&fx));
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Open(Offer::LoadTogether(f))] if *f == words
    ));

    let fx = sent(&mut state, &cx, Msg::LoadTogether(words));
    let file = format!("# kept on paper\n{}\n", numbered(WORDS));
    let (read, msg) = read_as(fx, &file);
    assert_eq!(read, words, "the words first");
    let (read, msg) = read_as(sent(&mut state, &cx, msg), "correct horse\r\n");
    assert_eq!(read, pass, "then the passphrase");
    let mut fx = sent(&mut state, &cx, msg);
    assert_eq!(fx.changes.len(), 1);
    let (any, reply) = changed(fx.changes.remove(0));
    let AnyChange::Session(session::Change::AddKey(add)) = any else {
        panic!("one key is asked for");
    };
    let session::KeyInput::Words(asked) = &add.key else {
        panic!("the words are the key");
    };
    assert_eq!(asked.as_str(), WORDS);
    assert_eq!(
        add.passphrase.as_ref().map(|p| p.as_str()),
        Some("correct horse")
    );
    let msg = reply(Done::Session(session::Done::AddKey(Ok(
        faraday_kernel::KeyId::minted(1),
    ))))
    .0;
    let fx = sent(&mut state, &cx, msg);
    assert_eq!(said(&view, &fx), ["Loaded words"]);
    assert!(!state.together.holds().typed, "nothing read is kept");
}

/// `words`, each with its place before it, five to a line.
fn numbered(words: &str) -> String {
    let mut out = String::new();
    for (i, w) in words.split(' ').enumerate() {
        out.push_str(&format!("{}. {w}", i + 1));
        out.push(if i % 5 == 4 { '\n' } else { ' ' });
    }
    out
}

/// Invariant: A split seed's Load reads each part's file in the panel's order and asks the session for one key of the shares with no passphrase: a SLIP-39 share's words in lower case, a codex32 string as written; the session's refusal is said, and nothing read is kept.
/// Regression: The panel listed SLIP-39 shares and codex32 strings that make a seed together and offered nothing, as the offer was of one file and the first alone does not make the seed.
/// Owner: app
#[test]
fn a_split_seeds_parts_load_as_one_key_of_their_shares() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("share-1.txt", FileKind::SeedPart)
        .with_inbox_file("share-2.txt", FileKind::SeedPart);
    let ids = inbox(&view);
    let (one, two) = (ids[0], ids[1]);
    let giving = Giving {
        inner: view.ctx().view.session,
        found: found("SLIP-39 seed", vec![one, two], false),
    };
    let mut cx = view.ctx();
    cx.view.session = &giving;
    let mut state = Files::start(&mut Carried::empty(), &cx).0;
    let load = |state: &mut State, parts: [&str; 2]| {
        let fx = sent(state, &cx, Msg::LoadTogether(two));
        let (read, msg) = read_as(fx, parts[0]);
        assert_eq!(read, one, "the panel's order");
        let (read, msg) = read_as(sent(state, &cx, msg), parts[1]);
        assert_eq!(read, two);
        let mut fx = sent(state, &cx, msg);
        let (any, reply) = changed(fx.changes.remove(0));
        let AnyChange::Session(session::Change::AddKey(add)) = any else {
            panic!("one key is asked for");
        };
        let session::KeyInput::Shares(shares) = &add.key else {
            panic!("the shares are the key");
        };
        assert!(add.passphrase.is_none());
        let shares: Vec<String> = shares.iter().map(|s| s.as_str().to_string()).collect();
        (shares, reply)
    };
    let (shares, reply) = load(
        &mut state,
        ["Duckling Enlarge Academic\n", "duckling enlarge acid\n"],
    );
    assert_eq!(
        shares,
        ["duckling enlarge academic", "duckling enlarge acid"]
    );
    let refusal = faraday_keys::Refusal::NotAllowed(faraday_text::Text::of("practice"));
    let fx = sent(
        &mut state,
        &cx,
        reply(Done::Session(session::Done::AddKey(Err(refusal)))).0,
    );
    assert_eq!(said(&view, &fx), ["The seed was not loaded"]);
    assert!(!state.together.holds().typed, "nothing read is kept");

    let (shares, _) = load(
        &mut state,
        [
            "  MS12NAMEA320ZYXWVUTSRQPNMLKJHGFEDCAXRPP870HKKQRM\n",
            "MS12NAMECACDEFGHJKLMNPQRSTUVWXYZ023FTR2GDZMPY6PN\n",
        ],
    );
    assert_eq!(
        shares,
        [
            "MS12NAMEA320ZYXWVUTSRQPNMLKJHGFEDCAXRPP870HKKQRM",
            "MS12NAMECACDEFGHJKLMNPQRSTUVWXYZ023FTR2GDZMPY6PN"
        ]
    );
}

/// Invariant: A seed's Load is refused while no key can load (a stick in, the self-test not passed), and for a seed loaded already or no longer listed, which draws no Load; an answer of a load given up for another, or ended by a lock, is dropped and nothing of it is kept.
/// Regression: The load could read a seed's files while the session would refuse its key, and a read answered after a lock could carry a seed's words into the next load.
/// Owner: app
#[test]
fn a_seeds_load_waits_for_keys_and_a_stale_read_is_dropped() {
    let stuck = TestView::device()
        .with_inbox_file("words.txt", FileKind::Words)
        .with_inbox_file("passphrase-0a0b0c0d.txt", FileKind::Text);
    let ids = inbox(&stuck);
    let (words, pass) = (ids[0], ids[1]);
    let giving = Giving {
        inner: stuck.ctx().view.session,
        found: found("words", vec![words, pass], false),
    };
    let mut cx = stuck.ctx();
    cx.view.session = &giving;
    let mut state = Files::start(&mut Carried::empty(), &cx).0;
    // The self-test has not passed: the press and the routed load are refused.
    let press = found_press(Offer::LoadTogether(words));
    assert!(refused(&sent(&mut state, &cx, press)));
    assert!(refused(&sent(&mut state, &cx, Msg::LoadTogether(words))));

    let view = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("words.txt", FileKind::Words)
        .with_inbox_file("passphrase-0a0b0c0d.txt", FileKind::Text);
    let ids = inbox(&view);
    let (words, pass) = (ids[0], ids[1]);
    let loaded = Giving {
        inner: view.ctx().view.session,
        found: found("words", vec![words, pass], true),
    };
    let mut cx = view.ctx();
    cx.view.session = &loaded;
    assert!(crate::panel::rows(&cx.view)[0].offer.is_none());
    assert!(refused(&sent(&mut state, &cx, Msg::LoadTogether(words))));

    let giving = Giving {
        inner: view.ctx().view.session,
        found: found("words", vec![words, pass], false),
    };
    cx.view.session = &giving;
    // A second load gives up the first: the first read's answer is dropped.
    let first = sent(&mut state, &cx, Msg::LoadTogether(words));
    let second = sent(&mut state, &cx, Msg::LoadTogether(words));
    let (_, stale) = read_as(first, WORDS);
    assert!(sent(&mut state, &cx, stale).changes.is_empty());
    let (_, msg) = read_as(second, WORDS);
    let fx = sent(&mut state, &cx, msg);
    assert_eq!(fx.changes.len(), 1, "the passphrase file is read");
    // A lock wipes the words read and ends the load: the passphrase's answer asks for nothing.
    AtLock::at_lock(&mut state);
    assert!(!state.together.holds().typed);
    let (_, msg) = read_as(fx, "correct horse");
    assert!(sent(&mut state, &cx, msg).changes.is_empty());
    assert!(!state.together.holds().typed);
}
