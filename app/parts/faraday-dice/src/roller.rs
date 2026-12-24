//! The dice roller of Faraday Demo (`main`'s `fresh/roller/mod.rs`, `docs/CODEX32.md` §5.6): a die
//! a click rolls for a person, its values this computer's randomness, landing on the entries of
//! the flow that hosts it as a press of the pad would, all of a click's values at once; the die
//! then tumbles a moment and shows the last.
//!
//! The roller never touches the entries: it hands back the values (1 to 6) and the host adds them
//! as keys. It remembers which positions it made ([`Roller::sim`]), so the result can say
//! "simulated dice". Its randomness is the session's: it asks for 32 bytes when it has none
//! ([`Roller::wants_draw`]) and is given the answer ([`Roller::supply`]); it never draws itself.

use crate::timing::{ROLLER_COUNT_DIGITS, ROLLER_COUNT_MAX, ROLLER_FACE_MS, ROLLER_ONE_TUMBLE_MS};
use zeroize::Zeroizing;

/// How many values one click of Roll makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PerClick {
    /// One (the default).
    #[default]
    One,
    /// Five.
    Five,
    /// Ten.
    Ten,
    /// Until the entries are full.
    ToEnd,
    /// The number typed.
    Typed,
}

/// A press on the roller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Roll as many values as one click makes.
    Roll,
    /// Stop the click's rolls where they are: the die's tumble ends.
    Stop,
    /// Choose how many one click makes.
    Per(PerClick),
    /// Choose the typed number, and type it.
    Count,
}

/// What the die is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Stage {
    /// At rest.
    #[default]
    Idle,
    /// Tumbling, since this time: the click's values are entered, and it
    /// shows faces until it lands on the last.
    Tumble(u64),
}

/// Whether a result's values came from the roller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sim {
    /// Every value was typed or pressed.
    No,
    /// Some were rolled by this computer, some typed.
    Some,
    /// All were rolled by this computer.
    All,
}

/// The roller's state. Holds no entry, but the last value it landed stays
/// in `face` until `reset`, along with the die, the choice and which
/// positions it made.
#[derive(Default)]
pub struct Roller {
    per: PerClick,
    /// The typed number's digits.
    typed: String, // public text: how many dice a click rolls
    /// Values still to land from this click.
    left: usize,
    stage: Stage,
    /// The face of the last value landed, 1 to 6, 0 before any.
    face: u8,
    /// The face a tumbling die shows now.
    shown: u8,
    /// When `shown` changes next, ms.
    face_at: u64,
    /// Where in a tumble the die is, 0 to 1.
    progress: f32,
    /// Cycles the faces of a tumble; no part of any value.
    spin: u32,
    /// Positions in the host's entries that this computer rolled, rising.
    marks: Vec<usize>,
    /// The answers being used up.
    pool: Pool,
}

/// An answer being used up, one value to a byte.
#[derive(Default)]
pub(crate) struct Pool {
    bytes: Zeroizing<[u8; 32]>,
    /// How many bytes of `bytes` are not used yet.
    n: usize,
    /// A value was asked for and there was no byte: the roller waits for an answer.
    starved: bool,
}

impl Pool {
    /// Erases what is left.
    pub(crate) fn clear(&mut self) {
        self.bytes.fill(0);
        self.n = 0;
        self.starved = false;
    }

    /// Whether a value was asked for with no byte to make it from.
    pub(crate) fn starved(&self) -> bool {
        self.starved
    }

    /// Takes an answer of 32 bytes, once the last one is used up; the answer is the caller's
    /// to wipe. Returns whether it was taken.
    pub(crate) fn supply(&mut self, answer: &[u8]) -> bool {
        let Ok(answer) = <[u8; 32]>::try_from(answer) else {
            return false;
        };
        if self.n != 0 {
            return false;
        }
        self.bytes.copy_from_slice(&answer);
        self.n = self.bytes.len();
        self.starved = false;
        true
    }

    /// The next face of a die of `faces` faces (2 to 20), 1 to `faces`, each byte taken from the
    /// answer's end; a byte among the `256 mod faces` highest is skipped so that no face is
    /// likelier (`faraday_entropy::uniform_face`): for six faces, every byte of 252 or more.
    /// `None` while there is no answer, which is then asked for.
    pub(crate) fn next(&mut self, faces: u8) -> Option<u8> {
        if !faraday_entropy::booklet::faces_ok(faces) {
            return None;
        }
        loop {
            if self.n == 0 {
                self.starved = true;
                return None;
            }
            self.n -= 1;
            let b = std::mem::take(&mut self.bytes[self.n]);
            if let Some(face) = faraday_entropy::uniform_face(b, faces) {
                self.starved = false;
                return Some(face);
            }
        }
    }
}

impl Roller {
    /// How many values one click makes now (a lookup).
    pub fn count(&self) -> usize {
        match self.per {
            PerClick::One => 1,
            PerClick::Five => 5,
            PerClick::Ten => 10,
            PerClick::ToEnd => usize::MAX,
            PerClick::Typed => {
                self.typed
                    .parse::<u32>()
                    .map_or(1, |n| n.clamp(1, ROLLER_COUNT_MAX)) as usize
            }
        }
    }

    /// The choice.
    pub fn per(&self) -> PerClick {
        self.per
    }

    /// The typed number as typed.
    pub fn typed(&self) -> &str {
        &self.typed
    }

    /// Whether a click's rolls are under way.
    pub fn rolling(&self) -> bool {
        self.left > 0
    }

