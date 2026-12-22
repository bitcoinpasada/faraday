//! When the window ticks and draws (`docs/MOTION.md` §3.2).
//!
//! The idle tick comes every [`TICK`]. While something moves, the ticks
//! come a frame apart: on Wayland with the compositor's own refreshes
//! (the window's redraws are delivered with the screen's next refresh
//! once a frame is presented), on X11 from the timer, on a grid of
//! refreshes from the first one. A machine that cannot draw a frame in
//! a refresh gets every other refresh, in even steps, rather than one
//! and then two.

use std::time::{Duration, Instant};

use faraday_port::Event;
use faraday_port::event::{Input, Time};

/// The idle tick.
pub const TICK: Duration = Duration::from_millis(50);

/// The tick while something moves and the compositor does not pace the
/// frames (X11): a refresh of a screen that does not say its rate, on a
/// grid from the first one (`docs/MOTION.md` §3.2). On Wayland the
/// ticks come with the screen's own refreshes instead.
pub const FRAME: Duration = Duration::from_micros(16_667);
/// How often `--timings` prints what the frames cost.
const TIMINGS_EVERY: Duration = Duration::from_secs(1);
/// A pause between two frames longer than this is a rest, not a dropped
/// frame, and is left out of the frame-to-frame figures.
const FRAME_REST: Duration = Duration::from_millis(100);
/// The coarsest grid step, in refreshes. A machine slower than that
/// draws as fast as it can.
const MOST_STEPS: u32 = 4;
/// A frame must fit the step with this much room for the step to be
/// kept; a step that no longer holds it is lengthened at once.
const KEEP: f64 = 1.25;
/// The step is shortened only when a frame fits the shorter one with
/// this much room, so the step does not flip at the boundary.
const SHORTEN: f64 = 1.6;

/// The window's clock and pace.
pub struct Pacer {
    /// When the window opened: ticks carry the milliseconds since.
    pub epoch: Instant,
    /// When the next tick is due.
    pub next_tick: Instant,
    /// The last tick asked for a frame: something is moving, so the next
    /// tick comes a frame later rather than at the idle rate.
    pub animating: bool,
    /// The compositor paces the frames (Wayland): a redraw asked for is
    /// delivered with the screen's next refresh, so the tick that moves
    /// what moves is sent on each redraw and every frame is drawn for
    /// the moment it will be shown. Without it (X11) the ticks come
    /// from the timer, on the 60 Hz grid.
    pub paced: bool,
    /// What the frames cost, printed once a second with `--timings`.
    timings: Option<FrameTimings>,
    /// What recent frames cost (render and copy), weighted towards the
    /// newest, and the whole refreshes the timer's grid steps by to hold
    /// one. Only the timer's grid uses it; a compositor that paces the
    /// frames settles the rate itself.
    cost: Option<Duration>,
    steps: u32,
}

impl Pacer {
    /// A clock starting now; `timings` prints what the frames cost once
    /// a second.
    pub fn new(timings: bool) -> Pacer {
        let now = Instant::now();
        Pacer {
            epoch: now,
            next_tick: now,
            animating: false,
            paced: false,
            timings: timings.then(FrameTimings::new),
            cost: None,
            steps: 1,
        }
    }

    /// The milliseconds since the window opened, for a tick.
    pub fn now_ms(&self) -> u64 {
        self.epoch.elapsed().as_millis() as u64
    }

    /// The time event for now: the milliseconds since the window opened
    /// and the computer's clock.
    pub fn tick(&self) -> Event {
        let unix_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        Event::Time(Time {
            now_ms: self.now_ms(),
            unix_secs,
        })
    }

    /// Whether an input may move something or bring a control under the
    /// pointer: the runtime draws what it moved or hovers at the next
    /// tick, with whatever else came before it, so input faster than the
    /// screen refreshes is one frame a refresh.
    pub fn moves(input: &Input) -> bool {
        matches!(
            input,
            Input::Wheel { .. }
                | Input::Scroll { .. }
                | Input::ScrollEnd { .. }
                | Input::Touch { .. }
                | Input::Key(_)
                | Input::Hover(_)
        )
    }

    /// An event is about to be delivered. What may move something is
    /// followed by a tick within a frame, which draws it. With the
    /// compositor pacing the frames, the redraw the window asks for
    /// brings that tick with the screen's next refresh instead.
    pub fn before(&mut self, input: &Input) {
        if !self.paced && Pacer::moves(input) {
            self.next_tick = self.next_tick.min(Instant::now() + FRAME);
        }
    }

    /// Whether `--timings` is on.
    pub fn timed(&self) -> bool {
        self.timings.is_some()
    }

