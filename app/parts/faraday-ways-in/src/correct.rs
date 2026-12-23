//! Codex32 error correction, the tick off by default (`docs/CODEX32.md` §8.4, F94): the tick
//! **Suggest corrections**, the proposal box by box, the re-entry from the paper, and the marks
//! a corrected string and its key carry (`main`'s `codex32_correct/mod.rs`).
//!
//! [`Correction`] is the whole of it, held by the form a codex32 string is typed on (Add a
//! key's codex32 form): the form owns one, fresh (the tick off) whenever it opens, and calls it
//! through the interface below. It holds no key and loads nothing: the
//! decoder (`faraday_bip::codex32::correct`) proposes, a person confirms, and what the form is
//! handed back ([`Taken`]) goes in through `Codex32::parse` like any string typed.
//!
//! The flow, with the tick on:
//!
//! 1. The form offers a string that does not parse ([`Correction::offer`]): one decode. A
//!    refusal is kept and drawn as its own line, with **Check the boxes**, which hands the entry
//!    back for editing ([`Outcome::Edit`]).
//! 2. A proposal is never applied. A run of more than eight unreadable boxes first shows its
//!    caution ([`Step::Caution`]); then the pairs, "Box 17 · q → p", four to a page, every page
//!    seen before a way on is offered ([`Step::Pairs`]).
//! 3. **I mistyped**: the changed boxes are cleared, every other box is locked, and the person
//!    types the changed boxes again from the paper ([`Step::Retype`]); only an exact match is
//!    taken, marked [`Mark::Corrected`]. **The paper is damaged**: the pairs as repairs to write
//!    on the paper ([`Step::Repairs`]), then the same re-entry, marked [`Mark::Repaired`].
//!    **Unreadable on the paper**, offered only where every changed box was marked `?`: a
//!    caution ([`Step::FromChecksum`]), then the proposal as it is, marked [`Mark::Repaired`].
//!
//! Every string held (the proposal, its text, the boxes typed again, the lines drawn of them)
//! wipes on drop and nothing here is `Clone` or `Debug`. A typed character reaches the correction
//! only as a `Key`, which the form's message withholds. `faraday-present`'s `correction` draws it.

use faraday_bip::codex32::{
    Codex32, Codex32Ascii, Edit, MAX_EDITS, MAX_STRING_LEN, Proposal, Refusal as Decoded, correct,
};
use faraday_crypto::Zeroize;
use faraday_crypto::work::Compute;
use faraday_kernel::session::Mark;
use faraday_kernel::{AtLock, Holds, Public, plain_at_lock};
use faraday_port::event::Key;
use faraday_text::secret::SecretText;

/// The pairs on one page of a proposal (§8.4: "four to a page").
pub const PAIRS_PER_PAGE: usize = 4;

/// The longest run of unreadable boxes the regular checksum fills.
const RUN: usize = 13;
/// The longest the long checksum of a 127-character string fills.
const RUN_LONG: usize = 15;

/// Where a shown proposal is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// A run of more than eight unreadable boxes: "This assumes every
    /// other box is right", before the pairs.
    Caution,
    /// "Possible correction": the pairs, a page at a time.
    Pairs,
    /// The paper is damaged: the pairs as repairs to write on it.
    Repairs,
    /// The changed boxes typed again from the paper.
    Retype,
    /// Unreadable on the paper: the caution before the proposal is taken
    /// as it is.
    FromChecksum,
}

/// A press on the correction's screens.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Press {
    /// The tick, **Suggest corrections**.
    Tick,
    /// **Continue**: past the run's caution, or past the repairs to the
    /// re-entry.
    Continue,
    /// The proposal's previous page.
    Previous,
    /// The proposal's next page.
    Next,
    /// **I mistyped**: the paper is right.
    Mistyped,
    /// **The paper is damaged**.
    Damaged,
    /// **Unreadable on the paper**.
    Unreadable,
    /// **Take the correction**, after the caution of Unreadable.
    Take,
    /// **Check the boxes**: the entry back, as typed, for editing.
    CheckBoxes,
    /// A press on the re-entry's group of four boxes, the one from 0 in
    /// the string: the caret goes to the group's first box that is typed
    /// again, and stays where it is when the group has none. A press
    /// carries no position within the group (`docs/TEXT-CURSOR.md`).
    Group(u8),
}

