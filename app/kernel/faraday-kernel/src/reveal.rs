//! The reveal part (04 §12.6.6, 06 §7): what a feature holds for each secret it shows. It asks the
//! device check under a gate of its own, opens only on the answer to the ask it has out, and
//! closes at a hide (every step change, a frame sheet over the page but the menu and the guide, a
//! code coming on the screen, the idle warning's Hide) and at a lock. A hide keeps the ask out,
//! since the device check's own sheet hides the page while it asks; a lock and a forget (Left,
//! the feature's reset) drop it. It holds no secret value: the feature keeps or makes the value
//! and lends it to the drawing only while its key is open.

use crate::handle::Gate;
use crate::lock::{AtLock, Holds};
use crate::message::Public;

/// The most parts one feature holds: a part's slot is below it, so the low bits of a gate say
/// which part asked.
const SLOTS: u32 = 8;

/// The device check's answer to a reveal ask, as a composite or root routes it to the feature
/// that asked. Its gate is private: a feature hands the answer to its part and never reads it.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Answer(Gate);

impl Answer {
    /// The device check cleared `gate`. Only a composite or root, which routes the answer, makes
    /// one: `lint-layers` K9 rule g refuses it in a feature crate.
    #[must_use]
    pub fn cleared(gate: Gate) -> Answer {
        Answer(gate)
    }
}

/// One reveal: which of its secrets (`K`, `()` for one) are on show, and the ask it has out.
pub struct Reveal<K> {
    /// Which part of the feature this is, below [`SLOTS`].
    slot: u32,
    /// The asks made so far; every ask's gate carries a count no earlier ask had.
    count: u32,
    /// The ask out: its gate and the key it is for.
    asked: Option<(Gate, K)>,
    /// The keys on show.
    open: Vec<K>,
}

impl<K: Copy + Eq> Reveal<K> {
    /// A part with nothing asked and nothing on show. `slot` is 0 to 7, one per part the feature
    /// holds, so no two of its parts mint the same gate; a larger one is taken modulo 8.
    #[must_use]
    pub fn new(slot: u8) -> Reveal<K> {
        Reveal {
            slot: u32::from(slot) % SLOTS,
            count: 0,
            asked: None,
            open: Vec::new(),
        }
    }

    /// A press on `k`'s Show or eye. On show, it closes and nothing is asked. Otherwise a fresh
    /// gate is asked for, replacing any ask out, and returned for the feature's `Out::Reveal`.
    pub fn press(&mut self, k: K) -> Option<Gate> {
        self.ask(k, false)
    }

    /// A press on the Show of `k` where `k` is drawn as a code (a SeedQR): as `press`, but the
    /// gate is a code's, so the device check takes every other secret off the screen before it
    /// answers (F349).
    pub fn press_code(&mut self, k: K) -> Option<Gate> {
        self.ask(k, true)
    }

    fn ask(&mut self, k: K, code: bool) -> Option<Gate> {
        if self.is_open(k) {
            self.open.retain(|o| *o != k);
            return None;
        }
        self.count = self.count.wrapping_add(1);
        let gate = Gate::app(self.count.wrapping_mul(SLOTS) | self.slot);
        let gate = if code { gate.coded() } else { gate };
        self.asked = Some((gate, k));
        Some(gate)
    }

    /// The device check's answer: opens and returns the key only when it answers the ask out;
    /// any other answer (another part's, an earlier ask's, one after a hide) changes nothing.
    pub fn answer(&mut self, a: Answer) -> Option<K> {
        let (gate, k) = self.asked?;
        if a.0 != gate {
            return None;
        }
        self.asked = None;
        if !self.open.contains(&k) {
            self.open.push(k);
        }
        Some(k)
    }

    /// Whether `k` is on show.
    #[must_use]
    pub fn is_open(&self, k: K) -> bool {
        self.open.contains(&k)
    }

    /// Whether an ask for `k` is out, waiting for the device check.
    #[must_use]
    pub fn asked(&self, k: K) -> bool {
        self.asked.is_some_and(|(_, a)| a == k)
    }

    /// Everything off the screen. The ask out stays: the Devices sheet that asks the person
    /// hides the page under it, and its answer opens the key once I understand is pressed. A step
    /// change is a hide too and keeps the ask, which can only happen while that sheet is up.
    pub fn hide(&mut self) {
        self.open.clear();
    }

    /// Everything off the screen and the ask dropped, so an answer that comes later opens
    /// nothing: at a lock, at Left and when the feature resets or what it shows is replaced.
    pub fn forget(&mut self) {
        self.open.clear();
        self.asked = None;
    }

    /// The reveal as [`Reveal::forget`] leaves it, taken out to stand in the state a feature
    /// builds anew (a reset, a Left that drops the flow), a new one left behind. Its count of asks
    /// goes on, so the answer to an ask made before the rebuild is no later ask's.
    #[must_use]
    pub fn take_forgotten(&mut self) -> Reveal<K> {
        self.forget();
        let fresh = Reveal::new(self.slot as u8);
        core::mem::replace(self, fresh)
    }
}

