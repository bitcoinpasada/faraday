//! The computer's die beside New key's dice (`docs/CODEX32.md` §5.6; `main`'s `keygen_roller` and
//! `keygen_roller_tick`), on Faraday Demo in Practice alone. Its values go through `State::roll`,
//! the way a face pressed or typed goes, and the entries keep nothing of their own for them: the
//! roller remembers which places it made, for the entropy line's "simulated dice".

use faraday_dice::{Act, PerClick, Roller, Sim};
use faraday_entropy::Source;
use faraday_kernel::View;
use faraday_port::event::Key;

use crate::state::State;

/// The die as a making holds it.
#[derive(Default)]
pub(crate) struct Die {
    /// The making's owner has the die: New key. A wallet's Keys card has none.
    hosted: bool,
    /// The roller.
    pub(crate) roller: Roller,
    /// 32 bytes are asked for and have not come: one ask is open at a time.
    pub(crate) asked: bool,
    /// The keys typed go to the number of rolls a click makes.
    typing: bool,
}

impl Die {
    /// Forgets which entries it made and ends its rolls; the choice of rolls per click stays.
    pub(crate) fn reset(&mut self) {
        self.roller.reset();
        self.typing = false;
    }
}

impl State {
    /// The making with the computer's die beside its dice, where the product and the mode offer it.
    #[must_use]
    pub fn with_die(mut self) -> State {
        self.die.hosted = true;
        self
    }

    /// The die.
    pub fn die(&self) -> &Roller {
        &self.die.roller
    }

    /// Whether the die is offered now: dice are being entered in a making that has it, on a
    /// product that runs online, in Practice, with keys allowed to load (`main`'s
    /// `roller_offered`).
    pub fn die_offered(&self, view: &View<'_>) -> bool {
        self.die.hosted
            && self.source() == Source::Dice
            && !self.locked()
            && view.mode.online
            && view.mode.practice
            && crate::gate::keys_refused(view).is_none()
    }

    /// The click the die tumbles for, by when it was made: none once it is over (the clock's next
    /// second), under Reduce motion and before any.
    pub fn die_tumble(&self) -> Option<u32> {
        let since = self.die.roller.tumbling_since()?;
        u32::try_from(since & u64::from(u32::MAX)).ok()
    }

    /// How many more rolls the entries take (a lookup).
    pub fn die_room(&self) -> usize {
        if self.source() != Source::Dice || self.locked() || self.made() {
            return 0;
        }
        let (have, need) = self.progress();
        need.saturating_sub(have)
    }

    /// Whether a click's rolls wait for randomness.
    pub fn die_rolling(&self) -> bool {
        self.die.roller.rolling()
    }

    /// Whether the keys typed are the number of rolls a click makes.
    pub fn counting(&self) -> bool {
        self.die.typing && self.source() == Source::Dice
    }

    /// Which of the dice entered this computer rolled.
    pub fn simulated(&self) -> Sim {
        if self.source() == Source::Dice {
            self.die.roller.sim(self.progress().0)
        } else {
            Sim::No
        }
    }

    /// The keys go back to the entries.
    pub(crate) fn die_leave_count(&mut self) {
        self.die.typing = false;
    }

    /// A press on the die. A click's values are entered at once.
    pub(crate) fn die_press(&mut self, act: Act, now_ms: u64, reduce: bool) {
        let room = self.die_room();
        self.die.roller.act(act, room, now_ms);
        self.die.typing = act == Act::Count;
        if act == Act::Roll {
            self.die_tick(now_ms, reduce);
        }
    }

    /// A key typed into the number of rolls: a digit, Backspace, or Enter or Escape to end it.
    pub(crate) fn die_key(&mut self, key: Key) {
        match key {
            Key::Char(c) => self.die.roller.digit(c),
            Key::Backspace => self.die.roller.backspace(),
            Key::Enter | Key::Escape => self.die.typing = false,
            _ => {}
        }
    }

    /// One tick: the values the die made are entered as rolls. Returns whether the screen needs a
    /// frame. A roll the procedure takes no entry from (a 5 or 6 rolled again) is not on the
    /// entries, so To the end rolls on until they are full.
    pub(crate) fn die_tick(&mut self, now_ms: u64, reduce: bool) -> bool {
        let mut frame = false;
        loop {
            let room = self.die_room();
            let (values, moved) = self
                .die
                .roller
                .tick(now_ms, reduce, self.progress().0, room);
            frame |= moved;
            for &v in &values {
                self.roll(v);
            }
            let len = self.progress().0;
            self.die.roller.trim(len);
            let on = !values.is_empty()
                && !self.die.roller.rolling()
                && self.die.roller.per() == PerClick::ToEnd
                && self.die_room() > 0;
            if !on {
                return frame;
            }
            let room = self.die_room();
            self.die.roller.act(Act::Roll, room, now_ms);
        }
    }
}