/// What the form does after a press or a key.
pub enum Outcome {
    /// Nothing: the correction's screen stays, or nothing changed.
    Stay,
    /// The correction's screen closed with the entry as it was typed,
    /// kept for editing.
    Edit,
    /// A string to take in place of the one typed, and its mark: the
    /// form reads it with `Codex32::parse` as it reads a string typed,
    /// and, once it is in, calls [`Correction::note`].
    Take(Taken),
}

/// A correction the person confirmed: the string, lowercase, and its
/// mark. Wiped on drop (its string is).
pub struct Taken {
    text: Codex32Ascii,
    mark: Mark,
}

impl Taken {
    /// The string.
    pub fn text(&self) -> &str {
        self.text.as_str()
    }

    /// How it was confirmed.
    pub fn mark(&self) -> Mark {
        self.mark
    }
}

/// What [`Correction::offer`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offered {
    /// The string holds as typed and has no unreadable box: the form
    /// takes it as it takes any string.
    Holds,
    /// A proposal or a refusal is shown in place of the field.
    Shown,
}

/// A box of the string as the re-entry shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxShown {
    /// A box not changed: locked, its character as typed.
    Locked(u8),
    /// A changed box not typed again yet; the next one typed into when
    /// `next`.
    Open {
        /// Typing goes here now.
        next: bool,
    },
    /// A changed box typed again; typing goes here now when `next`.
    Typed {
        /// Its character.
        ch: u8,
        /// The caret is on it.
        next: bool,
    },
}

/// The changed boxes as typed again, a box empty while 0, and the box
/// typing goes to (`at`), wiped on drop.
#[derive(Default)]
struct Retyped {
    chars: [u8; MAX_EDITS],
    at: usize,
}

impl Retyped {
    fn clear(&mut self) {
        self.chars.zeroize();
        self.at = 0;
    }

    /// How many of the first `total` boxes are typed.
    fn filled(&self, total: usize) -> usize {
        self.chars[..total.min(MAX_EDITS)]
            .iter()
            .filter(|&&c| c != 0)
            .count()
    }
}

impl Drop for Retyped {
    fn drop(&mut self) {
        self.clear();
    }
}

/// A proposal on screen. Its string, as text, is kept with it once (the
/// re-entry shows the locked boxes from it); both are wiped on drop.
struct Shown {
    proposal: Proposal,
    text: Codex32Ascii,
    step: Step,
    /// The page of pairs on show, from 0.
    page: usize,
    /// The furthest page seen, from 0.
    seen: usize,
    /// The mark the re-entry ends in.
    mark: Mark,
    retyped: Retyped,
    /// The last re-entry did not match the proposal.
    differs: bool,
    /// What the screen shows of it, made as it changes and borrowed by a frame.
    lines: Lines,
}

/// What a box that waits to be typed again shows.
const WAITS: char = '\u{b7}';

/// The characters of the string a frame draws: secrets, each a line of its own.
#[derive(Default)]
struct Lines {
    /// Each pair of the proposal, "q → p", first box first.
    pairs: Vec<SecretText>,
    /// The string's boxes in groups of four, as the re-entry shows them.
    groups: Vec<SecretText>,
    /// The boxes typed again alone.
    typed: SecretText,
}

impl Shown {
    fn pages(&self) -> usize {
        self.proposal.edits().len().div_ceil(PAIRS_PER_PAGE).max(1)
    }

    /// Box `n` (from 1) as the re-entry shows it.
    fn box_at(&self, n: usize) -> Option<BoxShown> {
        let ch = *self.text.as_str().as_bytes().get(n.checked_sub(1)?)?;
        let edits = self.proposal.edits();
        match edits.iter().position(|e| e.position() == n) {
            None => Some(BoxShown::Locked(ch)),
            Some(i) if self.retyped.chars[i] != 0 => Some(BoxShown::Typed {
                ch: self.retyped.chars[i],
                next: i == self.retyped.at,
            }),
            Some(i) => Some(BoxShown::Open {
                next: i == self.retyped.at,
            }),
        }
    }

    /// The pairs' lines, once: a proposal does not change.
    fn draw_pairs(&mut self) {
        self.lines.pairs = self
            .proposal
            .edits()
            .iter()
            .map(|e| {
                let mut line = SecretText::new();
                line.push(char::from(e.was()));
                line.push_str(" \u{2192} ");
                line.push(char::from(e.now()));
                line
            })
            .collect();
    }

