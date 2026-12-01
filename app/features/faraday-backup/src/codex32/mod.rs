//! Codex32 strings in a backup (`docs/CODEX32.md` §9): the checklist's item for a seed kept as
//! codex32 strings.
//!
//! - **A set that exists** (§9.4): nothing is made; **Check my copy** takes each string placed,
//!   typed back from the paper, and checks its checksum and its header against the set's facts;
//!   once enough are typed, that they rebuild this seed.
//! - **Strings made here** (a set the plan made): the string typed back is compared with the one
//!   made, box for box. A string scanned from a drawn copy counts only when it equals a string
//!   made here.
//!
//! What is here is the item's state and its rules, which read only what they are given; `card`
//! draws it and `update.rs` reaches the keys and the plan. The strings are secret: they are held
//! here in `SecretText`, wiped at a lock, and go with the backup.
//!
//! **Open:** who sends the strings made (the plan's split job), who sends the draw a new set
//! waits for, and the session's record of a set made.

pub(crate) mod card;
mod copy;
mod glue;
pub(crate) mod rules;
pub(crate) mod set;

use faraday_kernel::{AtLock, Holds};
use faraday_plan::codex32::{C32, CHARSET};
use faraday_port::event::Key;
use faraday_text::secret::SecretText;

pub(crate) use glue::SetAction;
pub(crate) use rules::{Differs, Found};

/// The codex32 item of one seed while the backup is open.
pub(crate) struct Strings {
    /// The seed, by its place among the wallet's.
    seed: usize,
    /// The strings made here, each with its index (a bech32 value).
    made: Vec<(usize, SecretText)>,
    /// The string open: its index.
    at: Option<usize>,
    /// Typed back, after `ms1`.
    typed: SecretText,
    /// What the string typed back was found to be.
    found: Option<Found>,
    /// Skip pressed once: the caution is shown.
    skip_ask: bool,
    /// The strings typed back that held, for the check that enough of them rebuild the seed.
    held: Vec<SecretText>,
    /// The indices of the strings held that count as proved: made here, or part of a proof that
    /// rebuilt the key.
    proven: Vec<usize>,
    /// Whether the strings typed back rebuild this seed, once enough are.
    rebuilds: Option<bool>,
    /// The set action under way.
    set: set::SetStep,
    /// What the set action says.
    note: Option<set::Note>,
    /// The string made at this index is shown, once the device check cleared the press.
    shown: Option<usize>,
    /// A press to show the string made at this index waits for the device check.
    revealing: Option<usize>,
    /// The strings typed back, put aside while a set action takes strings of its own.
    aside: Vec<SecretText>,
    /// The indices proved among them.
    aside_proven: Vec<usize>,
    /// The new set is waiting for this many random bytes.
    asked: Option<usize>,
    /// The Codex32QR of the string shown, to copy by hand (48 characters).
    qr: Option<faraday_codec::qr::QrMatrix>,
    /// The block of that Codex32QR marked, by its place in reading order; the row, where it is
    /// marked by rows.
    block: usize,
    /// The Codex32QR is marked row by row rather than block by block.
    rows: bool,
}

impl Strings {
    pub(crate) fn new(seed: usize) -> Strings {
        Strings {
            seed,
            made: Vec::new(),
            at: None,
            typed: SecretText::new(),
            found: None,
            skip_ask: false,
            held: Vec::new(),
            proven: Vec::new(),
            rebuilds: None,
            set: set::SetStep::None,
            note: None,
            shown: None,
            revealing: None,
            aside: Vec::new(),
            aside_proven: Vec::new(),
            asked: None,
            qr: None,
            block: 0,
            rows: false,
        }
    }

    pub(crate) fn at(&self) -> Option<usize> {
        self.at
    }

    pub(crate) fn typed(&self) -> &str {
        self.typed.as_str()
    }

    pub(crate) fn found(&self) -> Option<Found> {
        self.found
    }

    pub(crate) fn skip_asked(&self) -> bool {
        self.skip_ask
    }

    pub(crate) fn rebuilds(&self) -> Option<bool> {
        self.rebuilds
    }

    pub(crate) fn proven(&self) -> &[usize] {
        &self.proven
    }

    /// The string made here at index `j`.
    pub(crate) fn made(&self, j: usize) -> Option<&str> {
        self.made
            .iter()
            .find(|(x, _)| *x == j)
            .map(|(_, s)| s.as_str())
    }

    /// Keeps the strings made, each with its index; one already kept at an index is replaced,
    /// and what was checked of it is no longer so (the caller unchecks it).
    pub(crate) fn keep(&mut self, strings: Vec<(usize, SecretText)>) {
        for (j, s) in strings {
            self.made.retain(|(x, _)| *x != j);
            self.held.retain(|h| index_of_string(h.as_str()) != Some(j));
            self.proven.retain(|&x| x != j);
            self.made.push((j, s));
        }
    }

