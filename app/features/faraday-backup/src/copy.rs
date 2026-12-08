//! The bodies of the copy items, a seed copied by hand and a passphrase on paper
//! (`docs/WALLETS.md` §13, "A copy by hand is checked by its form"): **Show the seed** (or the
//! passphrase) behind the device check, then **Check my copy**, typed back whole and compared.
//!
//! What is on show leaves `faraday-keys` only through its named reveal (`Reveal::CopyByHand`,
//! `Reveal::Passphrase`), copied once at the device check's answer into a wiping text, and is
//! dropped when it is hidden, when the check opens, when the item closes, at the idle warning and
//! at a lock. The typed check is the copy-check part's; what is typed is wiped on a match, a
//! mismatch of a passphrase, Clear, Show, leaving the item and a lock.

use faraday_copy_check::{Typed, WordCheck};
use faraday_kernel::{AtLock, Ctx, Gate, Holds};
use faraday_keys::{CopyCheck, Reveal};
use faraday_plan::Item;
use faraday_port::event::Key;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_text::secret::SecretText;

/// What the open copy item shows or checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Of {
    /// Seed `i`'s words, copied by hand.
    Words(usize),
    /// Seed `i`'s passphrase, written on paper.
    Passphrase(usize),
}

impl Of {
    /// The copy item `item` is, if it is one.
    pub(crate) fn item(item: Item) -> Option<Of> {
        match item {
            Item::Copy(i) => Some(Of::Words(i)),
            Item::Passphrase(i) => Some(Of::Passphrase(i)),
            _ => None,
        }
    }

    pub(crate) fn seed(self) -> usize {
        match self {
            Of::Words(i) | Of::Passphrase(i) => i,
        }
    }
}

/// What the last comparison found, as the card says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Found {
    /// The copy matches.
    Matches,
    /// The copy differs, as the line says.
    Differs(Text),
}

/// The open copy item's state: the ask out, what is on show and the typed check.
#[derive(Default)]
pub(crate) struct Copy {
    /// The device check asked to show this; its answer opens it.
    asked: Option<Of>,
    /// What is on show, copied from the key store at the device check's answer: wiping.
    shown: Option<(Of, SecretText)>,
    /// The typed check, while it is open.
    check: Option<(Of, WordCheck)>,
    /// What the last comparison found.
    found: Option<Found>,
}

impl Copy {
    /// The one gate the copy items ask the device check under (the codex32 item's is 1).
    pub(crate) fn gate() -> Gate {
        Gate::app(2)
    }

    /// Everything shown, asked and typed is wiped: the item closed or another opened.
    pub(crate) fn put_away(&mut self) {
        *self = Copy::default();
    }

    /// A press on Show (or Hide) for `of`: shown, it hides; otherwise the device check is asked,
    /// and the check typed so far is wiped (Show ends a check, as the copy is not checked against
    /// the screen).
    pub(crate) fn press_show(&mut self, of: Of) -> bool {
        if self.shown.as_ref().is_some_and(|(o, _)| *o == of) {
            self.shown = None;
            return false;
        }
        self.check = None;
        self.found = None;
        self.asked = Some(of);
        true
    }

    /// The device check cleared `gate`: what was asked is copied out of the key store through its
    /// named reveal, where the key is loaded.
    pub(crate) fn cleared(&mut self, gate: Gate, place: Option<usize>, cx: &Ctx<'_>) {
        if gate != Copy::gate() {
            return;
        }
        let Some(of) = self.asked.take() else {
            return;
        };
        let Some(place) = place else {
            return;
        };
        let keys = cx.view.session.keys();
        let why = match of {
            Of::Words(_) => Reveal::CopyByHand,
            Of::Passphrase(_) => Reveal::Passphrase,
        };
        let text = keys.reveal(place, why);
        if !text.is_empty() {
            self.shown = Some((of, SecretText::of(&text)));
        }
    }

    /// What is on show for `of`.
    pub(crate) fn shown(&self, of: Of) -> Option<&str> {
        self.shown
            .as_ref()
            .filter(|(o, _)| *o == of)
            .map(|(_, t)| t.as_str())
    }

