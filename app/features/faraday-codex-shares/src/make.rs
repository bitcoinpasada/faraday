//! Make codex32 shares: the flow's state and what each press does (`main`'s `Codex32Make`,
//! `docs/CODEX32.md` §6).
//!
//! The person chooses the scheme, types the identifier, and puts in the entropy a character at a
//! time, rolled on the booklet's dice de-biasing worksheet or typed; the sheets fill as each
//! character arrives. The secret work is `faraday-keys`' [`WorkSet`]: the characters go to it as
//! each is complete, and it keeps every worksheet's cells, lent to drawing only as a paper form.
//! What is kept here is the transient input (the rolls of the character in progress) and how
//! each character was made, for the worksheets' review and every cell's working (§7.4).
//!
//! **Kept in step.** `made[s]` holds one record per data character initial share `s` has in the
//! work set, in box order: a push or a pop of a character changes both, and nothing else changes
//! either. The rolls of the character in progress are `seq`; `dice` and `rows` are what `seq`
//! gives, worked again from it at every press (`Make::replay`). `strings`, `fingerprint` and
//! `qr` are taken from the finished set when its last character arrives and dropped when any
//! character is taken back.
//!
//! Every secret here is held by a wiping type and nothing is `Clone` or `Debug`: the work set,
//! the rolls, the strings made and typed in, the QR code, the string typed back.

use faraday_bip::codex32::{
    Codex32, INDEX_ORDER, Length, MAX_SHARES, MAX_THRESHOLD, Scheme, symbol_char,
};
use faraday_codec::qr::QrMatrix;
use faraday_crypto::work::Compute;
use faraday_crypto::{Zeroize, Zeroizing};
use faraday_entropy::booklet::{self, BOOKLET_DICE, BookletChar};
use faraday_keys::{Held, Making, Reveal, WorkSet};
use faraday_port::event::Key;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::msg::Press;
use crate::types::{
    Begin, CARDS, Card, Cell, DIE_SIZES, DiceChoice, DieRow, Given, Note, PANEL_MAX, SPLITS, Split,
    Tab, Taken, WAYS, Way, step, symbol_of,
};
use faraday_kernel::session::Mark;

/// A rolled character's faces, in order, and the pairs they completed.
type Rolled = (Zeroizing<Vec<u8>>, Zeroizing<Vec<DieRow>>);

/// How one data character was made: the dice rows that made it, struck pairs included, in the
/// order they were completed, or none where it was typed.
#[derive(Default)]
pub struct Made {
    /// Every face entered for it, in order.
    seq: Zeroizing<Vec<u8>>,
    /// The completed pairs, in order.
    rows: Zeroizing<Vec<DieRow>>,
    /// The symbol it gave.
    value: u8,
    /// It was typed, not rolled.
    typed: bool,
    /// The faces of the dice it was rolled with.
    faces: u8,
    /// How it was made, as the review's row says it.
    line: SecretText,
}

impl Drop for Made {
    fn drop(&mut self) {
        self.value.zeroize();
    }
}

impl Made {
    /// The completed pairs, struck ones included, in order.
    #[must_use]
    pub fn rows(&self) -> &[DieRow] {
        &self.rows
    }

    /// How it was made, in words: as secret as the character.
    pub(crate) fn line(&self) -> &SecretText {
        &self.line
    }

    /// The symbol.
    #[must_use]
    pub fn value(&self) -> u8 {
        self.value
    }

    /// It was typed.
    #[must_use]
    pub fn typed(&self) -> bool {
        self.typed
    }

    /// The faces of the dice it was rolled with (6 for a typed one).
    #[must_use]
    pub fn faces(&self) -> u8 {
        self.faces
    }

    /// The five bits, die 1's first.
    #[must_use]
    pub fn bits(&self) -> [u8; BOOKLET_DICE] {
        let v = self.value;
        [v >> 4 & 1, v >> 3 & 1, v >> 2 & 1, v >> 1 & 1, v & 1]
    }
}

/// Where one 48- or 74-character set's strings stand on the Strings card.
#[derive(Default)]
struct Back {
    /// What is typed back of the string shown, from box 4.
    typed: SecretText,
    /// The first box that differs, once the whole string is typed.
    differs: Option<usize>,
    /// Each string typed back and found the same, or skipped.
    checked: Vec<bool>,
    /// The person asked to skip; a second press skips.
    skip_ask: bool,
}

/// The flow, open inside New key while its Start card's choice is Codex32.
pub struct Make {
    open: Option<Card>,
    done: [bool; 7],
    length: Length,
    split: Split,
    other_k: u8,
    other_n: u8,
    /// The scheme was chosen before the flow opened: the Scheme card is closed on it.
    fixed: bool,
    /// A wallet's key, made as shares: the Scheme card offers no "None, the secret alone".
    shares_only: bool,
    /// Begun for Make a new wallet's single key: the key loaded goes back to its slot.
    for_wallet: bool,
    id: [u8; 4],
    id_len: u8,
    /// Identifiers already used on this device, with where.
    taken: Vec<Taken>,
    way: Way,
    work: Option<WorkSet>,
    /// The faces entered for the character in progress, in order.
    seq: Zeroizing<Vec<u8>>,
    /// What `seq` gives on the booklet's sheet.
    dice: BookletChar,
    /// The pairs `seq` completed, struck ones included.
    rows: Zeroizing<Vec<DieRow>>,
    /// The words of `dice` and of the pairs struck.
    lines: crate::dice_view::DiceLines,
    /// The die whose pair just came out equal, until the next face.
    equal: Option<u8>,
    dice_choice: DiceChoice,
    /// A tens digit typed for dice of ten faces or more, waiting for its units digit.
    pending: Option<u8>,
    /// The dice sheet is open under its head row.
    dice_open: bool,
    made: Vec<Vec<Made>>,
    rolled: bool,
    typed: bool,
    tab: u8,
    seen: Vec<bool>,
    view: u8,
    panel: u8,
    cell: Option<Cell>,
    /// The working of the open cell, in words.
    cell_lines: Vec<SecretText>,
    strings: Option<Held<Vec<Text>>>,
    fingerprint: Option<[u8; 4]>,
    at: usize,
    qr: Option<QrMatrix>,
    qr_on: bool,
    back: Back,
    check_open: bool,
    note: Option<Note>,
    locked: bool,
    /// The sheets are masked (§6.4.6): every character, roll and working drawn as dots.
    hidden: bool,
    /// A set made of strings typed in, and what it makes (§8.1, §8.2).
    given: Option<Given>,
    /// The strings typed in, until the set is made of them.
    inputs: Vec<Codex32>,
    /// Add a share's index, lowercase.
    add_at: u8,
    /// The strongest mark the strings typed in carry (§8.4).
    mark: Option<Mark>,
    /// The Entropy card's Continue on shares made by hand.
    hand: bool,
    /// Practice put its sample in place of the set entered (§12).
    sample: bool,
    /// In Practice, the sample's published strings; `None` outside Practice.
    demo: Option<Vec<Codex32>>,
    /// The flow runs in Practice (told at begin): the strings made never leave the entry.
    practice: bool,
}

