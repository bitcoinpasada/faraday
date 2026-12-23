//! Send text: what a lock leaves of the text typed and of its code. Receive: a secret that waits
//! for its hold.

use faraday_app_test::{Seen, TestView, answer, asked, seen};
use faraday_kernel::{AtLock, Carried, Feature, Notice, ScanFor, route};
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_port::host::{HostAnswer, HostAsk};
use faraday_port::{Answer, Ask};
use faraday_qr::envelope::MAX_FILE;
use faraday_scan_part::Receive;
use faraday_secrets::MAX_TEXT;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::state::HOLD;
use crate::{Msg, Out, Press, State, Transfer};
use faraday_organisms::content::Block;
use faraday_present::Present;
use faraday_strings::EN;

/// Invariant: A lock leaves Send text with no text, shown as codes or not, and Transfer then holds nothing typed.
/// Regression: What was typed is kept where the lock does not reach, so it is still there after a lock.
/// Owner: app
#[test]
fn a_lock_leaves_no_text() {
    let view = TestView::demo();
    let cx = view.ctx();
    let mut state = <Transfer as Feature>::start(&mut Carried::empty(), &cx).0;
    let text = SecretText::of("lunch at noon, send it to the bakery");
    let _ = route::<Transfer>(
        &mut state,
        Msg::Field(faraday_text_field::Msg::Fill(text)),
        &cx,
    );
    let _ = route::<Transfer>(&mut state, Msg::Press(Press::Show), &cx);
    assert!(state.holds().typed);
    state.at_lock();
    assert!(state.text().is_empty());
    assert!(!state.holds().typed);
}

/// The line drawn under Send text's field for `text`, or none.
fn line_under(text: &str) -> Option<String> {
    let view = TestView::demo();
    let cx = view.ctx();
    let mut state = <Transfer as Feature>::start(&mut Carried::empty(), &cx).0;
    let _ = route::<Transfer>(
        &mut state,
        Msg::Field(faraday_text_field::Msg::Fill(SecretText::of(text))),
        &cx,
    );
    view.showing(|v, show| {
        <Transfer as Present>::present(&state, v, show)
            .0
            .into_iter()
            .find_map(|b| match b {
                Block::Field(f) => Some(f.error.map(|e| e.as_str().to_string())),
                _ => None,
            })
            .flatten()
    })
}

/// Invariant: Send text refuses 40 hex digits, the length of a seed's entropy, with the line for hex of a seed's length, and does not name it a CompactSeedQR.
/// Regression: Bare hex of a seed's length was refused as a CompactSeedQR, so the person looked for a code that was never there (main 078d38150).
/// Owner: app
#[test]
fn hex_of_a_seeds_length_is_refused_as_hex_not_as_a_compact_seedqr() {
    let line = line_under(&"ab".repeat(20)).expect("a refusal line is drawn");
    assert_eq!(line, EN.transfer_text_seed_hex);
    assert!(!line.contains(EN.read_compact_seedqr), "{line}");
}

const WIF: &str = "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn";

/// Invariant: A received file that holds a secret asks for its hold and saves nothing; it is gone, with no save left to press for, once the question is refused or Transfer is left.
/// Regression: A received seed stays in the app's state after Transfer is left, and a later hold saves it.
/// Owner: app
#[test]
fn a_received_secret_is_dropped_at_a_refusal_and_when_the_page_is_left() {
    let view = TestView::demo();
    let cx = view.ctx();
    for leave in [false, true] {
        let mut state = <Transfer as Feature>::start(&mut Carried::empty(), &cx).0;
        let mut scan = faraday_scan_part::State::new();
        let faraday_scan_part::Fed::Whole(whole) =
            scan.feed(cx.compute, ScanFor::Transfer, WIF.as_bytes())
        else {
            panic!("a key is one whole code");
        };
        let _ = route::<Transfer>(&mut state, Msg::Received(whole), &cx);
        assert!(state.holding());
        assert!(state.saved().is_empty());
        if leave {
            let _ = <Transfer as Feature>::notice(&mut state, &Notice::Left, &cx);
        } else {
            let _ = route::<Transfer>(&mut state, Msg::Declined, &cx);
        }
        assert!(!state.holding());
        let _ = route::<Transfer>(&mut state, Msg::Held, &cx);
        assert!(!state.holds().typed);
    }
}

fn started(view: &TestView) -> State {
    <Transfer as Feature>::start(&mut Carried::empty(), &view.ctx()).0
}

