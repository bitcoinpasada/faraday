//! An adapter: the window, mouse, touch, keys, clipboard, `MovesWindow`, OS randomness, the lens
//! (`ReadMode::Full`) (09 §6).
//!
//! The root's loop owns the pace: `poll` lets the window system speak (winit's pump, no waiting),
//! sends a `Time` when one is due and hands out the events queued, one at a time; `carry` takes the
//! effects of the window's family (the camera, the clipboard, randomness, the preview size, the
//! reset and the end); `paint` shows the runtime's frame.

#![warn(missing_docs)]

mod camera;
mod clipboard;
mod drag;
mod input;
mod lens;
mod pace;
mod panel;
pub mod start;
pub mod system32;
mod view;

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use faraday_port::bytes::{Bytes, Entropy, EntropyBytes, EntropySource};
use faraday_port::event::{HostFact, Time};
use faraday_port::frame::{Rect, Region};
use faraday_port::values::{Display, Pace, Preview};
use faraday_port::{Adapters, Answer, Ask, Effect, Event, Exit, Failure, Frame, Order, Waker};
use faraday_text::Text;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::platform::pump_events::{EventLoopExtPumpEvents, PumpStatus};
use winit::window::{Window as OsWindow, WindowAttributes, WindowId};
use zeroize::Zeroize;

use crate::clipboard::Clipboard;
use crate::drag::TitleDrag;
use crate::input::Pointer;
use crate::lens::Lens;
use crate::pace::{Pacer, TICK};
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
    /// Given by the root; the pass wakes through winit's own pump, and the adapter's threads (the
    /// capture, the scanner) are read on each pass.
    _waker: Arc<dyn Waker>,
    /// The window system ended the loop.
    ended: bool,
    /// The `Start` went out (P17: once, first).
    started: bool,
    /// The camera is not offered (`--no-camera`).
    no_camera: bool,
}

impl Window {
    /// Opens the window, or says why not: a `--panel` that cannot be shown, no window system.
    pub fn open(o: WindowOptions, waker: Arc<dyn Waker>) -> Result<Self, Failure> {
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
        // What the first passes made is the opening's, not the app's.
        shell.queue.clear();
        Ok(Window {
            event_loop,
            shell,
            _waker: waker,
            ended: false,
            started: false,
            no_camera: o.no_camera,
        })
    }

    /// The display the window shows now, for the root's `Start`.
    pub fn display(&self) -> Display {
        self.shell.display()
    }

    /// Shows a frame of the runtime's.
    pub fn paint(&mut self, f: &Frame<'_>) {
        self.shell.paint(f);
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
}

impl Shell {
    fn new(size: (u32, u32), panel: Option<Panel>, timings: bool, look: Look, lens: Lens) -> Shell {
        Shell {
            look,
            size,
            panel,
            preview: panel.is_none().then_some(Preview { chosen: None }),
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
        }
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

    /// Shows a frame, and keeps what is needed to show it again.
    fn paint(&mut self, f: &Frame<'_>) {
        self.regions = f.regions.iter().map(|Region::MovesWindow(r)| *r).collect();
        self.keep(f);
        self.stale = false;
        if let Some(view) = self.view.as_mut() {
            view.draw(f, &mut self.pace);
        }
    }

    /// Copies the frame's picture into the kept one.
    fn keep(&mut self, f: &Frame<'_>) {
        match self.kept.as_mut() {
            Some(k) => {
                let held = k.rgba.expose_mut();
                held.clear();
                held.extend_from_slice(f.rgba);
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
        let (Some(k), Some(view)) = (self.kept.as_ref(), self.view.as_mut()) else {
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
        view.draw(&frame, &mut self.pace);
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
                    self.preview = Some(Preview { chosen });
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
            WindowEvent::RedrawRequested => {
                // With the compositor pacing the frames, this is the moment before the screen's
                // next refresh: the tick moves whatever moves to now, and the frame the runtime
                // makes of it is drawn for the moment it will be seen. The timer stays as the
                // idle tick, pushed back so it does not tick between two refreshes.
                if self.pace.paced {
                    self.send_tick();
                    self.pace.next_tick = Instant::now() + TICK;
                }
                if !self.pace.paced || self.stale {
                    self.stale = false;
                    self.show_kept();
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.scale = scale_factor;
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
            WindowEvent::Resized(size) => {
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
        let now = Instant::now();
        if now >= self.pace.next_tick {
            self.send_tick();
            let refresh = view::refresh(self.view.as_ref().map(|v| &*v.window));
            self.pace.ticked_at(now, refresh);
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.lens.off();
        self.kept = None;
        self.view = None;
    }
}