impl Make {
    /// A fresh flow, on the Scheme card, as `opening` says.
    #[must_use]
    pub fn new(opening: Begin) -> Make {
        let mut m = Make {
            open: Some(Card::Scheme),
            done: [false; 7],
            length: Length::Chars48,
            split: Split::TwoOfThree,
            other_k: 2,
            other_n: 3,
            fixed: false,
            shares_only: opening.shares_only,
            for_wallet: opening.for_wallet,
            id: [0; 4],
            id_len: 0,
            taken: opening.taken,
            way: Way::Dice,
            work: None,
            seq: Zeroizing::new(Vec::new()),
            dice: BookletChar::new(),
            rows: Zeroizing::new(Vec::new()),
            lines: crate::dice_view::DiceLines::default(),
            equal: None,
            dice_choice: DiceChoice::default(),
            pending: None,
            dice_open: true,
            made: Vec::new(),
            rolled: false,
            typed: false,
            tab: 0,
            seen: Vec::new(),
            view: 0,
            panel: 0,
            cell: None,
            cell_lines: Vec::new(),
            strings: None,
            fingerprint: None,
            at: 0,
            qr: None,
            qr_on: false,
            back: Back::default(),
            check_open: false,
            note: None,
            locked: false,
            hidden: false,
            given: None,
            inputs: Vec::new(),
            add_at: b'a',
            mark: None,
            hand: false,
            sample: false,
            demo: None,
            practice: opening.practice,
        };
        if booklet::faces_ok(opening.dice.faces) {
            m.dice_choice = opening.dice;
            m.dice = BookletChar::with_faces(opening.dice.faces).unwrap_or_default();
        }
        if let Some((k, n)) = opening.fixed {
            m.split = Split::Other;
            m.other_k = k.clamp(2, MAX_THRESHOLD);
            m.other_n = n.clamp(m.other_k, MAX_SHARES);
            m.fixed = true;
            m.done[usize::from(Card::Scheme.index())] = true;
            m.open = Some(Card::Identifier);
        }
        m
    }

    /// The flow on `strings`, `k` strings of one set typed into Add a key's codex32 form (§8.1,
    /// §8.2), `mark` the strongest they carry: open on its first card, the identifier, the
    /// entropy and the entry being the strings'.
    #[must_use]
    pub fn given(kind: Given, strings: Vec<Codex32>, mark: Option<Mark>, opening: Begin) -> Make {
        let mut m = Make::new(opening);
        let k = strings.first().map_or(2, Codex32::threshold);
        let chars = strings.first().map_or(48, |s| s.encode().as_str().len());
        m.length = Length::of_chars(chars).unwrap_or(Length::Chars48);
        if let Some(first) = strings.first() {
            m.id = first
                .identifier()
                .map(|c| symbol_of(char::from(c)).unwrap_or(0));
            m.id_len = 4;
        }
        m.split = Split::Other;
        m.other_k = k;
        m.other_n = k.saturating_add(1).min(MAX_SHARES);
        let held: Vec<u8> = strings.iter().map(Codex32::share_index).collect();
        m.add_at = INDEX_ORDER
            .iter()
            .copied()
            .find(|i| !held.contains(i))
            .unwrap_or(b'a');
        for c in [Card::Identifier, Card::Entropy, Card::Enter] {
            m.done[usize::from(c.index())] = true;
        }
        m.way = Way::Typed;
        m.given = Some(kind);
        m.inputs = strings;
        m.mark = mark;
        m
    }

    /// Practice's sample, the published set that stands in place of the strings entered (the
    /// shares of BIP 93's vector 2).
    pub fn put_demo(&mut self, sample: Vec<Codex32>) {
        self.demo = Some(sample);
    }

    /// Make the rest's strings in all set to `n`: one more than the threshold at least.
    pub fn rest_of(&mut self, n: u8) {
        self.other_n = n.clamp(self.other_k.saturating_add(1).min(MAX_SHARES), MAX_SHARES);
    }

    // ----- What drawing reads -----

    /// Whether the flow was begun for Make a new wallet's single key.
    #[must_use]
    pub fn for_wallet(&self) -> bool {
        self.for_wallet
    }

    /// Whether the flow runs in Practice.
    #[must_use]
    pub fn demo(&self) -> bool {
        self.demo.is_some()
    }

    /// Whether the entry offers Practice's Use a sample: the entry card open in Practice with a
    /// character left to enter.
    #[must_use]
    pub fn sample_offered(&self) -> bool {
        self.open == Some(Card::Enter) && self.demo() && self.front().is_some()
    }

    /// The splits the Scheme card lists, by place in [`SPLITS`].
    #[must_use]
    pub fn splits(&self) -> Vec<(u8, Split)> {
        SPLITS
            .iter()
            .enumerate()
            .filter(|(_, s)| !(self.shares_only && **s == Split::Alone))
            .filter_map(|(i, &s)| u8::try_from(i).ok().map(|i| (i, s)))
            .collect()
    }

    /// A set made of strings typed in, and what it makes.
    #[must_use]
    pub fn given_kind(&self) -> Option<Given> {
        self.given
    }

    /// Add a share's index, lowercase.
    #[must_use]
    pub fn add_at(&self) -> u8 {
        self.add_at
    }

    /// Whether Add a share's index is one of the strings typed in, or the secret's: the index
    /// then makes nothing.
    #[must_use]
    pub fn add_at_taken(&self) -> bool {
        self.add_at == b's'
            || self.inputs.iter().any(|s| s.share_index() == self.add_at)
            || self
                .work
                .as_ref()
                .is_some_and(|w| w.inputs().contains(&self.add_at))
    }

    /// The Entropy card went on with shares made by hand (§5.3): they are typed on Add a key's
    /// codex32 form, Make the rest on.
    #[must_use]
    pub fn by_hand(&self) -> bool {
        self.hand
    }

    /// Practice's sample stands in place of the set entered (§12).
    #[must_use]
    pub fn sample(&self) -> bool {
        self.sample
    }

    /// The strongest mark the strings typed in carry (§8.4).
    #[must_use]
    pub fn mark(&self) -> Option<Mark> {
        self.mark
    }

    /// The open card.
    #[must_use]
    pub fn open(&self) -> Option<Card> {
        self.open
    }

    /// Whether card `c` is done.
    #[must_use]
    pub fn is_done(&self, c: Card) -> bool {
        self.done[usize::from(c.index())]
    }

    /// The sheets are masked now.
    #[must_use]
    pub fn masked(&self) -> bool {
        self.hidden
    }

    /// The app bar offers the eye: sheets exist.
    #[must_use]
    pub fn eye_offered(&self) -> bool {
        self.work.is_some()
    }

    /// The scheme was chosen before the flow opened.
    #[must_use]
    pub fn fixed(&self) -> bool {
        self.fixed
    }