fn run(state: &mut State, msg: Msg, view: &TestView) -> Seen<Msg, Out> {
    seen(route::<Transfer>(state, msg, &view.ctx()))
}

/// The whole file one code reads as, on a scan of its own.
fn whole(code: &[u8], view: &TestView) -> Msg {
    let mut scan = faraday_scan_part::State::new();
    match scan.feed(view.ctx().compute, ScanFor::Transfer, code) {
        faraday_scan_part::Fed::Whole(whole) => Msg::Received(whole),
        _ => panic!("one whole code"),
    }
}

/// What Receive says, if anything.
fn said(r: &Seen<Msg, Out>) -> Option<&Receive> {
    r.outs.iter().find_map(|o| match o {
        Out::Said(line) => Some(line),
        _ => None,
    })
}

/// Invariant: What Receive says when a code comes round again is of that code's file: a save that ends after another file was taken is said, and is not taken for the other's.
/// Regression: The computer finished saving one file while the next, a key, waited for its hold; the key declined and its code still before the camera, Receive answered it with Saved.
/// Owner: app
#[test]
fn a_save_that_ends_late_is_not_said_of_the_file_taken_after_it() {
    let view = TestView::demo();
    let mut state = started(&view);
    let mut first = run(&mut state, whole(b"lunch at noon", &view), &view);
    let save = first.asks.pop().expect("the first file saved");
    let r = run(&mut state, whole(WIF.as_bytes(), &view), &view);
    assert!(r.asks.is_empty() && state.holding());
    let path = Ok(Text::of("/downloads/received-1.txt"));
    let done = answer(save, Answer::Host(HostAnswer::Saved(path)));
    let r = run(&mut state, done, &view);
    assert!(matches!(said(&r), Some(Receive::Saved(_))));
    let _ = run(&mut state, Msg::Declined, &view);
    let r = run(&mut state, whole(WIF.as_bytes(), &view), &view);
    assert!(said(&r).is_none() && r.asks.is_empty());
}

/// Invariant: Clear leaves the field empty, though the clipboard answers a Paste pressed before it.
/// Regression: The text cleared came back by itself when a slow clipboard answered.
/// Owner: app
#[test]
fn a_paste_answered_after_clear_changes_nothing() {
    let view = TestView::demo();
    let mut state = started(&view);
    let fill = faraday_text_field::Msg::Fill(SecretText::of("typed"));
    let _ = run(&mut state, Msg::Field(fill), &view);
    let mut r = run(&mut state, Msg::Press(Press::Paste), &view);
    let paste = r.asks.pop().expect("the clipboard asked");
    let _ = run(&mut state, Msg::Press(Press::Clear), &view);
    let text = Ok(SecretText::of("pasted"));
    let _ = run(&mut state, answer(paste, Answer::Clipboard(text)), &view);
    assert!(state.text().is_empty());
}

/// The words of BIP-39's first test vector: a seed.
const SEED: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                    abandon abandon about";

/// The computer's answer to the one file asked for.
fn read_as(r: &mut Seen<Msg, Out>, bytes: &[u8]) -> Msg {
    let ask = r.asks.pop().expect("a file asked for");
    answer(
        ask,
        Answer::Host(HostAnswer::Read(Ok(Bytes::new(bytes.to_vec())))),
    )
}

fn drop_file(state: &mut State, name: &str, size: usize, view: &TestView) -> Seen<Msg, Out> {
    let path = Text::of(&format!("/downloads/{name}"));
    run(state, Msg::Dropped(path, size as u64), view)
}

/// The name of the file shown as codes, and whether the sheet is told it holds a secret.
fn shown(r: &Seen<Msg, Out>) -> Option<(&str, bool)> {
    r.outs.iter().find_map(|o| match o {
        Out::Show { name, secret, .. } => Some((name.as_str(), *secret)),
        _ => None,
    })
}

/// Invariant: A file sent is shown under its own name, not its path, and one whose kind is a secret's is marked as such under any name.
/// Regression: A file of seed words was shown as codes with nothing to say it is a secret.
/// Owner: app
#[test]
fn a_file_that_holds_a_secret_is_shown_marked() {
    let view = TestView::demo();
    for (bytes, secret) in [("lunch at noon", false), (SEED, true)] {
        let mut state = started(&view);
        let mut r = drop_file(&mut state, "note.txt", bytes.len(), &view);
        let msg = read_as(&mut r, bytes.as_bytes());
        let r = run(&mut state, msg, &view);
        assert_eq!(shown(&r), Some(("note.txt", secret)));
    }
}

