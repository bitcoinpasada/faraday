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
//! The set's actions (§9.7) take the strings typed in on the item's own field, ask the draw a new
//! set waits for under a ticket, and keep what they make in the plan a vault keeps.
//!
//! **Open:** who sends the strings made (the plan's split job), and the session's record of a
//! set made or a share added.

pub(crate) mod card;
mod copy;
mod glue;
pub(crate) mod rules;
pub(crate) mod set;

use faraday_kernel::reveal::{Answer, Reveal};
use faraday_kernel::{AtLock, Gate, Holds, Ticket, Waiting};
use faraday_plan::codex32::{C32, CHARSET};
use faraday_port::event::Key;
use faraday_present::reveal::{dots, or_masked};
use faraday_text::secret::SecretText;

pub(crate) use glue::{C32Onward, SetAction};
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
    /// What is typed is masked, at a lock or the idle warning, until the next key.
    shut: bool,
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
            shut: false,
            found: None,
            skip_ask: false,
            held: Vec::new(),
            proven: Vec::new(),
            rebuilds: None,
            set: set::SetStep::None,
            note: None,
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

    /// What is typed as it is drawn: a bullet for each character while it is masked.
    pub(crate) fn typed_drawn(&self) -> faraday_organisms::Shown<'_> {
        let masked = self.shut.then(|| dots(self.typed.as_str().chars().count()));
        or_masked(masked, self.typed.as_str())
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
        self.qr = None;
        self.typed.clear();
        self.shut = false;
        self.found = None;
        self.skip_ask = false;
    }

    /// Back to the list of strings.
    pub(crate) fn list(&mut self) {
        self.at = None;
        self.qr = None;
        self.typed.clear();
        self.shut = false;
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
    /// string typed whole once it holds, to be counted towards the rebuild; a string at an index
    /// the set's facts mark `destroyed` is not taken.
    pub(crate) fn key(&mut self, form: &C32, destroyed: &[usize], key: Key) -> Option<SecretText> {
        let room = usize::from(form.length).saturating_sub(3);
        // Any key shows what is typed again, so a string is never typed blind.
        self.shut = false;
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
        let found = rules::not_destroyed(
            rules::check(form, j, whole.as_str(), self.made(j)),
            destroyed,
        );
        self.found = Some(found);
        matches!(found, Found::Holds(_)).then_some(whole)
    }

    /// What a camera read off the drawn Codex32QR of the string open: read as that string typed
    /// back whole, either case, and checked as [`Strings::key`] checks it. Returns the string
    /// once it holds, and whether it equals a string made here, which is the only scan that
    /// counts as checked. A string at an index the set's facts mark `destroyed` is not taken.
    pub(crate) fn scanned(
        &mut self,
        form: &C32,
        destroyed: &[usize],
        text: &str,
    ) -> Option<(SecretText, bool)> {
        let j = self.at?;
        let mut whole = SecretText::new();
        for c in text.trim().chars() {
            whole.push(c.to_ascii_lowercase());
        }
        if whole.len() != usize::from(form.length)
            || faraday_intake::codex32::read(whole.as_str()).is_none()
        {
            self.found = Some(Found::Differs(Differs::NotAString));
            return None;
        }
        self.typed.set(whole.get(3..).unwrap_or(""));
        self.shut = false;
        self.skip_ask = false;
        let found = rules::not_destroyed(
            rules::check(form, j, whole.as_str(), self.made(j)),
            destroyed,
        );
        self.found = Some(found);
        let equals_made = self.made(j).is_some();
        matches!(found, Found::Holds(_)).then_some((whole, equals_made))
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

    /// The Codex32QR of the string shown goes with it.
    fn drop_qr(&mut self) {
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

    /// The Codex32QR of string `shown`, the one on show: drawn, or put away. Only a string shown
    /// (the device check cleared it) of 48 characters has one.
    fn toggle_qr(&mut self, c: &faraday_crypto::work::Compute, shown: Option<usize>) {
        if self.qr.take().is_some() {
            return;
        }
        if let Some(s) = shown.and_then(|j| self.made(j)) {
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

    /// The string open was typed whole and is not the one the key here has in its place.
    pub(crate) fn not_the_keys(&mut self) {
        self.found = Some(Found::Differs(Differs::NotTheKeys));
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

    /// The strings of the set that hold, one of each: those made here, those typed back and proved,
    /// then those that wait for others to prove them.
    pub(crate) fn strings_here(&self) -> Vec<SecretText> {
        let made = self.made.iter().map(|(j, s)| (*j, s.as_str()));
        let proved = self.held().filter(|(j, _)| self.proven.contains(j));
        let mut out: Vec<(usize, SecretText)> = Vec::with_capacity(32);
        for (j, s) in made.chain(proved).chain(self.held()) {
            if !out.iter().any(|(x, _)| *x == j) {
                out.push((j, SecretText::of(s)));
            }
        }
        out.into_iter().map(|x| x.1).collect()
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
    faraday_intake::codex32::index_of(s)
}

impl AtLock for Strings {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            typed: !self.made.is_empty()
                || !self.typed.is_empty()
                || !self.held.is_empty()
                || !self.aside.is_empty(),
            ..Holds::NONE
        }
    }

    /// What is shown goes; what was typed stays, masked where it is of a string (a new set's
    /// identifier is no secret).
    fn hide(&mut self) {
        self.qr = None;
        if self.typed.is_empty() {
            self.list();
        } else {
            self.shut = self.at.is_some() || matches!(self.set, set::SetStep::Typing(_));
        }
    }

    fn at_lock(&mut self) {
        *self = Strings::new(self.seed);
    }
}

/// The codex32 items of the backup, one for each seed that has strings, and the strings checked.
/// A string made here shows through the reveal part, keyed by its seed and index: it opens only
/// on the device check's answer to its own ask, and only while it is the string at hand.
#[derive(AtLock)]
pub(crate) struct Codex {
    #[lock(typed)]
    items: Vec<Strings>,
    #[lock(shown)]
    reveal: Reveal<(usize, usize)>,
    /// The draw a new set waits for: an answer to an earlier ask, or after the lock, is dropped.
    #[lock(session)]
    draw: Waiting,
}

impl Default for Codex {
    fn default() -> Codex {
        Codex {
            items: Vec::new(),
            // Slot 1: the copy item's reveal part is slot 0, and both take the flow's answers.
            reveal: Reveal::new(1),
            draw: Waiting::default(),
        }
    }
}

impl Codex {
    /// A new set's draw is asked: the ticket its answer must carry. A draw asked before is no
    /// longer waited for.
    pub(crate) fn draw_begin(&mut self) -> Ticket {
        self.draw.begin()
    }

    /// Whether `ticket` is the draw last asked and still waited for; it is waited for no more.
    pub(crate) fn draw_take(&mut self, ticket: Ticket) -> bool {
        self.draw.take(ticket)
    }

    /// The reveal part, which the drawing reads.
    pub(crate) fn reveal(&self) -> &Reveal<(usize, usize)> {
        &self.reveal
    }

    /// The index of seed `seed`'s string on show: the string at hand, opened by the device check.
    fn open_at(&self, seed: usize) -> Option<usize> {
        let j = self.item(seed)?.at()?;
        self.reveal.is_open((seed, j)).then_some(j)
    }

    /// Seed `seed`'s string made here that is on show, which the drawing is lent only while open.
    pub(crate) fn shown(&self, seed: usize) -> Option<&str> {
        self.item(seed)?.made(self.open_at(seed)?)
    }

    /// A press on Show (or Hide) of seed `seed`'s string `j`: on show, it closes; otherwise the
    /// device check is asked under the gate returned. A string not made here asks nothing.
    pub(crate) fn press_show(&mut self, seed: usize, j: usize) -> Option<Gate> {
        if !self.reveal.is_open((seed, j)) && self.item(seed).and_then(|s| s.made(j)).is_none() {
            return None;
        }
        let gate = self.reveal.press((seed, j));
        self.settle();
        gate
    }

    /// The device check answered: the string asked for opens, if the answer is to its own ask and
    /// it is still the string at hand.
    pub(crate) fn revealed(&mut self, a: Answer) {
        let _ = self.reveal.answer(a);
        self.settle();
    }

    /// Strings of seed `seed`'s set were made here: kept, and whatever was on show or asked for
    /// goes, as a string made again is another secret.
    pub(crate) fn keep(&mut self, seed: usize, strings: Vec<(usize, SecretText)>) {
        self.reveal.forget();
        self.item_mut(seed).keep(strings);
        self.settle();
    }

    /// Seed `seed`'s item starts over (its old set's strings are gone), and whatever was on show or
    /// asked for goes with them.
    pub(crate) fn start_over(&mut self, seed: usize) {
        self.reveal.forget();
        self.draw.forget();
        *self.item_mut(seed) = Strings::new(seed);
        self.settle();
    }

    /// What is on show is only a string made here that is at hand: one no longer at hand (another
    /// opened, the list) or no longer made closes, and the Codex32QR of an item with nothing on
    /// show goes.
    pub(crate) fn settle(&mut self) {
        let Codex { items, reveal, .. } = self;
        for st in items.iter_mut() {
            for j in 0..CHARSET.len() {
                let gone = st.at != Some(j) || st.made(j).is_none();
                if gone && reveal.is_open((st.seed, j)) {
                    let _ = reveal.press((st.seed, j));
                }
            }
            if !st.at.is_some_and(|j| reveal.is_open((st.seed, j))) {
                st.drop_qr();
            }
        }
    }

    /// Seed `seed`'s Codex32QR of the string on show: drawn, or put away.
    pub(crate) fn toggle_qr(&mut self, seed: usize, c: &faraday_crypto::work::Compute) {
        let shown = self.open_at(seed);
        if let Some(st) = self.existing_mut(seed) {
            st.toggle_qr(c, shown);
        }
    }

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
    /// check, never by opening the item again. A draw asked is dropped, so a late answer makes no
    /// set.
    pub(crate) fn put_away(&mut self) {
        self.reveal.forget();
        self.draw.forget();
        for s in &mut self.items {
            s.drop_qr();
            s.stop_asking();
        }
    }

    pub(crate) fn existing_mut(&mut self, seed: usize) -> Option<&mut Strings> {
        self.items.iter_mut().find(|s| s.seed == seed)
    }
}