    /// The length chosen.
    #[must_use]
    pub fn length(&self) -> Length {
        self.length
    }

    /// The split chosen.
    #[must_use]
    pub fn split(&self) -> Split {
        self.split
    }

    /// The threshold and the strings the split makes: (0, 1) alone.
    #[must_use]
    pub fn k_n(&self) -> (u8, u8) {
        match self.split {
            Split::TwoOfThree => (2, 3),
            Split::ThreeOfFive => (3, 5),
            Split::Other => (self.other_k, self.other_n),
            Split::Alone => (0, 1),
        }
    }

    /// The indices of the strings a typed-in set is made from.
    #[must_use]
    pub fn input_indices(&self) -> Vec<u8> {
        match self.work.as_ref() {
            Some(w) if w.is_given() => w.inputs().to_vec(),
            _ => self.inputs.iter().map(|s| s.share_index()).collect(),
        }
    }

    /// The identifier typed so far, lowercase.
    #[must_use]
    pub fn identifier(&self) -> Text {
        self.id[..usize::from(self.id_len)]
            .iter()
            .map(|&v| char::from(symbol_char(v & 31)))
            .collect()
    }

    /// Where the identifier typed is used already, when it is whole and some set on this device
    /// carries it.
    #[must_use]
    pub fn id_refused(&self) -> Option<&Taken> {
        if self.id_len < 4 {
            return None;
        }
        let id = self
            .id
            .map(|v| faraday_bip::codex32::CHARSET[usize::from(v & 31)]);
        self.taken.iter().find(|t| t.id == id)
    }

    /// Whether the identifier is whole and no set on this device has it: the Identifier card's
    /// Continue takes its press.
    #[must_use]
    pub fn id_ready(&self) -> bool {
        self.id_len == 4 && self.id_refused().is_none()
    }

    /// The way chosen.
    #[must_use]
    pub fn way(&self) -> Way {
        self.way
    }

    /// The work set, once the entry has begun.
    #[must_use]
    pub fn work(&self) -> Option<&WorkSet> {
        self.work.as_ref()
    }

    /// The initial share being entered, and how many characters it has: `None` once every one is
    /// complete.
    #[must_use]
    pub fn front(&self) -> Option<(usize, usize)> {
        let w = self.work.as_ref()?;
        let data = w.scheme().length().data_len();
        (0..w.inputs().len())
            .map(|s| (s, w.entered(s)))
            .find(|&(_, n)| n < data)
    }

    /// How data character `n` of initial share `share` was made.
    #[must_use]
    pub fn made_of(&self, share: usize, n: usize) -> Option<&Made> {
        self.made.get(share)?.get(n)
    }

    /// The rolls of the character in progress on the booklet's sheet.
    #[must_use]
    pub fn dice(&self) -> &BookletChar {
        &self.dice
    }

    /// The words of the character in progress's rolls.
    pub(crate) fn dice_lines(&self) -> &crate::dice_view::DiceLines {
        &self.lines
    }

    /// The open cell's working is closed, and its words wiped with it.
    fn close_cell(&mut self) {
        self.cell = None;
        self.cell_lines.clear();
    }

    /// The working of the open cell, in words.
    pub(crate) fn cell_lines(&self) -> &[SecretText] {
        &self.cell_lines
    }

    /// The pairs the character in progress has completed, struck ones included.
    #[must_use]
    pub fn rows(&self) -> &[DieRow] {
        &self.rows
    }

    /// The die whose pair just came out equal, to be rolled again.
    #[must_use]
    pub fn equal(&self) -> Option<u8> {
        self.equal
    }

    /// The dice the person rolls: faces and colours.
    #[must_use]
    pub fn dice_choice(&self) -> DiceChoice {
        self.dice_choice
    }

    /// Whether the dice can be changed now: no character in progress.
    #[must_use]
    pub fn dice_changeable(&self) -> bool {
        self.seq.is_empty() && self.pending.is_none()
    }

    /// Whether the dice sheet is open under its head row.
    #[must_use]
    pub fn dice_sheet_open(&self) -> bool {
        self.dice_open
    }

    /// The tens digit typed and waiting, if any.
    #[must_use]
    pub fn pending(&self) -> Option<u8> {
        self.pending
    }

    /// Where the entropy came from, for Strings made: rolled, typed, or both.
    #[must_use]
    pub fn sources(&self) -> (bool, bool) {
        (self.rolled, self.typed)
    }

    /// Faces entered for the character in progress, struck pairs included.
    #[must_use]
    pub fn seq_len(&self) -> usize {
        self.seq.len()
    }

    /// The review's tab shown, and which have been shown.
    #[must_use]
    pub fn tab(&self) -> (u8, &[bool]) {
        (self.tab, &self.seen)
    }

    /// The worksheet beside the dice on the entry: 0 the share's checksum worksheet, `n` the
    /// `n`-th translation worksheet.
    #[must_use]
    pub fn view(&self) -> u8 {
        self.view
    }

    /// Whether the entry card is open and a character is left to enter: where Practice's Use a
    /// sample asks for the sample set.
    #[must_use]
    pub fn sample_offered_open(&self) -> bool {
        self.open == Some(Card::Enter) && self.front().is_some()
    }

    /// The small panel's context: 0 the dice, 1 the checksum, 2 the string.
    #[must_use]
    pub fn panel(&self) -> u8 {
        self.panel
    }

    /// The small panel's context shown: the one chosen, or the string where the dice were
    /// chosen and the characters are typed (no dice panel stands then), so what is typed is in
    /// view.
    #[must_use]
    pub fn panel_shown(&self) -> u8 {
        if self.panel == 0 && self.way() != Way::Dice {
            2
        } else {
            self.panel.min(2)
        }
    }

    /// The cell whose working is open, unless the sheets are masked.
    #[must_use]
    pub fn cell(&self) -> Option<Cell> {
        self.cell.filter(|_| !self.hidden)
    }

    /// The strings to write, once the set is made.
    #[must_use]
    pub fn strings(&self) -> Option<&[Text]> {
        self.strings.as_ref().map(|s| s.as_slice())
    }

    /// The fingerprint of the key the set makes, once made.
    #[must_use]
    pub fn fingerprint(&self) -> Option<[u8; 4]> {
        self.fingerprint
    }

    /// The string on the Strings card, by its place.
    #[must_use]
    pub fn at(&self) -> usize {
        self.at
    }

    /// The string shown's Codex32QR code, while it is shown in place of the string.
    #[must_use]
    pub fn qr(&self) -> Option<&QrMatrix> {
        self.qr.as_ref().filter(|_| self.qr_on)
    }

    /// What is typed back of the string shown, and the first box that differs.
    #[must_use]
    pub fn typed_back(&self) -> (&str, Option<usize>) {
        (self.back.typed.as_str(), self.back.differs)
    }

