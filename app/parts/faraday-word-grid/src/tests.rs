//! The word grid's rules: a typed word is taken only where it is on the list, the on-screen
//! keyboard offers only keys that continue a word, Tab completes a single match, a caret key
//! reopens the word beside it, and a lock leaves no word.

use faraday_app_test::{TestView, seen};
use faraday_bip::bip39::{Language, last_word_candidates};
use faraday_kernel::AtLock;
use faraday_port::event::Key;
use faraday_text::secret::SecretText;

use crate::{ENTRY_WORDS, Fault, LANGUAGES, Msg, Press, State, WordEntry, update};

fn keys(state: &mut State, text: &str) {
    let view = TestView::device();
    for c in text.chars() {
        let _ = seen(update(state, Msg::Key(Key::Char(c), false), &view.ctx()));
    }
}

fn letter(state: &mut State, c: char) {
    let view = TestView::device();
    let _ = seen(update(state, Msg::Letter(c), &view.ctx()));
}

fn press(state: &mut State, press: Press) {
    let view = TestView::device();
    let _ = seen(update(state, Msg::Press(press), &view.ctx()));
}

fn english() -> State {
    State::new(false)
}

/// Invariant: A word typed on a Latin list is taken as a word of the list only where it is on the list; the first that is not is named by its place.
/// Regression: A misspelt word reaches the mnemonic parser as if it were a word, so the refusal names the checksum and not the word to correct.
/// Owner: app
#[test]
fn a_word_not_on_the_list_is_named_by_its_place() {
    let mut s = english();
    keys(&mut s, "abandon ");
    keys(&mut s, "zzzz ");
    assert_eq!(
        s.take_indices().err(),
        Some(Fault::NotInList { at: 2, language: 0 })
    );
}

/// Invariant: Words typed on the list in full give their places on the list, in the order typed.
/// Regression: The words come back in another order or with another word's place, so a key is made from other words than the person typed.
/// Owner: app
#[test]
fn typed_words_give_their_places_in_order() {
    let mut s = english();
    keys(&mut s, "zoo abandon ");
    let got = s.take_indices();
    let want = [
        Language::English.find_in("zoo"),
        Language::English.find_in("abandon"),
    ];
    assert_eq!(
        got.as_ref().map(|i| i.as_slice().to_vec()),
        Ok(vec![
            want[0].unwrap_or(u16::MAX),
            want[1].unwrap_or(u16::MAX)
        ])
    );
}

/// Invariant: Tab completes the word typed where the letters can become one word of the list and no other.
/// Regression: Tab leaves a single-match prefix as typed, so the word is refused at Add.
/// Owner: app
#[test]
fn tab_completes_a_single_match() {
    let mut s = english();
    let view = TestView::device();
    keys(&mut s, "abando");
    let _ = seen(update(&mut s, Msg::Key(Key::Tab, false), &view.ctx()));
    assert_eq!(s.typed(), "abandon ");
}

/// Invariant: A word typed whole and alone on its prefix is taken at once, with the space a person would type.
/// Regression: A whole word stays open until Space, so a typed word runs into the next.
/// Owner: app
#[test]
fn a_whole_word_is_taken_at_once() {
    let mut s = english();
    keys(&mut s, "zoo");
    assert_eq!(s.typed(), "zoo ");
}

/// Invariant: On the list's own keyboard a key that continues no word is ignored, and a key that does is live before it is pressed.
/// Regression: Any key is taken, so the person types a prefix no word has and the strip is empty with no way to see why.
/// Owner: app
#[test]
fn a_key_that_continues_no_word_is_ignored() {
    let mut s = State::new(true);
    let view = TestView::device();
    let _ = seen(update(&mut s, Msg::Letter('q'), &view.ctx()));
    let Some(w) = s.keys() else {
        panic!("the entry is on the keyboard");
    };
    assert!(!w.live().contains('w'), "no English word starts with qw");
    assert!(
        w.live().contains('u'),
        "quarter, quick and more go on with u"
    );
    letter(&mut s, 'w');
    let Some(w) = s.keys() else {
        panic!("the entry is on the keyboard");
    };
    assert_eq!(w.prefix(), &['q']);
}

