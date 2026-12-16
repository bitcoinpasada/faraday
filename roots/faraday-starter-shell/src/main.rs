//! The Starter's root: the command line, the window, desktop, storage and operating-system
//! adapters, and the loop of 02 §1 (09 §7).

// A window program on Windows: no console opens beside it.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod look;
mod options;

use std::process::ExitCode;
use std::time::{Duration, Instant};

use faraday_desktop_adapter::Desktop;
use faraday_os_adapter::{Setup, System};
use faraday_port::event::Scheme;
use faraday_port::system::SystemAsk;
use faraday_port::{Adapters, Ask, Effect, Event, Exit, Frame, Order, Text};
use faraday_runtime::{Phase, Root, Runtime, Workers};
use faraday_starter_product::{Starter, StarterOptions};
use faraday_window::{Window, WindowOptions};

fn main() -> ExitCode {
    // First of all, before any library is loaded: libraries come from System32 only.
    if let Err(code) = faraday_window::system32::system32_only() {
        eprintln!("cannot restrict library loading (error {code})");
        return ExitCode::FAILURE;
    }
    // Windows' elevated copy answers before anything else is made (`docs/STARTER.md` §2).
    let given: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = faraday_os_adapter::early(&given) {
        return code;
    }
    let options::Options {
        product,
        window,
        sticks,
        downloads,
    } = options::parse();
    // A developer's image that cannot be opened is a mistake in the command line (exit code 2, as
    // before): said before a window opens that offers nothing.
    if let Some(file) = product.image.as_ref()
        && let Err(why) = std::fs::File::open(file.as_str())
    {
        eprintln!("faraday-starter: --image {}: {why}", file.as_str());
        return ExitCode::from(2);
    }
    let adapters = match adapters(
        window,
        &sticks,
        downloads.as_deref(),
        product.image.as_ref(),
    ) {
        Ok(adapters) => adapters,
        Err(why) => {
            eprintln!("faraday-starter: {why}");
            return ExitCode::FAILURE;
        }
    };
    let waker = adapters.window.waker();
    let mut rt = Runtime::new(
        Starter::new(this_computer(product)),
        waker,
        Workers::Threads,
    );
    let code = run(&mut rt, adapters);
    // The window is closed: what an uninstall left for now (`docs/STARTER.md` §5.2).
    faraday_os_adapter::exiting();
    code
}

/// The options with what this computer says of its look: the text size the installed Starter's
/// settings file keeps, and whether its own colour scheme is dark (`docs/STARTER.md` §5.2, §5.3;
/// only a dark scheme turns the Starter dark, and its colour stays Cobalt).
fn this_computer(product: StarterOptions) -> StarterOptions {
    let settings = System::settings();
    let dark = matches!(System::scheme(), Some(Scheme::Dark));
    product.on_this_computer(settings.as_ref().map(Text::as_str), dark)
}

/// The folder a template's PDF is saved in to be opened: `faraday-print` under the home folder.
fn print_folder() -> String {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| String::from("."));
    format!("{home}/faraday-print")
}

/// The window, the desktop adapter (which holds the folder sticks, the files of this computer, the
/// print folder and, while the Starter is installed, its settings file) and the operating system's
/// adapter. The window owns the loop's wait, so its waker is the one the other adapters and the
/// runtime's workers wake.
fn adapters(
    window: WindowOptions,
    sticks: &str,
    downloads: Option<&str>,
    image: Option<&Text>,
) -> Result<StarterAdapters, String> {
    let window = Window::open(window)
        // not shown: a line on the console of the desktop shell, no screen shows it
        .map_err(|failure| format!("the window did not open: {failure:?}"))?;
    let downloads = downloads.map_or_else(System::downloads, Text::of);
    let mut desktop = Desktop::new(Text::of(sticks), Some(downloads.clone()), window.waker())
        .print_into(Text::of(&print_folder()))
        .free_memory_by(faraday_os_adapter::free_memory_mib);
    if let Some(file) = System::settings_file() {
        desktop = desktop.keep_settings_in(file);
    }
    let system = System::with(
        window.waker(),
        Setup {
            downloads: Some(downloads),
            image: image.cloned(),
        },
    );
    Ok(StarterAdapters {
        window,
        desktop,
        system,
    })
}