    /// A frame took `took` to render and copy, on a screen that
    /// refreshes every `refresh`: the timer's grid step is the fewest
    /// refreshes that hold one with room. One slow frame (the frame a
    /// sheet opens on) moves the smoothed cost a fifth of the way and
    /// changes nothing; a machine slow every frame does.
    pub fn drew(&mut self, took: Duration, refresh: Duration) {
        let cost = match self.cost {
            None => took,
            Some(c) => (c * 4 + took) / 5,
        };
        self.cost = Some(cost);
        let holds = |steps: u32, room: f64| refresh * steps >= cost.mul_f64(room);
        if !holds(self.steps, KEEP) {
            self.steps = (self.steps + 1..=MOST_STEPS)
                .find(|&n| holds(n, KEEP))
                .unwrap_or(MOST_STEPS);
        } else if self.steps > 1 && holds(self.steps - 1, SHORTEN) {
            self.steps -= 1;
        }
    }

    /// Records one frame presented at `now` for `--timings`, after a
    /// wait of `wait` for the surface's buffer; returns whether its line
    /// was printed with this frame.
    pub fn presented(
        &mut self,
        wait: Duration,
        render: Duration,
        blit: Duration,
        now: Instant,
    ) -> bool {
        self.timings
            .as_mut()
            .is_some_and(|t| t.frame(wait, render, blit, now))
    }

    /// A frame was shown at `now`, which cost `cost` to render and copy,
    /// on a screen that refreshes every `refresh`; `moving` when it says
    /// something moves. Without the compositor's pacing the grid's step
    /// follows the cost, and a moving frame has its tick within a step,
    /// so a motion an input started (a press, a key) moves at once rather
    /// than at the idle tick; a tick already sooner, on the grid of a
    /// motion running, is kept.
    pub fn shown(&mut self, moving: bool, cost: Duration, now: Instant, refresh: Duration) {
        self.animating = moving;
        if self.paced {
            return;
        }
        self.drew(cost, refresh);
        if moving {
            self.next_tick = self.next_tick.min(now + refresh * self.steps);
        }
    }

    /// Whether a tick is due at `now`; if so, it counts as sent and the
    /// next one is set ([`Pacer::ticked_at`]) on a screen that refreshes
    /// every `refresh()`, asked only then.
    pub fn due(&mut self, now: Instant, refresh: impl FnOnce() -> Duration) -> bool {
        if now < self.next_tick {
            return false;
        }
        self.ticked_at(now, refresh());
        true
    }

    /// The tick due at `now` has been sent: when the next one is.
    /// Without the compositor's pacing, a motion runs on a grid of
    /// frames from its first tick, not a frame after each pass, so the
    /// steps stay even; a pass that ran past its deadline starts the
    /// grid again from now. With the pacing, the ticks ride the
    /// redraws, and this one is the idle tick, or the one that keeps
    /// time while the window is hidden and the compositor sends no
    /// refreshes.
    pub fn ticked_at(&mut self, now: Instant, refresh: Duration) {
        self.next_tick = if self.animating && !self.paced {
            let step = refresh * self.steps;
            let on_grid = self.next_tick + step;
            if on_grid > now { on_grid } else { now + step }
        } else {
            now + TICK
        };
    }
}

/// How long the window's pump may wait at `now` for a tick due at `due`:
/// in whole milliseconds rounded up, since the window system's wait counts
/// in them and one cut short would wake the loop to find the tick not
/// yet due.
pub fn wait_until(due: Instant, now: Instant) -> Duration {
    let left = due.saturating_duration_since(now);
    let ms = left.as_micros().div_ceil(1000);
    Duration::from_millis(u64::try_from(ms).unwrap_or(u64::MAX))
}

/// What a second's frames cost: the render, the copy into the window,
/// and the time from one frame to the next while something moved.
struct FrameTimings {
    since: Instant,
    /// When the last frame was presented.
    last: Option<Instant>,
    frames: u32,
    /// Mean and worst, as a total and a maximum: the wait for the
    /// surface's buffer (the compositor still holding it), the render
    /// and the copy.
    wait: (Duration, Duration),
    render: (Duration, Duration),
    blit: (Duration, Duration),
    /// Between consecutive frames of a motion, and how many of them.
    gap: (Duration, Duration),
    gaps: u32,
}

impl FrameTimings {
    fn new() -> FrameTimings {
        FrameTimings {
            since: Instant::now(),
            last: None,
            frames: 0,
            wait: (Duration::ZERO, Duration::ZERO),
            render: (Duration::ZERO, Duration::ZERO),
            blit: (Duration::ZERO, Duration::ZERO),
            gap: (Duration::ZERO, Duration::ZERO),
            gaps: 0,
        }
    }