/// Invariant: A candidate pressed is taken as the next word, and Backspace on an empty field steps back into the word before it.
/// Regression: Backspace on an empty prefix does nothing, so a wrong word taken cannot be corrected on the keyboard.
/// Owner: app
#[test]
fn backspace_on_an_empty_field_reopens_the_word_before() {
    let mut s = State::new(true);
    for c in "aband".chars() {
        letter(&mut s, c);
    }
    let view = TestView::device();
    let _ = seen(update(&mut s, Msg::Pick(0), &view.ctx()));
    assert_eq!(s.filled(), 1);
    press(&mut s, Press::Back);
    assert_eq!(s.filled(), 0);
    let Some(w) = s.keys() else {
        panic!("the entry is on the keyboard");
    };
    assert_eq!(w.prefix().iter().collect::<String>(), "abandon");
}

/// Invariant: A caret key past a word's left edge opens the word before it for an edit, and the words after it are put back where they were once it is taken again.
/// Regression: Past a word's edge the earlier word was not reopened (main 0d9ef7dd7)
/// Owner: app
#[test]
fn a_caret_key_past_the_edge_reopens_the_earlier_word() {
    let mut w = WordEntry::new(Language::English, 12);
    for word in ["abandon", "zoo"] {
        for c in word.chars() {
            w.type_char(c);
        }
        w.take_typed();
    }
    assert_eq!(w.committed(), 2);
    let moved = w.caret_key(Key::Left, None, false);
    assert!(moved.is_some());
    assert!(w.is_open(), "the word before the caret is open");
    assert_eq!(w.committed(), 1);
    assert!(w.close_word());
    assert_eq!(w.committed(), 2, "the held word is put back after it");
}

/// Invariant: After a lock the words, the keys and the held words are gone and the state holds nothing.
/// Regression: A lock leaves the typed words in the entry, so the next person to use the device reads a key's words on Add a key.
/// Owner: app
#[test]
fn a_lock_leaves_no_word() {
    for on_keys in [false, true] {
        let mut s = State::new(on_keys);
        keys(&mut s, "abandon ability ");
        letter(&mut s, 'z');
        assert!(s.holds().typed, "the words are held before the lock");
        s.at_lock();
        assert!(!s.holds().any());
        assert_eq!(s.filled(), 0);
    }
}

/// Invariant: The print of the state names a count and never a word.
/// Regression: The state's debug print shows the words typed, so one log line is a seed.
/// Owner: app
#[test]
fn the_print_names_no_word() {
    let mut s = english();
    keys(&mut s, "abandon ");
    let shown = format!("{s:?}");
    assert!(!shown.contains("abandon"));
}

/// Invariant: The list chosen decides which keyboard types the words: a Latin list is typed as text, kana and the other three on their own keyboard.
/// Regression: Japanese words are typed into the Latin text field, which has no key for them.
/// Owner: app
#[test]
fn a_list_with_its_own_keyboard_is_typed_on_it() {
    let mut s = english();
    assert!(s.keys().is_none());
    for (at, lang) in LANGUAGES.iter().enumerate() {
        press(&mut s, Press::Language(at as u8));
        let on_own_keyboard = matches!(
            lang,
            Language::Japanese
                | Language::Korean
                | Language::ChineseSimplified
                | Language::ChineseTraditional
        );
        assert_eq!(s.keys().is_some(), on_own_keyboard, "{lang:?}");
    }
}

/// Invariant: A word of a list is found by the keys that type it, whatever its accents or script: a Spanish word with a tilde by its ASCII fold, a Korean word by its jamo.
/// Regression: Words of a non-Latin list, or typed without their accents, are not found on their BIP-39 list, so a valid seed is not recognised (main 1dff48548)
/// Owner: app
#[test]
fn a_word_is_found_by_the_keys_that_type_it() {
    for lang in [Language::Spanish, Language::Korean, Language::French] {
        let found = (0..2048u16).find(|&i| !lang.word(i).is_ascii());
        let Some(i) = found else { continue };
        let Some(keys) = lang.typed(i) else { continue };
        let typed: String = keys.as_chars().iter().collect();
        assert_eq!(crate::typed_index(lang, &typed), Some(i));
    }
}