/// Invariant: Only the file asked for last is shown: the answer of one picked before another, of one given up for a refused one, or that comes after Transfer was left is dropped.
/// Regression: The codes of a file came up over the one picked after it, or over another page.
/// Owner: app
#[test]
fn only_the_file_asked_for_last_is_shown() {
    let view = TestView::demo();
    let mut state = started(&view);
    let mut first = drop_file(&mut state, "first.txt", 5, &view);
    let mut second = drop_file(&mut state, "second.txt", 5, &view);
    let late = read_as(&mut first, b"first");
    assert_eq!(shown(&run(&mut state, late, &view)), None);
    let msg = read_as(&mut second, b"other");
    let r = run(&mut state, msg, &view);
    assert_eq!(shown(&r), Some(("second.txt", false)));

    for leave in [false, true] {
        let mut r = drop_file(&mut state, "first.txt", 5, &view);
        if leave {
            let _ = <Transfer as Feature>::notice(&mut state, &Notice::Left, &view.ctx());
        } else {
            let _ = drop_file(&mut state, "empty.txt", 0, &view);
        }
        let late = read_as(&mut r, b"first");
        assert_eq!(shown(&run(&mut state, late, &view)), None);
    }
}

/// Invariant: A file over what the codes carry, or an empty one, is refused without being read; the largest that fits is read, and one that grew past it by the time it was read is refused.
/// Regression: A file of gigabytes was read into memory to be refused, or one that grew was cut short.
/// Owner: app
#[test]
fn a_file_the_codes_cannot_carry_is_refused() {
    let view = TestView::demo();
    let mut state = started(&view);
    for size in [0, MAX_FILE + 1] {
        let r = drop_file(&mut state, "big.bin", size, &view);
        assert!(r.asks.is_empty() && state.refused().is_some(), "{size}");
    }
    let mut r = drop_file(&mut state, "big.bin", MAX_FILE, &view);
    assert!(state.refused().is_none());
    let msg = read_as(&mut r, &vec![b'a'; MAX_FILE + 1]);
    let r = run(&mut state, msg, &view);
    assert_eq!(shown(&r), None);
    assert!(state.refused().is_some() && state.reading().is_none());
}

/// The name and the bytes of the file the computer is asked to save, if one is.
fn save_of(r: &mut Seen<Msg, Out>) -> Option<(String, Vec<u8>)> {
    let (ask, _) = asked(r.asks.pop()?);
    match ask {
        Ask::Host(HostAsk::Save { name, bytes }) => {
            Some((name.as_str().to_string(), bytes.expose().to_vec()))
        }
        _ => panic!("a save"),
    }
}

/// Invariant: Receive saves a code held before the camera once and says the same of it again, numbers each file that brings no name, and saves it anew once Receive is pressed again.
/// Regression: Downloads filled with copies of one file while its code stayed before the camera, or a second file took the first one's name.
/// Owner: app
#[test]
fn a_code_held_up_is_saved_once() {
    let view = TestView::demo();
    let mut state = started(&view);
    let mut r = run(&mut state, whole(b"lunch at noon", &view), &view);
    let first = said(&r).cloned();
    assert!(matches!(first, Some(Receive::Saving(_))));
    let (name, bytes) = save_of(&mut r).expect("saved");
    assert_eq!(
        (name.as_str(), bytes.as_slice()),
        ("received-1.txt", &b"lunch at noon"[..])
    );
    let r = run(&mut state, whole(b"lunch at noon", &view), &view);
    assert!(r.asks.is_empty() && said(&r) == first.as_ref());
    let mut r = run(&mut state, whole(b"supper at eight", &view), &view);
    let (_, reply) = asked(r.asks.pop().expect("saved"));
    let path = Text::of("/downloads/received-2.txt");
    let done = reply(Answer::Host(HostAnswer::Saved(Ok(path.clone())))).0;
    let _ = run(&mut state, done, &view);
    // Once it is saved, its code is answered with where.
    let r = run(&mut state, whole(b"supper at eight", &view), &view);
    assert!(r.asks.is_empty() && said(&r) == Some(&Receive::Saved(path)));
    let mut r = run(&mut state, whole(b"breakfast", &view), &view);
    assert_eq!(save_of(&mut r).unwrap().0, "received-3.txt");
    let _ = run(&mut state, Msg::Press(Press::Receive), &view);
    let mut r = run(&mut state, whole(b"breakfast", &view), &view);
    assert_eq!(save_of(&mut r).unwrap().0, "received-4.txt");
}

