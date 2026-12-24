//! The bodies of the copy items, a seed copied by hand and a passphrase on paper
//! (`docs/WALLETS.md` §13, "A copy by hand is checked by its form"): **Show the seed** (or the
//! passphrase), and **Show the SeedQR** where the plan copies one, each behind the device check
//! through the kernel's reveal part, then **Check my copy**, typed back whole and compared, or
//! **Scan my copy**.
//!
//! What is on show leaves `faraday-keys` only through its named reveal (`Reveal::CopyByHand`,
//! `Reveal::Passphrase`, `Reveal::SeedQr`), copied once at the device check's answer to the
//! reveal part's own ask into a wiping text (or a held code), lent to the drawing only while the
//! part holds it open, and dropped when it is hidden, when the check opens, at a scan, when the
//! item closes (left, another opened, or closed by a rebuild), at the idle warning and at a lock. The typed check is the copy-check part's; what is typed is wiped on a match, a
//! mismatch of a passphrase, Clear, Show, leaving the item and a lock.

use faraday_copy_check::{Typed, WordCheck};
use faraday_kernel::reveal::{Answer, Reveal as Part};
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
    /// Part `.1` of seed `.0`'s Seed XOR set, written on paper: never shown through this, only
    /// typed back.
    Part(usize, usize),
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
            Of::Words(i) | Of::Passphrase(i) | Of::Part(i, _) => i,
        }
    }
}

/// What the last comparison found, as the card says it. What it says of a copy being typed goes once
/// the copy is typed on or changed, not at a Space after the last word, which is taken at its last
/// letter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Found {
    /// The copy matches.
    Matches,
    /// The copy differs, as the line says.
    Differs(Text),
    /// The words typed are not a copy to compare yet, as the line says: a box is empty, or its
    /// word is on no list.
    Refused(Text),
}

/// What a copy item shows through the reveal part, each behind its own device check: seed `i`'s
/// words or passphrase, or seed `i`'s SeedQR.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shows {
    /// The seed's words, or its passphrase.
    Text(Of),
    /// The seed's SeedQR, to copy square by square.
    SeedQr(usize),
}

/// The open copy item's state: the reveal part (the ask out and what is open), what is on show
/// and the typed check.
pub(crate) struct Copy {
    /// The reveal part: what the device check was asked to show, and what it opened.
    reveal: Part<Shows>,
    /// What is on show, copied from the key store at the device check's answer: wiping.
    shown: Option<(Of, SecretText)>,
    /// The typed check, while it is open.
    check: Option<(Of, WordCheck)>,
    /// What the last comparison found.
    found: Option<Found>,
    /// The SeedQR on show, made at the device check's answer: wiped as it closes; boxed, as a code
    /// is some kilobytes and the flow's state moves whole.
    qr: Option<Box<faraday_keys::Held<faraday_codec::qr::QrMatrix>>>,
    /// The SeedQR is the Compact one.
    compact: bool,
    /// The grid is marked by rows rather than blocks.
    rows: bool,
    /// The block (or row) marked.
    pin: usize,
    /// A match of a seed whose checked form the plan keeps at more than one place: the seed, the
    /// form and those places, until **Which copy was this?** is answered.
    which: Option<(usize, faraday_plan::What, Vec<usize>)>,
    /// The copy just matched and known by its place, to be dated in the plan's notes: the place
    /// and the form. Taken by the update that set it.
    dated: Option<(usize, faraday_plan::What)>,
    /// The typed check open is of an Electrum key's words or extension (`docs/KEY-FORMS.md`
    /// §8.4), so Clear opens the same kind again.
    electrum: bool,
}

impl Default for Copy {
    fn default() -> Copy {
        Copy {
            reveal: Part::new(0),
            shown: None,
            check: None,
            found: None,
            qr: None,
            compact: false,
            rows: false,
            pin: 0,
            which: None,
            dated: None,
            electrum: false,
        }
    }
}

impl Copy {
    /// Everything shown, asked and typed is wiped: the item closed or another opened. The reveal
    /// part drops its ask but keeps its count, so no later ask has an earlier one's gate.
    pub(crate) fn put_away(&mut self) {
        let mut reveal = core::mem::replace(&mut self.reveal, Part::new(0));
        reveal.forget();
        *self = Copy {
            reveal,
            ..Copy::default()
        };
    }

