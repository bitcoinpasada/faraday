//! What every leak flow shares: the device product run whole on the small panel, a person's
//! touches and keys in, the scan armed over the flow's own thread, and the answer of the scan.

use std::path::Path;
use std::sync::Arc;

use faraday_device::PublishedPress;
use faraday_device_product::{AppPress, Device, Page, Press};
use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_leak_scan::Leak;
use faraday_port::event::{Event, Input, Key};
use faraday_port::values::Point;
use faraday_port::{Adapters, Waker};
use faraday_present::Pressed as _;
use faraday_runtime::{Phase, Runtime, Workers};

struct NoWake;

impl Waker for NoWake {
    fn wake(&self) {}
}

/// The device's runtime on a 480 by 640 display at 286 dpi, which is the small panel, run with
/// `Workers::Inline` so every job runs on the flow's own thread (05 §9).
pub struct Run {
    pub runtime: Runtime<Device>,
    pub fixtures: Fixtures,
}

impl Run {
    /// The product started with the scan armed over this thread, so every block the run keeps is
    /// listed from the first.
    pub fn start() -> Run {
        Run::start_at(480, 640, 286)
    }

    /// The same on a display of `width` by `height` pixels at `dpi`.
    pub fn start_at(width: u16, height: u16, dpi: u16) -> Run {
        Leak::arm();
        let mut fixtures = Fixtures::device(Path::new(""));
        fixtures.display_of(width, height, dpi);
        let runtime = Runtime::new(Device, Arc::new(NoWake), Workers::Inline);
        let mut run = Run { runtime, fixtures };
        run.settle();
        run
    }

    /// Carries every event and effect until the runtime is quiet and a frame is drawn.
    pub fn settle(&mut self) {
        for _ in 0..10_000 {
            let mut moved = false;
            while let Some(event) = self.fixtures.poll() {
                moved = true;
                for effect in self.runtime.event(event) {
                    self.fixtures.carry(effect);
                }
            }
            for effect in self.runtime.woken() {
                moved = true;
                self.fixtures.carry(effect);
            }
            if !moved {
                break;
            }
        }
        let _ = self.runtime.frame();
    }

    /// Lets the frames after the last input draw.
    pub fn rest(&mut self) {
        self.fixtures.advance(500);
        self.settle();
    }

    /// Whether the top layer draws a control whose press `is`.
    pub fn draws_where(&self, is: impl Fn(&Press) -> bool) -> bool {
        let hits = self.runtime.hits();
        let top = hits.iter().map(|h| h.layer).max();
        hits.iter().any(|h| Some(h.layer) == top && is(&h.press))
    }

    /// Touches the control of the top layer whose press `is`.
    pub fn touch_where(&mut self, is: impl Fn(&Press) -> bool) {
        let top = self.runtime.hits().iter().map(|h| h.layer).max();
        let hit = self
            .runtime
            .hits()
            .iter()
            .find(|h| Some(h.layer) == top && is(&h.press))
            .unwrap_or_else(|| {
                let kinds: Vec<_> = self.runtime.hits().iter().map(|h| h.press.kind()).collect();
                panic!("the control is not on the screen: {kinds:?}")
            });
        let at = Point {
            x: hit.rect.x + hit.rect.w / 2,
            y: hit.rect.y + hit.rect.h / 2,
        };
        self.fixtures.input(&[Scripted::Touch(at)]);
        self.settle();
    }

    /// Wheels the page until a control whose press `is` is drawn, then touches it.
    pub fn bring_where(&mut self, is: impl Fn(&Press) -> bool) {
        for _ in 0..60 {
            if self.runtime.hits().iter().any(|h| is(&h.press)) {
                break;
            }
            self.input(Input::Wheel {
                at: Point { x: 240, y: 320 },
                dy: 40,
            });
            for _ in 0..4 {
                self.fixtures.advance(100);
                self.settle();
            }
        }
        self.touch_where(is);
    }

    pub fn input(&mut self, input: Input) {
        for effect in self.runtime.event(Event::Input(input)) {
            self.fixtures.carry(effect);
        }
        self.settle();
    }

    /// Characters typed on the keyboard, one key each.
    pub fn typed(&mut self, text: &str) {
        for c in text.chars() {
            self.input(Input::Key(Key::Char(c)));
        }
        self.rest();
    }

    /// Whether the product ended its process (a Lock does).
    pub fn ended(&self) -> bool {
        self.runtime.phase() == Phase::Ended
    }
}

/// A press of the device composite's page.
pub fn device(press: faraday_device::Press) -> impl Fn(&Press) -> bool {
    move |p| *p == Press::App(AppPress::Device(press.clone()))
}

/// The Tools tile of `tool`, wheeled into view and touched.
pub fn open_tool(run: &mut Run, tool: faraday_kernel::Tool) {
    let tools = device(faraday_device::Press::Home(faraday_home::Press::Place(
        faraday_home::Place::Tools,
    )));
    if !run.draws_where(&tools) {
        run.touch_where(|p| matches!(p, Press::App(AppPress::Open(Page::Device(_)))));
    }
    run.touch_where(tools);
    run.bring_where(device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(tool),
    )));
    run.rest();
}

/// `words` typed on Add a key and added; the Published words caution that a published key opens
/// is answered with Keep, which the flows' published test secrets need.
pub fn add_key(run: &mut Run, words: &str) {
    open_tool(run, faraday_kernel::Tool::AddKey);
    run.typed(words);
    run.touch_where(|p| p.kind() == "faraday-add-key.Add");
    if run.draws_where(device(faraday_device::Press::Published(PublishedPress::Keep))) {
        run.touch_where(device(faraday_device::Press::Published(PublishedPress::Keep)));
    }
    run.rest();
}

/// The Devices sheet's I understand, which lets the first secret of the session show.
pub fn understood(run: &mut Run) {
    if run.draws_where(device(faraday_device::Press::Devices(
        faraday_devices::Press::Understood,
    ))) {
        run.touch_where(device(faraday_device::Press::Devices(
            faraday_devices::Press::Understood,
        )));
    }
}

/// Lock: the menu's Lock, then the sheet's Lock. The product's process ends with it.
pub fn lock(run: &mut Run) {
    run.touch_where(|p| matches!(p, Press::App(AppPress::More)));
    run.touch_where(|p| matches!(p, Press::App(AppPress::Lock)));
    run.touch_where(device(faraday_device::Press::Power(faraday_power::Press::Lock)));
    assert!(run.ended(), "the Lock did not end the product");
}

/// Names the forms of the secret the flow plants: the scan looks for each.
pub fn watch(forms: &[&[u8]]) {
    for form in forms {
        Leak::watch(form);
    }
}

/// The scan's answer: no live block of the flow's thread holds a watched form. The run is
/// dropped first when the flow ended with a Lock, as the runtime drops the model at a lock.
pub fn nothing_live(what: &str) {
    assert!(!Leak::live(), "{what}: a copy of the secret is live");
}