/// Invariant: A received secret is saved only by its hold, once and as it came, and said to be one; while it waits, no other file is taken, so the hold saves the file the question named.
/// Regression: A code read under the question took the held file's place, and the hold saved a file the person was not asked about.
/// Owner: app
#[test]
fn the_hold_saves_the_secret_it_asked_about() {
    let view = TestView::demo();
    let mut state = started(&view);
    let r = run(&mut state, whole(SEED.as_bytes(), &view), &view);
    let asked_of = r.outs.iter().find_map(|o| match o {
        Out::Hold(plain) => Some(plain.name.clone()),
        _ => None,
    });
    let asked_of = asked_of.expect("the hold asked");
    for code in [&b"lunch at noon"[..], WIF.as_bytes()] {
        let r = run(&mut state, whole(code, &view), &view);
        assert!(r.asks.is_empty() && r.outs.is_empty());
    }
    let mut r = run(&mut state, Msg::Held, &view);
    let ask = r.asks.pop().expect("the save");
    let (ask, reply) = asked(ask);
    match ask {
        Ask::Host(HostAsk::Save { name, bytes }) => {
            assert_eq!(name.as_str(), asked_of.as_str());
            assert_eq!(bytes.expose(), SEED.as_bytes());
        }
        _ => panic!("a save"),
    }
    assert!(!state.holds().typed);
    let done = reply(Answer::Host(HostAnswer::Saved(Ok(Text::of(
        "/downloads/x",
    )))))
    .0;
    let r = run(&mut state, done, &view);
    assert!(matches!(said(&r), Some(Receive::SavedSecret(_))));
    assert!(run(&mut state, Msg::Held, &view).asks.is_empty());
}

/// Fills Send text's field, as a paste does, and tries Show as QR: the text shown, if it is.
fn shows(state: &mut State, text: &str, view: &TestView) -> Option<String> {
    let fill = faraday_text_field::Msg::Fill(SecretText::of(text));
    let _ = run(state, Msg::Field(fill), view);
    show(state, view)
}

fn show(state: &mut State, view: &TestView) -> Option<String> {
    let r = run(state, Msg::Press(Press::Show), view);
    r.outs.iter().find_map(|o| match o {
        Out::ShowText(t) => Some(t.as_str().to_string()),
        _ => None,
    })
}

/// Invariant: Send text shows what was typed with its ends trimmed; spaces alone, a secret, and a text over what a code shows are not shown, and the text is judged again at each key.
/// Regression: A key typed letter by letter, or pasted over a text that was fine, was shown as a code on a computer that is online.
/// Owner: app
#[test]
fn send_text_shows_no_secret_and_no_text_too_long() {
    let view = TestView::demo();
    let mut state = started(&view);
    let most = "ab ".repeat(MAX_TEXT / 3);
    assert_eq!(
        shows(&mut state, " lunch at noon\n", &view).as_deref(),
        Some("lunch at noon")
    );
    assert!(shows(&mut state, &most, &view).is_some());
    for text in ["  \n ", WIF, SEED, &format!("{most}{most}")] {
        assert_eq!(shows(&mut state, text, &view), None);
    }
    let _ = run(&mut state, Msg::Press(Press::Clear), &view);
    let mut last = None;
    for ch in WIF.chars() {
        let typed = Typed {
            key: Key::Char(ch),
            by: KeyBy::Hardware,
        };
        let _ = run(&mut state, Msg::Typed(typed), &view);
        last = show(&mut state, &view);
    }
    assert_eq!(last, None);
}

/// Invariant: A paste longer than the field holds leaves a text that is too long to show, never a shorter one that is; one cut in the middle of a character loses that character alone.
/// Regression: A long paste was cut to what fits and shown as if it were the whole of it.
/// Owner: app
#[test]
fn a_paste_too_long_is_refused_not_cut_to_fit() {
    let view = TestView::demo();
    let mut state = started(&view);
    let mut r = run(&mut state, Msg::Press(Press::Paste), &view);
    let long = format!("a{}", "é".repeat(HOLD));
    let pasted = Answer::Clipboard(Ok(SecretText::of(&long)));
    let msg = answer(r.asks.pop().unwrap(), pasted);
    let _ = run(&mut state, msg, &view);
    let held = state.text().secret().as_str().len();
    assert!(held > MAX_TEXT && held <= HOLD, "{held}");
    assert_eq!(show(&mut state, &view), None);
}

