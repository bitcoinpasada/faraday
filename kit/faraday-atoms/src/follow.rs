//! A view that follows the work (`docs/CODEX32.md` §7.5, `docs/MOTION.md` §3.5): when what it
//! follows moves, the place that keeps it in view is worked out once and the view goes there in a
//! timed move on Material's standard curve over `SHEET_FOLLOW_MS`, as a change of theme fades,
//! not the wheel's glide. Each frame only places the view by the time it is drawn at. A new place
//! while a move is under way starts from where the view is, at the speed it has, so the move
//! bends rather than jumps. Under Reduce motion the view is placed at once. A drag, the wheel or a
//! key stops the move where it is (the motion store drops it, `MotionStore::stop_follow`).

use faraday_tokens::dims::SHEET_FOLLOW_ENTRY_MAX;
use faraday_tokens::motion::{EASE_STANDARD, SHEET_FOLLOW_MS};

use crate::motion::{ComponentId, Motion, follow_key, progress};
use crate::{Anchor, Pressed, Ui};

/// Material's standard curve at `t`, 0 to 1.
fn ease(t: f32) -> f32 {
    faraday_draw::ease::ease(EASE_STANDARD, t.clamp(0.0, 1.0))
}

/// The curve's slope at `t`, measured. Arithmetic.
fn slope(t: f32) -> f32 {
    let h = 1e-3;
    let (a, b) = ((t - h).max(0.0), (t + h).min(1.0));
    (ease(b) - ease(a)) / (b - a)
}

/// A move under way: part of the standard curve from `from` to `to`, entered at `t0` of the way
/// along it so that it leaves at the speed the view had, plus whatever of that speed was across
/// the way, dying out.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Move {
    from: (f32, f32),
    to: (f32, f32),
    t0: f32,
    carry: (f32, f32),
}

impl Move {
    /// A move from `pos`, at speed `v` (units a millisecond), to `to`: the point of the curve
    /// whose speed, for the way left, is the view's speed along it (found by halving, once), so
    /// the view goes on as fast as it went. Arithmetic.
    fn from_moving(pos: (f32, f32), v: (f32, f32), to: (f32, f32)) -> Move {
        let d = (to.0 - pos.0, to.1 - pos.1);
        let dd = d.0 * d.0 + d.1 * d.1;
        let along = if dd > 0.0 {
            (v.0 * d.0 + v.1 * d.1) / dd
        } else {
            0.0
        };
        // Along the way, the curve entered at t0 leaves at slope(t0) / (1 − e(t0)) of the way
        // left a unit of its time.
        let want = (along * SHEET_FOLLOW_MS as f32).max(0.0);
        let g = |t: f32| slope(t) / (1.0 - ease(t)).max(1e-4);
        let (mut lo, mut hi) = (0.0f32, SHEET_FOLLOW_ENTRY_MAX);
        let t0 = if want <= 0.0 {
            0.0
        } else if g(hi) <= want {
            hi
        } else {
            for _ in 0..24 {
                let mid = (lo + hi) / 2.0;
                if g(mid) < want {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            lo
        };
        let e = ease(t0);
        let from = (
            (pos.0 - to.0 * e) / (1.0 - e),
            (pos.1 - to.1 * e) / (1.0 - e),
        );
        // What of the speed the curve does not carry: across the way.
        let rest = SHEET_FOLLOW_MS as f32 * (1.0 - t0);
        let lead = slope(t0) / rest.max(1.0);
        let carry = (
            v.0 - (to.0 - from.0) * lead * (1.0 - t0),
            v.1 - (to.1 - from.1) * lead * (1.0 - t0),
        );
        Move {
            from,
            to,
            t0,
            carry,
        }
    }

    /// How long the move lasts, ms: what is left of the curve.
    fn ms(&self) -> f32 {
        (SHEET_FOLLOW_MS as f32 * (1.0 - self.t0)).max(1.0)
    }

    /// Where the move stands `u` of its time through, 0 to 1. Arithmetic.
    fn at_u(&self, u: f32) -> (f32, f32) {
        let u = u.clamp(0.0, 1.0);
        let e = ease(self.t0 + u * (1.0 - self.t0));
        let c = self.ms() * u * (1.0 - u) * (1.0 - u);
        (
            self.from.0 + (self.to.0 - self.from.0) * e + self.carry.0 * c,
            self.from.1 + (self.to.1 - self.from.1) * e + self.carry.1 * c,
        )
    }

    /// Its speed `u` of its time through, units a millisecond, measured.
    fn speed_u(&self, u: f32) -> (f32, f32) {
        let h = 1e-3;
        let (a, b) = ((u - h).max(0.0), (u + h).min(1.0));
        let (pa, pb) = (self.at_u(a), self.at_u(b));
        let dt = (b - a) * self.ms();
        ((pb.0 - pa.0) / dt, (pb.1 - pa.1) / dt)
    }
}

impl<A: Pressed> Ui<'_, A> {
    /// Where the view of the region `id` stands, across and down, units, for a view that follows
    /// `followed` (a number not 0 naming what it follows: a box). When `followed` is not what the
    /// view last followed, `target` is asked once, from where the view stands now, for the place
    /// to go to, and the view goes there in a timed move (at once under Reduce motion); a move
    /// under way goes on each frame by the frame's time and asks another frame. Writes the place
    /// into the region's entries, so the region opened after reads it.
    pub fn follow_view(
        &mut self,
        id: Anchor,
        followed: u32,
        target: impl FnOnce((f32, f32)) -> (f32, f32),
    ) -> (f32, f32) {
        let cid = ComponentId(self.page, id);
        let key = follow_key(cid);
        let here = (self.across_of(id), self.scroll_of(id));
        let running = match self.motion.get(&key) {
            Some(Motion::Follow {
                from,
                to,
                t0,
                carry,
                began_ms,
            }) => Some((
                Move {
                    from: *from,
                    to: *to,
                    t0: *t0,
                    carry: *carry,
                },
                *began_ms,
            )),
            _ => None,
        };
        if self.followed_of(id) != followed {
            let to = target(here);
            if self.reduce {
                self.motion.remove(&key);
                self.place_view(cid, to, followed);
                return to;
            }
            // Taking over from a move under way: from where the view is, at the speed it has.
            let v = running.map_or((0.0, 0.0), |(m, began)| {
                let u = progress(began, self.now_ms, m.ms() as u64);
                m.speed_u(u)
            });
            let m = Move::from_moving(here, v, to);
            self.motion.set(
                key,
                Motion::Follow {
                    from: m.from,
                    to: m.to,
                    t0: m.t0,
                    carry: m.carry,
                    began_ms: self.now_ms,
                },
            );
            self.place_view(cid, here, followed);
            if here != to {
                self.moving = true;
            }
            return here;
        }
        let Some((m, began)) = running else {
            return here;
        };
        let u = progress(began, self.now_ms, m.ms() as u64);
        let at = m.at_u(u);
        if u >= 1.0 || self.reduce {
            self.motion.remove(&key);
            self.place_view(cid, m.to, followed);
            return m.to;
        }
        self.moving = true;
        self.place_view(cid, at, followed);
        at
    }

    /// Puts the view of the region `cid` at `at`, across and down, having followed `followed`.
    fn place_view(&mut self, cid: ComponentId, at: (f32, f32), followed: u32) {
        self.motion.set_across(cid, at.0.max(0.0), followed);
        if (self.scroll_of(cid.1) - at.1).abs() > f32::EPSILON {
            self.motion.place_region(cid, at.1.max(0.0));
        }
    }
}