/// The Starter's adapters behind one value: each effect to the adapter of its family.
struct StarterAdapters {
    window: Window,
    desktop: Desktop,
    system: System,
}

impl Adapters for StarterAdapters {
    fn carry(&mut self, effect: Effect) {
        match effect {
            Effect::Ask(_, Ask::Camera(_) | Ask::Clipboard | Ask::Entropy) => {
                self.window.carry(effect);
            }
            // The desktop adapter makes Faraday Demo's sticks (06 §5.3); every other ask of the
            // computer is the operating system's.
            Effect::Ask(_, Ask::System(SystemAsk::PrepareDemoSticks)) => {
                self.desktop.carry(effect);
            }
            Effect::Ask(_, Ask::System(_)) => self.system.carry(effect),
            Effect::Ask(
                _,
                Ask::Host(_)
                | Ask::Print(_)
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
        self.window
            .poll()
            .or_else(|| self.desktop.poll())
            .or_else(|| self.system.poll())
    }
}

/// What the loop asks of the window besides carrying effects: the paint and the wait.
trait Shows: Adapters {
    /// Shows a frame of the runtime's, which took `render` to make.
    fn paint(&mut self, frame: &Frame<'_>, render: Duration);
    /// The loop's one wait, when a pass found nothing to do.
    fn wait(&mut self);
}

impl Shows for StarterAdapters {
    fn paint(&mut self, frame: &Frame<'_>, render: Duration) {
        self.window.paint(frame, render);
    }

    fn wait(&mut self) {
        self.window.wait();
    }
}

/// What one handling of the runtime gave, which took `handled`: its effects to the adapters in
/// the order made (P18), and the frame to the window with what the handling and the drawing took
/// (`--timings`' render, and the step of the window's frame grid). Whether anything was done.
fn settle<R: Root, A: Shows>(
    rt: &mut Runtime<R>,
    adapters: &mut A,
    effects: Vec<Effect>,
    handled: Duration,
) -> bool {
    let mut done = !effects.is_empty();
    for effect in effects {
        adapters.carry(effect);
    }
    let drawing = Instant::now();
    if let Some(frame) = rt.frame() {
        adapters.paint(&frame, handled + drawing.elapsed());
        done = true;
    }
    done
}

/// The loop, shared in form by each root and by a journey (06 §8): events from the adapters, the
/// runtime's answer to each, the frame to the window. A pass that found nothing to do waits on the
/// window (`Window::wait`): until input, a wake from a worker or the desktop adapter, or the next
/// tick, a frame away while something moves (02 §1).
fn run<R: Root, A: Shows>(rt: &mut Runtime<R>, mut adapters: A) -> ExitCode {
    loop {
        if let Some(code) = pass(rt, &mut adapters) {
            return code;
        }
    }
}

/// One pass of the loop: every event waiting, what the workers finished, and the wait on the
/// window when none of it did anything. The status once the runtime has ended.
fn pass<R: Root, A: Shows>(rt: &mut Runtime<R>, adapters: &mut A) -> Option<ExitCode> {
    let mut busy = false;
    while let Some(event) = adapters.poll() {
        let began = Instant::now();
        let effects = rt.event(event);
        settle(rt, adapters, effects, began.elapsed());
        busy = true;
    }
    let began = Instant::now();
    let effects = rt.woken();
    busy |= settle(rt, adapters, effects, began.elapsed());
    if rt.phase() == Phase::Ended {
        return Some(ExitCode::SUCCESS);
    }
    if !busy {
        adapters.wait();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_fixture_adapters::Fixtures;
    use faraday_port::Waker;
    use faraday_port::event::{Input, Time, TouchPhase};
    use faraday_port::values::{Display, Orientation, Pace, Point, Preview};
    use std::collections::VecDeque;
    use std::sync::Arc;

    struct NoWake;

    impl Waker for NoWake {
        fn wake(&self) {}
    }

    /// What the loop did, in order, as the window saw it.
    #[derive(Debug, PartialEq)]
    enum Did {
        Painted(Pace),
        Waited,
    }

    /// A window standing in for `faraday-window` over the fixtures: its clock moves only in
    /// `wait`, a frame while the last frame said it moves and the idle tick otherwise, the tick
    /// the window sends when the wait ends.
    struct Stand {
        fixtures: Fixtures,
        queue: VecDeque<Event>,
        now_ms: u64,
        moving: bool,
        did: Vec<Did>,
        renders: Vec<Duration>,
    }

    impl Adapters for Stand {
        fn carry(&mut self, effect: Effect) {
            self.fixtures.carry(effect);
        }

        fn poll(&mut self) -> Option<Event> {
            self.queue.pop_front().or_else(|| self.fixtures.poll())
        }
    }

    impl Shows for Stand {
        fn paint(&mut self, frame: &Frame<'_>, render: Duration) {
            self.moving = frame.pace == Pace::Moving;
            self.did.push(Did::Painted(frame.pace));
            self.renders.push(render);
        }

        fn wait(&mut self) {
            self.did.push(Did::Waited);
            self.now_ms += if self.moving { 17 } else { 50 };
            // The wall clock turns a second as the ticks pass one.
            self.queue.push_back(Event::Time(Time {
                now_ms: self.now_ms,
                unix_secs: 1 + self.now_ms / 1000,
            }));
        }
    }

    fn display() -> Display {
        Display {
            width: 1024,
            height: 600,
            dpi: 160,
            orientation: Orientation::Landscape,
            rotation_offered: None,
            external: false,
            preview: Some(Preview::of(None)),
        }
    }

    /// Invariant: in the Starter's loop a press is painted in the pass it arrives in, before the loop waits; while the frame says something moves the loop paints a frame after every wait on the window, and it waits on nothing else; each frame reaches the window with a render time.
    /// Regression: the loop slept 50 ms itself whenever a pass drew nothing, so a crossfade got a frame every 50 ms, and the window was handed no render time (`--timings` said 0.0 ms).
    /// Owner: root
    #[test]
    fn a_press_is_painted_at_once_and_a_motion_every_wait() {
        let mut rt = Runtime::new(
            Starter::new(StarterOptions::plain()),
            Arc::new(NoWake),
            Workers::Inline,
        );
        let mut fixtures = Fixtures::starter(std::path::Path::new(""));
        let _ = fixtures.poll();
        let time = Time {
            now_ms: 0,
            unix_secs: 1,
        };
        let mut stand = Stand {
            fixtures,
            queue: VecDeque::from([Event::Start(faraday_window::start::start(
                display(),
                time,
                true,
            ))]),
            now_ms: 0,
            moving: false,
            did: Vec::new(),
            renders: Vec::new(),
        };
        // Opened and at rest: the frames drawn and the last of them settled.
        for _ in 0..400 {
            assert!(pass(&mut rt, &mut stand).is_none());
            if !rt.hits().is_empty() && !stand.moving && stand.did.last() == Some(&Did::Waited) {
                break;
            }
        }
        assert!(!rt.hits().is_empty(), "nothing drawn to press");
        // A press on each drawn hit of the top layer in turn, until one starts a motion.
        let targets: Vec<Point> = {
            let hits = rt.hits();
            let top = hits.iter().map(|h| h.layer).max().unwrap_or(0);
            hits.iter()
                .filter(|h| h.layer == top)
                .map(|h| Point {
                    x: h.rect.x + h.rect.w / 2,
                    y: h.rect.y + h.rect.h / 2,
                })
                .collect()
        };
        let mut moved = false;
        for at in targets {
            let from = stand.did.len();
            for phase in [TouchPhase::Down, TouchPhase::Up] {
                stand
                    .queue
                    .push_back(Event::Input(Input::Touch { at, phase }));
            }
            assert!(pass(&mut rt, &mut stand).is_none());
            let after = &stand.did[from..];
            assert!(
                matches!(after.first(), Some(Did::Painted(_))),
                "the press was not painted before a wait: {after:?}"
            );
            if stand.moving {
                moved = true;
                break;
            }
            // Back to rest before the next press.
            for _ in 0..200 {
                assert!(pass(&mut rt, &mut stand).is_none());
                if !stand.moving && stand.did.last() == Some(&Did::Waited) {
                    break;
                }
            }
        }
        assert!(moved, "no press on the first page started a motion");
        // The motion: every wait is followed by a frame until one settles.
        let from = stand.did.len();
        for _ in 0..200 {
            assert!(pass(&mut rt, &mut stand).is_none());
            if !stand.moving {
                break;
            }
        }
        assert!(!stand.moving, "the motion never settled");
        let motion = &stand.did[from..];
        for pair in motion.windows(2) {
            if pair[0] == Did::Waited {
                assert!(
                    matches!(pair[1], Did::Painted(_)),
                    "a wait mid-motion drew nothing: {motion:?}"
                );
            }
        }
        assert!(
            stand.renders.iter().all(|r| *r > Duration::ZERO),
            "a frame reached the window with no render time"
        );
    }

    /// Invariant: the Starter opened and at rest paints nothing over 120 of the window's ticks while six wall seconds turn: the loop only waits.
    /// Regression: each wall second's notice of the time counted as a dispatch, so the Starter drew a whole frame every second at rest, forever.
    /// Owner: root
    #[test]
    fn at_rest_the_loop_paints_nothing_as_the_seconds_turn() {
        let mut rt = Runtime::new(
            Starter::new(StarterOptions::plain()),
            Arc::new(NoWake),
            Workers::Inline,
        );
        let mut fixtures = Fixtures::starter(std::path::Path::new(""));
        let _ = fixtures.poll();
        // The system's randomness answers: the session holds its seed and asks for no more.
        fixtures.randomness([7; 32]);
        let time = Time {
            now_ms: 0,
            unix_secs: 1,
        };
        let mut stand = Stand {
            fixtures,
            queue: VecDeque::from([Event::Start(faraday_window::start::start(
                display(),
                time,
                true,
            ))]),
            now_ms: 0,
            moving: false,
            did: Vec::new(),
            renders: Vec::new(),
        };
        // Opened, and two seconds for what moves at opening to settle.
        for _ in 0..400 {
            assert!(pass(&mut rt, &mut stand).is_none());
            if stand.now_ms >= 2_000 && !stand.moving && stand.did.last() == Some(&Did::Waited) {
                break;
            }
        }
        assert!(!rt.hits().is_empty(), "the Starter drew");
        let from = stand.did.len();
        let at = stand.now_ms;
        while stand.now_ms < at + 6_000 {
            assert!(pass(&mut rt, &mut stand).is_none());
        }
        let after = &stand.did[from..];
        assert!(
            after.iter().all(|d| *d == Did::Waited),
            "the loop painted at rest: {after:?}"
        );
        assert!(after.len() >= 120, "it waited each tick: {}", after.len());
    }

    /// Invariant: the Start the window adapter builds for the Starter takes the runtime out of Starting to its first frame, as the loop in `run` drives it.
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
            preview: Some(Preview::of(None)),
        };
        let time = Time {
            now_ms: 0,
            unix_secs: 1,
        };
        let waker: Arc<dyn Waker> = Arc::new(NoWake);
        let starter = Starter::new(StarterOptions::plain());
        let mut rt = Runtime::new(starter, waker, Workers::Inline);
        let first = Event::Start(faraday_window::start::start(display, time, true));
        // The fixtures answer the asks; their own Start is set aside for the window's.
        let mut fixtures = faraday_fixture_adapters::Fixtures::starter(std::path::Path::new(""));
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