    /// Off the screen: the reveal part closes and what it showed is dropped; the ask out stays
    /// (the device check's own sheet hides the page while it asks).
    fn close(&mut self) {
        self.reveal.hide();
        self.shown = None;
        self.qr = None;
    }

    /// The reveal part, which the drawing reads.
    pub(crate) fn reveal(&self) -> &Part<Shows> {
        &self.reveal
    }

    /// A press on Show (or Hide) of `k`: open, it closes and what it showed goes; otherwise the
    /// device check is asked, under the gate returned, and the check typed so far is wiped (Show
    /// ends a check, as the copy is not checked against the screen).
    pub(crate) fn press_show(&mut self, k: Shows) -> Option<Gate> {
        // The SeedQR is a code: every other secret goes off the screen before it shows.
        let asked = match k {
            Shows::Text(_) => self.reveal.press(k),
            Shows::SeedQr(_) => self.reveal.press_code(k),
        };
        let Some(gate) = asked else {
            match k {
                Shows::Text(_) => self.shown = None,
                Shows::SeedQr(_) => self.qr = None,
            }
            return None;
        };
        self.which = None;
        self.check = None;
        self.found = None;
        Some(gate)
    }

    /// The device check answered: what it opens, where it is still the open item's (`open`) and
    /// the key is loaded at `place`, is copied out of the key store through its named reveal; the
    /// SeedQR where the plan copies the seed as one (`seedqr`). Anything else opens nothing.
    pub(crate) fn revealed(
        &mut self,
        a: Answer,
        open: Option<Of>,
        place: Option<usize>,
        seedqr: bool,
        cx: &Ctx<'_>,
    ) {
        let Some(k) = self.reveal.answer(a) else {
            return;
        };
        let keys = cx.view.session.keys();
        match (k, place) {
            (Shows::Text(of), Some(place)) if open == Some(of) => {
                // An Electrum key's words and extension leave only as a paper form, which a copy
                // by hand is (`docs/KEY-FORMS.md` §8.3).
                let text = match (of, keys.electrum_type(place).is_some()) {
                    (Of::Words(_), true) => keys.electrum_words(place, Reveal::PaperForm),
                    (Of::Passphrase(_), true) => keys.electrum_extension(place, Reveal::PaperForm),
                    (Of::Words(_), false) => keys.reveal(place, Reveal::CopyByHand),
                    (Of::Passphrase(_), false) => keys.reveal(place, Reveal::Passphrase),
                    // A part is no text of the key's: the split alone lends it.
                    (Of::Part(..), _) => return self.close(),
                };
                if !text.is_empty() {
                    self.shown = Some((of, SecretText::of(&text)));
                }
            }
            (Shows::SeedQr(i), Some(place)) if open == Some(Of::Words(i)) && seedqr => {
                self.pin = 0;
                self.qr = keys
                    .seedqr_matrix(cx.compute, place, self.compact, Reveal::SeedQr)
                    .map(|(m, _)| Box::new(m));
            }
            _ => {}
        }
        let lent = match k {
            Shows::Text(_) => self.shown.is_some(),
            Shows::SeedQr(_) => self.qr.is_some(),
        };
        if !lent {
            self.close();
        }
    }

    /// The SeedQR on show beside the words.
    pub(crate) fn qr(&self) -> Option<&faraday_codec::qr::QrMatrix> {
        self.qr.as_deref().map(std::ops::Deref::deref)
    }

    /// Whether the SeedQR is the Compact one.
    pub(crate) fn compact(&self) -> bool {
        self.compact
    }

    /// Whether the grid is marked by rows.
    pub(crate) fn rows(&self) -> bool {
        self.rows
    }

    /// The block (or row) marked.
    pub(crate) fn pin(&self) -> usize {
        self.pin
    }