    /// Opens string `j`: typed back afresh.
    pub(crate) fn open(&mut self, j: usize) {
        self.at = Some(j);
        self.shown = None;
        self.qr = None;
        self.revealing = None;
        self.typed.clear();
        self.found = None;
        self.skip_ask = false;
    }

    /// Back to the list of strings.
    pub(crate) fn list(&mut self) {
        self.at = None;
        self.shown = None;
        self.qr = None;
        self.revealing = None;
        self.typed.clear();
        self.found = None;
        self.skip_ask = false;
    }

    /// A first press of Skip asks; the second goes on. True on the second.
    pub(crate) fn skip(&mut self) -> bool {
        let second = self.skip_ask;
        self.skip_ask = !second;
        second
    }

    /// A key of the codex32 keyboard while string `at` of `form` is open: the character goes
    /// in, or the last comes out. A string is checked only once typed at its full length
    /// (`form.length` less the three of `ms1`); a shorter one is never checked. Returns the
    /// string typed whole once it holds, to be counted towards the rebuild.
    pub(crate) fn key(&mut self, form: &C32, key: Key) -> Option<SecretText> {
        let room = usize::from(form.length).saturating_sub(3);
        match key {
            Key::Char(ch) => {
                let ch = ch.to_ascii_lowercase();
                if self.typed.len() >= room || !ch.is_ascii() || !CHARSET.contains(&(ch as u8)) {
                    return None;
                }
                self.typed.push(ch);
                self.skip_ask = false;
            }
            Key::Backspace => {
                self.typed.pop();
                self.found = None;
                return None;
            }
            _ => return None,
        }
        if self.typed.len() < room {
            return None;
        }
        let j = self.at?;
        let mut whole = SecretText::of("ms1");
        whole.push_str(self.typed.as_str());
        let found = rules::check(form, j, whole.as_str(), self.made(j));
        self.found = Some(found);
        matches!(found, Found::Holds(_)).then_some(whole)
    }

    /// What a camera read off the drawn Codex32QR of the string open: read as that string typed
    /// back whole, either case, and checked as [`Strings::key`] checks it. Returns the string
    /// once it holds, and whether it equals a string made here, which is the only scan that
    /// counts as checked.
    pub(crate) fn scanned(&mut self, form: &C32, text: &str) -> Option<(SecretText, bool)> {
        let j = self.at?;
        let mut whole = SecretText::new();
        for c in text.trim().chars() {
            whole.push(c.to_ascii_lowercase());
        }
        if whole.len() != usize::from(form.length)
            || faraday_bip::codex32::Codex32::parse(whole.as_str()).is_err()
        {
            self.found = Some(Found::Differs(Differs::NotAString));
            return None;
        }
        self.typed.set(whole.get(3..).unwrap_or(""));
        self.skip_ask = false;
        let found = rules::check(form, j, whole.as_str(), self.made(j));
        self.found = Some(found);
        let equals_made = self.made(j).is_some();
        matches!(found, Found::Holds(_)).then_some((whole, equals_made))
    }

    /// A press to show string `j` made here: it waits for the device check. False where no
    /// string is made at `j`.
    pub(crate) fn ask_show(&mut self, j: usize) -> bool {
        let made = self.made(j).is_some();
        self.revealing = made.then_some(j);
        made
    }

    /// Says `note` under the set action, which stays where it is.
    pub(crate) fn say(&mut self, note: set::Note) {
        self.note = Some(note);
        self.asked = None;
    }

    /// The new set waits for `len` random bytes.
    pub(crate) fn ask_draw(&mut self, len: usize) {
        self.note = None;
        self.asked = Some(len);
    }

    pub(crate) fn asked(&self) -> Option<usize> {
        self.asked
    }

    pub(crate) fn stop_asking(&mut self) {
        self.asked = None;
    }

    /// The device check cleared the press: the string asked for shows.
    pub(crate) fn cleared(&mut self) {
        self.shown = self.revealing.take().filter(|&j| self.at == Some(j));
    }

    /// The string made here that is shown, if the device check cleared it.
    pub(crate) fn shown(&self) -> Option<&str> {
        self.made(self.shown?)
    }

    /// Puts away the string shown, its code and a reveal waiting for the device check.
    pub(crate) fn put_away(&mut self) {
        self.shown = None;
        self.qr = None;
        self.revealing = None;
    }

    /// Hides the string shown.
    pub(crate) fn unshow(&mut self) {
        self.shown = None;
        self.qr = None;
    }

    pub(crate) fn qr(&self) -> Option<&faraday_codec::qr::QrMatrix> {
        self.qr.as_ref()
    }

