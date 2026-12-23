//! The word grid's rules: a typed word is taken only where it is on the list, the on-screen
//! keyboard offers only keys that continue a word, Tab completes a single match, a caret key
//! reopens the word beside it, and a lock leaves no word.

use faraday_app_test::{TestView, seen};
use faraday_bip::bip39::{Language, last_word_candidates};
use faraday_bip::kana;
use faraday_kernel::AtLock;
use faraday_port::event::Key;
use faraday_text::secret::SecretText;

use crate::{ENTRY_WORDS, Fault, LANGUAGES, Msg, Press, State, WordEntry, WordKey, update};

fn send(state: &mut State, msg: Msg) {
    let view = TestView::device();
    let _ = seen(update(state, msg, &view.ctx()));
}

fn key(state: &mut State, key: Key) {
    send(state, Msg::Key(key, false));
}

fn keys(state: &mut State, text: &str) {
    for c in text.chars() {
        key(state, Key::Char(c));
    }
}

fn english() -> State {
    State::new()
}

/// `words` taken on the entry of a list with a keyboard of its own. Its rules are the same for
/// every list; English is one whose keys and words can be read here.
fn keyed(words: &[u16]) -> State {
    let mut w = WordEntry::new(Language::English, 24);
    for &i in words {
        w.put(i);
    }
    let mut s = State::new();
    s.keys = Some(Box::new(w));
    s
}

/// The entry on a list's own keyboard.
fn on_keyboard(lang: Language) -> State {
    let mut s = State::new();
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
    assert_eq!(given(&mut s), Ok(vec![index("zoo"), index("abandon")]));
}

