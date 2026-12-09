//! When the next tick is due, and the thread that wakes the root's loop for it
//! (`docs/MOTION.md` §3.2).
//!
//! The root's loop waits on its gate until something wakes it; the pacer thread wakes it when the
//! tick is due. At rest the tick comes every [`TICK`]. While something moves the ticks come on a
//! grid, a step apart from the first one, not a step after each pass, so a pass that runs late
//! does not push every later tick back; and the frame that starts a motion has its first tick a
//! step later, not at the idle tick. The pacer thread sleeps to the deadline itself, and is woken
//! when the deadline moves sooner, so the wake and the deadline never drift apart.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::Thread;
use std::time::{Duration, Instant};

use faraday_port::Waker;

/// How long the loop waits between ticks at rest.
pub const TICK: Duration = Duration::from_millis(50);

/// When the next tick is due, as the loop sets it and the pacer thread reads it.
pub struct Due {
    /// The next tick's deadline.
    next: Instant,
    /// The deadline in microseconds from `epoch`, for the pacer thread.
    shared: Arc<AtomicU64>,
    epoch: Instant,
    /// The pacer thread, woken when the deadline moves sooner; none if it could not start.
    pacer: Option<Thread>,
}

impl Due {
    /// A deadline a [`TICK`] after `now`, and the pacer thread that wakes `waker` at each
    /// deadline until `stop` is set.
    pub fn start(now: Instant, waker: Arc<dyn Waker>, stop: Arc<AtomicBool>) -> Due {
        let shared = Arc::new(AtomicU64::new(micros(now + TICK, now)));
        let pacer = spawn(now, Arc::clone(&shared), waker, stop);
        Due {
            next: now + TICK,
            shared,
            epoch: now,
            pacer,
        }
    }

    /// Whether a tick is due at `now`; if so it counts as sent, and the next deadline is a `step`
    /// on, on the grid, while something moves (`step` is some), or a [`TICK`] at rest.
    pub fn tick(&mut self, now: Instant, step: Option<Duration>) -> bool {
        if now < self.next {
            return false;
        }
        self.next = next_after(self.next, now, step);
        self.publish();
        true
    }

    /// A frame that says something moves was shown at `now`: its tick comes a `step` on at the
    /// latest. A deadline already sooner, on the grid of a motion running, is kept.
    pub fn moving(&mut self, now: Instant, step: Duration) {
        if now + step < self.next {
            self.next = now + step;
            self.publish();
        }
    }

    /// Hands the deadline to the pacer thread, and wakes it to sleep to the new one.
    fn publish(&self) {
        self.shared
            .store(micros(self.next, self.epoch), Ordering::Relaxed);
        if let Some(pacer) = self.pacer.as_ref() {
            pacer.unpark();
        }
    }
}

/// The deadline after one at `due`, reached at `now`: a `step` on, on the grid, while something
/// moves, or a step from `now` when a pass ran past the next one; a [`TICK`] from `now` at rest.
fn next_after(due: Instant, now: Instant, step: Option<Duration>) -> Instant {
    match step {
        Some(step) => {
            let on_grid = due + step;
            if on_grid > now { on_grid } else { now + step }
        }
        None => now + TICK,
    }
}

fn micros(at: Instant, epoch: Instant) -> u64 {
    u64::try_from(at.saturating_duration_since(epoch).as_micros()).unwrap_or(u64::MAX)
}

/// The thread that wakes the root's loop at each deadline, so a tick is sent when nothing else
/// woke it; it ends when `stop` is set.
fn spawn(
    epoch: Instant,
    due: Arc<AtomicU64>,
    waker: Arc<dyn Waker>,
    stop: Arc<AtomicBool>,
) -> Option<Thread> {
    let spawned = std::thread::Builder::new()
        .name(String::from("pacer"))
        .spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                // Read once: the wait below is for this deadline to move, even if the loop moves
                // it before this thread looks again.
                let sent = due.load(Ordering::Relaxed);
                let at = epoch + Duration::from_micros(sent);
                let now = Instant::now();
                if now < at {
                    std::thread::park_timeout(at - now);
                    continue;
                }
                waker.wake();
                // The loop sends the tick and sets the next deadline, which wakes this thread;
                // until it has (a pass still drawing), the loop is woken again only at the idle
                // tick's pace.
                while due.load(Ordering::Relaxed) == sent && !stop.load(Ordering::Relaxed) {
                    std::thread::park_timeout(TICK);
                    if due.load(Ordering::Relaxed) == sent {
                        waker.wake();
                    }
                }
            }
        });
    spawned.ok().map(|handle| handle.thread().clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: on the device, a motion a frame starts gets its first tick a step later, then one every step on a grid from it, a late pass starting the grid again from now, and the idle tick once it settles.
    /// Regression: the pacer slept a fixed step beside a tick sent when a step had passed since the last one, so a pass that took the wake late skipped the next step, and a motion started at rest waited for the idle tick.
    /// Owner: adapter
    #[test]
    fn a_motion_is_ticked_on_a_grid_from_the_frame_that_starts_it() {
        let opened = Instant::now();
        let step = Duration::from_micros(16_667);
        let mut due = Due {
            next: opened + TICK,
            shared: Arc::new(AtomicU64::new(0)),
            epoch: opened,
            pacer: None,
        };
        // A press at 5 ms draws a frame that says it moves.
        let shown = opened + Duration::from_millis(5);
        due.moving(shown, step);
        assert_eq!(due.next, shown + step);
        assert_eq!(
            due.shared.load(Ordering::Relaxed),
            micros(shown + step, opened)
        );
        // The ticks: each taken a little late (the wake's latency), each on the grid.
        let mut ticks = Vec::new();
        for n in 1..=10u32 {
            let late = Duration::from_micros(300 * u64::from(n % 3));
            let now = shown + step * n + late;
            assert!(due.tick(now, Some(step)), "tick {n} not due at {now:?}");
            ticks.push(now - late);
            // A frame shown during the motion moves nothing on the grid.
            due.moving(now + Duration::from_millis(3), step);
        }
        for pair in ticks.windows(2) {
            assert_eq!(pair[1] - pair[0], step);
        }
        // A pass that ran past a whole step: the grid starts again from now.
        let late = due.next + step + Duration::from_millis(2);
        assert!(due.tick(late, Some(step)));
        assert_eq!(due.next, late + step);
        // Settled: the next tick is the idle one.
        let rest = due.next;
        assert!(due.tick(rest, None));
        assert_eq!(due.next, rest + TICK);
        assert!(!due.tick(rest + step, None));
    }
}