/// Invariant: Words typed on a list's own keyboard are the key's only when every word on show is taken: one begun after them, or one opened again and changed, is named by its place, and the words before it alone are not given.
/// Regression: Add made a key of the first twelve words, whose checksum held, while a thirteenth was begun or the words after it stood on the screen, held for the word being changed.
/// Owner: app
#[test]
fn a_word_not_finished_is_no_end_of_the_words() {
    let view = TestView::device();
    let mut twelve = vec![0u16; 11];
    twelve.push(3); // abandon eleven times and about, whose checksum holds
    let refused = |s: &mut State, at: u16| {
        assert_eq!(
            s.take_indices().err(),
            Some(Fault::NotInList { at, language: 0 })
        );
    };
    let mut s = State::new(true);
    let _ = seen(update(&mut s, Msg::Put(0, twelve.clone()), &view.ctx()));
    letter(&mut s, 'z');
    refused(&mut s, 13);
    press(&mut s, Press::Back);
    assert_eq!(
        s.take_indices().map(|i| i.as_slice().to_vec()),
        Ok(twelve.clone())
    );

    // Twenty-four, the thirteenth opened again: changed, then with every letter taken back.
    let all: Vec<u16> = twelve.iter().chain(&twelve).copied().collect();
    let mut s = State::new(true);
    let _ = seen(update(&mut s, Msg::Put(0, all.clone()), &view.ctx()));
    let end_of_the_thirteenth = 13 * crate::STRIDE - 1;
    let _ = seen(update(
        &mut s,
        Msg::Place(end_of_the_thirteenth),
        &view.ctx(),
    ));
    for _ in 0..5 {
        press(&mut s, Press::Back);
    }
    refused(&mut s, 13);
    press(&mut s, Press::Back);
    press(&mut s, Press::Back);
    refused(&mut s, 13);
    // Typed whole again, the words after it stand as they were.
    keys(&mut s, "abandon ");
    assert_eq!(s.take_indices().map(|i| i.as_slice().to_vec()), Ok(all));
}

fn word_at(s: &State, text: &str) -> bool {
    s.typed() == text
}

/// Invariant: A press inside a typed word puts the caret there: a letter, Backspace and Delete edit the words at it, Left and Right move it a character, and End goes back to typing at the end.
/// Regression: A press on a cell was dropped and every key went to the end of the text, so a misspelt word in the middle was corrected only by deleting every word after it.
/// Owner: app
#[test]
fn a_press_in_a_word_puts_the_caret_there() {
    let mut s = english();
    keys(&mut s, "abandon abandon abandon ");
    let view = TestView::device();
    // The second word starts at 8: the press lands after its third letter.
    let _ = seen(update(&mut s, Msg::Place(11), &view.ctx()));
    assert_eq!(s.at(), Some(11));
    keys(&mut s, "x");
    assert!(word_at(&s, "abandon abaxndon abandon "), "{:?}", s.at());
    assert_eq!(s.at(), Some(12));
    let _ = seen(update(&mut s, Msg::Key(Key::Delete, false), &view.ctx()));
    assert!(word_at(&s, "abandon abaxdon abandon "));
    let _ = seen(update(&mut s, Msg::Key(Key::Backspace, false), &view.ctx()));
    assert!(word_at(&s, "abandon abadon abandon "));
    let _ = seen(update(&mut s, Msg::Key(Key::Left, false), &view.ctx()));
    assert_eq!(s.at(), Some(10));
    let _ = seen(update(&mut s, Msg::Key(Key::Right, false), &view.ctx()));
    assert_eq!(s.at(), Some(11));
    // Inside the text no word is completed or taken: a space splits, it does not complete.
    keys(&mut s, "b");
    assert!(word_at(&s, "abandon ababdon abandon "));
    let _ = seen(update(&mut s, Msg::Key(Key::End, false), &view.ctx()));
    assert_eq!(s.at(), None);
    keys(&mut s, "z");
    assert!(s.typed().ends_with("abandon z"), "{:?}", s.typed());
}

/// Invariant: Every key that leads to no word of the list is dead: on English only the next letters of the words the typed ones can become are live, all of them where no word is begun.
/// Regression: The keyboard offered every key and a word that is on no list was typed to its end before anything said so.
/// Owner: app
#[test]
fn only_the_letters_that_continue_a_word_are_live() {
    let mut s = english();
    let all = crate::Read::of(&s).live();
    assert!(all.contains('a') && all.contains('z'));
    keys(&mut s, "zo");
    let live = crate::Read::of(&s).live();
    assert!(live.contains('o') && live.contains('n'), "zoo and zone");
    assert!(!live.contains('a') && !live.contains('z'));
}