    /// Opens the typed check of `of`, for a seed of `count` words: the seed is hidden first.
    pub(crate) fn open_check(&mut self, of: Of, count: usize, on_keys: bool) {
        self.shown = None;
        self.asked = None;
        self.found = None;
        let check = match of {
            Of::Words(_) => WordCheck::words(count, on_keys),
            Of::Passphrase(_) => WordCheck::passphrase(),
        };
        self.check = Some((of, check));
    }

    /// The typed check of `of`, while it is open.
    pub(crate) fn check(&self, of: Of) -> Option<&WordCheck> {
        self.check.as_ref().filter(|(o, _)| *o == of).map(|(_, c)| c)
    }

    pub(crate) fn check_mut(&mut self, of: Of) -> Option<&mut WordCheck> {
        self.check
            .as_mut()
            .filter(|(o, _)| *o == of)
            .map(|(_, c)| c)
    }

    /// What the last comparison found.
    pub(crate) fn found(&self) -> Option<&Found> {
        self.found.as_ref()
    }

    /// Clear: what is typed is wiped and the check starts again.
    pub(crate) fn clear(&mut self, on_keys: bool) {
        if let Some((of, check)) = self.check.take() {
            let count = check.count();
            self.open_check(of, count, on_keys);
        }
    }

    /// A key typed into the check of `of`: whether the copy now matches. The words are compared
    /// once the last is taken, a passphrase at Enter; the key's words or passphrase stay in the
    /// key store, which says only whether they match.
    pub(crate) fn key(&mut self, of: Of, key: Key, place: Option<usize>, cx: &Ctx<'_>) -> bool {
        let Some(check) = self.check_mut(of) else {
            return false;
        };
        match check.key(key, cx) {
            Typed::Nothing => false,
            Typed::Close => {
                self.check = None;
                false
            }
            Typed::Compare | Typed::Words => self.compare(of, place, cx),
        }
    }

    /// Compares the check of `of` with the key at `place`: a match wipes what was typed and
    /// says so; words that differ keep the words before the first that differs, and a passphrase
    /// that differs is wiped.
    pub(crate) fn compare(&mut self, of: Of, place: Option<usize>, cx: &Ctx<'_>) -> bool {
        let Some(place) = place else {
            return false;
        };
        let keys = cx.view.session.keys();
        let Some(check) = self.check_mut(of) else {
            return false;
        };
        let found = match of {
            Of::Words(_) => {
                if check.taken() < check.count() {
                    return false;
                }
                let Some(grid) = check.grid_mut() else {
                    return false;
                };
                let Ok(typed) = grid.take_indices() else {
                    return false;
                };
                match keys.words_match(cx.compute, place, typed.as_slice()) {
                    Some(CopyCheck::Matches) => Found::Matches,
                    Some(CopyCheck::WrongWord(k) | CopyCheck::AnotherSeed(k)) => {
                        let line = Text::fill(EN.copy_check_word_differs, &[Text::num(k as u64).as_str()]);
                        check.wrong(k, line.clone(), cx);
                        self.found = Some(Found::Differs(line));
                        return false;
                    }
                    None => return false,
                }
            }
            Of::Passphrase(_) => {
                let typed = check.whole();
                if typed.is_empty() {
                    return false;
                }
                if keys.passphrase_matches(place, typed.as_str()) {
                    Found::Matches
                } else {
                    Found::Differs(Text::of(EN.copy_check_passphrase_differs))
                }
            }
        };
        // Matched or not, a passphrase typed is wiped; matched words are too.
        let matched = found == Found::Matches;
        if matched || matches!(of, Of::Passphrase(_)) {
            self.check = None;
        }
        self.found = Some(found);
        matched
    }
}

impl AtLock for Copy {
    fn holds(&self) -> Holds {
        let typed = self.check.as_ref().is_some_and(|(_, c)| c.holds_any());
        Holds::secret(self.shown.is_some() || typed)
    }