    /// The re-entry's lines, after a box changed.
    fn draw_boxes(&mut self) {
        let len = self.text.as_str().len();
        self.lines.groups = (1..=len)
            .step_by(4)
            .map(|from| {
                let mut line = SecretText::new();
                for n in from..(from + 4).min(len + 1) {
                    line.push(match self.box_at(n) {
                        Some(BoxShown::Locked(ch) | BoxShown::Typed { ch, .. }) => char::from(ch),
                        _ => WAITS,
                    });
                }
                line
            })
            .collect();
        let total = self.proposal.edits().len().min(MAX_EDITS);
        self.lines.typed = SecretText::new();
        for &ch in &self.retyped.chars[..total] {
            self.lines
                .typed
                .push(if ch == 0 { WAITS } else { char::from(ch) });
        }
    }
}

/// What is on screen in place of the form's field.
enum Stage {
    /// Nothing: the form as it is.
    Closed,
    /// A refusal, with the string's length (the run bound depends on it).
    Refused(Decoded, usize),
    /// A proposal.
    Shown(Box<Shown>),
}

/// One string that went in by a correction, by what names it without its
/// data: identifier and share index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Noted {
    identifier: [u8; 4],
    index: u8,
    mark: Mark,
}

/// Error correction for one codex32 form (§8.4). The form holds it; it
/// starts with the tick off.
#[derive(AtLock)]
pub struct Correction {
    /// The tick.
    #[lock(session)]
    on: bool,
    #[lock(typed)]
    stage: Stage,
    /// The strings in that came by a correction: public facts, gone with the strings.
    #[lock(session)]
    noted: Vec<Noted>,
}

impl Default for Correction {
    fn default() -> Self {
        Correction::new()
    }
}

impl Correction {
    /// The tick off, nothing shown, nothing noted: as every form opens.
    pub fn new() -> Correction {
        Correction {
            on: false,
            stage: Stage::Closed,
            noted: Vec::new(),
        }
    }

    // ---- What the form reads ----

    /// The tick: corrections are suggested.
    pub fn on(&self) -> bool {
        self.on
    }

    /// Whether a box may be typed as unreadable, `?`: with the tick on,
    /// and not while changed boxes are typed again from the paper. With
    /// the tick off `?` is not on the keyboard.
    #[must_use]
    pub fn takes_unreadable(&self) -> bool {
        self.on && self.step() != Some(Step::Retype)
    }

    /// Whether the correction's screen stands in place of the form's
    /// field: a proposal or a refusal is up, and keys go to
    /// [`Correction::key`].
    pub fn is_open(&self) -> bool {
        !matches!(self.stage, Stage::Closed)
    }

    /// The refusal on screen, if one is, and the length of the string it was made for.
    pub fn refusal(&self) -> Option<(Decoded, usize)> {
        match self.stage {
            Stage::Refused(r, len) => Some((r, len)),
            _ => None,
        }
    }

    /// The longest run of unreadable boxes the checksum of a string of `len` characters fills:
    /// what the refusal "too many unreadable" names beside [`CORRECTION_BOUND`].
    pub fn run_bound(len: usize) -> usize {
        if len == MAX_STRING_LEN { RUN_LONG } else { RUN }
    }

    fn shown(&self) -> Option<&Shown> {
        match &self.stage {
            Stage::Shown(s) => Some(s),
            _ => None,
        }
    }

    fn shown_mut(&mut self) -> Option<&mut Shown> {
        match &mut self.stage {
            Stage::Shown(s) => Some(s),
            _ => None,
        }
    }

    /// Where the proposal on screen is, if one is.
    pub fn step(&self) -> Option<Step> {
        self.shown().map(|s| s.step)
    }

    /// Every box the proposal changes, first box first.
    pub fn edits(&self) -> &[Edit] {
        self.shown().map_or(&[], |s| s.proposal.edits())
    }

    /// The page of pairs on show and how many there are, from 0.
    pub fn page(&self) -> Option<(usize, usize)> {
        self.shown().map(|s| (s.page, s.pages()))
    }

    /// The pairs on the page on show.
    pub fn page_edits(&self) -> &[Edit] {
        let Some(s) = self.shown() else {
            return &[];
        };
        let all = s.proposal.edits();
        let from = (s.page * PAIRS_PER_PAGE).min(all.len());
        &all[from..(from + PAIRS_PER_PAGE).min(all.len())]
    }

    /// Whether every page of the proposal has been on screen: the ways on
    /// are offered only then.
    pub fn all_seen(&self) -> bool {
        self.shown().is_some_and(|s| s.seen + 1 >= s.pages())
    }