/// Invariant: A press on a taken word's cell on a list's own keyboard opens the word again, a change to it is taken, and the words after it are kept in their places.
/// Regression: A taken word could only be changed by taking back every word after it.
/// Owner: app
#[test]
fn a_taken_word_opened_again_keeps_the_words_after_it() {
    let mut s = State::new(true);
    for c in "zoozonezero".chars() {
        letter(&mut s, c);
    }
    let words = |s: &State| -> Vec<&'static str> {
        s.keys()
            .map(|k| {
                k.committed_indices()
                    .map(|i| Language::English.word(i))
                    .collect()
            })
            .unwrap_or_default()
    };
    assert_eq!(words(&s), ["zoo", "zone", "zero"]);
    let view = TestView::device();
    let end_of_the_second = 2 * crate::STRIDE - 1;
    let _ = seen(update(&mut s, Msg::Place(end_of_the_second), &view.ctx()));
    press(&mut s, Press::Back);
    press(&mut s, Press::Back);
    // zone and zoo, from zo: the second is zoo.
    let _ = seen(update(&mut s, Msg::Pick(1), &view.ctx()));
    assert_eq!(words(&s), ["zoo", "zoo", "zero"]);
}

/// Invariant: With a stick in, the word grid takes no letter, key, erase or fill, and the words typed stay as they were until the stick is out.
/// Regression: Seed words were typed into the grid with a stick attached unless each feature remembered to refuse the key.
/// Owner: app
#[test]
fn the_grid_takes_no_word_with_a_stick_in() {
    let stick = TestView::device().with_stick_attached();
    let mut state = english();
    keys(&mut state, "abo");
    let before = state.typed().to_owned();
    for msg in [
        Msg::Letter('v'),
        Msg::Key(Key::Char('v'), false),
        Msg::Key(Key::Backspace, false),
        Msg::Press(Press::Back),
    ] {
        let _ = seen(update(&mut state, msg, &stick.ctx()));
    }
    assert_eq!(state.typed(), before);
    keys(&mut state, "v");
    assert_eq!(state.typed(), format!("{before}v"));
}

fn send(state: &mut State, msg: Msg) {
    let view = TestView::device();
    let _ = seen(update(state, msg, &view.ctx()));
}

fn key(state: &mut State, key: Key) {
    send(state, Msg::Key(key, false));
}

/// The entry on a list's own keyboard.
fn on_keyboard(lang: Language) -> State {
    let mut s = State::new(true);
    let at = LANGUAGES.iter().position(|&l| l == lang);
    send(&mut s, Msg::Press(Press::Language(at.unwrap_or(0) as u8)));
    s
}

fn entry(s: &State) -> &WordEntry {
    s.keys()
        .unwrap_or_else(|| panic!("the entry is on the keyboard"))
}

/// The words taken on a list's own keyboard.
fn taken(s: &State) -> Vec<u16> {
    entry(s).committed_indices().collect()
}

fn index(word: &str) -> u16 {
    Language::English.find_in(word).unwrap_or(u16::MAX)
}

/// What Add would make the key of.
fn given(s: &mut State) -> Result<Vec<u16>, Fault> {
    s.take_indices().map(|i| i.as_slice().to_vec())
}