/// Invariant: Of two pastes the last one's text goes in, whichever the clipboard answers first; an empty clipboard, or an answer after Transfer was left, changes nothing.
/// Regression: The first paste's answer came last and replaced the text of the second, or an empty clipboard emptied the field.
/// Owner: app
#[test]
fn only_the_last_paste_goes_in() {
    let view = TestView::demo();
    let mut state = started(&view);
    let paste = |state: &mut State| {
        run(state, Msg::Press(Press::Paste), &view)
            .asks
            .pop()
            .unwrap()
    };
    let text = |t: &str| Answer::Clipboard(Ok(SecretText::of(t)));
    let first = paste(&mut state);
    // The keyboard's paste is the button's.
    let key = Typed {
        key: Key::Paste,
        by: KeyBy::Hardware,
    };
    let second = run(&mut state, Msg::Typed(key), &view).asks.pop().unwrap();
    let _ = run(&mut state, answer(second, text("second")), &view);
    let _ = run(&mut state, answer(first, text("first")), &view);
    assert_eq!(state.text().secret().as_str(), "second");
    let empty = paste(&mut state);
    let _ = run(&mut state, answer(empty, text("")), &view);
    let late = paste(&mut state);
    let _ = <Transfer as Feature>::notice(&mut state, &Notice::Left, &view.ctx());
    let _ = run(&mut state, answer(late, text("late")), &view);
    assert_eq!(state.text().secret().as_str(), "second");
}

/// `text` in UTF-16 with its mark, the low byte first.
fn utf16(text: &str) -> Vec<u8> {
    let units = text.encode_utf16().flat_map(u16::to_le_bytes);
    [0xFF, 0xFE].into_iter().chain(units).collect()
}

/// Files whose bytes are a seed's in another form than plain text: behind a few odd bytes, of even
/// length and odd, behind a mark it does not follow, among other words, and in UTF-16.
fn seeds_in_other_forms() -> [Vec<u8>; 5] {
    let odd = [0x00, 0xFF, 0x01, 0x20];
    let seed = SEED.as_bytes();
    [
        [&odd[..], seed].concat(),
        [&odd[..], seed, b"\n"].concat(),
        [&[0xFF, 0xFE][..], seed].concat(),
        [&odd[..], b"my old seed: ", seed].concat(),
        utf16(SEED),
    ]
}

/// Invariant: A received file that is a seed's text behind odd bytes or in UTF-16 waits for the hold, and one sent is marked as a secret; a UTF-16 note with a rule drawn in it is saved and shown as any file is.
/// Regression: Transfer asked only of the bytes as they are, so a seed behind the bytes 00 FF 01 20 went to Downloads with no hold.
/// Owner: app
#[test]
fn a_seed_in_another_text_form_waits_for_the_hold() {
    let view = TestView::demo();
    let note = utf16("Watch only.\r\n════════════════════════════════════════\r\nBought in 2024.");
    let files = seeds_in_other_forms().map(|f| (f, true)).into_iter();
    for (bytes, secret) in files.chain([(note, false)]) {
        let mut state = started(&view);
        let r = run(&mut state, whole(&bytes, &view), &view);
        assert_eq!(
            (state.holding(), r.asks.is_empty()),
            (secret, secret),
            "{bytes:x?}"
        );
        let mut state = started(&view);
        let mut r = drop_file(&mut state, "note.txt", bytes.len(), &view);
        let msg = read_as(&mut r, &bytes);
        let r = run(&mut state, msg, &view);
        assert_eq!(shown(&r), Some(("note.txt", secret)), "{bytes:x?}");
    }
}

/// Invariant: A received file whose code says nothing of a secret waits for the hold all the same when what is in it is one: a Bitcoin Core wallet file.
/// Regression: Only the code's own kind was asked, so a wallet file with its private keys was saved unasked.
/// Owner: app
#[test]
fn a_file_that_turns_out_a_secret_waits_for_the_hold() {
    let view = TestView::demo();
    let mut state = started(&view);
    let r = run(
        &mut state,
        whole(b"SQLite format 3\0 and its pages", &view),
        &view,
    );
    assert!(r.asks.is_empty() && state.holding());
}
