//! An adapter: the window, mouse, touch, keys, clipboard, `MovesWindow`, OS randomness, the lens
//! (`ReadMode::Full`) (09 §6).
//!
//! The window owns the root's wait (02 §1): `wait` is the loop's one wait, winit's pump blocked
//! until the window system speaks (input, a redraw, the compositor's frame callback), a worker or
//! an adapter thread wakes it through [`Window::waker`], or the next tick is due, one frame away
//! while something moves (`docs/MOTION.md` §3.2). `poll` lets the window system speak without
//! waiting, sends a `Time` when one is due and hands out the events queued, one at a time; `carry`
//! takes the effects of the window's family (the camera, the clipboard, randomness, the preview
//! size, the reset and the end); `paint` shows the runtime's frame with what it cost to make.

mod camera;
mod clipboard;
mod drag;
mod input;
mod lens;
mod pace;
mod panel;
pub mod shared;
pub mod start;
pub mod system32;
mod view;

#[cfg(test)]
mod first_frame_tests;
#[cfg(test)]
mod preview_tests;
#[cfg(test)]
mod surface_tests;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use faraday_port::bytes::{Bytes, Entropy, EntropyBytes, EntropySource};
use faraday_port::event::{HostFact, Time};
use faraday_port::frame::{Rect, Region};
use faraday_port::values::{Display, Pace, Preview};
use faraday_port::{Adapters, Answer, Ask, Effect, Event, Exit, Failure, Frame, Order, Waker};
use faraday_storage::sync::lock;
use faraday_text::Text;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::platform::pump_events::{EventLoopExtPumpEvents, PumpStatus};
use winit::window::{Window as OsWindow, WindowAttributes, WindowId};
use zeroize::Zeroize;

use crate::clipboard::Clipboard;
use crate::drag::TitleDrag;
use crate::input::Pointer;
use crate::lens::Lens;
use crate::pace::{FRAME, Pacer, TICK};
use crate::panel::Panel;
use crate::view::View;

/// The name the desktop knows the window by: the `.desktop` file's and the window class.
const APP_ID: &str = "app.faradayoffline.FaradayDemo";

/// The size the window opens at, when the command line gives none.
const OPENS_AT: (u32, u32) = (1280, 800);

/// The smallest the window can be made.
const SMALLEST: (f64, f64) = (640.0, 400.0);

/// How long `open` waits for the window system to show the window.
const OPENING: Duration = Duration::from_secs(10);

/// How long `open` waits, on a compositor that gives the window its scale only once it exists
/// (Wayland), for that scale, so the first frame is drawn at it rather than stretched.
const SCALE_WAIT: Duration = Duration::from_millis(100);

/// The window icon: 8-bit RGBA pixels, row by row, decoded by the root.
#[derive(Clone)]
pub struct Icon {
    /// The pixels, 8 bits each of red, green, blue and alpha.
    pub rgba: Vec<u8>,
    /// The icon's width in pixels.
    pub width: u32,
    /// The icon's height in pixels.
    pub height: u32,
}

/// What the window calls itself, given by the root (the adapter holds no strings).
#[derive(Clone)]
pub struct Look {
    /// The title of a window of any size.
    pub title: String,
    /// The title of a window standing for a device's panel; its `{}` is the panel's inches.
    pub panel_title: String,
    /// The icon the window system shows on X11; none leaves the system's own.
    pub icon: Option<Icon>,
}

/// The window's command line, as the adapter takes it.
pub struct WindowOptions {
    /// How the window looks.
    pub look: Look,
    /// The window size, if given.
    pub size: Option<(u16, u16)>,
    /// The panel, if named.
    pub panel: Option<Text>,
    /// The aspect, if given.
    pub aspect: Option<Text>,
    /// The pixels per inch, if given.
    pub ppi: Option<u16>,
    /// Whether to report timings.
    pub timings: bool,
    /// Whether there is no camera.
    pub no_camera: bool,
}