    /// Whether the proposal fills a run of more than eight unreadable
    /// boxes, which assumes every other box is right.
    pub fn assumes_the_rest(&self) -> bool {
        self.shown().is_some_and(|s| s.proposal.assumes_the_rest())
    }

    /// Whether **Unreadable on the paper** is offered: every box the
    /// proposal changes was marked `?`.
    pub fn offers_unreadable(&self) -> bool {
        self.shown()
            .is_some_and(|s| s.proposal.substitutions() == 0 && !s.proposal.edits().is_empty())
    }

    /// The re-entry's boxes typed and how many there are to type.
    pub fn retyped(&self) -> (usize, usize) {
        self.shown().map_or((0, 0), |s| {
            let total = s.proposal.edits().len();
            (s.retyped.filled(total), total)
        })
    }

    /// Whether the last re-entry differed from the proposal.
    pub fn differs(&self) -> bool {
        self.shown().is_some_and(|s| s.differs)
    }

    /// The string's length in boxes, while a proposal is up.
    pub fn len(&self) -> usize {
        self.shown().map_or(0, |s| s.text.as_str().len())
    }

    /// Whether no proposal is up.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Box `n` (from 1) as the re-entry shows it: locked with its
    /// character, open, or typed again. `None` past the string's end or
    /// with no proposal up. A lookup.
    pub fn box_at(&self, n: usize) -> Option<BoxShown> {
        self.shown()?.box_at(n)
    }

    /// The characters of each pair on the page on show, "q → p", in the order of
    /// [`Correction::page_edits`].
    pub fn page_lines(&self) -> &[SecretText] {
        let Some(s) = self.shown() else {
            return &[];
        };
        let all = &s.lines.pairs;
        let from = (s.page * PAIRS_PER_PAGE).min(all.len());
        &all[from..(from + PAIRS_PER_PAGE).min(all.len())]
    }

    /// The string's boxes in groups of four, as the re-entry shows them: a character where a box
    /// is locked or typed again, a dot where it waits.
    pub fn group_lines(&self) -> &[SecretText] {
        self.shown().map_or(&[], |s| &s.lines.groups)
    }

    /// The boxes typed again alone, a dot for each that waits.
    pub fn typed_line(&self) -> Option<&str> {
        self.shown().map(|s| s.lines.typed.as_str())
    }

    /// The mark of a string noted in, by its identifier and share index.
    pub fn mark_of(&self, string: &Codex32) -> Option<Mark> {
        let (identifier, index) = (string.identifier(), string.share_index());
        self.noted
            .iter()
            .find(|n| n.identifier == identifier && n.index == index)
            .map(|n| n.mark)
    }

    /// The mark the key these strings make carries: the strongest of the
    /// strings noted, `None` where none went in by a correction.
    pub fn key_mark(&self) -> Option<Mark> {
        self.noted.iter().map(|n| n.mark).max()
    }

    // ---- What the form does ----

    /// The strings in are gone, all of them: so are their marks.
    pub fn forget_marks(&mut self) {
        self.noted.clear();
    }

    /// The page was left: the tick goes off and what is shown closes. The marks of the strings in
    /// stay, for as long as the strings do.
    pub fn leave(&mut self) {
        self.on = false;
        self.stage = Stage::Closed;
    }

    /// What is shown closes, the tick as it is: what was typed is forgotten.
    pub fn close(&mut self) {
        self.stage = Stage::Closed;
    }

    /// The tick pressed. Turned off, whatever is shown closes and the
    /// entry stays as typed.
    pub fn toggle(&mut self) {
        self.on = !self.on;
        if !self.on {
            self.stage = Stage::Closed;
        }
    }