impl<K: Copy + Eq> AtLock for Reveal<K> {
    // A stick arrived: everything off the screen and the ask out dropped, so an answer the
    // device check gives later opens nothing (SECURITY-MODEL).
    fn stick_arrived(&mut self) {
        Reveal::forget(self);
    }

    fn holds(&self) -> Holds {
        Holds::secret(!self.open.is_empty())
    }

    fn hide(&mut self) {
        Reveal::hide(self);
    }

    fn at_lock(&mut self) {
        Reveal::forget(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gate(r: &mut Reveal<u8>, k: u8) -> Gate {
        r.press(k).unwrap_or_else(|| panic!("a closed key asks"))
    }

    /// Invariant: A reveal opens only on the answer to the ask it has out, never on another gate's answer or an unasked one.
    /// Regression: Any answer of the device check opened the secret, or an answer with no ask out showed it.
    /// Owner: app
    #[test]
    fn an_answer_opens_only_the_ask_out() {
        let mut r = Reveal::<u8>::new(0);
        assert_eq!(r.answer(Answer::cleared(Gate::app(8))), None);
        let g = gate(&mut r, 1);
        assert!(r.asked(1) && !r.is_open(1));
        assert_eq!(r.answer(Answer::cleared(Gate::app(g.get() + 1))), None);
        assert!(!r.is_open(1));
        assert_eq!(r.answer(Answer::cleared(g)), Some(1));
        assert!(r.is_open(1) && !r.asked(1));
        assert!(AtLock::holds(&r).typed);
        // A second press closes it, asking nothing.
        assert_eq!(r.press(1), None);
        assert!(!r.is_open(1));
    }

    /// Invariant: Every press mints a gate no earlier press had, so a late answer to an earlier ask opens nothing once a later ask is out.
    /// Regression: A fixed gate per feature let an earlier ask's late answer open a later one.
    /// Owner: app
    #[test]
    fn every_press_asks_under_a_fresh_gate() {
        let mut r = Reveal::<()>::new(2);
        let first = r.press(()).unwrap_or_else(|| panic!("asks"));
        let second = r.press(()).unwrap_or_else(|| panic!("asks"));
        assert_ne!(first, second);
        assert_eq!(r.answer(Answer::cleared(first)), None);
        assert!(!r.is_open(()));
        assert_eq!(r.answer(Answer::cleared(second)), Some(()));
    }

    /// Invariant: Two parts of one feature, in different slots, never mint the same gate, so one part's answer never opens the other.
    /// Regression: Two secrets of one page shared a gate and one answer showed both.
    /// Owner: app
    #[test]
    fn two_slots_never_share_a_gate() {
        let (mut a, mut b) = (Reveal::<()>::new(0), Reveal::<()>::new(1));
        let mut seen = Vec::new();
        for _ in 0..64 {
            seen.push(a.press(()).unwrap_or_else(|| panic!("asks")));
            seen.push(b.press(()).unwrap_or_else(|| panic!("asks")));
        }
        let mut unique = seen.clone();
        unique.sort_by_key(|g| g.get());
        unique.dedup();
        assert_eq!(unique.len(), seen.len());
        let g = b.press(()).unwrap_or_else(|| panic!("asks"));
        assert_eq!(a.answer(Answer::cleared(g)), None);
        assert!(!a.is_open(()));
    }

    /// Invariant: A hide between the ask and the answer closes what is on show but keeps the ask, so the answer after it opens the key; a lock, a stick put in or a forget drops the ask, so the answer after it opens nothing.
    /// Regression: The Devices sheet the ask brought up hid the page and dropped the ask, so I understand opened nothing and Show had to be pressed twice; or an answer after a lock, a stick put in or Left put the secret on screen.
    /// Owner: app
    #[test]
    fn a_hide_keeps_the_ask_and_a_lock_drops_it() {
        let mut r = Reveal::<()>::new(0);
        let g = r.press(()).unwrap_or_else(|| panic!("asks"));
        AtLock::hide(&mut r);
        assert!(r.asked(()));
        assert_eq!(r.answer(Answer::cleared(g)), Some(()));
        AtLock::hide(&mut r);
        assert!(!r.is_open(()));
        assert!(!AtLock::holds(&r).typed);
        let g = r.press(()).unwrap_or_else(|| panic!("asks"));
        AtLock::at_lock(&mut r);
        assert_eq!(r.answer(Answer::cleared(g)), None);
        let g = r.press(()).unwrap_or_else(|| panic!("asks"));
        AtLock::stick_arrived(&mut r);
        assert_eq!(r.answer(Answer::cleared(g)), None, "a stick came in");
        let g = r.press(()).unwrap_or_else(|| panic!("asks"));
        r.forget();
        assert_eq!(r.answer(Answer::cleared(g)), None);
        assert!(!r.is_open(()));
    }
}