/// The window, its input, the clipboard, the randomness and the lens.
pub struct Window {
    event_loop: EventLoop<()>,
    shell: Shell,
    /// Wakes the pump from another thread: the root gives it to the runtime's workers and to its
    /// other adapters.
    waker: Arc<PumpWaker>,
    /// The window system ended the loop.
    ended: bool,
    /// The `Start` went out (P17: once, first).
    started: bool,
    /// The camera is not offered (`--no-camera`).
    no_camera: bool,
}

impl Window {
    /// Opens the window, or says why not: a `--panel` that cannot be shown, no window system.
    pub fn open(o: WindowOptions) -> Result<Self, Failure> {
        let panel = match o.panel.as_ref() {
            Some(inches) => match Panel::from_options(inches, o.aspect.as_ref(), o.ppi) {
                Ok(p) => {
                    eprintln!(
                        "faraday: a {} in panel at {:.0} pixels per inch here",
                        p.inches, p.ppi
                    );
                    Some(p)
                }
                Err(reason) => {
                    eprintln!("faraday: {reason}");
                    return Err(Failure::Unavailable);
                }
            },
            None => None,
        };
        let mut event_loop = EventLoop::new().map_err(|e| {
            eprintln!("faraday: cannot open a window: {e}");
            Failure::Unavailable
        })?;
        let size = o
            .size
            .map_or(OPENS_AT, |(w, h)| (u32::from(w), u32::from(h)));
        let mut shell = Shell::new(
            size,
            panel,
            o.timings,
            o.look,
            Lens::new(camera::Camera::new(None, o.no_camera)),
        );
        // The window system shows the window on its first passes.
        let until = Instant::now() + OPENING;
        while shell.view.is_none() && shell.failed.is_none() && Instant::now() < until {
            if let PumpStatus::Exit(_) =
                event_loop.pump_app_events(Some(Duration::from_millis(10)), &mut shell)
            {
                break;
            }
        }
        if shell.view.is_none() {
            return Err(Failure::Unavailable);
        }
        // A compositor that paces the frames (Wayland) gives the window its scale after it exists:
        // the window waits a moment for it, so the `Start` and the first frame are at the scale
        // shown, not drawn for scale 1 and stretched. Elsewhere the scale is known already.
        if shell.view.as_ref().is_some_and(View::paced) {
            let until = Instant::now() + SCALE_WAIT;
            while !shell.scale_told && Instant::now() < until {
                let left = until.saturating_duration_since(Instant::now());
                if let PumpStatus::Exit(_) = event_loop.pump_app_events(Some(left), &mut shell) {
                    break;
                }
            }
        }
        // What the first passes made is the opening's, not the app's.
        shell.queue.clear();
        let waker = Arc::new(PumpWaker(Mutex::new(event_loop.create_proxy())));
        Ok(Window {
            event_loop,
            shell,
            waker,
            ended: false,
            started: false,
            no_camera: o.no_camera,
        })
    }

    /// The display the window shows now, for the root's `Start`.
    pub fn display(&self) -> Display {
        self.shell.display()
    }

    /// What wakes the loop's wait from another thread: the root gives it to the runtime's workers
    /// and to its other adapters, so one wait serves input, ticks and work.
    pub fn waker(&self) -> Arc<dyn Waker> {
        Arc::clone(&self.waker) as Arc<dyn Waker>
    }

    /// Shows a frame of the runtime's, which took `render` to make (the runtime's handling and
    /// drawing, timed by the root): for `--timings`, and for the step of the frame grid where the
    /// window keeps it (`docs/MOTION.md` §3.2).
    pub fn paint(&mut self, f: &Frame<'_>, render: Duration) {
        self.shell.paint(f, render);
    }