    /// Costs a decode of one string (`faraday_bip::codex32::correct`):
    /// syndromes, Berlekamp–Massey and a search of every box, or a solve
    /// of at most 15 unknowns. With the tick on, the form hands over the
    /// string typed, `?` marking boxes that cannot be read, when it does
    /// not parse as typed; `held` is a string of the set already in,
    /// whose threshold and identifier boxes are fixed.
    ///
    /// A string that holds with no box unreadable is [`Offered::Holds`]
    /// and shows nothing. Otherwise the proposal or the refusal is shown.
    /// With the tick off nothing is decoded and the string is
    /// [`Offered::Holds`]: the form refuses it as it always has.
    pub fn offer(&mut self, c: &Compute, text: &str, held: Option<&Codex32>) -> Offered {
        if !self.on {
            return Offered::Holds;
        }
        self.stage = match correct(c, text, held) {
            Ok(p) if p.edits().is_empty() => return Offered::Holds,
            Ok(proposal) => {
                let text = proposal.string().encode();
                let step = if proposal.assumes_the_rest() {
                    Step::Caution
                } else {
                    Step::Pairs
                };
                let mut shown = Shown {
                    proposal,
                    text,
                    step,
                    page: 0,
                    seen: 0,
                    mark: Mark::Corrected,
                    retyped: Retyped::default(),
                    differs: false,
                    lines: Lines::default(),
                };
                shown.draw_pairs();
                shown.draw_boxes();
                Stage::Shown(Box::new(shown))
            }
            Err(r) => Stage::Refused(r, text.len()),
        };
        Offered::Shown
    }