    /// Each string checked or skipped, and whether a skip was asked.
    #[must_use]
    pub fn checked(&self) -> (&[bool], bool) {
        (&self.back.checked, self.back.skip_ask)
    }

    /// Check on another device is open.
    #[must_use]
    pub fn check_open(&self) -> bool {
        self.check_open
    }

    /// The last thing worth saying.
    #[must_use]
    pub fn note(&self) -> Option<&Note> {
        self.note.as_ref()
    }

    /// The key is loaded: nothing changes after this.
    #[must_use]
    pub fn locked(&self) -> bool {
        self.locked
    }

    /// Whether anything of the key is held: a roll or a character of a share, a string typed in,
    /// the strings made, the code or the string typed back.
    #[must_use]
    pub fn holds_any(&self) -> bool {
        !self.seq.is_empty()
            || self.pending.is_some()
            || self.work.is_some()
            || !self.inputs.is_empty()
            || self.strings.is_some()
            || self.qr.is_some()
            || !self.back.typed.is_empty()
            || self.demo.is_some()
    }

    /// Whether anything of the key is entered: a roll or a character of a share, or a string
    /// typed in.
    #[must_use]
    pub fn entered_any(&self) -> bool {
        !self.seq.is_empty() || self.entered_all() > 0 || !self.inputs.is_empty()
    }

    /// The review's tabs, in the booklet's order (§6.5): the share index the tab is named for
    /// (`b's'` for the secret) and what it shows.
    #[must_use]
    pub fn tabs(&self) -> Vec<(u8, Tab)> {
        let Some(w) = self.work.as_ref() else {
            return Vec::new();
        };
        let initial = w.inputs();
        let mut out = Vec::new();
        let name = |s: u8| {
            if w.scheme().threshold() == 0 { b's' } else { s }
        };
        // The dice are the person's; with Practice's sample in place they made no string shown
        // (§12).
        if self.rolled && !self.sample {
            for (s, &i) in initial.iter().enumerate() {
                out.push((name(i), Tab::Dice(s)));
            }
        }
        // Each input's checksum worksheet: of a set typed in, the strings typed, in the
        // verification form (§8.1 step 3).
        for (s, &i) in initial.iter().enumerate() {
            out.push((name(i), Tab::Checksum(s)));
        }
        for (n, &t) in w.targets().iter().enumerate() {
            out.push((t, Tab::Translation(n)));
        }
        out
    }

    // ----- Presses -----

    /// Costs what the press does: a worksheet column (see `roll`), the work set's headers, or a
    /// QR encoding. One press. `Lock` is the parent's (`ready_to_lock`) and `Suggest` takes its
    /// draw through [`Make::suggest`].
    pub fn act(&mut self, c: &Compute, press: &Press) {
        let was = self.rolled_at();
        self.act_press(c, press);
        self.after_rolls(was);
    }

    /// The presses of a locked flow: only a card and a tab change what stands, and
    /// the presses that only change what is shown.
    fn locked_passes(press: &Press) -> bool {
        matches!(
            press,
            Press::Card(_)
                | Press::Tab(_)
                | Press::Check
                | Press::Cell(_)
                | Press::CellClose
                | Press::CellStep(_)
                | Press::Eye
        )
    }

    fn act_press(&mut self, c: &Compute, press: &Press) {
        if self.locked && !Self::locked_passes(press) {
            return;
        }
        match press {
            Press::Card(i) => self.toggle(*i),
            Press::Next => self.next(c),
            Press::Length(i) => {
                if self.scheme_open() {
                    self.length = if *i == 0 {
                        Length::Chars48
                    } else {
                        Length::Chars74
                    };
                }
            }
            Press::Split(i) => {
                if self.scheme_open()
                    && let Some((_, s)) = self.splits().into_iter().find(|(at, _)| at == i)
                {
                    self.split = s;
                }
            }
            Press::K(d) => {
                if self.scheme_open() {
                    self.other_k = step(self.other_k, *d, 2, MAX_THRESHOLD);
                    self.other_n = self.other_n.max(self.other_k);
                }
            }
            // Make the rest asks how many strings in all: one more than those typed, at least
            // (§8.1 step 2).
            Press::N(d) => {
                if self.work.is_none() && self.given == Some(Given::Rest) {
                    self.other_n = step(
                        self.other_n,
                        *d,
                        self.other_k.saturating_add(1).min(MAX_SHARES),
                        MAX_SHARES,
                    );
                } else if self.scheme_open() {
                    self.other_n = step(self.other_n, *d, self.other_k, MAX_SHARES);
                }
            }
            Press::Way(i) => {
                if self.work.is_none()
                    && let Some(&w) = WAYS.get(usize::from(*i))
                {
                    self.way = w;
                }
            }
            Press::DiceSheet => self.dice_open = !self.dice_open,
            Press::Faces(i) => {
                if let Some(&n) = DIE_SIZES.get(usize::from(*i)) {
                    self.change_faces(n);
                }
            }
            Press::Colour(d) => {
                if let Some(col) = self.dice_choice.colours.get_mut(usize::from(*d)) {
                    *col = col.next();
                }
            }
            Press::Qr => self.qr_on = !self.qr_on && self.qr.is_some(),
            Press::Skip => self.skip(c),
            Press::Sample => {
                if self.open == Some(Card::Enter) {
                    self.use_sample(c);
                }
            }
            Press::Tab(_)
            | Press::View(_)
            | Press::Panel(_)
            | Press::Cell(_)
            | Press::CellClose
            | Press::CellStep(_)
            | Press::Eye
            | Press::Check => self.view_press(press),
            // The parent's: Suggest draws through `suggest`, Lock in is `ready_to_lock`.
            Press::Suggest | Press::Lock | Press::Cancel | Press::Discard | Press::Keep => {}
            // The pad's and the keyboard's: the host sends them as entries.
            Press::Face(_) | Press::Key(_) | Press::IdentifierKey(_) => {}
            // Pressing the identifier's box keeps the typing in it.
            Press::Identifier => {}
        }
    }

    /// Whether Suggest, pressed now, draws an identifier: the key is not loaded and no work is
    /// under way. Used by the press and again when the draw's answer comes, so a press that does
    /// nothing never waits and an answer that comes late is dropped.
    #[must_use]
    pub fn suggest_draws(&self) -> bool {
        !self.locked && self.work.is_none()
    }

    /// Whether the card on show is the identifier's, its box taking the typing.
    pub fn identifying(&self) -> bool {
        self.open == Some(Card::Identifier) && self.work.is_none()
    }

    /// Four characters from the system's randomness for the identifier. Nothing where
    /// [`Make::suggest_draws`] is false.
    pub fn suggest(&mut self, fresh: &[u8]) {
        if !self.suggest_draws() || fresh.len() < self.id.len() {
            return;
        }
        for (slot, b) in self.id.iter_mut().zip(fresh) {
            *slot = *b & 31;
        }
        self.id_len = 4;
        self.note = None;
    }