    /// The loop's one wait, when a pass found nothing to do: until the window system speaks, a
    /// worker or an adapter thread wakes the loop ([`Window::waker`]), or the next tick is due,
    /// one frame away while something moves. Returns at once while an event waits.
    pub fn wait(&mut self) {
        if !self.started || !self.shell.queue.is_empty() {
            return;
        }
        if self.ended {
            // The window system ended: no event comes from it again, and the root's other
            // adapters are read at the idle tick's pace until the runtime ends.
            std::thread::sleep(TICK);
            return;
        }
        let timeout = self.shell.wait_for(Instant::now());
        if let PumpStatus::Exit(_) = self
            .event_loop
            .pump_app_events(Some(timeout), &mut self.shell)
        {
            self.ended = true;
        }
    }
}

/// Wakes the window's pump from any thread: a user event through winit's proxy, which ends the
/// pump's wait. The proxy is not `Sync` on every system, so it is held behind a lock.
struct PumpWaker(Mutex<EventLoopProxy<()>>);

impl Waker for PumpWaker {
    fn wake(&self) {
        // The loop is gone once the window closed: nothing is left to wake.
        let _ = lock(&self.0).send_event(());
    }
}

impl Adapters for Window {
    fn carry(&mut self, effect: Effect) {
        match effect {
            Effect::Ask(id, Ask::Camera(on)) => {
                self.shell.lens.on(id, on.camera, &mut self.shell.queue)
            }
            Effect::Ask(id, Ask::Clipboard) => {
                let answer = self.shell.clipboard.answer();
                self.shell
                    .queue
                    .push_back(Event::Answer(id, Answer::Clipboard(answer)));
            }
            Effect::Ask(id, Ask::Entropy) => {
                self.shell
                    .queue
                    .push_back(Event::Answer(id, Answer::Entropy(entropy())));
            }
            Effect::Ask(id, ask) => {
                // The root routes each ask to its family's adapter: this one is not the window's.
                eprintln!("faraday: the window does not carry {id:?} {ask:?}");
            }
            Effect::Order(order) => self.shell.order(order),
        }
    }

    fn poll(&mut self) -> Option<Event> {
        // The first event, once; what the window queued before it waits (P17).
        if !self.started {
            self.started = true;
            let time = Time {
                now_ms: self.shell.pace.now_ms(),
                unix_secs: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs()),
            };
            // The cameras there are, right after the Start, so that Scan is offered before any
            // scan opened the camera: V4L2's nodes on Linux, Media Foundation's devices on
            // Windows.
            if !self.no_camera {
                self.shell.queue.push_back(Lens::listed());
            }
            return Some(Event::Start(start::start(
                self.display(),
                time,
                self.no_camera,
            )));
        }
        if self.shell.queue.is_empty() && !self.ended {
            let status = self
                .event_loop
                .pump_app_events(Some(Duration::ZERO), &mut self.shell);
            if let PumpStatus::Exit(_) = status {
                self.ended = true;
            }
        }
        self.shell.queue.pop_front()
    }
}

/// 32 bytes from the operating system.
fn entropy() -> Result<Entropy, Failure> {
    let mut bytes = [0u8; 32];
    let made = getrandom::fill(&mut bytes);
    let answer = match made {
        Ok(()) => Ok(Entropy {
            bytes: EntropyBytes::new(bytes),
            source: EntropySource::Os,
        }),
        Err(_) => Err(Failure::Unavailable),
    };
    bytes.zeroize();
    answer
}

/// The last frame the runtime gave, kept to show again when the window system asks for a redraw
/// and no new frame has come. It wipes when dropped (P13).
struct Kept {
    width: u16,
    height: u16,
    rgba: Bytes,
    pace: Pace,
}