    /// Whether the roller has anything to tick: values to enter, or the
    /// die tumbling (a lookup).
    pub fn active(&self) -> bool {
        self.left > 0 || matches!(self.stage, Stage::Tumble(_))
    }

    /// The face of the last value landed, 1 to 6 (0: none yet).
    pub fn landed(&self) -> u8 {
        self.face
    }

    /// The face the die shows: the tumbling one, else the last landed
    /// (0: none yet).
    pub fn shown(&self) -> u8 {
        if matches!(self.stage, Stage::Tumble(_)) {
            self.shown
        } else {
            self.face
        }
    }

    /// When the click the die tumbles for was made, ms; none at rest.
    pub fn tumbling_since(&self) -> Option<u64> {
        match self.stage {
            Stage::Tumble(since) => Some(since),
            Stage::Idle => None,
        }
    }

    /// Where in its tumble the die is, 0 to 1; 0 at rest.
    pub fn progress(&self) -> f32 {
        if matches!(self.stage, Stage::Tumble(_)) {
            self.progress
        } else {
            0.0
        }
    }

    /// A press. `room` is how many more values the host's entries take.
    pub fn act(&mut self, act: Act, room: usize, now_ms: u64) {
        match act {
            Act::Roll => {
                if room == 0 {
                    return;
                }
                self.left = self.count().min(room);
                self.stage = Stage::Tumble(now_ms);
                self.progress = 0.0;
                self.face_at = now_ms;
            }
            Act::Stop => self.stop(),
            Act::Per(p) => self.per = p,
            Act::Count => self.per = PerClick::Typed,
        }
    }

    /// A digit typed into the number's field.
    pub fn digit(&mut self, c: char) {
        if c.is_ascii_digit() && self.typed.len() < ROLLER_COUNT_DIGITS {
            self.typed.push(c);
        }
    }

    /// Backspace in the number's field.
    pub fn backspace(&mut self) {
        self.typed.pop();
    }

    /// Ends a click's rolls.
    pub fn stop(&mut self) {
        self.left = 0;
        self.stage = Stage::Idle;
    }

    /// Forgets which positions it made and ends any rolls: the host's
    /// entries started over.
    pub fn reset(&mut self) {
        self.stop();
        self.marks.clear();
        self.face = 0;
        self.pool.clear();
    }

    /// The host's entries are now `len` long: positions past it are not
    /// the roller's any more.
    pub fn trim(&mut self, len: usize) {
        while self.marks.last().is_some_and(|&m| m >= len) {
            self.marks.pop();
        }
    }

    /// Whether the value at `pos` was rolled by this computer.
    pub fn is_rolled(&self, pos: usize) -> bool {
        self.marks.binary_search(&pos).is_ok()
    }

    /// Whether the `len` entries came from the roller, in part or all.
    pub fn sim(&self, len: usize) -> Sim {
        let n = self.marks.iter().filter(|&&m| m < len).count();
        if n == 0 {
            Sim::No
        } else if n == len {
            Sim::All
        } else {
            Sim::Some
        }
    }

    /// Whether the roller still holds bytes of an answer it has not used.
    pub fn holds(&self) -> bool {
        self.pool.n > 0
    }

    /// Whether the roller waits for 32 bytes of randomness: values are due and it has none.
    pub fn wants_draw(&self) -> bool {
        self.left > 0 && self.pool.starved()
    }

    /// Gives the roller an answer of 32 bytes. It is kept only while the roller has none left.
    pub fn supply(&mut self, answer: &[u8]) -> bool {
        self.pool.supply(answer)
    }

    /// The next value, 1 to 6 (see [`Pool::next`]).
    fn next(&mut self) -> Option<u8> {
        self.pool.next(6)
    }

    /// One tick. `len` is how many entries the host has, `room` how many
    /// more it takes and `reduce` whether Reduce motion is on. Returns the values to
    /// add, in order, and whether the screen needs a frame: every value a
    /// click makes at the first tick after it, the die then tumbling for
    /// `ROLLER_ONE_TUMBLE_MS` (not at all under Reduce motion). A click
    /// waits, tumbling, for an answer when it has none ([`Roller::wants_draw`]).
    pub fn tick(&mut self, now_ms: u64, reduce: bool, len: usize, room: usize) -> (Vec<u8>, bool) {
        let mut landed = Vec::new();
        if !self.active() {
            return (landed, false);
        }
        if room == 0 && self.left > 0 {
            self.stop();
            return (landed, true);
        }
        // The click's values, all at once.
        while self.left > 0 && landed.len() < room {
            let Some(v) = self.next() else { break };
            self.land(v, len + landed.len());
            landed.push(v);
        }
        if landed.len() >= room {
            self.left = 0;
        }
        if reduce {
            // No tumble.
            if self.left == 0 {
                self.stage = Stage::Idle;
            }
            return (landed, true);
        }
        if let Stage::Tumble(since) = self.stage {
            let t = now_ms.saturating_sub(since);
            self.progress = (t as f32 / ROLLER_ONE_TUMBLE_MS as f32).min(1.0);
            if t >= ROLLER_ONE_TUMBLE_MS && self.left == 0 {
                self.stage = Stage::Idle;
            } else if now_ms >= self.face_at {
                self.spin = self.spin.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                let f = ((self.spin >> 16) % 6) as u8 + 1;
                self.shown = if f == self.shown { f % 6 + 1 } else { f };
                self.face_at = now_ms + ROLLER_FACE_MS;
            }
        }
        (landed, true)
    }

    /// A value landed as the host's entry `pos`.
    fn land(&mut self, v: u8, pos: usize) {
        self.face = v;
        self.left -= 1;
        self.marks.push(pos);
    }
}