    /// Whether the Scheme card's length and split take a press: before the entry, not chosen
    /// before the flow opened, not a set typed in.
    fn scheme_open(&self) -> bool {
        self.work.is_none() && !self.fixed && self.given.is_none()
    }

    /// The presses that only change what is shown.
    fn view_press(&mut self, press: &Press) {
        match press {
            Press::Tab(i) => self.show_tab(usize::from(*i)),
            Press::View(v) => self.view = *v,
            Press::Panel(p) => self.panel = (*p).min(PANEL_MAX),
            Press::Cell(cell) => {
                if !self.masked() {
                    self.cell = Some(*cell);
                }
            }
            Press::CellClose => self.close_cell(),
            Press::CellStep(d) => {
                if let Some(n) = self.cell.and_then(|c| self.neighbour(c, *d)) {
                    self.cell = Some(n);
                }
            }
            // The Eye is the state's (`State::eye`): masking here, showing on the device
            // check's answer only.
            Press::Eye => self.mask_values(),
            Press::Check => self.check_open = !self.check_open,
            Press::Card(_)
            | Press::Next
            | Press::Length(_)
            | Press::Split(_)
            | Press::K(_)
            | Press::N(_)
            | Press::Suggest
            | Press::Identifier
            | Press::IdentifierKey(_)
            | Press::Way(_)
            | Press::Qr
            | Press::Skip
            | Press::Lock
            | Press::Faces(_)
            | Press::DiceSheet
            | Press::Colour(_)
            | Press::Face(_)
            | Press::Key(_)
            | Press::Sample
            | Press::Cancel
            | Press::Discard
            | Press::Keep => {}
        }
    }

    fn show_tab(&mut self, i: usize) {
        if let Some(s) = self.seen.get_mut(i) {
            *s = true;
            self.tab = u8::try_from(i).unwrap_or(0);
        }
    }

    /// A card's press: the open one stays; a later one opens once the ones before it are done.
    fn toggle(&mut self, i: u8) {
        let Some(&card) = CARDS.get(usize::from(i)) else {
            return;
        };
        // A step is always open: a press on it does nothing.
        if self.open == Some(card) {
            return;
        }
        let reachable = CARDS
            .iter()
            .take_while(|&&c| c != card)
            .all(|&c| self.is_done(c));
        if reachable {
            // Back past the first entry card: the sheets are masked again (§6.4.6).
            if self.work.is_some() && card.index() < Card::Enter.index() {
                self.mask();
            }
            self.open = Some(card);
            self.close_cell();
        }
    }

    /// Back to card `card`, an earlier one: what the flow holds stays, and the sheets are
    /// masked again when it goes back past the first entry card (§6.4.6).
    pub(crate) fn go_back_to(&mut self, card: Card) {
        if self.work.is_some() && card.index() < Card::Enter.index() {
            self.mask();
        }
        self.open = Some(card);
        self.note = None;
        self.close_cell();
    }

    /// The values masked by the Eye: a working shows values, so it closes too.
    pub(crate) fn mask_values(&mut self) {
        if self.eye_offered() {
            self.hidden = true;
            self.close_cell();
        }
    }

    /// The values shown again, on the device check's answer to the Eye.
    pub(crate) fn unmask(&mut self) {
        self.hidden = false;
    }

    /// The flow is left or put aside: the sheets are masked (§6.4.6).
    pub fn mask(&mut self) {
        self.hidden = true;
        self.close_cell();
    }

    /// The cell `d` places along the row of `cell`, if there is one.
    fn neighbour(&self, cell: Cell, d: i8) -> Option<Cell> {
        let work = self.work.as_ref()?;
        let step = |v: u8, lo: usize, len: usize| -> Option<u8> {
            let n = usize::try_from(i32::from(v) + i32::from(d)).ok()?;
            (n >= lo && n < lo + len)
                .then(|| u8::try_from(n).ok())
                .flatten()
        };
        let chars = work.scheme().length().chars();
        let cols = chars - 3;
        let sheet_of = |sheet: u8| work.worksheet(usize::from(sheet), Reveal::PaperForm);
        Some(match cell {
            Cell::Given { sheet, b } => Cell::Given {
                sheet,
                b: step(b, 4, cols)?,
            },
            Cell::Translated { sheet, i, b } => Cell::Translated {
                sheet,
                i,
                b: step(b, 4, cols)?,
            },
            Cell::TSum { sheet, b } => Cell::TSum {
                sheet,
                b: step(b, 4, cols)?,
            },
            Cell::Hrp { sheet, i } => Cell::Hrp {
                sheet,
                i: step(i, 0, sheet_of(sheet)?.hrp_row().len())?,
            },
            Cell::Sum { sheet, j, i } => Cell::Sum {
                sheet,
                j,
                i: step(i, 0, sheet_of(sheet)?.checksum_len())?,
            },
            Cell::Lookup { sheet, j, i } => Cell::Lookup {
                sheet,
                j,
                i: step(i, 0, sheet_of(sheet)?.checksum_len())?,
            },
            Cell::Symbol { .. } => return None,
        })
    }

    fn finish(&mut self, card: Card, next: Card) {
        self.done[usize::from(card.index())] = true;
        self.open = Some(next);
        self.note = None;
        self.close_cell();
    }

    /// Whether the open card's Continue would do anything now: the Identifier card's needs a
    /// whole identifier no set on this device has.
    #[must_use]
    pub fn next_ready(&self) -> bool {
        match self.open {
            Some(Card::Identifier) => self.id_ready(),
            Some(Card::Enter) => self.strings.is_some(),
            Some(Card::Strings) => self.back.checked.get(self.at).copied().unwrap_or(false),
            Some(Card::Scheme | Card::Entropy | Card::Sheets | Card::Made) | None => true,
        }
    }

    /// Costs the work set's headers (Entropy's Continue) or a QR encoding (a string shown). The
    /// open card's Continue.
    fn next(&mut self, c: &Compute) {
        match self.open {
            Some(Card::Scheme) if self.given.is_some() => self.make_given(c),
            Some(Card::Scheme) => self.finish(Card::Scheme, Card::Identifier),
            Some(Card::Identifier) => {
                if self.id_len < 4 {
                    self.note = Some(Note::FourCharacters);
                } else if self.id_refused().is_none() {
                    self.finish(Card::Identifier, Card::Entropy);
                }
            }
            // Shares made by hand are typed whole on Add a key's form (§5.3): New key hands over
            // to it (`Make::by_hand`).
            Some(Card::Entropy) if self.way == Way::Shares && self.work.is_none() => {
                self.hand = true;
            }
            Some(Card::Entropy) => {
                if self.work.is_none() && !self.begin(c) {
                    return;
                }
                self.finish(Card::Entropy, Card::Enter);
            }
            Some(Card::Enter) if self.strings.is_some() => {
                // In Practice the strings made never leave the entry: the sample stands in their
                // place (§12).
                if self.practice && !self.sample && !self.put_sample(c) {
                    return;
                }
                self.seen = vec![false; self.tabs().len()];
                self.show_tab(0);
                self.finish(Card::Enter, Card::Sheets);
            }
            Some(Card::Sheets) => {
                self.at = 0;
                self.back = Back {
                    checked: vec![false; self.strings().map_or(0, <[_]>::len)],
                    ..Back::default()
                };
                self.show_string(c);
                self.finish(Card::Sheets, Card::Strings);
            }
            Some(Card::Strings) => self.string_next(c),
            Some(Card::Enter | Card::Made) | None => {}
        }
    }