    /// Records one frame presented at `now`, and prints a line once a
    /// second; returns whether it printed.
    fn frame(&mut self, wait: Duration, render: Duration, blit: Duration, now: Instant) -> bool {
        self.frames += 1;
        self.wait = (self.wait.0 + wait, self.wait.1.max(wait));
        self.render = (self.render.0 + render, self.render.1.max(render));
        self.blit = (self.blit.0 + blit, self.blit.1.max(blit));
        if let Some(last) = self.last {
            let gap = now - last;
            if gap < FRAME_REST {
                self.gap = (self.gap.0 + gap, self.gap.1.max(gap));
                self.gaps += 1;
            }
        }
        self.last = Some(now);
        if now - self.since < TIMINGS_EVERY {
            return false;
        }
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let mean = |total: Duration, n: u32| ms(total) / f64::from(n.max(1));
        eprintln!(
            "faraday: {} frames · wait {:.1} ms (worst {:.1}) · render {:.1} ms (worst {:.1}) · blit {:.1} ms (worst {:.1}) · frame to frame {:.1} ms (worst {:.1}) over {}",
            self.frames,
            mean(self.wait.0, self.frames),
            ms(self.wait.1),
            mean(self.render.0, self.frames),
            ms(self.render.1),
            mean(self.blit.0, self.frames),
            ms(self.blit.1),
            mean(self.gap.0, self.gaps),
            ms(self.gap.1),
            self.gaps,
        );
        *self = FrameTimings {
            since: now,
            last: self.last,
            ..FrameTimings::new()
        };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One pass of the window under X11 at `now`: the wait the pump is given.
    fn waits(p: &Pacer, now: Instant) -> Duration {
        wait_until(p.next_tick, now)
    }

    /// Invariant: on a window the compositor does not pace (X11), a motion a press starts gets its first tick within a refresh, then one tick every refresh until it settles, and the window waits the idle tick once it has.
    /// Regression: the Demo's loop slept 50 ms whenever a pass drew nothing, and the first tick of a motion came at the idle tick: a crossfade got three to five frames.
    /// Owner: adapter
    #[test]
    fn a_motion_a_press_starts_is_ticked_every_refresh() {
        let mut p = Pacer::new(false);
        let opened = p.epoch;
        p.next_tick = opened + TICK;
        let cost = Duration::from_millis(3);
        // The press, 5 ms after the window opened: the pump returns with it at once and the
        // runtime's frame says a crossfade runs.
        let mut now = opened + Duration::from_millis(5) + cost;
        p.shown(true, cost, now, FRAME);
        let first = waits(&p, now);
        assert!(
            first <= FRAME + Duration::from_millis(1),
            "first tick in {first:?}"
        );
        // The crossfade: each wait ends at the tick due, whose frame moves until 250 ms.
        let ends = now + Duration::from_millis(250);
        let mut frames = 0;
        let mut ticks = Vec::new();
        loop {
            let wait = waits(&p, now);
            assert!(
                wait <= FRAME + Duration::from_millis(1),
                "a wait of {wait:?} mid-motion"
            );
            now += wait;
            assert!(p.due(now, || FRAME), "a wait that ends before its tick");
            ticks.push(now);
            now += cost;
            let moving = now < ends;
            p.shown(moving, cost, now, FRAME);
            frames += 1;
            if !moving {
                break;
            }
        }
        assert!(frames >= 14, "{frames} frames over a 250 ms motion");
        for pair in ticks.windows(2) {
            let gap = pair[1] - pair[0];
            assert!(
                gap <= FRAME + Duration::from_millis(1),
                "ticks {gap:?} apart"
            );
        }
        // Settled: the next tick is the idle one.
        p.due(p.next_tick, || FRAME);
        assert!(waits(&p, now) > FRAME * 2);
    }

    /// The refreshes from one tick to the next once `frames` frames of `cost` were shown.
    fn steps_after(p: &mut Pacer, frames: u32, cost: Duration) -> u32 {
        for _ in 0..frames {
            p.shown(true, cost, p.next_tick, FRAME);
            let due = p.next_tick;
            assert!(p.due(due, || FRAME));
        }
        let step = p.next_tick;
        assert!(p.due(step, || FRAME));
        ((p.next_tick - step).as_micros() / FRAME.as_micros()) as u32
    }

    /// Invariant: a machine that cannot draw a frame in a refresh is ticked every other one, in even steps; one slow frame changes nothing, and a cost at the edge does not flip the step back and forth.
    /// Regression: the step followed the last frame's cost, so a motion went one refresh and then two, or a machine slow every frame was asked for each refresh and dropped every second frame.
    /// Owner: adapter
    #[test]
    fn a_machine_slow_every_frame_is_ticked_every_other_refresh() {
        let ms = Duration::from_millis;
        let mut p = Pacer::new(false);
        p.next_tick = p.epoch;
        assert_eq!(steps_after(&mut p, 20, ms(3)), 1);
        assert_eq!(steps_after(&mut p, 1, ms(40)), 1, "one slow frame");
        assert_eq!(steps_after(&mut p, 20, ms(20)), 2, "slow every frame");
        // It would fit one refresh, without the room that keeps it there.
        assert_eq!(steps_after(&mut p, 40, ms(12)), 2, "at the edge");
        assert_eq!(steps_after(&mut p, 40, ms(3)), 1, "quick again");
    }
}
