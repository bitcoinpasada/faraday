//! The five-dice roller as the worksheet flow hosts it (`docs/CODEX32.md` §5.6): a click rolls
//! faces from this computer's randomness, the session's, and they enter the flow exactly as the
//! same faces pressed on the pad would (`Make::face`), each marked as rolled by the roller.

use faraday_crypto::work::Compute;
use faraday_randomness::{FiveAct, FiveRoller, REACHES, Where};

use super::Make;
use crate::types::{Card, Way};

impl Make {
    /// The roller.
    #[must_use]
    pub fn five(&self) -> &FiveRoller {
        &self.five
    }

    /// Whether the roller is offered: the entry with the dice way and a character left to enter.
    #[must_use]
    pub fn five_offered(&self) -> bool {
        !self.locked
            && self.open == Some(Card::Enter)
            && self.way == Way::Dice
            && self.front().is_some()
    }

    /// Characters still to enter in the share in progress, and in every share.
    fn five_left(&self) -> (usize, usize) {
        let Some(work) = self.work.as_ref() else {
            return (0, 0);
        };
        let data = work.scheme().length().data_len();
        let left = |s: usize| data.saturating_sub(work.entered(s));
        let all = (0..work.inputs().len()).map(left).sum();
        (self.front().map_or(0, |(s, _)| left(s)), all)
    }

    /// A press on the roller: Roll, Stop, or the reach by its place in the reaches. Nothing
    /// where the roller is not offered. Cheap.
    pub fn five_press(&mut self, press: &crate::Press, now_ms: u64) {
        let act = match press {
            crate::Press::Roll => FiveAct::Roll,
            crate::Press::StopRoll => FiveAct::Stop,
            crate::Press::Reach(i) => match REACHES.get(usize::from(*i)) {
                Some(&r) => FiveAct::Reach(r),
                None => return,
            },
            _ => return,
        };
        if !self.five_offered() {
            return;
        }
        self.five.set_faces(self.dice_choice.faces);
        let (share_left, all_left) = self.five_left();
        let at = Where {
            seq: &self.seq,
            done: self.entered_all(),
            share_left,
            all_left,
        };
        self.five.act(act, &at, now_ms);
    }

    /// One tick of the roller: the faces it lands enter the flow. Whether the screen needs a
    /// frame. Costs what [`Make::roll`] costs, for each face landed.
    pub fn five_tick(&mut self, c: &Compute, now_ms: u64, reduce: bool) -> bool {
        if !self.five.active() {
            return false;
        }
        if !self.five_offered() {
            self.five.stop();
            return true;
        }
        let (share_left, all_left) = self.five_left();
        let at = Where {
            seq: &self.seq,
            done: self.entered_all(),
            share_left,
            all_left,
        };
        let (faces, frame) = self.five.tick(now_ms, reduce, &at);
        for face in faces {
            self.five_face(c, face);
        }
        frame
    }

    /// Costs what [`Make::roll`] costs. A face the roller made enters the flow as a pad's face
    /// does and is marked as the roller's, by its character and its place in it.
    fn five_face(&mut self, c: &Compute, face: u8) {
        self.put_whole(c);
        let (ch, place) = (self.entered_all(), self.seq.len());
        self.face(c, face);
        if self.seq.len() > place || self.entered_all() > ch {
            self.five.mark(ch, place);
        }
    }

    /// Whether the roller waits for 32 bytes of the session's randomness that none is asked for.
    #[must_use]
    pub fn five_wants_draw(&self) -> bool {
        self.five.wants_draw() && !self.five_drawing
    }

    /// The draw is asked for.
    pub fn five_asked(&mut self) {
        self.five_drawing = true;
    }

    /// The session's answer: the roller takes it and lands what it was waiting to, or, with
    /// none to give, stops where it is. An answer the roller no longer wants is dropped.
    pub fn five_answered(&mut self, c: &Compute, now_ms: u64, reduce: bool, answer: Option<&[u8]>) {
        self.five_drawing = false;
        if !self.five.wants_draw() {
            return;
        }
        match answer {
            Some(bytes) => {
                self.five.supply(bytes);
                let _ = self.five_tick(c, now_ms, reduce);
            }
            None => self.five.stop(),
        }
    }
}