    /// Standard or Compact SeedQR: a code on show is made again in the form chosen, from the
    /// first block.
    pub(crate) fn set_compact(&mut self, compact: bool, place: Option<usize>, cx: &Ctx<'_>) {
        if self.compact == compact {
            return;
        }
        self.compact = compact;
        self.pin = 0;
        if self.qr.take().is_some()
            && let Some(place) = place
        {
            self.qr = cx
                .view
                .session
                .keys()
                .seedqr_matrix(cx.compute, place, compact, Reveal::SeedQr)
                .map(|(m, _)| Box::new(m));
        }
    }

    /// The block (or row) marked: `at`, kept within the code's blocks (rows).
    pub(crate) fn mark(&mut self, at: usize) {
        let Some(n) = self.qr().map(faraday_codec::qr::QrMatrix::size) else {
            return;
        };
        let count = if self.rows {
            n
        } else {
            faraday_organisms::qr_grid::copy_blocks(n).pow(2)
        };
        self.pin = at.min(count.saturating_sub(1));
    }

    /// Marked by rows (`true`) or by blocks, from the first.
    pub(crate) fn mark_rows(&mut self, rows: bool) {
        self.rows = rows;
        self.pin = 0;
    }

    /// The match that asks **Which copy was this?**: the seed, the form and the places to name.
    pub(crate) fn which(&self) -> Option<&(usize, faraday_plan::What, Vec<usize>)> {
        self.which.as_ref()
    }

    /// A match of seed `seed` in the form `what`, which the plan keeps at `places`: the one place
    /// is the copy matched, to be dated; at more than one, which copy it was is asked first. A
    /// question still open was for an earlier match, which is not dated.
    pub(crate) fn ask_which(&mut self, seed: usize, what: faraday_plan::What, places: Vec<usize>) {
        self.which = None;
        match places[..] {
            [] => {}
            [p] => self.dated = Some((p, what)),
            _ => self.which = Some((seed, what, places)),
        }
    }

    /// The copy matched to be dated, taken: its place and form.
    pub(crate) fn take_dated(&mut self) -> Option<(usize, faraday_plan::What)> {
        self.dated.take()
    }

    /// **Which copy was this?** answered, or no longer asked.
    pub(crate) fn answered(&mut self) {
        self.which = None;
    }

    /// The drawn SeedQR read by the camera, its code's bytes (a Standard SeedQR's digits or a
    /// Compact SeedQR's entropy), compared word by word with the key at `place` in the key store:
    /// what it found. What is on show goes first. A read that is no SeedQR is no match.
    pub(crate) fn scanned(&mut self, code: &[u8], place: usize, cx: &Ctx<'_>) -> Found {
        self.reveal.forget();
        self.shown = None;
        self.qr = None;
        self.check = None;
        use faraday_copy_check::Scanned;
        let found = match faraday_copy_check::scanned(code, place, cx) {
            Scanned::Matches => Found::Matches,
            Scanned::WrongWord(k) => Found::Differs(Text::fill(
                EN.copy_check_word_differs,
                &[Text::num(k as u64).as_str()],
            )),
            // A whole seed of its own, not this one copied wrong: no word of either is named.
            Scanned::AnotherSeed => Found::Differs(Text::of(EN.read_another_seed)),
            Scanned::NotSeedQr => Found::Differs(Text::of(EN.copy_scanned_not_seedqr)),
        };
        self.found = Some(found.clone());
        found
    }

    /// Keep the words only: the SeedQR on show goes with the form.
    pub(crate) fn drop_qr(&mut self) {
        self.reveal.hide();
        self.shown = None;
        self.qr = None;
        self.pin = 0;
        self.found = None;
    }

    /// What is on show for `of`, lent only while the reveal part holds it open.
    pub(crate) fn shown(&self, of: Of) -> Option<&str> {
        self.shown
            .as_ref()
            .filter(|(o, _)| *o == of && self.reveal.is_open(Shows::Text(of)))
            .map(|(_, t)| t.as_str())
    }

    /// Opens the typed check of `of`, for a seed of `count` words, an Electrum key's where
    /// `electrum` (its words on the English list, its extension in the pass field's Electrum
    /// kind): the seed is hidden first.
    pub(crate) fn open_check(&mut self, of: Of, count: usize, electrum: bool) {
        self.reveal.forget();
        self.shown = None;
        self.qr = None;
        self.found = None;
        self.which = None;
        let check = match (of, electrum) {
            (Of::Words(_), false) | (Of::Part(..), _) => WordCheck::words(count),
            (Of::Words(_), true) => WordCheck::electrum_words(count),
            (Of::Passphrase(_), false) => WordCheck::passphrase(),
            (Of::Passphrase(_), true) => WordCheck::electrum_extension(),
        };
        self.electrum = electrum;
        self.check = Some((of, check));
    }