    /// Costs what `WorkSet::given` costs: a worksheet of each string typed in and an
    /// interpolation for each string made. The first card's Continue for a set typed in (§8.1,
    /// §8.2): the strings made, the worksheets read back next.
    fn make_given(&mut self, c: &Compute) {
        let making = match self.given {
            Some(Given::Add) => {
                if self.add_at_taken() {
                    self.note = Some(Note::IndexTaken);
                    return;
                }
                Making::Add(self.add_at)
            }
            Some(Given::Rest) | None => Making::Rest(self.other_n),
        };
        match WorkSet::given(c, &self.inputs, making) {
            Ok(w) => {
                self.work = Some(w);
                self.inputs.clear();
                self.made.clear();
                self.complete(c);
                self.seen = vec![false; self.tabs().len()];
                self.show_tab(0);
                self.finish(Card::Scheme, Card::Sheets);
            }
            Err(e) => self.note = Some(Note::Refused(e)),
        }
    }

    /// Costs what `WorkSet::given` costs for the sample. Practice's sample in place of the set
    /// entered (§12): the sample's own scheme, its strings and every worksheet of it; the
    /// characters entered and how each was made are dropped. False, with the note, where
    /// Practice has no sample.
    fn put_sample(&mut self, c: &Compute) -> bool {
        let Some(set) = self.demo.as_ref() else {
            self.note = Some(Note::NoSample);
            return false;
        };
        let n = set.first().map_or(0, Codex32::threshold) + 1;
        match WorkSet::given(c, set, Making::All(n)) {
            Ok(w) => {
                self.length = w.scheme().length();
                self.id = w
                    .scheme()
                    .identifier()
                    .map(|ch| symbol_of(char::from(ch)).unwrap_or(0));
                self.id_len = 4;
                self.split = Split::Other;
                self.other_k = w.scheme().threshold();
                self.other_n = w.scheme().shares();
                self.work = Some(w);
                self.made.clear();
                self.seq.clear();
                self.replay();
                self.sample = true;
                self.complete(c);
                true
            }
            Err(_) => {
                self.note = Some(Note::NoSample);
                false
            }
        }
    }

    /// Costs what [`Make::put`] costs for each character. **Use a sample** in Practice (§12): the
    /// characters left of the entry, as typed, from the sample's own shares, share by share.
    fn use_sample(&mut self, c: &Compute) {
        let Some(set) = self.demo.as_ref() else {
            return;
        };
        let data: Vec<Zeroizing<Vec<u8>>> = set
            .iter()
            .map(|s| Zeroizing::new(s.payload().to_vec()))
            .collect();
        if data.is_empty() || data.iter().any(|d| d.is_empty()) {
            return;
        }
        self.seq.clear();
        self.replay();
        while let Some((share, n)) = self.front() {
            let from = &data[share % data.len()];
            let v = from[n % from.len()];
            let before = self.entered_all();
            self.put(c, v, None);
            if self.entered_all() == before {
                break;
            }
        }
    }

    /// Costs the header's columns of every worksheet. The work set for the scheme and identifier
    /// chosen.
    fn begin(&mut self, c: &Compute) -> bool {
        let (k, n) = self.k_n();
        let id = self
            .id
            .map(|v| faraday_bip::codex32::CHARSET[usize::from(v & 31)]);
        match Scheme::new(k, n, id, self.length).and_then(|s| WorkSet::new(c, s)) {
            Ok(w) => {
                self.made = w
                    .scheme()
                    .initial_indices()
                    .iter()
                    .map(|_| Vec::new())
                    .collect();
                self.work = Some(w);
                true
            }
            Err(e) => {
                self.note = Some(Note::Refused(e));
                false
            }
        }
    }

    /// A key of the computer's keyboard, or of the codex32 keyboard on screen, to the open
    /// card's field. Costs what [`Make::roll`] or [`Make::next`] costs.
    pub fn key(&mut self, c: &Compute, k: Key) {
        if self.locked {
            return;
        }
        let was = self.rolled_at();
        self.key_to(c, k);
        self.after_rolls(was);
    }

    fn key_to(&mut self, c: &Compute, k: Key) {
        let ch = match k {
            Key::Char(ch) => Some(ch),
            _ => None,
        };
        let back = k == Key::Backspace;
        let done = k == Key::Enter;
        match (self.open, ch) {
            // Add a share's index, typed over the one offered (§8.2).
            (Some(Card::Scheme), Some(ch))
                if self.given == Some(Given::Add) && self.work.is_none() =>
            {
                if let Some(v) = symbol_of(ch) {
                    self.add_at = faraday_bip::codex32::CHARSET[usize::from(v & 31)];
                    self.note = None;
                }
            }
            (Some(Card::Identifier), Some(ch)) if self.work.is_none() => {
                if let Some(v) = symbol_of(ch)
                    && self.id_len < 4
                {
                    self.id[usize::from(self.id_len)] = v;
                    self.id_len += 1;
                    self.note = None;
                }
            }
            (Some(Card::Identifier), None) if back && self.work.is_none() => {
                self.id_len = self.id_len.saturating_sub(1);
                self.note = None;
            }
            (Some(Card::Enter), Some(ch)) => match self.way {
                Way::Dice => {
                    if let Some(d) = ch.to_digit(10).and_then(|d| u8::try_from(d).ok()) {
                        self.digit(c, d);
                    } else if ch == ' ' {
                        self.take_pending(c);
                    }
                }
                Way::Typed => {
                    if let Some(v) = symbol_of(ch) {
                        self.put(c, v, None);
                    }
                }
                Way::Shares => {}
            },
            (Some(Card::Enter), None) if back && self.pending.is_some() => self.pending = None,
            (Some(Card::Enter), None) if done && self.pending.is_some() => self.take_pending(c),
            (Some(Card::Enter), None) if back => self.undo(),
            (Some(Card::Strings), Some(ch)) => self.type_back(ch),
            (Some(Card::Strings), None) if back => {
                self.back.typed.pop();
                self.back.differs = None;
            }
            (_, None) if done => self.next(c),
            _ => {}
        }
    }

    /// A face pressed on the dice's pad: one die's face, in the booklet's order. Only on the
    /// entry with the dice way and a character still to enter.
    pub fn face(&mut self, c: &Compute, f: u8) {
        if self.locked || self.open != Some(Card::Enter) || self.way != Way::Dice {
            return;
        }
        let was = self.rolled_at();
        self.pending = None;
        if (1..=self.dice_choice.faces).contains(&f) {
            self.roll(c, f);
        }
        self.after_rolls(was);
    }