/// Invariant: A word typed whole at the last place is the word taken, also where the checksum of the words before it leaves another that starts the same; and one the checksum alone leaves is taken only when it is chosen.
/// Regression: With a mistake in an earlier word, `act` and Space at the last place gave `action`, which made the wrong words a key; a Chinese character that alone fitted the checksum was taken by its reading in place of the one meant.
/// Owner: app
#[test]
fn the_last_word_is_never_changed_to_fit_the_checksum() {
    // Twenty-three words whose checksum leaves one word that starts `act`, a longer one than act.
    let act = index("act");
    let starts = |i: &u16| Language::English.word(*i).starts_with("act");
    let (first, _) = before_a_last_word(|fits| {
        let mut left = fits.iter().filter(|i| starts(i));
        left.next().is_some_and(|&i| i != act) && left.next().is_none()
    });
    for end in [Some(Key::Char(' ')), Some(Key::Tab), None] {
        let mut s = State::new(true);
        send(&mut s, Msg::Put(0, first.clone()));
        keys(&mut s, "act");
        assert_eq!(taken(&s).len(), 23, "actor and more start so");
        if let Some(end) = end {
            key(&mut s, end);
        }
        assert_eq!(given(&mut s).map(|w| w.last().copied()), Ok(Some(act)));
    }

    // Letters several words start with, one of which fits.
    let ab = |i: &&u16| Language::English.word(**i).starts_with("ab");
    let (first, _) = before_a_last_word(|fits| fits.iter().filter(ab).count() == 1);
    let mut begun = State::new(true);
    send(&mut begun, Msg::Put(0, first));
    keys(&mut begun, "ab");
    assert_eq!(entry(&begun).candidates().count(), 1);

    // Characters read alike, one of which fits: it is offered, and waits to be chosen.
    let lang = Language::ChineseSimplified;
    let read = lang.word_readings(0).next();
    let alike: Vec<u16> = (0..2048)
        .filter(|&i| lang.word_readings(i).any(|r| Some(r) == read))
        .collect();
    assert!(alike.len() > 1);
    let (first, fits) =
        before_a_last_word(|fits| fits.iter().filter(|i| alike.contains(i)).count() == 1);
    let mut s = on_keyboard(lang);
    send(&mut s, Msg::Put(8, first));
    let (spelling, tone) = read.unwrap_or_default();
    keys(&mut s, &format!("{spelling}{tone}"));
    let offered: Vec<u16> = entry(&s).candidates().collect();
    assert_eq!(offered.len(), 1);
    assert!(fits.contains(&offered[0]));
    let waits = |s: &mut State| {
        for end in [Key::Char(' '), Key::Tab] {
            key(s, end);
            assert_eq!(taken(s).len(), 23);
        }
        let at_24 = Err(Fault::NotInList {
            at: 24,
            language: s.language_at(),
        });
        assert_eq!(given(s), at_24, "Add takes none either");
    };
    waits(&mut begun);
    waits(&mut s);
    send(&mut s, Msg::Pick(0));
    assert_eq!(taken(&s).last(), offered.first());
}

/// Twenty-three words, all but the last of them the list's first, with those that fit after them,
/// for which `good` holds.
fn before_a_last_word(good: impl Fn(&[u16]) -> bool) -> (Vec<u16>, Vec<u16>) {
    (0..2048u16)
        .map(|i| {
            let mut first = vec![0; 22];
            first.push(i);
            let fits = last_word_candidates(&first).map(Iterator::collect);
            (first, fits.unwrap_or_default())
        })
        .find(|(_, fits): &(_, Vec<u16>)| good(fits))
        .unwrap_or_else(|| panic!("no such words"))
}

/// Invariant: Words past the most an entry holds are not taken, and are named by their place; those before them stay.
/// Regression: The 34th word typed on the word keyboard wrote past the entry's end and the app stopped, with every word typed gone.
/// Owner: app
#[test]
fn a_word_past_the_most_an_entry_holds_is_refused() {
    let mut s = State::new(true);
    let full = vec![index("zoo"); ENTRY_WORDS];
    send(&mut s, Msg::Put(0, full.clone()));
    keys(&mut s, "zone zero");
    assert_eq!(taken(&s), full);
    let at = ENTRY_WORDS as u16 + 1;
    assert_eq!(given(&mut s), Err(Fault::NotInList { at, language: 0 }));
}

/// Invariant: Words put in as text are the list's words as they are written, on the text and on the word keyboard; where one is on no list the word keyboard takes none of them.
/// Regression: A word of the text that is on no list was taken for the one its first letters lead to, so the words on the screen are not the ones read.
/// Owner: app
#[test]
fn words_put_in_as_text_are_taken_only_as_written() {
    for on_keys in [false, true] {
        let mut s = State::new(on_keys);
        send(&mut s, Msg::Fill(SecretText::of("zoo act abandon")));
        assert_eq!(
            given(&mut s),
            Ok(["zoo", "act", "abandon"].map(index).to_vec())
        );
    }
    for wrong in ["zoo abandox act", "zoo aband act", "zoo act 7"] {
        let mut s = State::new(true);
        send(&mut s, Msg::Fill(SecretText::of(wrong)));
        assert!(s.is_empty(), "{wrong}");
    }
}