    /// The idle warning's Hide and a step change: what is on show goes; what is typed stays.
    fn hide(&mut self) {
        self.shown = None;
        if let Some((_, c)) = self.check.as_mut() {
            AtLock::hide(c);
        }
    }

    fn at_lock(&mut self) {
        self.put_away();
    }

    fn stick_arrived(&mut self) {
        if let Some((_, c)) = self.check.as_mut() {
            AtLock::stick_arrived(c);
        }
    }
}

impl crate::BackUp {
    /// The copy item whose card is open, if one is.
    pub(crate) fn open_copy(&self) -> Option<Of> {
        self.open_row()
            .and_then(|n| self.rows().get(n))
            .and_then(|r| Of::item(r.item))
    }

    /// Where the key of `of`'s seed is in the key store, if it is loaded.
    pub(crate) fn copy_place(&self, of: Of, view: &faraday_kernel::View<'_>) -> Option<usize> {
        self.fingerprint_of(of.seed())
            .and_then(|fp| view.session.keys().position(fp))
    }

    /// How many words the seed of `of` has, none where its key is not loaded or has no words.
    pub(crate) fn copy_words(&self, of: Of, view: &faraday_kernel::View<'_>) -> usize {
        self.fingerprint_of(of.seed())
            .and_then(|fp| view.session.keys().find(fp))
            .and_then(|k| k.word_count)
            .map_or(0, usize::from)
    }

    /// The open copy item's Continue while it is not done: Check my copy opens the typed check; on
    /// a passphrase's check it compares (as Enter does). A match marks the item done.
    pub(crate) fn copy_forward(&mut self, of: Of, cx: &Ctx<'_>) {
        if self.copy().check(of).is_none() {
            let count = self.copy_words(of, &cx.view);
            self.copy_mut().open_check(of, count, false);
            return;
        }
        let place = self.copy_place(of, &cx.view);
        if self.copy_mut().compare(of, place, cx) {
            self.copy_matched(of);
        }
    }

    /// The copy of `of` matched: the item's mark, which only a match sets.
    pub(crate) fn copy_matched(&mut self, of: Of) {
        let marks = self.marks_mut();
        let (list, seed) = match of {
            Of::Words(i) => (&mut marks.copied, i),
            Of::Passphrase(i) => (&mut marks.phrased, i),
        };
        if !list.contains(&seed) {
            list.push(seed);
        }
        self.remark();
    }

    /// A key typed into the open copy item's check.
    pub(crate) fn copy_key(&mut self, key: Key, cx: &Ctx<'_>) {
        let Some(of) = self.open_copy() else {
            return;
        };
        let place = self.copy_place(of, &cx.view);
        if self.copy_mut().key(of, key, place, cx) {
            self.copy_matched(of);
        }
    }

    /// A press on the open check's word grid.
    pub(crate) fn copy_grid(&mut self, msg: faraday_word_grid::Msg, cx: &Ctx<'_>) {
        let Some(of) = self.open_copy() else {
            return;
        };
        if let Some(grid) = self.copy_mut().check_mut(of).and_then(WordCheck::grid_mut) {
            let _ = faraday_word_grid::update(grid, msg, cx);
        }
        // A candidate picked can take the last word.
        let place = self.copy_place(of, &cx.view);
        if matches!(of, Of::Words(_)) && self.copy_mut().compare(of, place, cx) {
            self.copy_matched(of);
        }
    }
}

impl crate::BackUp {
    /// Whether `item` is the open copy item, not done, whose Continue is its next action (Check
    /// my copy, or a passphrase's Compare).
    pub(crate) fn copy_onward(&self, item: Item) -> bool {
        let Some(of) = Of::item(item) else {
            return false;
        };
        let done = self
            .index_of(item)
            .and_then(|n| self.rows().get(n))
            .is_some_and(|r| r.done);
        !done
            && !(matches!(of, Of::Words(_)) && self.copy().check(of).is_some())
            && self.open_copy() == Some(of)
    }
}