    /// The typed check of `of`, while it is open.
    pub(crate) fn check(&self, of: Of) -> Option<&WordCheck> {
        self.check
            .as_ref()
            .filter(|(o, _)| *o == of)
            .map(|(_, c)| c)
    }

    pub(crate) fn check_mut(&mut self, of: Of) -> Option<&mut WordCheck> {
        self.check
            .as_mut()
            .filter(|(o, _)| *o == of)
            .map(|(_, c)| c)
    }

    /// The Seed XOR part whose typed check is open, if one is.
    pub(crate) fn part(&self) -> Option<Of> {
        let (of, _) = self.check.as_ref()?;
        matches!(of, Of::Part(..)).then_some(*of)
    }

    /// The words typed of the part whose check is open, each a word of the English list; `None`,
    /// and said, where one is on no list.
    pub(crate) fn part_words(&mut self) -> Option<faraday_word_grid::Indices> {
        let (Of::Part(..), check) = self.check.as_mut()? else {
            return None;
        };
        match check.grid_mut()?.take_indices() {
            Ok(typed) => Some(typed),
            Err(fault) => {
                self.found = Some(Found::Refused(faraday_present::word_fault(fault)));
                None
            }
        }
    }

    /// The part typed differs from word `k` on, as `line` says: the words before it stay.
    pub(crate) fn part_differs(&mut self, k: usize, line: Text, cx: &Ctx<'_>) {
        if let Some((_, check)) = self.check.as_mut() {
            check.wrong(k, line.clone(), cx);
        }
        self.found = Some(Found::Differs(line));
    }

    /// The check closes, what was typed wiped: the part matched, as its row says.
    pub(crate) fn part_done(&mut self) {
        self.check = None;
        self.found = None;
    }

    /// What the last comparison found.
    pub(crate) fn found(&self) -> Option<&Found> {
        self.found.as_ref()
    }

    /// Clear: what is typed is wiped and the check starts again.
    pub(crate) fn clear(&mut self) {
        if let Some((of, check)) = self.check.take() {
            let count = check.count();
            self.open_check(of, count, self.electrum);
        }
    }