/// Costs a copy of what `f` changed. Brings `held`, the picture of the frame before `f`, `was`
/// wide and high, to `f`'s picture: the rows of each rectangle `f` says changed, or the whole
/// picture where its size differs or it does not say.
fn keep_into(held: &mut Vec<u8>, was: (u16, u16), f: &Frame<'_>) {
    let stride = usize::from(f.width) * 4;
    let rows = usize::from(f.height);
    if f.changed.is_empty() || was != (f.width, f.height) || held.len() != f.rgba.len() {
        held.zeroize();
        held.extend_from_slice(f.rgba);
        return;
    }
    for r in f.changed {
        let x0 = usize::try_from(r.x.max(0)).unwrap_or(0) * 4;
        let x1 = (usize::try_from(r.x.saturating_add(r.w).max(0)).unwrap_or(0) * 4).min(stride);
        let y0 = usize::try_from(r.y.max(0)).unwrap_or(0);
        let y1 = usize::try_from(r.y.saturating_add(r.h).max(0))
            .unwrap_or(0)
            .min(rows);
        if x1 <= x0 {
            continue;
        }
        for y in y0..y1 {
            let at = y * stride;
            held[at + x0..at + x1].copy_from_slice(&f.rgba[at + x0..at + x1]);
        }
    }
}

/// What the window holds and the window system calls into.
struct Shell {
    /// The size the window opens at.
    size: (u32, u32),
    /// A device's screen to stand for, when given.
    panel: Option<Panel>,
    /// The preview of a device's size, as the app last chose it; none with `--panel`.
    preview: Option<Preview>,
    /// The title and icon the root gave.
    look: Look,
    /// The window and its surface.
    view: Option<View>,
    /// Why the window could not open.
    failed: Option<String>,
    /// The window's size in pixels, as last told to the app.
    shown: (u32, u32),
    /// The window's scale factor.
    scale: f64,
    /// The ticks and the frames' pace.
    pace: Pacer,
    /// The mouse, a finger and the keyboard.
    pointer: Pointer,
    /// A press on a `MovesWindow` region that may move the window.
    title: TitleDrag,
    /// The webcam, when the app asks for it, and the scanner that reads its frames.
    lens: Lens,
    /// The system clipboard, read for Paste.
    clipboard: Clipboard,
    /// What the window has for the root: the events, in order.
    queue: VecDeque<Event>,
    /// Where a press is the window's, from the last frame.
    regions: Vec<Rect>,
    /// The last frame, for a redraw the window system asks for.
    kept: Option<Kept>,
    /// The window changed size or scale since a frame was shown: the kept one is drawn again.
    stale: bool,
    /// The window system has said the window's scale since it opened.
    scale_told: bool,
    /// The kept frame is not shown yet: on a compositor that paces the frames the first frame
    /// waits for the window's first redraw, by which the window has its size and scale.
    held: bool,
    /// The size of the last frame shown, in pixels, and how many were shown.
    presented: Option<(u16, u16)>,
    shows: u64,
    /// A frame of the runtime's was not handed to the surface (not current, or held): the
    /// surface lacks what it changed, so the next frame handed says nothing and is
    /// taken whole.
    behind: bool,
    /// What the surface was handed, frame by frame, for a test to replay.
    #[cfg(test)]
    handed: Vec<(u16, u16, Vec<u8>, Vec<Rect>)>,
}

impl Shell {
    fn new(size: (u32, u32), panel: Option<Panel>, timings: bool, look: Look, lens: Lens) -> Shell {
        Shell {
            look,
            size,
            panel,
            preview: panel.is_none().then_some(Preview::of(None)),
            view: None,
            failed: None,
            shown: size,
            scale: 1.0,
            pace: Pacer::new(timings),
            pointer: Pointer::new(),
            title: TitleDrag::default(),
            lens,
            clipboard: Clipboard::system(),
            queue: VecDeque::new(),
            regions: Vec::new(),
            kept: None,
            stale: false,
            scale_told: false,
            held: false,
            presented: None,
            shows: 0,
            behind: false,
            #[cfg(test)]
            handed: Vec::new(),
        }
    }

    /// How long the loop may wait from `now`: until the next tick is due, and no longer than a
    /// frame while the camera runs, whose frames and reads are taken on each pass.
    fn wait_for(&self, now: Instant) -> Duration {
        let due = if self.lens.running() {
            self.pace.next_tick.min(now + FRAME)
        } else {
            self.pace.next_tick
        };
        pace::wait_until(due, now)
    }