    pub(crate) fn block(&self) -> usize {
        self.block
    }

    pub(crate) fn by_rows(&self) -> bool {
        self.rows
    }

    /// The Codex32QR of the string shown: drawn, or put away. Only a string shown (the device
    /// check cleared it) of 48 characters has one.
    pub(crate) fn toggle_qr(&mut self, c: &faraday_crypto::work::Compute) {
        if self.qr.take().is_some() {
            return;
        }
        if let Some(s) = self.shown() {
            self.qr = faraday_codec::qr::codex32qr(c, s);
            self.block = 0;
        }
    }

    /// The block (or row) marked: `at`, kept within the code's blocks (rows).
    pub(crate) fn mark(&mut self, at: usize) {
        let Some(n) = self.qr.as_ref().map(faraday_codec::qr::QrMatrix::size) else {
            return;
        };
        let count = if self.rows {
            n
        } else {
            faraday_organisms::qr_grid::copy_blocks(n).pow(2)
        };
        self.block = at.min(count.saturating_sub(1));
    }

    /// Marked by rows (`true`) or by blocks, from the first.
    pub(crate) fn mark_rows(&mut self, rows: bool) {
        self.rows = rows;
        self.block = 0;
    }

    /// Keeps a string typed back that held, once.
    pub(crate) fn hold(&mut self, whole: SecretText) {
        if !self.held.iter().any(|h| h.as_str() == whole.as_str()) {
            self.held.push(whole);
        }
    }

    /// String `j` counts as proved.
    pub(crate) fn prove_index(&mut self, j: usize) {
        if !self.proven.contains(&j) {
            self.proven.push(j);
        }
    }

    /// The strings held, with each one's index, for the proof: those proved and those waiting.
    pub(crate) fn held(&self) -> impl Iterator<Item = (usize, &str)> {
        self.held
            .iter()
            .filter_map(|h| Some((index_of_string(h.as_str())?, h.as_str())))
    }

    /// The strings that did not prove are typed again.
    pub(crate) fn drop_held(&mut self, js: &[usize]) {
        self.held
            .retain(|h| index_of_string(h.as_str()).is_none_or(|j| !js.contains(&j)));
    }

    pub(crate) fn set_rebuilds(&mut self, r: Option<bool>) {
        self.rebuilds = r;
    }

    pub(crate) fn all_held(&self) -> Vec<&str> {
        self.held.iter().map(SecretText::as_str).collect()
    }
}

/// The share index of codex32 string `s`, as its value.
fn index_of_string(s: &str) -> Option<usize> {
    faraday_plan::codex32::index_of(*s.as_bytes().get(8)?)
}

impl AtLock for Strings {
    fn holds(&self) -> Holds {
        Holds {
            typed: !self.made.is_empty()
                || !self.typed.is_empty()
                || !self.held.is_empty()
                || !self.aside.is_empty(),
            ..Holds::NONE
        }
    }

    /// What is shown goes; what was typed stays.
    fn hide(&mut self) {
        self.shown = None;
        self.qr = None;
        self.revealing = None;
        if self.typed.is_empty() {
            self.list();
        }
    }

    fn at_lock(&mut self) {
        *self = Strings::new(self.seed);
    }
}

/// The codex32 items of the backup, one for each seed that has strings, and the strings checked.
#[derive(Default)]
pub(crate) struct Codex {
    items: Vec<Strings>,
}

impl Codex {
    pub(crate) fn item(&self, seed: usize) -> Option<&Strings> {
        self.items.iter().find(|s| s.seed == seed)
    }

    pub(crate) fn item_mut(&mut self, seed: usize) -> &mut Strings {
        match self.items.iter().position(|s| s.seed == seed) {
            Some(n) => &mut self.items[n],
            None => {
                self.items.push(Strings::new(seed));
                let last = self.items.len() - 1;
                &mut self.items[last]
            }
        }
    }

    /// Every item's shown string put away: a string shown comes back only through the device
    /// check, never by opening the item again.
    pub(crate) fn put_away(&mut self) {
        for s in &mut self.items {
            s.put_away();
        }
    }

    pub(crate) fn existing_mut(&mut self, seed: usize) -> Option<&mut Strings> {
        self.items.iter_mut().find(|s| s.seed == seed)
    }
}

impl AtLock for Codex {
    fn holds(&self) -> Holds {
        self.items
            .iter()
            .fold(Holds::NONE, |h, s| h.merge(s.holds()))
    }

    fn hide(&mut self) {
        for s in &mut self.items {
            s.hide();
        }
    }

    fn at_lock(&mut self) {
        for s in &mut self.items {
            s.at_lock();
        }
        self.items.clear();
    }
}