    /// A key typed into the check of `of`: whether the copy now matches. The words are compared
    /// once the last is taken, a passphrase at Enter; the key's words or passphrase stay in the
    /// key store, which says only whether they match.
    pub(crate) fn key(&mut self, of: Of, key: Key, place: Option<usize>, cx: &Ctx<'_>) -> bool {
        let types = match key {
            Key::Char(c) => !c.is_whitespace(),
            Key::Backspace | Key::Delete => true,
            _ => false,
        };
        if types {
            self.found = None;
        }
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
        if matches!(self.found, Some(Found::Refused(_))) {
            self.found = None;
        }
        let keys = cx.view.session.keys();
        let electrum = self.electrum;
        let Some(check) = self.check_mut(of) else {
            return false;
        };
        let found = match of {
            // A part is compared by the flow, which holds the parts or their fingerprints
            // (`part_typed`): here only whether every word is in.
            Of::Part(..) => return check.taken() >= check.count(),
            Of::Words(_) => {
                if check.taken() < check.count() {
                    return false;
                }
                let Some(grid) = check.grid_mut() else {
                    return false;
                };
                let typed = match grid.take_indices() {
                    Ok(typed) => typed,
                    // Said, with every word kept: the box named is put right and compared again.
                    Err(fault) => {
                        self.found = Some(Found::Refused(faraday_present::word_fault(fault)));
                        return false;
                    }
                };
                let read = if electrum {
                    faraday_copy_check::electrum_words_match(keys, place, &typed)
                } else {
                    keys.words_match(cx.compute, place, typed.as_slice())
                };
                match read {
                    Some(CopyCheck::Matches) => Found::Matches,
                    Some(CopyCheck::WrongWord(k) | CopyCheck::AnotherSeed(k)) => {
                        let line =
                            Text::fill(EN.copy_check_word_differs, &[Text::num(k as u64).as_str()]);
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
                let matches = if electrum {
                    faraday_copy_check::electrum_extension_matches(keys, place, check)
                        .unwrap_or(false)
                } else {
                    keys.passphrase_matches(place, typed.as_str())
                };
                if matches {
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
        Holds::secret(self.shown.is_some() || self.qr.is_some() || typed)
    }

    /// The idle warning's Hide and a step change: what is on show goes; what is typed stays.
    fn hide(&mut self) {
        self.close();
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
        let item = self.open_row().and_then(|n| self.rows().get(n))?.item;
        self.copy().part().or_else(|| Of::item(item))
    }

    /// Where the key of `of`'s seed is in the key store, if it is loaded.
    pub(crate) fn copy_place(&self, of: Of, view: &faraday_kernel::View<'_>) -> Option<usize> {
        self.fingerprint_of(of.seed())
            .and_then(|fp| view.session.keys().position(fp))
    }

    /// How many words the seed of `of` has, BIP-39's or Electrum's, none where its key is not
    /// loaded or has no words.
    pub(crate) fn copy_words(&self, of: Of, view: &faraday_kernel::View<'_>) -> usize {
        let keys = view.session.keys();
        let Some(place) = self.copy_place(of, view) else {
            return 0;
        };
        keys.electrum_word_count(place).unwrap_or_else(|| {
            keys.info(place)
                .and_then(|k| k.word_count)
                .map_or(0, usize::from)
        })
    }

    /// Whether the key of `of`'s seed is an Electrum seed's (`docs/KEY-FORMS.md` §8.4).
    pub(crate) fn copy_electrum(&self, of: Of, view: &faraday_kernel::View<'_>) -> bool {
        self.copy_place(of, view)
            .is_some_and(|place| view.session.keys().electrum_type(place).is_some())
    }

    /// The open copy item's Continue while it is not done: Check my copy opens the typed check; on
    /// a passphrase's check it compares (as Enter does). A match marks the item done.
    pub(crate) fn copy_forward(&mut self, of: Of, cx: &Ctx<'_>) {
        if self.copy().check(of).is_none() {
            let count = self.copy_words(of, &cx.view);
            let electrum = self.copy_electrum(of, &cx.view);
            self.copy_mut().open_check(of, count, electrum);
            return;
        }
        let place = self.copy_place(of, &cx.view);
        if self.copy_mut().compare(of, place, cx) {
            self.copy_whole(of, cx);
        }
    }

    /// What was typed into the check of `of` is whole: a copy that matched, or a part to compare.
    fn copy_whole(&mut self, of: Of, cx: &Ctx<'_>) {
        match of {
            Of::Part(seed, j) => self.part_typed(seed, j, cx),
            Of::Words(_) | Of::Passphrase(_) => self.copy_matched(of, &cx.view),
        }
    }

    /// The typed check of `of` matched. A passphrase's item is done; a seed's words are marked
    /// typed, and its item is done once every form the plan copies it in has matched.
    pub(crate) fn copy_matched(&mut self, of: Of, view: &faraday_kernel::View<'_>) {
        match of {
            Of::Passphrase(i) => {
                let marks = self.marks_mut();
                if !marks.phrased.contains(&i) {
                    marks.phrased.push(i);
                }
                self.remark();
            }
            Of::Words(i) => {
                let marks = self.marks_mut();
                if !marks.typed.contains(&i) {
                    marks.typed.push(i);
                }
                let words = self.shape().words(i);
                self.copy_settle(of, view, words);
            }
            Of::Part(i, j) => {
                let marks = self.marks_mut();
                if !marks.parts.contains(&(i, j)) {
                    marks.parts.push((i, j));
                }
                self.copy_settle(of, view, faraday_plan::What::xor_part(i, j));
            }
        }
    }

    /// Seed `of`'s copies after a match of the form `what`: the checklist reads its done mark
    /// against what the plan now asks ([`crate::checklist::done`]); and where the plan keeps
    /// `what` at more than one place, **Which copy was this?** is asked.
    fn copy_settle(&mut self, of: Of, view: &faraday_kernel::View<'_>, what: faraday_plan::What) {
        self.recheck_copies(view);
        self.remark();
        let places = self.copy_places(what);
        self.copy_mut().ask_which(of.seed(), what, places);
    }

    /// The places of the plan's map that keep `what`.
    pub(crate) fn copy_places(&self, what: faraday_plan::What) -> Vec<usize> {
        self.mapped()
            .map(|m| {
                m.map
                    .iter()
                    .filter_map(|s| match s.at {
                        faraday_plan::At::Place(p) if s.holds.iter().any(|(w, _)| *w == what) => {
                            Some(p)
                        }
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The forms seed `of`'s copies take on the plan's map: a passphrase has none of its own.
    pub(crate) fn copy_forms(&self, of: Of) -> faraday_plan::CopyForms {
        match of {
            Of::Words(i) => self
                .mapped()
                .map(|m| faraday_plan::copy_forms_on(m, i))
                .unwrap_or_default(),
            Of::Passphrase(_) | Of::Part(..) => faraday_plan::CopyForms::default(),
        }
    }

    /// Whether `of`'s key is loaded in the English word list, the one SeedQR has.
    pub(crate) fn copy_english(&self, of: Of, view: &faraday_kernel::View<'_>) -> bool {
        self.fingerprint_of(of.seed())
            .and_then(|fp| view.session.keys().find(fp))
            .is_some_and(|k| k.language == faraday_bip::bip39::Language::English)
    }

    /// Whether the open seed's SeedQR is drawn beside its words: the plan copies it as one and
    /// its words are English.
    pub(crate) fn copy_seedqr(&self, of: Of, view: &faraday_kernel::View<'_>) -> bool {
        self.copy_forms(of).seedqr && self.copy_english(of, view)
    }

    /// What checking `of`'s copies asks for: a SeedQR copy is scanned where a camera is listed
    /// and its words are English, else checked by its typed words.
    pub(crate) fn copy_checks(
        &self,
        of: Of,
        view: &faraday_kernel::View<'_>,
    ) -> faraday_plan::CopyChecks {
        self.copy_forms(of)
            .checks(!view.facts.cameras.is_empty(), self.copy_english(of, view))
    }

    /// Whether **Scan my copy** is offered on the open item: its seed's SeedQR copy is checked
    /// by a scan, not matched yet.
    pub(crate) fn copy_scan_offered(&self, view: &faraday_kernel::View<'_>) -> bool {
        self.open_copy().is_some_and(|of| {
            matches!(of, Of::Words(_))
                && self.copy_checks(of, view).scan
                && !self.marks().scanned.contains(&of.seed())
        })
    }

    /// The camera read the open seed's drawn SeedQR, `code` the code's bytes (text or not): a match
    /// marks it scanned; a read that does not match is counted, and names the first word that
    /// differs.
    pub(crate) fn copy_scanned(&mut self, code: &[u8], cx: &Ctx<'_>) {
        let Some(of @ Of::Words(i)) = self.open_copy() else {
            return;
        };
        if !self.copy_scan_offered(&cx.view) {
            return;
        }
        let Some(place) = self.copy_place(of, &cx.view) else {
            return;
        };
        match self.copy_mut().scanned(code, place, cx) {
            Found::Matches => {
                if !self.marks().scanned.contains(&i) {
                    self.marks_mut().scanned.push(i);
                }
                self.copy_settle(of, &cx.view, faraday_plan::What::seed_qr(i));
            }
            Found::Differs(_) | Found::Refused(_) => {
                let marks = self.marks_mut();
                match marks.misses.iter_mut().find(|(s, _)| *s == i) {
                    Some((_, n)) => *n = n.saturating_add(1),
                    None => marks.misses.push((i, 1)),
                }
            }
        }
    }

    /// The scans of seed `i`'s drawn SeedQR that did not match.
    pub(crate) fn copy_misses(&self, i: usize) -> u8 {
        self.marks()
            .misses
            .iter()
            .find(|(s, _)| *s == i)
            .map_or(0, |(_, n)| *n)
    }

    /// **Keep the words only**: the open seed's SeedQR copies become its words on the plan, the
    /// grid drawn so far kept on the map drawn in part; the SeedQR on show goes. The plan so
    /// changed is saved again by `own`, as every change after Make the checklist is.
    pub(crate) fn copy_keep_words(&mut self, cx: &Ctx<'_>) {
        let Some(of @ Of::Words(i)) = self.open_copy() else {
            return;
        };
        if !self.copy_forms(of).seedqr {
            return;
        }
        let answers = faraday_plan::keep_words(self.shape(), self.answers(), i);
        self.copy_mut().drop_qr();
        self.set_answers(answers, cx);
        if let Some(n) = self.index_of(Item::Copy(i)) {
            self.set_open(Some(n));
        }
    }

    /// **Which copy was this?** answered with place `p`: recorded with the seed's checks, and that
    /// copy is the one dated.
    pub(crate) fn copy_which(&mut self, p: usize) {
        let Some((seed, what, places)) = self.copy().which().cloned() else {
            return;
        };
        if !places.contains(&p) {
            return;
        }
        let marks = self.marks_mut();
        marks.which.retain(|&(s, _)| s != seed);
        marks.which.push((seed, p));
        self.copy_mut().answered();
        self.copy_mut().dated = Some((p, what));
    }

    /// A key typed into the open copy item's check.
    pub(crate) fn copy_key(&mut self, key: Key, cx: &Ctx<'_>) {
        let Some(of) = self.open_copy() else {
            return;
        };
        let place = self.copy_place(of, &cx.view);
        if self.copy_mut().key(of, key, place, cx) {
            self.copy_whole(of, cx);
        }
    }

    /// A press on the open check's word grid.
    pub(crate) fn copy_grid(&mut self, msg: faraday_word_grid::Msg, cx: &Ctx<'_>) {
        let Some(of) = self.open_copy() else {
            return;
        };
        self.copy_mut().found = None;
        if let Some(grid) = self.copy_mut().check_mut(of).and_then(WordCheck::grid_mut) {
            let _ = faraday_word_grid::update(grid, msg, cx);
        }
        // A candidate picked can take the last word.
        let place = self.copy_place(of, &cx.view);
        if !matches!(of, Of::Passphrase(_)) && self.copy_mut().compare(of, place, cx) {
            self.copy_whole(of, cx);
        }
    }
}

impl crate::BackUp {
    /// Where **Keep the words only** stands on the open copy item: on its card while its seed's
    /// SeedQR copy has had fewer than [`faraday_copy_check::MISSES`] scans without a match, at
    /// its foot beside Check my copy from then on, and nowhere once the item is done or the seed
    /// has no SeedQR copy.
    pub(crate) fn keep_words_at(&self) -> Option<KeepAt> {
        let of @ Of::Words(i) = self.open_copy()? else {
            return None;
        };
        let done = self
            .index_of(Item::Copy(i))
            .and_then(|n| self.rows().get(n))
            .is_none_or(|r| r.done);
        if done || !self.copy_forms(of).seedqr {
            return None;
        }
        Some(if self.copy_misses(i) >= faraday_copy_check::MISSES {
            KeepAt::Foot
        } else {
            KeepAt::Card
        })
    }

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

/// Where **Keep the words only** stands on a copy item ([`crate::BackUp::keep_words_at`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeepAt {
    /// On the item's card, among its own presses.
    Card,
    /// At the step's foot beside Check my copy, after the scans without a match.
    Foot,
}

/// Today as the plan's notes keep a date, `YYYY-MM-DD`: the person's local day, the clock moved by
/// the time zone (minutes east of UTC), as the backups list dates a check; empty while the clock
/// is not checked, a date kept being a checked one.
pub(crate) fn today(clock: &faraday_kernel::Clock, zone_min: Option<i16>) -> Text {
    let Some(unix) = clock.checked() else {
        return Text::new();
    };
    let local = i64::try_from(unix)
        .unwrap_or(i64::MAX)
        .saturating_add(i64::from(zone_min.unwrap_or(0)) * 60);
    let (y, m, d) = faraday_crypto::date::civil_from_days(local.div_euclid(86_400));
    Text::of(&format!("{y:04}-{m:02}-{d:02}"))
}