    // ----- The entry -----

    /// The dice's faces become `n`; an earlier character keeps the faces it was rolled with.
    /// Cheap.
    fn set_faces(&mut self, n: u8) {
        if booklet::faces_ok(n) {
            self.dice_choice.faces = n;
            self.replay();
        }
    }

    /// Other dice chosen: between characters they are simply taken; in the middle of one, its
    /// rolls so far are cleared (they were of the other dice), and the note says so.
    fn change_faces(&mut self, n: u8) {
        if n == self.dice_choice.faces {
            return;
        }
        if !self.dice_changeable() {
            self.seq.clear();
            self.pending = None;
            self.note = Some(Note::DiceChanged);
        }
        self.set_faces(n);
    }

    /// Costs what [`Make::roll`] costs. A digit typed on the keyboard: a face at once where it
    /// cannot begin a face of two digits on these dice; else it waits for the units digit (10 to
    /// 20), Space or Enter. A tens digit followed by a digit that would pass the dice's faces is
    /// a face alone, and the new digit starts over. On ten-faced dice a 0 alone is 10, as a die
    /// numbered 0 to 9 reads.
    fn digit(&mut self, c: &Compute, d: u8) {
        let n = self.dice_choice.faces;
        if let Some(tens) = self.pending.take() {
            let v = tens * 10 + d;
            if v <= n {
                self.roll(c, v);
                return;
            }
            self.roll(c, tens);
        }
        if d >= 1 && d * 10 <= n {
            self.pending = Some(d);
        } else if (1..=n).contains(&d) {
            self.roll(c, d);
        } else if d == 0 && n == 10 {
            // A ten-faced die numbered 0 to 9: its 0 is 10.
            self.roll(c, 10);
        }
    }

    /// Costs what [`Make::roll`] costs. The tens digit waiting, taken as a face of one digit.
    fn take_pending(&mut self, c: &Compute) {
        if let Some(d) = self.pending.take() {
            self.roll(c, d);
        }
    }

    /// Characters entered so far, of every initial share.
    fn entered_all(&self) -> usize {
        self.work
            .as_ref()
            .map_or(0, |w| (0..w.inputs().len()).map(|s| w.entered(s)).sum())
    }

    /// Costs a worksheet column of each sheet the character is in, and at a share's last
    /// character its checksum, and at the set's last the set, its key's fingerprint and the
    /// first string's Codex32QR. One die's face, in the booklet's order.
    fn roll(&mut self, c: &Compute, face: u8) {
        if self.front().is_none() {
            return;
        }
        // A character held whole goes into its box before a face of the next.
        self.put_whole(c);
        self.push_face(face);
        self.put_whole(c);
    }

    /// A face onto the character in progress, the sheet worked again; a character it makes whole
    /// stays out of its box. Cheap.
    fn push_face(&mut self, face: u8) {
        self.seq.push(face);
        self.replay();
    }

    /// Costs what [`Make::put`] costs. The character in progress, once whole, into its box;
    /// nothing while it is not.
    fn put_whole(&mut self, c: &Compute) {
        if self.seq.is_empty() {
            return;
        }
        if let Ok(ch) = self.dice.character() {
            let value = symbol_of(char::from(ch)).unwrap_or(0);
            let seq = std::mem::take(&mut self.seq);
            let rows = std::mem::take(&mut self.rows);
            self.replay();
            self.put(c, value, Some((seq, rows)));
        }
    }

    /// Works `seq` out on the booklet's sheet again: the rolls, the pairs completed, an equal
    /// pair struck and its die rolled again. Cheap: a few dozen faces at most.
    fn replay(&mut self) {
        self.dice = BookletChar::with_faces(self.dice_choice.faces).unwrap_or_default();
        self.rows.clear();
        self.equal = None;
        for &face in self.seq.iter() {
            let place = (0..2 * BOOKLET_DICE).find(|&p| {
                if p < BOOKLET_DICE {
                    self.dice.first(p).is_none()
                } else {
                    self.dice.second(p - BOOKLET_DICE).is_none()
                }
            });
            if self.dice.push(face).is_err() {
                continue;
            }
            self.equal = None;
            if let Some(p) = place.filter(|&p| p >= BOOKLET_DICE) {
                let die = p - BOOKLET_DICE;
                let row = DieRow {
                    die: u8::try_from(die).unwrap_or(0),
                    first: self.dice.first(die).unwrap_or(0),
                    second: face,
                };
                self.rows.push(row);
                if row.bit().is_none() {
                    self.dice.redo(die);
                    self.equal = u8::try_from(die).ok();
                }
            }
        }
        self.lines = crate::dice_view::DiceLines::of(&self.dice, &self.rows);
    }

    /// Costs what [`Make::roll`] costs. A character, rolled (`seq`) or typed, into the share
    /// being entered.
    fn put(&mut self, c: &Compute, value: u8, rolled: Option<Rolled>) {
        let Some((share, _)) = self.front() else {
            return;
        };
        let Some(work) = self.work.as_mut() else {
            return;
        };
        if let Err(e) = work.push(c, share, value) {
            self.note = Some(Note::Refused(e));
            return;
        }
        let typed = rolled.is_none();
        let (seq, rows) = rolled.unwrap_or_default();
        self.rolled |= !typed;
        self.typed |= typed;
        let faces = if typed {
            booklet::BOOKLET_FACES
        } else {
            self.dice_choice.faces
        };
        if let Some(list) = self.made.get_mut(share) {
            let mut made = Made {
                seq,
                rows,
                value,
                typed,
                faces,
                line: SecretText::new(),
            };
            made.line = crate::body::made_line(&made);
            list.push(made);
        }
        self.note = None;
        if work.is_complete() {
            self.complete(c);
        }
    }

    /// Costs an HMAC-SHA512 and an elliptic-curve multiplication (the key's fingerprint), a QR
    /// encoding and a checksum worksheet of each share made. Takes the finished set's strings,
    /// as a paper form, its key's fingerprint.
    fn complete(&mut self, c: &Compute) {
        let Some(work) = self.work.as_ref() else {
            return;
        };
        self.strings = work.strings(Reveal::PaperForm);
        self.fingerprint = work.fingerprint(c).map(|f| f.0);
        self.at = 0;
        self.encode_qr(c);
    }

    /// Takes back the last face of the character in progress, or, with none, the last character,
    /// its rolls back on the sheet less the last.
    fn undo(&mut self) {
        // A set typed in, or Practice's sample, has no entry to take back.
        if self.work.as_ref().is_some_and(WorkSet::is_given) {
            return;
        }
        self.undo_entry();
        self.replay();
    }