    /// The window's own display, for the app to lay itself out in.
    fn display(&self) -> Display {
        view::display(
            self.shown,
            self.scale,
            self.panel.map(|p| p.ppi),
            self.preview,
        )
    }

    /// Tells the app the display.
    fn send_display(&mut self) {
        let display = self.display();
        self.queue.push_back(Event::Display(display));
    }

    /// A tick, queued.
    fn send_tick(&mut self) {
        let tick = self.pace.tick();
        self.queue.push_back(tick);
    }

    /// The window's attributes: title, size and identity.
    fn attributes(&self, event_loop: &ActiveEventLoop) -> WindowAttributes {
        let attributes = match self.panel {
            // A device's screen keeps its size: given in the compositor's units, since a window
            // is sized before it knows its scale.
            Some(p) => {
                let (w, h) = p.pixels();
                // The laptop's own panel, whose EDID gave the pixels per inch, is the screen it
                // stands on.
                let monitors: Vec<_> = event_loop.available_monitors().collect();
                let scale = monitors
                    .iter()
                    .find(|m| m.name().is_some_and(|n| n.starts_with("eDP")))
                    .or(monitors.first())
                    .map_or(1.0, |m| m.scale_factor());
                let size = LogicalSize::new(f64::from(w) / scale, f64::from(h) / scale);
                OsWindow::default_attributes()
                    .with_title(self.look.panel_title.replace("{}", &p.inches.to_string()))
                    .with_inner_size(size)
                    .with_min_inner_size(size)
                    .with_max_inner_size(size)
                    .with_resizable(false)
            }
            None => OsWindow::default_attributes()
                .with_title(self.look.title.as_str())
                .with_inner_size(LogicalSize::new(
                    f64::from(self.size.0),
                    f64::from(self.size.1),
                ))
                .with_min_inner_size(LogicalSize::new(SMALLEST.0, SMALLEST.1)),
        };
        view::identify(attributes, APP_ID, self.look.icon.as_ref())
    }

    /// Shows a frame that took `render` to make, and keeps what is needed to show it again. A
    /// frame made before the window's size or scale changed is not shown: the app draws again
    /// for the new one, which is shown instead. On a compositor that paces the frames, the first
    /// frame waits for the window's first redraw.
    ///
    /// The frame's changed rows are since the frame before it, so a frame not handed to the
    /// surface makes the next one handed say nothing: the surface compares or takes it whole.
    fn paint(&mut self, f: &Frame<'_>, render: Duration) {
        self.regions = f.regions.iter().map(|Region::MovesWindow(r)| *r).collect();
        self.keep(f);
        if !self.current((f.width, f.height)) {
            self.behind = true;
            return;
        }
        if self.pace.paced && self.presented.is_none() {
            self.held = true;
            self.behind = true;
            if let Some(view) = self.view.as_ref() {
                view.window.request_redraw();
            }
            return;
        }
        self.stale = false;
        self.presented = Some((f.width, f.height));
        self.shows += 1;
        let said = if std::mem::take(&mut self.behind) {
            &[][..]
        } else {
            f.changed
        };
        let frame = Frame {
            width: f.width,
            height: f.height,
            rgba: f.rgba,
            changed: said,
            moved: f.moved,
            regions: f.regions,
            pace: f.pace,
        };
        self.hand(&frame, render);
    }

    /// Hands a frame to the surface. A window opened later takes its first frame whole.
    fn hand(&mut self, f: &Frame<'_>, render: Duration) {
        #[cfg(test)]
        self.handed
            .push((f.width, f.height, f.rgba.to_vec(), f.changed.to_vec()));
        if let Some(view) = self.view.as_mut() {
            view.draw(f, &mut self.pace, render);
        }
    }

    /// Whether a frame of this size is for the window as it is now: the display the app was
    /// last told, with no change of it still on its way to the app.
    fn current(&self, (width, height): (u16, u16)) -> bool {
        let display = self.display();
        (display.width, display.height) == (width, height)
            && !self.queue.iter().any(|e| matches!(e, Event::Display(_)))
    }

