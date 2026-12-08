//! Faraday Demo's root: the command line, the window, desktop and storage adapters, and the loop
//! of 02 §1 (09 §7).

mod look;
mod options;

use std::process::ExitCode;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use faraday_demo_product::Demo;
use faraday_desktop_adapter::Desktop;
use faraday_port::{Adapters, Ask, Effect, Event, Exit, Order, Text, Waker};
use faraday_runtime::{Phase, Root, Runtime, Workers};
use faraday_window::{Window, WindowOptions};

/// The longest the loop sleeps when nothing is pending: the window adapter does not wait, so the
/// loop's own sleep is the pace of its pass.
const SLEEP: Duration = Duration::from_millis(50);

/// Wakes the loop: the runtime's workers and every adapter thread hold it.
struct Gate {
    woken: Mutex<bool>,
    cv: Condvar,
}

impl Gate {
    fn new() -> Self {
        Gate {
            woken: Mutex::new(false),
            cv: Condvar::new(),
        }
    }

    /// Waits until something woke the loop or `SLEEP` passed, then clears the wake.
    fn sleep(&self) {
        let woken = self.woken.lock().unwrap_or_else(PoisonError::into_inner);
        let (mut woken, _) = self
            .cv
            .wait_timeout_while(woken, SLEEP, |woken| !*woken)
            .unwrap_or_else(PoisonError::into_inner);
        *woken = false;
    }
}

impl Waker for Gate {
    fn wake(&self) {
        *self.woken.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.cv.notify_one();
    }
}

fn main() -> ExitCode {
    // First of all, before any library is loaded: libraries come from System32 only.
    if let Err(code) = faraday_window::system32::system32_only() {
        eprintln!("cannot restrict library loading (error {code})");
        return ExitCode::FAILURE;
    }
    let options = options::parse();
    let gate = Arc::new(Gate::new());
    let waker: Arc<dyn Waker> = Arc::clone(&gate) as Arc<dyn Waker>;
    let options::Options {
        product,
        window,
        sticks,
        downloads,
    } = options;
    let adapters = match adapters(window, &sticks, downloads.as_deref(), &waker) {
        Ok(adapters) => adapters,
        Err(why) => {
            eprintln!("faraday: {why}");
            return ExitCode::FAILURE;
        }
    };
    eprintln!("faraday: sticks are folders in {sticks}");
    let mut rt = Runtime::new(Demo::new(product), waker, Workers::Threads);
    run(&mut rt, adapters, &gate)
}

/// The window and the desktop adapter (which holds the folder sticks and the storage over them)
/// behind one value, both woken by the loop's waker.
fn adapters(
    window: WindowOptions,
    sticks: &str,
    downloads: Option<&str>,
    waker: &Arc<dyn Waker>,
) -> Result<DemoAdapters, String> {
    let window = Window::open(window, Arc::clone(waker))
        // not shown: a line on the console of the desktop shell, no screen shows it
        .map_err(|failure| format!("the window did not open: {failure:?}"))?;
    let desktop = Desktop::new(Text::of(sticks), downloads.map(Text::of), Arc::clone(waker));
    Ok(DemoAdapters { window, desktop })
}

/// The Demo's adapters behind one value: each effect to the adapter of its family.
struct DemoAdapters {
    window: Window,
    desktop: Desktop,
}

impl Adapters for DemoAdapters {
    fn carry(&mut self, effect: Effect) {
        match effect {
            Effect::Ask(_, Ask::Camera(_) | Ask::Clipboard | Ask::Entropy) => {
                self.window.carry(effect);
            }
            Effect::Ask(
                _,
                Ask::Host(_)
                | Ask::Print(_)
                | Ask::System(_)
                | Ask::Settings(_)
                | Ask::Storage(_)
                | Ask::Keep(_)
                | Ask::Forget
                | Ask::Memory,
            ) => self.desktop.carry(effect),
            // A reset reaches both: the window drops its picture, the desktop the asks of the
            // dropped scope and tells the sticks again.
            Effect::Order(Order::Exit(Exit::Reset(generation))) => {
                self.desktop
                    .carry(Effect::Order(Order::Exit(Exit::Reset(generation))));
                self.window
                    .carry(Effect::Order(Order::Exit(Exit::Reset(generation))));
            }
            Effect::Order(Order::ToggleStick(_)) => self.desktop.carry(effect),
            Effect::Order(_) => self.window.carry(effect),
        }
    }

    fn poll(&mut self) -> Option<Event> {
        self.window.poll().or_else(|| self.desktop.poll())
    }
}

/// What one handling of the runtime gave: its effects to the adapters in the order made (P18),
/// and the frame to the window. Whether anything was done.
fn settle<R: Root>(rt: &mut Runtime<R>, adapters: &mut DemoAdapters, effects: Vec<Effect>) -> bool {
    let mut done = !effects.is_empty();
    for effect in effects {
        adapters.carry(effect);
    }
    if let Some(frame) = rt.frame() {
        adapters.window.paint(&frame);
        done = true;
    }
    done
}

/// The loop, shared in form by each root and by a journey (06 §8): events from the adapters, the
/// runtime's answer to each, the frame to the window. The window adapter does not wait, so the
/// loop sleeps itself, at most `SLEEP`, when no event, effect or frame was pending.
fn run<R: Root>(rt: &mut Runtime<R>, mut adapters: DemoAdapters, gate: &Gate) -> ExitCode {
    loop {
        let mut busy = false;
        while let Some(event) = adapters.poll() {
            let effects = rt.event(event);
            settle(rt, &mut adapters, effects);
            busy = true;
        }
        let effects = rt.woken();
        busy |= settle(rt, &mut adapters, effects);
        if rt.phase() == Phase::Ended {
            return ExitCode::SUCCESS;
        }
        if !busy {
            gate.sleep();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_demo_product::DemoOptions;
    use faraday_port::event::Time;
    use faraday_port::values::{Display, Orientation, Preview};

    /// Invariant: the Start the window adapter builds takes the runtime out of Starting to a first frame, as the loop in `run` drives it.
    /// Regression: no adapter sent a Start, so the window opened and nothing was ever drawn.
    /// Owner: root
    #[test]
    fn the_windows_start_reaches_a_first_frame() {
        let display = Display {
            width: 1024,
            height: 600,
            dpi: 160,
            orientation: Orientation::Landscape,
            rotation_offered: None,
            external: false,
            preview: Some(Preview { chosen: None }),
        };
        let time = Time {
            now_ms: 0,
            unix_secs: 1,
        };
        let waker: Arc<dyn Waker> = Arc::new(Gate::new());
        let demo = Demo::new(DemoOptions {
            text: None,
            transfer: false,
        });
        let mut rt = Runtime::new(demo, waker, Workers::Inline);
        let first = Event::Start(faraday_window::start::start(display, time, true));
        // The fixtures answer the asks; their own Start is set aside for the window's.
        let mut fixtures = faraday_fixture_adapters::Fixtures::demo(std::path::Path::new(""));
        let _ = fixtures.poll();
        let mut drawn = false;
        let mut next = Some(first);
        for _ in 0..1000 {
            while let Some(event) = next.take().or_else(|| fixtures.poll()) {
                for effect in rt.event(event) {
                    fixtures.carry(effect);
                }
            }
            for effect in rt.woken() {
                fixtures.carry(effect);
            }
            if rt.frame().is_some() {
                drawn = true;
                break;
            }
        }
        assert!(drawn, "no frame after the window's Start");
    }
}