    /// [`Make::undo`] on the entry alone.
    fn undo_entry(&mut self) {
        if !self.seq.is_empty() {
            self.seq.pop();
            self.replay();
            return;
        }
        let share = match self.front() {
            Some((s, 0)) if s > 0 => s - 1,
            Some((s, _)) => s,
            None => self.made.len().saturating_sub(1),
        };
        let Some(work) = self.work.as_mut() else {
            return;
        };
        if work.entered(share) == 0 {
            return;
        }
        work.pop(share);
        self.strings = None;
        self.fingerprint = None;
        self.qr = None;
        self.qr_on = false;
        if let Some(m) = self.made.get_mut(share).and_then(Vec::pop)
            && !m.typed
        {
            // Its rolls come back on the dice they were rolled with.
            self.dice_choice.faces = m.faces;
            self.seq = Zeroizing::new(m.seq.to_vec());
            self.seq.pop();
            self.replay();
        }
    }

    /// Where the entry stands, for [`Make::after_rolls`]: the front and the faces of the
    /// character in progress.
    fn rolled_at(&self) -> (Option<(usize, usize)>, usize) {
        (self.front(), self.seq.len())
    }

    /// The entry moved on from `was`: a share's rolling done closes the dice sheet to its head
    /// row, a roll opens it.
    fn after_rolls(&mut self, (front, rolled): (Option<(usize, usize)>, usize)) {
        let share = |f: Option<(usize, usize)>| f.map(|f| f.0);
        let now = self.front();
        if front.is_some() && share(now) != share(front) {
            self.dice_open = false;
        } else if self.seq.len() > rolled || (now != front && now.is_some()) {
            self.dice_open = true;
        }
        self.cell_lines = crate::cell_view::lines(self);
    }

    // ----- The strings -----

    /// Costs a QR encoding. The string shown's Codex32QR code, kept: at 48 characters only
    /// (§10.2), upper case, byte mode, version 3, level L.
    fn encode_qr(&mut self, c: &Compute) {
        self.qr = None;
        let Some(s) = self.strings().and_then(|s| s.get(self.at)) else {
            return;
        };
        self.qr = faraday_codec::qr::codex32qr(c, s);
    }

    /// Costs a QR encoding. Shows string `at`, nothing typed back.
    fn show_string(&mut self, c: &Compute) {
        self.back.typed.clear();
        self.back.differs = None;
        self.back.skip_ask = false;
        self.qr_on = false;
        self.encode_qr(c);
    }

    /// A character typed back, from box 4; the whole string typed compared box by box.
    fn type_back(&mut self, ch: char) {
        let Some(s) = self.strings().and_then(|s| s.get(self.at)) else {
            return;
        };
        let room = s.len().saturating_sub(3);
        if symbol_of(ch).is_none() || self.back.typed.len() >= room {
            return;
        }
        let want = Text::of(s.get(3..).unwrap_or(""));
        self.back.typed.push(ch.to_ascii_lowercase());
        self.back.skip_ask = false;
        if self.back.typed.len() == room {
            self.back.differs = want
                .bytes()
                .zip(self.back.typed.as_str().bytes())
                .position(|(a, b)| a != b)
                .map(|p| p + 4);
            if self.back.differs.is_none()
                && let Some(done) = self.back.checked.get_mut(self.at)
            {
                *done = true;
            }
        }
    }

    /// Costs a QR encoding. The Strings card's Continue: the next string once this one is typed
    /// back the same (or skipped), and Strings made after the last.
    fn string_next(&mut self, c: &Compute) {
        if !self.back.checked.get(self.at).copied().unwrap_or(false) {
            self.note = Some(Note::TypeItBack);
            return;
        }
        let n = self.strings().map_or(0, <[_]>::len);
        if self.at + 1 < n {
            self.at += 1;
            self.note = None;
            self.show_string(c);
        } else {
            self.finish(Card::Strings, Card::Made);
        }
    }

    /// Costs what [`Make::string_next`] costs. Skip: a first press asks, a second goes on
    /// without the typing back. Only on Strings.
    fn skip(&mut self, c: &Compute) {
        if self.open != Some(Card::Strings) {
            return;
        }
        if self.back.skip_ask {
            if let Some(done) = self.back.checked.get_mut(self.at) {
                *done = true;
            }
            self.string_next(c);
        } else {
            self.back.skip_ask = true;
        }
    }

    /// The string's Codex32QR code put away, its modules wiped as it drops.
    pub fn hide_qr(&mut self) {
        self.qr = None;
        self.qr_on = false;
    }

    /// The key is loaded (Lock in): nothing changes after this.
    pub fn set_locked(&mut self) {
        self.locked = true;
        self.done[usize::from(Card::Made.index())] = true;
        self.note = None;
    }

    /// Lock in was refused: the session's refusal is the card's note.
    pub fn refused(&mut self, why: faraday_keys::Refusal) {
        self.note = Some(Note::Keys(why));
    }

    /// Whether Lock in may load the key: not loaded, Strings made is open and the set is whole.
    #[must_use]
    pub fn ready_to_lock(&self) -> bool {
        !self.locked
            && self.open == Some(Card::Made)
            && self.work.as_ref().is_some_and(WorkSet::is_complete)
    }

    /// The Check on another device record's sets to try (§6.8), as the share indices of each
    /// set: subsets of `k` share indices in which every string is at least once; `ceil(n / k)`
    /// of them. None for the secret alone.
    #[must_use]
    pub fn sets_to_try(&self) -> Vec<Vec<u8>> {
        let (k, n) = self.k_n();
        if k == 0 {
            return Vec::new();
        }
        let order = &INDEX_ORDER[..usize::from(n)];
        let (k, n) = (usize::from(k), usize::from(n));
        (0..n.div_ceil(k))
            .map(|t| (0..k).map(|i| order[(t * k + i) % n]).collect())
            .collect()
    }
}

#[cfg(test)]
mod leak {
    use super::Made;
    use crate::types::DieRow;
    use faraday_crypto::Zeroizing;
    use faraday_leak_scan::Leak;

    /// Invariant: how a rolled character was made wipes its faces and its dice pairs when it drops.
    /// Regression: `Made`'s faces or pairs stopped being a wiping buffer, so a share's dice rolls stayed in their blocks.
    /// Owner: app
    #[test]
    fn a_dropped_made_character_wipes_its_rolls() {
        let seq = vec![6, 2, 5, 1, 4, 3, 6, 6, 2, 1, 5, 3];
        // Each pair's die and values alike, so the form does not hang on the fields' order.
        let rows: Vec<DieRow> = [5, 3, 6, 2]
            .iter()
            .map(|&v| DieRow {
                die: v,
                first: v,
                second: v,
            })
            .collect();
        let row_form = [5, 5, 5, 3, 3, 3, 6, 6, 6, 2, 2, 2];
        let make = || Made {
            seq: Zeroizing::new(seq.clone()),
            rows: Zeroizing::new(rows.clone()),
            value: 17,
            typed: false,
            faces: 6,
            line: faraday_text::secret::SecretText::new(),
        };
        assert!(Leak::wiped(&seq, make));
        assert!(Leak::wiped(&row_form, make));
    }
}