/// Invariant: Tab completes the word typed where the letters can become one word of the list and no other.
/// Regression: Tab leaves a single-match prefix as typed, so the word is refused at Add.
/// Owner: app
#[test]
fn tab_completes_a_single_match() {
    let mut s = english();
    keys(&mut s, "abando");
    key(&mut s, Key::Tab);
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

/// Invariant: On a Latin list a candidate pressed is taken whole in place of the letters typed, `act` as well as the words that start with it, and the next word begins with none offered.
/// Regression: A press on a pill did nothing on a list typed as text, or a second one put in the first word of the list.
/// Owner: app
#[test]
fn a_candidate_pressed_is_the_word_taken_on_a_latin_list() {
    let mut s = english();
    keys(&mut s, "zoo act");
    let offered = s.candidates();
    assert_eq!(offered.first(), Some(&index("act")));
    assert!(offered.contains(&index("action")));
    send(&mut s, Msg::Pick(0));
    send(&mut s, Msg::Pick(0));
    keys(&mut s, "act");
    let nth = s.candidates().iter().position(|&w| w == index("action"));
    send(&mut s, Msg::Pick(nth.unwrap_or(usize::MAX) as u8));
    let words = ["zoo", "act", "action"].map(index);
    assert_eq!(given(&mut s), Ok(words.to_vec()));
}

/// Invariant: With the caret in an earlier word of a Latin list the candidates are that word's, and one pressed takes its place alone, the caret back at the end; where taken words are hidden, none are offered for one.
/// Regression: The candidates stayed the last word's while an earlier one was corrected, so a press changed another word than the one shown; or a hidden word's candidates spelled it out.
/// Owner: app
#[test]
fn a_candidate_takes_the_place_of_the_word_the_caret_is_in() {
    let corrected = |mut s: State| {
        keys(&mut s, "zoo actor ab");
        // The end of `actor`, and its last letters taken back.
        send(&mut s, Msg::Place(9));
        key(&mut s, Key::Backspace);
        key(&mut s, Key::Backspace);
        s
    };
    let mut s = corrected(english());
    let nth = s.candidates().iter().position(|&w| w == index("action"));
    send(&mut s, Msg::Pick(nth.unwrap_or(usize::MAX) as u8));
    assert_eq!(s.typed(), "zoo action ab");
    keys(&mut s, "andon");
    let words = ["zoo", "action", "abandon"].map(index);
    assert_eq!(given(&mut s), Ok(words.to_vec()));

    let hidden = corrected(english().hidden_once_taken());
    assert!(hidden.candidates().is_empty());
}

/// Invariant: A word of a Latin list erased letter by letter keeps its box, empty, and while a word stands after it the words are refused by that box; a word typed there goes in between the two beside it.
/// Regression: The empty box was passed over, so words taken out of their places were taken in another order with nothing said.
/// Owner: app
#[test]
fn an_empty_box_with_a_word_after_it_is_refused_by_its_place() {
    let mut s = english();
    keys(&mut s, "zoo act add ");
    send(&mut s, Msg::Place(7));
    for _ in 0..5 {
        key(&mut s, Key::Backspace);
    }
    assert_eq!(given(&mut s), Err(Fault::Empty { at: 2 }));
    keys(&mut s, "ab");
    send(&mut s, Msg::Pick(0));
    let words = ["zoo", "abandon", "add"].map(index);
    assert_eq!(given(&mut s), Ok(words.to_vec()));
    // Emptied with none after it, a box is no word left out.
    send(&mut s, Msg::Place(15));
    for _ in 0..3 {
        key(&mut s, Key::Backspace);
    }
    assert_eq!(given(&mut s), Ok(words[..2].to_vec()));
}

/// Invariant: Backspace at a word's first letter leaves the word before it alone, however often it is pressed; an empty place before it is closed.
/// Regression: The word was glued to the one before it, every word after it moved up a box, and the letters keyboard has no Space to part the two.
/// Owner: app
#[test]
fn backspace_at_a_words_first_letter_never_reaches_the_word_before() {
    let mut s = english();
    keys(&mut s, "zoo abandon act ");
    send(&mut s, Msg::Place(8));
    for _ in 0..9 {
        key(&mut s, Key::Backspace);
    }
    assert_eq!(s.typed(), "zoo don act ");
    send(&mut s, Msg::Place(7));
    for _ in 0..9 {
        key(&mut s, Key::Backspace);
    }
    assert_eq!(s.typed(), "zoo  act ");
    send(&mut s, Msg::Place(5));
    for _ in 0..9 {
        key(&mut s, Key::Backspace);
    }
    assert_eq!(given(&mut s), Ok(["zoo", "act"].map(index).to_vec()));
}

/// Invariant: With a real keyboard a Space at a word's end goes on to the next word and makes no box between them; a second one, at that word's first letter, opens a box before it for a word left out.
/// Regression: The Space that ends a word corrected in the middle left an empty box after it, so an ordinary correction was refused at Add.
/// Owner: app
#[test]
fn a_space_goes_on_to_the_next_word_and_a_second_makes_room() {
    let mut s = english();
    keys(&mut s, "zoo act ");
    send(&mut s, Msg::Place(3));
    keys(&mut s, " ");
    assert_eq!((s.typed(), s.at()), ("zoo act ", Some(4)));
    keys(&mut s, " add");
    let words = ["zoo", "add", "act"].map(index);
    assert_eq!(given(&mut s), Ok(words.to_vec()));
}

/// Invariant: Every word of the Latin lists that others start with is among the candidates offered once it is typed whole.
/// Regression: The candidates are cut before the word itself, so it could be taken by no press.
/// Owner: app
#[test]
fn a_word_typed_whole_is_always_offered() {
    for (at, lang) in LANGUAGES.into_iter().enumerate() {
        if crate::on_screen(lang) {
            continue;
        }
        let mut s = State::new();
        send(&mut s, Msg::Press(Press::Language(at as u8)));
        for i in 0..2048 {
            let typed: String = lang
                .typed(i)
                .map_or_else(String::new, |t| t.as_chars().iter().collect());
            s.typed = SecretText::of(&typed);
            assert!(s.candidates().contains(&i), "{typed} of {lang:?}");
        }
    }
}

/// Invariant: On the list's own keyboard a key that continues no word is ignored, and a key that does is live before it is pressed.
/// Regression: Any key is taken, so the person types a prefix no word has and the strip is empty with no way to see why.
/// Owner: app
#[test]
fn a_key_that_continues_no_word_is_ignored() {
    let mut s = keyed(&[]);
    keys(&mut s, "q");
    let live = entry(&s).live();
    assert!(!live.contains('w'), "no English word starts with qw");
    assert!(live.contains('u'), "quarter, quick and more go on with u");
    keys(&mut s, "w");
    assert_eq!(entry(&s).prefix(), &['q']);
}

/// Invariant: A candidate pressed is taken as the next word, and Backspace on an empty field steps back into the word before it.
/// Regression: Backspace on an empty prefix does nothing, so a wrong word taken cannot be corrected on the keyboard.
/// Owner: app
#[test]
fn backspace_on_an_empty_field_reopens_the_word_before() {
    let mut s = keyed(&[]);
    keys(&mut s, "aband");
    send(&mut s, Msg::Pick(0));
    assert_eq!(s.filled(), 1);
    key(&mut s, Key::Backspace);
    assert_eq!(s.filled(), 0);
    assert_eq!(entry(&s).prefix_text(), "abandon");
}

/// Invariant: A caret key past a word's left edge opens the word before it for an edit, Home the first; Right past its end, or End, puts it back with the words after it, and the word being typed, where they were.
/// Regression: Past a word's edge the earlier word was not reopened (main 0d9ef7dd7).
/// Owner: app
#[test]
fn a_caret_key_past_the_edge_reopens_the_earlier_word() {
    let mut s = keyed(&[]);
    keys(&mut s, "abandonzooze");
    let words = [index("abandon"), index("zoo")];
    let mut open = |go: &[Key], word: &str, before: usize| {
        for &k in go {
            key(&mut s, k);
        }
        assert!(entry(&s).is_open(), "{go:?}");
        assert_eq!((entry(&s).prefix_text(), s.filled()), (word, before));
        assert_eq!(entry(&s).held_text(), "ze");
    };
    // Two letters back to the edge of what is being typed, and one more past it.
    open(&[Key::Left, Key::Left, Key::Left], "zoo", 1);
    open(&[Key::Home], "abandon", 0);
    open(&[Key::Right; 8], "zoo", 1);
    key(&mut s, Key::End);
    assert!(!entry(&s).is_open());
    assert_eq!((taken(&s), entry(&s).prefix_text()), (words.to_vec(), "ze"));
}

/// Invariant: After a lock the words, the keys and the held words are gone and the state holds nothing.
/// Regression: A lock leaves the typed words in the entry, so the next person to use the device reads a key's words on Add a key.
/// Owner: app
#[test]
fn a_lock_leaves_no_word() {
    for own_keys in [false, true] {
        let mut s = if own_keys { keyed(&[]) } else { english() };
        keys(&mut s, "abandon ability z");
        if own_keys {
            // The first opened again: the second and the letter after it are held aside.
            key(&mut s, Key::Home);
        }
        assert!(s.holds().typed, "the words are held before the lock");
        s.at_lock();
        assert!(!s.holds().any());
        assert_eq!((s.filled(), s.typed()), (0, ""));
        if let Some(w) = s.keys() {
            assert_eq!((w.prefix_text(), w.held_text()), ("", ""));
            assert_eq!(w.held_indices().count(), 0);
        }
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

/// Invariant: The words typed in Latin letters stay when another list of Latin letters is chosen; a list with a keyboard of its own starts with none, and where English alone is offered no other list is taken, chosen or pasted.
/// Regression: Electrum's words are typed or pasted from a Spanish list, which its seed is never made of, or a change from English to Spanish drops what was typed.
/// Owner: app
#[test]
fn a_change_of_list_keeps_only_what_its_keyboard_can_type() {
    let mut s = english();
    keys(&mut s, "no");
    send(&mut s, Msg::Press(Press::Language(1)));
    assert_eq!((s.language(), s.typed()), (Language::Spanish, "no"));
    send(&mut s, Msg::Press(Press::Language(6)));
    assert_eq!((s.language(), s.filled()), (Language::Japanese, 0));
    let mut only = State::english_only(&[12, 13]);
    send(&mut only, Msg::Press(Press::Language(1)));
    send(&mut only, Msg::Put(1, vec![0; 12]));
    assert_eq!((only.language(), only.typed()), (Language::English, ""));
}

/// Invariant: A word of a list is found by the keys that type it, whatever its accents or script: a Spanish word with a tilde by its ASCII fold, a Korean word by its jamo.
/// Regression: Words of a non-Latin list, or typed without their accents, are not found on their BIP-39 list, so a valid seed is not recognised (main 1dff48548)
/// Owner: app
#[test]
fn a_word_is_found_by_the_keys_that_type_it() {
    for lang in LANGUAGES {
        for i in (0..2048u16).step_by(97) {
            let Some(keys) = lang.typed(i) else { continue };
            let typed: String = keys.as_chars().iter().collect();
            assert_eq!(crate::typed_index(lang, &typed), Some(i), "{typed}");
        }
    }
    let nino = Language::Spanish.find_in("ni\u{f1}o");
    assert!(nino.is_some());
    assert_eq!(crate::typed_index(Language::Spanish, "nino"), nino);
    assert_eq!(crate::typed_index(Language::Spanish, "nin"), None);
}

/// Invariant: Words typed on a list's own keyboard are the key's only when every word on show is taken: one begun after them, or one opened again and changed, is named by its place, and the words before it alone are not given.
/// Regression: Add made a key of the first twelve words, whose checksum held, while a thirteenth was begun or the words after it stood on the screen, held for the word being changed.
/// Owner: app
#[test]
fn a_word_not_finished_is_no_end_of_the_words() {
    let mut twelve = vec![0u16; 11];
    twelve.push(3); // abandon eleven times and about, whose checksum holds
    let refused = |s: &mut State, at: u16| {
        assert_eq!(
            s.take_indices().err(),
            Some(Fault::NotInList { at, language: 0 })
        );
    };
    let mut s = keyed(&twelve);
    keys(&mut s, "z");
    refused(&mut s, 13);
    key(&mut s, Key::Backspace);
    assert_eq!(given(&mut s), Ok(twelve.clone()));

    // Twenty-four, the thirteenth opened again: changed, then with every letter taken back.
    let all: Vec<u16> = twelve.iter().chain(&twelve).copied().collect();
    let mut s = keyed(&all);
    let end_of_the_thirteenth = 13 * crate::STRIDE - 1;
    send(&mut s, Msg::Place(end_of_the_thirteenth));
    for _ in 0..5 {
        key(&mut s, Key::Backspace);
    }
    key(&mut s, Key::End);
    refused(&mut s, 13);
    // One more than its letters: the word before stays taken.
    for _ in 0..3 {
        key(&mut s, Key::Backspace);
    }
    assert_eq!(given(&mut s), Err(Fault::Empty { at: 13 }));
    // Typed whole again, the words after it stand as they were.
    keys(&mut s, "abandon ");
    assert_eq!(given(&mut s), Ok(all));
}

fn word_at(s: &State, text: &str) -> bool {
    s.typed() == text
}

/// Invariant: Add takes a word opened again and left as it was as it was, in its place, on a list that is read as on one that is spelled, and the word being typed after them with it; one changed and not finished is refused with every word kept.
/// Regression: A Chinese word pressed to look at it was "not on the list" at every Add, as many characters share its reading; or the first Add refused the word being typed after it, and the second took it.
/// Owner: app
#[test]
fn a_word_opened_and_left_is_taken_as_it_was() {
    // The list's first character, one of several read alike.
    let twelve: Vec<u16> = [vec![0; 11], vec![3]].concat();
    for at in 0..12 {
        let mut s = State::new();
        send(&mut s, Msg::Put(8, twelve.clone()));
        send(&mut s, Msg::Place(at * crate::STRIDE));
        assert!(entry(&s).is_open());
        assert_eq!(given(&mut s), Ok(twelve.clone()));
    }
    // Its tone taken back and Add pressed: refused, and once it is chosen again all are there.
    let mut s = State::new();
    send(&mut s, Msg::Put(8, twelve.clone()));
    send(&mut s, Msg::Place(5 * crate::STRIDE - 1));
    let tone = entry(&s).prefix().last().copied().unwrap_or(' ');
    key(&mut s, Key::Backspace);
    for _ in 0..2 {
        let at_5 = Fault::NotInList { at: 5, language: 8 };
        assert_eq!(given(&mut s), Err(at_5));
    }
    key(&mut s, Key::Char(tone));
    let nth = entry(&s).candidates().position(|w| w == 0);
    send(&mut s, Msg::Pick(nth.unwrap_or(usize::MAX) as u8));
    assert_eq!(given(&mut s), Ok(twelve));

    // Eleven words and the twelfth begun, the third looked at: one Add takes both.
    let [zoo, abandon, zone] = ["zoo", "abandon", "zone"].map(index);
    let begun = |letters: &str| {
        let mut s = keyed(&[zoo; 11]);
        keys(&mut s, letters);
        send(&mut s, Msg::Place(2 * crate::STRIDE));
        s
    };
    let whole = |last| Ok([vec![zoo; 11], vec![last]].concat());
    assert_eq!(given(&mut begun("aband")), whole(abandon));
    // The third made another word, whole though more start so.
    let mut s = begun("aband");
    key(&mut s, Key::End);
    send(&mut s, Msg::Place(3 * crate::STRIDE - 1));
    for _ in 0..3 {
        key(&mut s, Key::Backspace);
    }
    keys(&mut s, "act");
    let mut words = [vec![zoo; 11], vec![abandon]].concat();
    words[2] = index("act");
    assert_eq!(given(&mut s), Ok(words));
    // One that is two words yet is refused, and typed on at its end.
    let mut s = begun("zo");
    let at_12 = Fault::NotInList {
        at: 12,
        language: 0,
    };
    assert_eq!(given(&mut s), Err(at_12));
    keys(&mut s, "ne");
    assert_eq!(given(&mut s), whole(zone));
}

/// Invariant: A press inside a typed word puts the caret there: a letter, Backspace and Delete edit the words at it, Left and Right move it a character, and End goes back to typing at the end.
/// Regression: A press on a cell was dropped and every key went to the end of the text, so a misspelt word in the middle was corrected only by deleting every word after it.
/// Owner: app
#[test]
fn a_press_in_a_word_puts_the_caret_there() {
    let mut s = english();
    keys(&mut s, "abandon abandon abandon ");
    // The second word starts at 8: the press lands after its third letter.
    send(&mut s, Msg::Place(11));
    assert_eq!(s.at(), Some(11));
    keys(&mut s, "x");
    assert!(word_at(&s, "abandon abaxndon abandon "), "{:?}", s.at());
    assert_eq!(s.at(), Some(12));
    key(&mut s, Key::Delete);
    assert!(word_at(&s, "abandon abaxdon abandon "));
    key(&mut s, Key::Backspace);
    assert!(word_at(&s, "abandon abadon abandon "));
    key(&mut s, Key::Left);
    assert_eq!(s.at(), Some(10));
    key(&mut s, Key::Right);
    assert_eq!(s.at(), Some(11));
    // Inside the text no word is completed or taken: a space splits, it does not complete.
    keys(&mut s, "b");
    assert!(word_at(&s, "abandon ababdon abandon "));
    key(&mut s, Key::End);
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
    let mut s = keyed(&[]);
    keys(&mut s, "zoozonezero");
    let [zoo, zone, zero] = ["zoo", "zone", "zero"].map(index);
    assert_eq!(taken(&s), [zoo, zone, zero]);
    let end_of_the_second = 2 * crate::STRIDE - 1;
    send(&mut s, Msg::Place(end_of_the_second));
    key(&mut s, Key::Backspace);
    key(&mut s, Key::Backspace);
    // zone and zoo, from zo: the second is zoo.
    send(&mut s, Msg::Pick(1));
    assert_eq!(taken(&s), [zoo, zoo, zero]);
    // From the first opened, a press on the last, which is held aside for it.
    for (cell, word) in [(0, "zoo"), (2, "zero")] {
        send(&mut s, Msg::Place(cell * crate::STRIDE));
        assert_eq!((entry(&s).prefix_text(), s.filled()), (word, cell));
    }
}

/// Invariant: With a stick in, the word grid takes no letter, key, erase or fill, and the words typed stay as they were until the stick is out.
/// Regression: Seed words were typed into the grid with a stick attached unless each feature remembered to refuse the key.
/// Owner: app
#[test]
fn the_grid_takes_no_word_with_a_stick_in() {
    let stick = TestView::device().with_stick_attached();
    for own_keys in [false, true] {
        let mut state = if own_keys { keyed(&[]) } else { english() };
        keys(&mut state, "zoo abo");
        let shown = |s: &State| {
            let typing = s.keys().map(|w| w.prefix_text().to_owned());
            (s.typed().to_owned(), s.filled(), typing)
        };
        let before = shown(&state);
        for msg in [
            Msg::Key(Key::Char('v'), false),
            Msg::Key(Key::Backspace, false),
            Msg::Pick(0),
            Msg::Put(0, vec![0; 12]),
            Msg::Fill(SecretText::of("zoo zoo")),
        ] {
            let _ = seen(update(&mut state, msg, &stick.ctx()));
            assert_eq!(shown(&state), before);
        }
        keys(&mut state, "v");
        assert_ne!(shown(&state), before);
    }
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
        let mut s = keyed(&first);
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
    let mut begun = keyed(&first);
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

/// Invariant: At the last place only the words that fit the checksum are offered while any starts as typed; where none does, every word that starts so is, and before the last place all are.
/// Regression: A word that fits no checksum is offered as the last one, or a wrong earlier word leaves the strip empty with no way on.
/// Owner: app
#[test]
fn the_last_place_offers_the_words_that_fit() {
    let (first, fits) = before_a_last_word(|_| true);
    let mut s = keyed(&first);
    let start = |i: u16| Language::English.word(i).chars().next().unwrap_or(' ');
    let one = start(fits[0]);
    keys(&mut s, &one.to_string());
    let offered: Vec<u16> = entry(&s).candidates().collect();
    let want: Vec<u16> = fits.iter().copied().filter(|&i| start(i) == one).collect();
    assert_eq!(offered, want);
    key(&mut s, Key::Backspace);
    let none = ('a'..='z')
        .find(|&c| c != 'x' && fits.iter().all(|&i| start(i) != c))
        .unwrap_or('x');
    keys(&mut s, &none.to_string());
    assert!(entry(&s).candidates().count() > 1);
    // One word fewer: the next is not the last, and nothing is held back.
    let mut s = keyed(&first[1..]);
    keys(&mut s, "ab");
    assert_eq!(
        entry(&s).candidates().collect::<Vec<_>>(),
        [0, 1, 2, 3, 4, 5, 6, 7]
    );
}

/// Invariant: Words past the most an entry holds are not taken, and are named by their place; those before them stay.
/// Regression: The 34th word typed on the word keyboard wrote past the entry's end and the app stopped, with every word typed gone.
/// Owner: app
#[test]
fn a_word_past_the_most_an_entry_holds_is_refused() {
    let full = vec![index("zoo"); ENTRY_WORDS];
    let mut s = keyed(&full);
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
    for own_keys in [false, true] {
        let mut s = if own_keys { keyed(&[]) } else { english() };
        send(&mut s, Msg::Fill(SecretText::of("zoo act abandon")));
        assert_eq!(
            given(&mut s),
            Ok(["zoo", "act", "abandon"].map(index).to_vec())
        );
    }
    for wrong in ["zoo abandox act", "zoo aband act", "zoo act 7"] {
        let mut s = keyed(&[]);
        send(&mut s, Msg::Fill(SecretText::of(wrong)));
        assert!(s.is_empty(), "{wrong}");
    }
}

/// Invariant: Pasted words stand in the grid as if typed, in their order and with their count chosen, as text and on a list's own keyboard, in the list they are of.
/// Regression: Words pasted from another list keep the list that was chosen, so their places on it name other words.
/// Owner: app
#[test]
fn pasted_words_stand_as_if_typed() {
    let words: Vec<u16> = (0..15).map(|i| 2047 - i * 100).collect();
    for own_keys in [false, true] {
        for (at, lang) in [
            (0, Language::English),
            (2, Language::French),
            (7, Language::Korean),
        ] {
            let mut s = if own_keys { keyed(&[]) } else { english() };
            keys(&mut s, "zoo z");
            send(&mut s, Msg::Put(at, words.clone()));
            assert_eq!((s.language(), s.chosen(), s.filled()), (lang, 15, 15));
            assert_eq!(given(&mut s), Ok(words.clone()));
        }
    }
}

/// Invariant: Where words may be typed as numbers, four digits are the word at that place of the list, counted from 0; a number past the list names its place among the words, and digits and letters never mix in one word.
/// Regression: The number is counted from 1, or a fifth digit begins the number anew, so another word than the one engraved is taken.
/// Owner: app
#[test]
fn four_digits_are_the_word_at_that_place() {
    let mut s = english();
    let type_in = |s: &mut State, text: &str| {
        for c in text.chars() {
            send(s, Msg::Key(Key::Char(c), true));
        }
    };
    type_in(&mut s, "000020470003");
    assert_eq!(s.typed(), "abandon zoo about ");
    type_in(&mut s, "2048");
    assert_eq!(s.last(), Some(WordKey::NotInList(4)));
    assert_eq!(s.typed(), "abandon zoo about ");
    type_in(&mut s, "12a 3");
    assert_eq!(s.typed(), "abandon zoo about 123");
    for _ in 0..3 {
        key(&mut s, Key::Backspace);
    }
    type_in(&mut s, "zo1");
    assert_eq!(s.typed(), "abandon zoo about zo");
    keys(&mut s, "o1");
    assert_eq!(
        s.typed(),
        "abandon zoo about zoo ",
        "no digit where none is asked"
    );
}

/// Invariant: Every word of a list with a keyboard of its own can be typed on it: each of its keys is live before it is pressed, a voiced or a small kana by its two, a Chinese character by its reading and tone, which offer it.
/// Regression: A mark, a small kana or a tone has no live key, or more characters share a reading than the strip lists, so a word of a valid seed cannot be typed.
/// Owner: app
#[test]
fn every_word_can_be_typed_on_its_lists_keyboard() {
    let marks = ['\u{2c9}', '\u{2ca}', '\u{2c7}', '\u{2cb}', '\u{2d9}'];
    for (at, lang) in LANGUAGES.into_iter().enumerate().skip(6) {
        for i in (0..2048u16).step_by(229) {
            let mut pressed: Vec<char> = Vec::new();
            match (lang.typed(i), lang.word_readings(i).next()) {
                (Some(t), _) => {
                    for &c in t.as_chars() {
                        pressed.push(kana::key_for(c));
                        if lang == Language::Japanese && kana::large(c).is_some() {
                            pressed.push(kana::SMALL_KEY);
                        }
                    }
                }
                (None, Some((spelling, tone))) => {
                    pressed.extend(spelling.chars());
                    pressed.push(if lang == Language::ChineseSimplified {
                        char::from(b'0' + tone)
                    } else {
                        marks[usize::from(tone) - 1]
                    });
                }
                (None, None) => panic!("{lang:?} {i} has no keys"),
            }
            let mut s = on_keyboard(lang);
            assert_eq!(usize::from(s.language_at()), at);
            for c in pressed {
                assert!(entry(&s).live().contains(c), "{lang:?} {i}: {c:?} is live");
                key(&mut s, Key::Char(c));
            }
            if taken(&s).is_empty() {
                let nth = entry(&s).candidates().position(|w| w == i);
                assert!(nth.is_some(), "{lang:?} {i} is offered");
                send(&mut s, Msg::Pick(nth.unwrap_or(0) as u8));
            }
            assert_eq!(taken(&s), [i], "{lang:?}");
        }
    }
    // The characters of one reading are never more than the strip lists.
    for lang in [Language::ChineseSimplified, Language::ChineseTraditional] {
        let mut read = std::collections::HashMap::new();
        for i in 0..2048u16 {
            for r in lang.word_readings(i) {
                *read.entry(r).or_insert(0usize) += 1;
            }
        }
        assert!(read.values().all(|&n| n <= crate::MAX_CANDIDATES_HANZI));
    }
}

/// Invariant: A Chinese reading offers no character until its tone is pressed, which ends it: no key but Backspace follows.
/// Regression: The strip lists the first twenty of every character a syllable begins, so the one meant is not among them and another is pressed.
/// Owner: app
#[test]
fn a_reading_offers_characters_only_with_its_tone() {
    let mut s = on_keyboard(Language::ChineseSimplified);
    keys(&mut s, "shi");
    assert_eq!(entry(&s).candidates().count(), 0);
    keys(&mut s, "4");
    let w = entry(&s);
    assert!(w.candidates().count() > 1 && w.live().is_empty());
    let read = |i| {
        Language::ChineseSimplified
            .word_readings(i)
            .any(|r| r == ("shi", 4))
    };
    assert!(w.candidates().all(read));
    keys(&mut s, "a1");
    assert_eq!(entry(&s).prefix_text(), "shi4");
}

/// Invariant: No damaged list of words, typed, pasted or read from a file, in any language, makes its reading or the grid panic or hang.
/// Regression: A word longer than any of the list, or more words than an entry holds, indexes past an end.
/// Owner: app
/// Slow (over 0.1 s): the sweep runs its share of the damaged copies.
#[test]
fn hostile_bip39_words() {
    let numbered = b"\0# my seed\n1. abandon\n2) zoo\n03 act\n";
    faraday_test_support::sweep(
        "bip39_words",
        &[
            include_bytes!("../../../../fuzz/faraday/corpus/bip39_words/english-12.txt"),
            include_bytes!("../../../../fuzz/faraday/corpus/bip39_words/japanese.txt"),
            numbered,
        ],
        |bytes| {
            let Some((&first, rest)) = bytes.split_first() else {
                return;
            };
            let Ok(text) = core::str::from_utf8(rest) else {
                return;
            };
            let lang = Language::ALL[usize::from(first) % Language::ALL.len()];
            let _ = faraday_keys::words::parse(faraday_app_test::test_compute(), lang, text);
            let words = faraday_intake::file_words(text);
            for text in [text, words.as_str()] {
                let typed: Option<Vec<u16>> = text
                    .split_whitespace()
                    .map(|w| crate::typed_index(lang, w))
                    .collect();
                if let Some(typed) = typed {
                    let _ = faraday_keys::words::from_indices(lang, &typed);
                }
            }
            let mut s = on_keyboard(lang);
            send(&mut s, Msg::Fill(SecretText::of(&words)));
            let _ = s.take_indices();
        },
    );
}