    /// The window system asks for the window to be drawn: with the compositor pacing the
    /// frames, this is the moment before the screen's next refresh, and the tick moves whatever
    /// moves to now. The kept frame is shown again where the window needs it and it is still the
    /// window's size and scale.
    fn redraw_asked(&mut self) {
        // The frame the runtime makes of the tick is drawn for the moment it will be seen. The
        // timer stays as the idle tick, pushed back so it does not tick between two refreshes.
        if self.pace.paced {
            self.send_tick();
            self.pace.next_tick = Instant::now() + TICK;
        }
        if !self.pace.paced || self.stale || self.held {
            self.stale = false;
            self.held = false;
            if self
                .kept
                .as_ref()
                .is_some_and(|k| self.current((k.width, k.height)))
            {
                self.show_kept();
            }
        }
    }

    /// The window system says the window's scale.
    fn scaled(&mut self, scale_factor: f64) {
        self.scale = scale_factor;
        self.scale_told = true;
        // A device's screen stays the same size in this screen's pixels at any scale.
        if let (Some(p), Some(view)) = (self.panel, self.view.as_ref()) {
            let (w, h) = p.pixels();
            let size = PhysicalSize::new(w, h);
            view.window.set_min_inner_size(Some(size));
            view.window.set_max_inner_size(Some(size));
            let _ = view.window.request_inner_size(size);
        }
        self.stale = true;
        self.send_display();
    }

    /// The window system says the window's size.
    fn resized(&mut self, size: PhysicalSize<u32>) {
        if size.width > 0 && size.height > 0 && (size.width, size.height) != self.shown {
            self.shown = (size.width, size.height);
            // The app lays itself out again.
            self.send_display();
        }
        self.stale = true;
        if let Some(view) = self.view.as_ref() {
            view.window.request_redraw();
        }
    }

    /// Costs a copy of what the frame changed. Keeps the frame's picture to show again: over a
    /// kept picture of the same size, only the rows the frame says changed are copied, since the
    /// kept one holds every frame before it; a frame of another size, or one that does not say
    /// what changed, is copied whole.
    fn keep(&mut self, f: &Frame<'_>) {
        match self.kept.as_mut() {
            Some(k) => {
                keep_into(k.rgba.expose_mut(), (k.width, k.height), f);
                k.width = f.width;
                k.height = f.height;
                k.pace = f.pace;
            }
            None => {
                self.kept = Some(Kept {
                    width: f.width,
                    height: f.height,
                    rgba: Bytes::new(f.rgba.to_vec()),
                    pace: f.pace,
                });
            }
        }
    }

    /// Shows the kept frame again.
    fn show_kept(&mut self) {
        let Some(k) = self.kept.as_ref() else {
            return;
        };
        self.presented = Some((k.width, k.height));
        self.shows += 1;
        // The kept picture is the last frame the runtime handed: shown whole, the surface holds
        // it and is behind no frame.
        self.behind = false;
        // Taken out while it is handed, and put back: shown from where it is kept, not copied.
        let Some(k) = self.kept.take() else {
            return;
        };
        let frame = Frame {
            width: k.width,
            height: k.height,
            rgba: k.rgba.expose(),
            changed: &[],
            moved: None,
            regions: &[],
            pace: k.pace,
        };
        // Shown again, not made again: no render.
        self.hand(&frame, Duration::ZERO);
        self.kept = Some(k);
    }

    /// Whether a point is where a press is the window's.
    fn moves_window_at(regions: &[Rect], x: i32, y: i32) -> bool {
        regions
            .iter()
            .any(|r| x >= r.x && y >= r.y && x - r.x < r.w && y - r.y < r.h)
    }

