//! Faraday Demo's root: the command line, the window, desktop and storage adapters, and the loop
//! of 02 §1 (09 §7).

mod options;

use std::collections::VecDeque;
use std::process::ExitCode;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use faraday_demo_product::Demo;
use faraday_desktop_adapter::Desktop;
use faraday_port::{Adapters, Answer, Ask, Effect, Event, Exit, Failure, Order, Text, Waker};
use faraday_runtime::{Phase, Root, Runtime, Workers};
use faraday_window::Window;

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
    let sticks = options.sticks.clone();
    let adapters = match adapters(options, &waker) {
        Ok(adapters) => adapters,
        Err(why) => {
            eprintln!("faraday: {why}");
            return ExitCode::FAILURE;
        }
    };
    eprintln!("faraday: sticks are folders in {sticks}");
    let mut rt = Runtime::new(product(), waker, Workers::Threads);
    run(&mut rt, adapters, &gate)
}

/// The Demo product value, with its `DemoOptions` from the command line.
fn product() -> Demo {
    // Stopped: `Demo` has no way to be made from `DemoOptions` outside its crate (09 §4.8 gives
    // the struct and no constructor), and the product crate is another piece's.
    todo!()
}

/// The window and the desktop adapter (which holds the folder sticks and the storage over them)
/// behind one value, both woken by the loop's waker.
fn adapters(options: options::Options, waker: &Arc<dyn Waker>) -> Result<DemoAdapters, String> {
    let window = Window::open(options.window, Arc::clone(waker))
        .map_err(|failure| format!("the window did not open: {failure:?}"))?;
    let desktop = Desktop::new(
        Text::of(&options.sticks),
        options.downloads.as_deref().map(Text::of),
        Arc::clone(waker),
    );
    Ok(DemoAdapters {
        window,
        desktop,
        ready: VecDeque::new(),
    })
}

/// The Demo's adapters behind one value: each effect to the adapter of its family.
struct DemoAdapters {
    window: Window,
    desktop: Desktop,
    /// Answers the root itself gives.
    ready: VecDeque<Event>,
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
                | Ask::Storage(_)
                | Ask::Keep(_)
                | Ask::Forget
                | Ask::Memory,
            ) => self.desktop.carry(effect),
            // The Demo changes no setting of the machine.
            Effect::Ask(id, Ask::Settings(_)) => {
                let answer = Answer::Settings(Err(Failure::Unsupported));
                self.ready.push_back(Event::Answer(id, answer));
            }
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
        if let Some(event) = self.ready.pop_front() {
            return Some(event);
        }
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