    /// A press on the correction's screens. A lookup: nothing is decoded
    /// again.
    pub fn press(&mut self, p: Press) -> Outcome {
        if p == Press::Tick {
            self.toggle();
            return Outcome::Stay;
        }
        if p == Press::CheckBoxes {
            return if self.is_open() {
                self.stage = Stage::Closed;
                Outcome::Edit
            } else {
                Outcome::Stay
            };
        }
        let all_seen = self.all_seen();
        let unreadable = self.offers_unreadable();
        let Some(s) = self.shown_mut() else {
            return Outcome::Stay;
        };
        match (s.step, p) {
            (Step::Caution, Press::Continue) => s.step = Step::Pairs,
            (Step::Repairs, Press::Continue) => s.step = Step::Retype,
            (Step::Pairs | Step::Repairs, Press::Next) if s.page + 1 < s.pages() => {
                s.page += 1;
                s.seen = s.seen.max(s.page);
            }
            (Step::Pairs | Step::Repairs, Press::Previous) => s.page = s.page.saturating_sub(1),
            (Step::Pairs, Press::Mistyped) if all_seen => {
                s.mark = Mark::Corrected;
                s.step = Step::Retype;
            }
            (Step::Pairs, Press::Damaged) if all_seen => {
                s.mark = Mark::Repaired;
                s.step = Step::Repairs;
                s.page = 0;
            }
            (Step::Pairs, Press::Unreadable) if all_seen && unreadable => {
                s.step = Step::FromChecksum;
            }
            (Step::FromChecksum, Press::Take) => return self.take(Mark::Repaired),
            (Step::Retype, Press::Group(g)) => {
                let lo = usize::from(g) * 4 + 1;
                let first = s
                    .proposal
                    .edits()
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| (lo..lo + 4).contains(&e.position()))
                    .min_by_key(|(_, e)| e.position());
                if let Some((i, _)) = first {
                    s.retyped.at = i;
                }
            }
            _ => {}
        }
        Outcome::Stay
    }

    /// The re-entry's caret put on box `n` of the string (from 1), where
    /// that box is one typed again; a box locked leaves it where it is.
    pub fn caret_to_box(&mut self, n: usize) {
        if let Some(s) = self.shown_mut()
            && s.step == Step::Retype
            && let Some(i) = s.proposal.edits().iter().position(|e| e.position() == n)
        {
            s.retyped.at = i;
        }
    }

    /// Where box `n` of the string (from 1) is typed again, from 0, when
    /// it is one of the re-entry's boxes. A lookup.
    pub fn open_box(&self, n: usize) -> Option<usize> {
        let s = self.shown()?;
        s.proposal.edits().iter().position(|e| e.position() == n)
    }

    /// A key while the correction's screen is up. In the re-entry: a
    /// bech32 character fills the next changed box, Backspace clears the
    /// last, and once every changed box is typed it is compared with the
    /// proposal, taken only where it matches exactly. Escape is **Check
    /// the boxes**; Enter goes on where one way does.
    pub fn key(&mut self, k: Key) -> Outcome {
        if k == Key::Escape {
            return self.press(Press::CheckBoxes);
        }
        let out = self.key_in(k);
        if let Some(s) = self.shown_mut().filter(|s| s.step == Step::Retype) {
            s.draw_boxes();
        }
        out
    }

    fn key_in(&mut self, k: Key) -> Outcome {
        let Some(s) = self.shown_mut() else {
            return Outcome::Stay;
        };
        match (s.step, k) {
            (Step::Retype, Key::Char(ch)) => {
                let ch = ch.to_ascii_lowercase();
                let total = s.proposal.edits().len();
                if !ch.is_ascii()
                    || faraday_bip::codex32::charval(ch as u8).is_none()
                    || s.retyped.at >= total
                {
                    return Outcome::Stay;
                }
                // The box at the caret takes it, and the caret moves on.
                s.retyped.chars[s.retyped.at] = ch as u8;
                s.retyped.at = (s.retyped.at + 1).min(total - 1);
                s.differs = false;
                if s.retyped.filled(total) == total {
                    let matches = s
                        .proposal
                        .edits()
                        .iter()
                        .zip(&s.retyped.chars)
                        .all(|(e, &t)| e.now() == t);
                    if matches {
                        let mark = s.mark;
                        return self.take(mark);
                    }
                    s.retyped.clear();
                    s.differs = true;
                }
                Outcome::Stay
            }
            (Step::Retype, Key::Backspace) => {
                // The box before the caret, or the last one typed where
                // the caret is on a box typed at the end.
                let total = s.proposal.edits().len();
                let at = s.retyped.at;
                let clear = if at + 1 == total && s.retyped.chars[at] != 0 {
                    at
                } else {
                    at.saturating_sub(1)
                };
                if let Some(c) = s.retyped.chars.get_mut(clear) {
                    *c = 0;
                }
                s.retyped.at = clear;
                Outcome::Stay
            }
            (Step::Retype, Key::Delete) => {
                if let Some(c) = s.retyped.chars.get_mut(s.retyped.at) {
                    *c = 0;
                }
                Outcome::Stay
            }
            (Step::Retype, Key::Left | Key::Right | Key::Home | Key::End) => {
                let last = s.proposal.edits().len().saturating_sub(1);
                s.retyped.at = match k {
                    Key::Left => s.retyped.at.saturating_sub(1),
                    Key::Right => (s.retyped.at + 1).min(last),
                    Key::Home => 0,
                    _ => last,
                };
                Outcome::Stay
            }
            (Step::Caution | Step::Repairs, Key::Enter) => self.press(Press::Continue),
            (Step::Pairs, Key::Enter) => self.press(Press::Next),
            (Step::FromChecksum, Key::Enter) => self.press(Press::Take),
            _ => Outcome::Stay,
        }
    }

    /// The proposal taken with `mark`: the screen closes and the string
    /// is the form's to read.
    fn take(&mut self, mark: Mark) -> Outcome {
        let Stage::Shown(s) = std::mem::replace(&mut self.stage, Stage::Closed) else {
            return Outcome::Stay;
        };
        Outcome::Take(Taken {
            text: s.proposal.string().encode(),
            mark,
        })
    }

    /// The form took `string` in with `mark`: it carries the mark, and so
    /// does the key the strings make ([`Correction::key_mark`]). A mark
    /// never goes, and a stronger one replaces a weaker.
    pub fn note(&mut self, string: &Codex32, mark: Mark) {
        let (identifier, index) = (string.identifier(), string.share_index());
        match self
            .noted
            .iter_mut()
            .find(|n| n.identifier == identifier && n.index == index)
        {
            Some(n) => n.mark = n.mark.max(mark),
            None => self.noted.push(Noted {
                identifier,
                index,
                mark,
            }),
        }
    }
}

plain_at_lock!(Noted);

/// A proposal is of a string typed and not yet in: a secret on its way.
impl AtLock for Stage {
    /// The string typed goes with a stick, and so does what was proposed for it.
    fn stick_arrived(&mut self) {
        *self = Stage::Closed;
    }

    fn holds(&self) -> Holds {
        Holds::secret(matches!(self, Stage::Shown(_)))
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        *self = Stage::Closed;
    }
}

#[cfg(test)]
mod leak {
    use super::{MAX_EDITS, Retyped};
    use faraday_leak_scan::Leak;

    /// Invariant: the boxes a correction has typed again wipe their characters when they drop.
    /// Regression: `Retyped`'s `Drop` stopped clearing its characters, so a share's corrected characters stayed in their block.
    /// Owner: app
    #[test]
    fn dropped_retyped_boxes_wipe_their_characters() {
        let chars: [u8; MAX_EDITS] =
            core::array::from_fn(|i| b"qpzry9x8gf2tvdw0s3jn54khce6mua7l"[i % 32]);
        assert!(Leak::wiped(&chars, || Retyped { chars, at: 3 }));
    }
}