    /// An order for the window's family; the rest are no business of the window's.
    fn order(&mut self, order: Order) {
        match order {
            Order::CameraOff => self.lens.off(),
            Order::PreviewSize(chosen) => {
                if self.panel.is_none() {
                    self.preview = Some(Preview::of(chosen));
                    self.send_display();
                }
            }
            Order::Exit(Exit::Reset(_)) => self.reset(),
            Order::Exit(Exit::End) => {
                self.reset();
                self.view = None;
            }
            // A window turns nothing, shakes nothing and holds no stick, device or marker.
            _ => {}
        }
    }

    /// The scope was dropped: the picture's copies are wiped, the camera is off, and the facts
    /// the app needs again are sent (P13).
    fn reset(&mut self) {
        self.lens.off();
        self.kept = None;
        self.regions.clear();
        self.queue.retain(|e| !matches!(e, Event::Camera(_)));
        if let Some(view) = self.view.as_mut() {
            view.blank();
        }
        self.send_display();
    }
}

impl ApplicationHandler for Shell {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.view.is_some() {
            return;
        }
        let attributes = self.attributes(event_loop);
        let view = match View::open(event_loop, attributes) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("faraday: {e}");
                self.failed = Some(e);
                event_loop.exit();
                return;
            }
        };
        let size = view.window.inner_size();
        self.shown = (size.width, size.height);
        self.scale = view.window.scale_factor();
        self.pace.paced = view.paced();
        self.view = Some(view);
        self.pace.next_tick = Instant::now() + TICK;
    }

    fn window_event(&mut self, _event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => self.queue.push_back(Event::CloseAsked),
            // A file dragged over the window edges the page as the place it drops, until it is
            // dropped or the drag leaves. Only X11 reports a drop in winit 0.30.
            WindowEvent::HoveredFile(_) => {
                self.queue.push_back(Event::Host(HostFact::Hovered(true)));
            }
            WindowEvent::HoveredFileCancelled => {
                self.queue.push_back(Event::Host(HostFact::Hovered(false)));
            }
            WindowEvent::DroppedFile(path) => {
                let size = std::fs::metadata(&path).map_or(0, |m| m.len());
                self.queue.push_back(Event::Host(HostFact::Hovered(false)));
                self.queue.push_back(Event::Host(HostFact::Dropped {
                    path: Text::of(&path.to_string_lossy()),
                    size,
                }));
            }
            WindowEvent::RedrawRequested => self.redraw_asked(),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => self.scaled(scale_factor),
            WindowEvent::Resized(size) => self.resized(size),
            // The mouse, a finger, the wheel and the keyboard, as the port's input.
            other => {
                // A press on a place that moves the window, and a drag, move it, and a
                // double-click maximises it; not the press the system makes of a finger's. The
                // app is not told.
                let Shell {
                    pointer,
                    title,
                    view,
                    regions,
                    pace,
                    queue,
                    ..
                } = self;
                if !pointer.is_echo(&other)
                    && let Some(view) = view.as_ref()
                    && title.takes(&other, pointer.cursor, &view.window, |x, y| {
                        Shell::moves_window_at(regions, x, y)
                    })
                {
                    return;
                }
                for input in pointer.translate(&other) {
                    pace.before(&input);
                    // Drawn at the screen's next refresh: the redraw brings the tick.
                    if pace.paced
                        && Pacer::moves(&input)
                        && let Some(view) = view.as_ref()
                    {
                        view.window.request_redraw();
                    }
                    queue.push_back(Event::Input(input));
                }
            }
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if self.view.is_none() {
            return;
        }
        // The newest camera frame, and whatever the scanner has read since.
        self.lens.pump(&mut self.queue);
        let window = self.view.as_ref().map(|v| &*v.window);
        if self.pace.due(Instant::now(), || view::refresh(window)) {
            self.send_tick();
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.lens.off();
        self.kept = None;
        self.view = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_port::AskId;
    use faraday_port::camera::Failure as CameraFailure;
    use faraday_port::event::CameraFact;

    /// A frame `w` x `h` saying it changed `changed`.
    fn frame<'a>(rgba: &'a [u8], (w, h): (u16, u16), changed: &'a [Rect]) -> Frame<'a> {
        Frame {
            width: w,
            height: h,
            rgba,
            changed,
            moved: None,
            regions: &[],
            pace: Pace::Rest,
        }
    }

    /// Invariant: The window's kept picture, given only the rows each frame says it changed, is each frame's picture: through frames that change a few rows, one that says nothing, a new size and a frame of the old size again.
    /// Regression: The kept picture copied the whole frame every frame, a third pass over the frame for a redraw it may never need; one that copied only the rows said and missed a new size would show a stale picture at the next redraw.
    /// Owner: adapter
    #[test]
    fn the_kept_picture_given_only_the_rows_said_is_each_frame() {
        let (w, h) = (6u16, 9u16);
        let stride = usize::from(w) * 4;
        let mut picture: Vec<u8> = (0..stride * usize::from(h))
            .map(|i| (i % 253) as u8)
            .collect();
        let mut held = Vec::new();
        let all = [Rect {
            x: 0,
            y: 0,
            w: 6,
            h: 9,
        }];
        keep_into(&mut held, (0, 0), &frame(&picture, (w, h), &all));
        assert_eq!(held, picture, "the first frame");
        for (step, rows) in [(1u8, vec![2i32]), (2, vec![0, 8]), (3, vec![4, 5, 6])] {
            for &y in &rows {
                picture[y as usize * stride + 5] ^= step;
            }
            let said: Vec<Rect> = rows
                .iter()
                .map(|&y| Rect {
                    x: 1,
                    y,
                    w: 1,
                    h: 1,
                })
                .collect();
            keep_into(&mut held, (w, h), &frame(&picture, (w, h), &said));
            assert_eq!(held, picture, "step {step}");
        }
        // A frame that does not say what changed is taken whole.
        picture[0] ^= 9;
        keep_into(&mut held, (w, h), &frame(&picture, (w, h), &[]));
        assert_eq!(held, picture, "nothing said");
        // A new size, then the old one, each taken whole whatever it says.
        let small: Vec<u8> = vec![7; 4 * 4 * 3];
        let one = [Rect {
            x: 0,
            y: 0,
            w: 4,
            h: 1,
        }];
        keep_into(&mut held, (w, h), &frame(&small, (4, 3), &one));
        assert_eq!(held, small, "a new size");
        keep_into(&mut held, (4, 3), &frame(&picture, (w, h), &one));
        assert_eq!(held, picture, "the old size again");
    }
    /// Invariant: After a lock the window keeps nothing of the picture before it: a redraw the window system asks for shows nothing, and no frame of the camera still waiting reaches the app.
    /// Regression: The kept frame outlives the lock, and the next redraw shows the screen from before it.
    /// Owner: adapter
    #[test]
    fn a_lock_leaves_no_picture_to_show_again() {
        let look = Look {
            title: String::new(),
            panel_title: String::new(),
            icon: None,
        };
        let lens = Lens::new(camera::Camera::new(None, true));
        let mut shell = Shell::new((4, 3), None, false, look, lens);
        let display = shell.display();
        let size = (display.width, display.height);
        let rgba = vec![9u8; usize::from(size.0) * usize::from(size.1) * 4];
        shell.paint(&frame(&rgba, size, &[]), Duration::ZERO);
        shell.redraw_asked();
        let shows = shell.shows;
        assert_eq!(shows, 2, "shown, and shown again when asked");
        shell.queue.push_back(Event::Camera(CameraFact::Ended {
            stream: AskId {
                generation: 0,
                n: 1,
            },
            why: CameraFailure::Unavailable,
        }));
        shell.order(Order::Exit(Exit::Reset(1)));
        assert!(!shell.queue.iter().any(|e| matches!(e, Event::Camera(_))));
        shell.queue.clear();
        shell.redraw_asked();
        assert_eq!(shell.shows, shows, "nothing left to show");
    }
}
