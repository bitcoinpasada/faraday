//! The stick adapter: the panel, the input devices, the clock, the entropy and the orders, behind
//! the port's `carry` and `poll` (02 §1, §3, §4), and the root's two seams, `present` and `ended`.

use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use faraday_boot::medium::Record;
use faraday_crypto::Zeroizing;
use faraday_port::bytes::{Entropy, EntropyBytes, EntropySource};
use faraday_port::event::{Abilities, DevicesFact, Event, Input, Start, Time, TouchPhase};
use faraday_port::host::HostAnswer;
use faraday_port::order::{Exit, Order};
use faraday_port::system::{Reason, SystemAnswer, SystemAsk};
use faraday_port::values::{Display, Orientation, Pace, Point};
use faraday_port::{Adapters, Answer, Ask, AskId, Effect, Failure, Frame, Waker};
use faraday_storage::unsupported;

use crate::bootreport;
use crate::camera::Camera;
use crate::cursor::{Cursor, Pointed};
use crate::devices_watch::DevicesWatch;
use crate::devnodes;
use crate::due::Due;
use crate::evdev::{self, Direct};
use crate::fb::Depth;
use crate::files::Files;
use crate::lens::Lens;
use crate::machine;
use crate::orient::{self, Turn};
use crate::panel::{Panel, lock};
use crate::present::{Changed, Known, Moved, Presenter};
use crate::radios;
use crate::refresh;
use crate::start_window;
use crate::sticks_watch::SticksWatch;
use crate::timings::Timings;
use crate::touch;
use crate::usb;
use crate::wakechan::{self, WakeRx, WakeTx};
use crate::{Arrow, StickOptions, Wake};

/// How long after the last frame a dev card reads the framebuffer back: the write is done and the
/// panel holds what was put out.
const READBACK_AFTER: Duration = Duration::from_millis(250);
/// Wakes the ring holds. A pass takes every one of them, so the depth only has to cover the
/// touches a controller can report between two passes.
const WAKES: usize = 64;

/// How often the machine's cameras are looked for again after the Start.
const CAMERA_RELIST: Duration = Duration::from_secs(2);

/// The exit statuses init reads (`faraday/image/common/rootfs-overlay/etc/inittab`): a lock
/// starts a fresh process, a restart restarts the computer, anything else powers off.
pub const RESTART_CODE: u8 = 75;
/// The exit status that restarts the computer.
pub const RESTART_COMPUTER_CODE: u8 = 76;

/// Every device adapter but storage.
pub struct Stick {
    rx: WakeRx,
    /// Kept for the readers of devices plugged in later, and for the tests.
    tx: WakeTx,
    waker: Arc<dyn Waker>,
    geometry: crate::fb::Geometry,
    turn: orient::Shared,
    setup: orient::Setup,
    dpi: u16,
    external: bool,
    panel: Arc<Mutex<Panel>>,
    presenter: Presenter,
    cursor: Option<Arc<Mutex<Cursor>>>,
    pointer_speed: f32,
    touch_panel: evdev::TouchPanel,
    watch: Option<evdev::Watch>,
    window: start_window::Window,
    /// The notice of what was plugged in at start, made when the window closed and told once the
    /// stick Faraday started from is known.
    notice: Option<start_window::Notice>,
    scanned: Instant,
    /// When the cameras were last looked for.
    relisted: Instant,
    trust_told: Option<(bool, bool)>,
    epoch: Instant,
    /// When the next tick is due, and the pacer thread that wakes the loop for it (`due.rs`).
    due: Due,
    /// The last frame said `Pace::Moving`, or a finger is down.
    moving: bool,
    /// The step of the frame grid while something moves, from what a pass costs (`pace.rs`).
    step: Duration,
    grid: crate::pace::Pace,
    /// The CPU clock, raised while something moves (`clock.rs`).
    boost: crate::clock::Boost,
    /// When the tick the next frame answers was sent: a pass is timed from it.
    pass_began: Option<Instant>,
    contact: bool,
    sent_start: bool,
    queue: VecDeque<Event>,
    answers: Receiver<Event>,
    answer_tx: Sender<Event>,
    panic_timer: crate::keyboard::PanicTimer,
    stop: Arc<AtomicBool>,
    ended: Option<u8>,
    off_device: bool,
    verbose: bool,
    timings: Option<Timings>,
    /// On a dev card (`timings`), when the last frame was put out, for the readback a quarter
    /// second later.
    readback_after: Option<Instant>,
    /// The dev image's boot report (`boot_report`).
    boot_report: Option<bootreport::Report>,
    files: Files,
    boot_params: Vec<u8>,
    drm_edid: Vec<u8>,
    /// The device check's watch (`Order::WatchDevices`).
    devices: DevicesWatch,
    /// What `/sys` shows attached and the medium Faraday started from (`SticksFact`).
    sticks: SticksWatch,
    /// Frames drawn, and how many end the run.
    drawn: u64,
    frame_limit: Option<u64>,
    /// `--no-camera`: the camera is not carried, and an ask for it is refused.
    no_camera: bool,
    /// The camera and the scanner that reads its frames.
    lens: Lens,
}

impl Stick {
    /// Opens the panel and the input devices and starts the clock's thread. The first `poll` is
    /// the `Start`.
    pub fn open(o: StickOptions, waker: Arc<dyn Waker>) -> Result<Self, Failure> {
        let fb_path = PathBuf::from(o.fb.as_str());
        let off_device = !fb_path.starts_with("/dev");
        let depth = (o.depth != 0)
            .then(|| Depth::from_bits(u32::from(o.depth)))
            .flatten();
        let probed = machine::probe(&fb_path, off_device)?;
        let screen = machine::geometry(o.size, depth, probed)?;
        let cmdline = std::fs::read_to_string(machine::CMDLINE).unwrap_or_default();
        // Only a framebuffer's own stride can hold a window, so never with a size given.
        let inset = (!off_device && o.size.is_none())
            .then(|| screen.window(machine::window_asked(&cmdline)?))
            .flatten();
        let geometry = inset.map_or(screen, |(inside, _)| inside);
        let boot_params = if off_device {
            Vec::new()
        } else {
            std::fs::read(machine::BOOT_PARAMS).unwrap_or_default()
        };
        let drm_edid = if off_device {
            Vec::new()
        } else {
            orient::drm_edid(Path::new(machine::DRM_CLASS))
        };
        let external = !drm_edid.is_empty();
        let edid_size = faraday_paper::edid::from_boot_params(&boot_params)
            .or_else(|| (!drm_edid.is_empty()).then_some(drm_edid.as_slice()))
            .and_then(faraday_paper::edid::size)
            // The EDID gives the size of the whole screen, never of a window in it.
            .filter(|_| inset.is_none());
        let fb_size = (geometry.width, geometry.height);
        let dpi = machine::dpi((o.dpi != 0).then_some(o.dpi), &cmdline, edid_size, fb_size);
        let mount = match o.mount.as_str() {
            "90" => Some(Turn::R90),
            "270" => Some(Turn::R270),
            _ => None,
        };
        let setup = if let Some(native) = o.native {
            orient::Setup::stated(native == Orientation::Portrait, mount)
        } else if off_device {
            orient::Setup::stated(fb_size.1 > fb_size.0, mount)
        } else {
            let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
            orient::Setup::detected(
                fb_size,
                edid_size,
                &read(machine::SYS_VENDOR),
                &read(machine::PRODUCT_NAME),
            )
        };
        // A dev card (`timings`) also reads the framebuffer back.
        let fb = OpenOptions::new()
            .read(o.timings)
            .write(true)
            .create(off_device)
            .truncate(false)
            .open(&fb_path)
            .map_err(|e| {
                e.raw_os_error().map_or(Failure::Unavailable, |c| {
                    Failure::Os(faraday_port::ask::OsError(c))
                })
            })?;

        let (tx, rx) = wakechan::channel(WAKES, Some(waker.clone()));
        let mut window = start_window::Window::load(Path::new(machine::BOXES));
        window.set_laptop(machine::chassis_laptop(
            &std::fs::read_to_string(machine::CHASSIS_TYPE).unwrap_or_default(),
        ));
        // Files of recorded input are the devices, and nothing is plugged in later.
        let mut watch = (!off_device && o.input.is_empty()).then(|| {
            evdev::Watch::new(
                Path::new("/sys/class/input"),
                Path::new("/dev/input"),
                o.touch_name
                    .as_ref()
                    .map_or(touch::DEFAULT_TOUCH_NAME, faraday_text::Text::as_str),
            )
        });
        let found: Vec<(u32, evdev::Device)> = match watch.as_mut() {
            Some(watch) => watch.rescan(&mut |sys| window.admit(sys)),
            None => o
                .input
                .iter()
                .zip(0..)
                .map(|(v, i)| (i, evdev::Device::from_input_flag(v.as_str())))
                .collect(),
        };
        let pointing = found.iter().any(|(_, d)| d.mouse || d.touchpad);
        // What the shell found, for the boot report: taken before the devices go to their readers.
        let boot_report = o.boot_report.then(|| {
            let devices: Vec<evdev::Device> = found.iter().map(|(_, d)| d.clone()).collect();
            bootreport::Report::new(bootreport::inventory(geometry, dpi, setup, &devices))
        });
        let turn = orient::Shared::new(setup.at_start());
        let frame = turn.get().frame_size(fb_size);
        let vblank = fb
            .try_clone()
            .ok()
            .filter(|_| !off_device)
            .map(|f| Box::new(refresh::FbVblank(f)) as Box<dyn refresh::Vblank>);
        let mut panel = Panel::new(fb, geometry);
        if let Some((_, at)) = inset {
            panel.window_in(screen, at);
        }
        panel.set_turn(turn.get());
        let panel = Arc::new(Mutex::new(panel));
        let mut presenter = Presenter::default();
        presenter.write_on_thread(&panel, vblank);
        let pointer_speed = f32::from(if o.pointer_speed == 0 {
            10
        } else {
            o.pointer_speed
        }) / 10.0;
        let cursor =
            pointing.then(|| Arc::new(Mutex::new(Cursor::new(frame.0, frame.1, pointer_speed))));
        let touch_panel = evdev::TouchPanel {
            width: geometry.width,
            height: geometry.height,
            grid: o.touch_grid.unwrap_or(touch::DEFAULT_TOUCH_GRID),
            calibration: o.calibration,
            turn: turn.clone(),
            window: inset.map(|(_, at)| evdev::Window {
                screen: (screen.width, screen.height),
                at,
            }),
        };
        let arrow = cursor.clone().map(|cursor| Arrow {
            cursor,
            panel: panel.clone(),
        });
        for (id, device) in found {
            // A device that is not part of the machine is never believed: its input is held back
            // and dropped (fails closed).
            let flag = Arc::new(AtomicBool::new(device.trusted));
            evdev::spawn(
                id,
                device,
                &touch_panel,
                tx.clone(),
                Direct {
                    arrow: arrow.clone(),
                    believed: flag,
                },
            );
        }
        let lens = Lens::new(Camera::new(
            o.camera.as_ref().map(|c| PathBuf::from(c.as_str())),
            o.no_camera,
            tx.clone(),
        ));
        let (answer_tx, answers) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let now = Instant::now();
        let due = Due::start(now, waker.clone(), stop.clone());
        Ok(Stick {
            rx,
            tx,
            waker,
            geometry,
            turn,
            setup,
            dpi,
            external,
            panel,
            presenter,
            cursor,
            pointer_speed,
            touch_panel,
            watch,
            window,
            notice: None,
            scanned: now,
            relisted: now,
            trust_told: None,
            epoch: now,
            due,
            moving: false,
            step: crate::pace::FRAME,
            grid: crate::pace::Pace::new(),
            boost: crate::clock::Boost::new(o.timings),
            pass_began: None,
            contact: false,
            sent_start: false,
            queue: VecDeque::new(),
            answers,
            answer_tx,
            panic_timer: crate::keyboard::PanicTimer::default(),
            stop,
            ended: None,
            off_device,
            verbose: o.verbose,
            timings: o
                .timings
                .then(|| Timings::new(env!("CARGO_PKG_VERSION"), frame.0, frame.1)),
            readback_after: None,
            boot_report,
            files: Files::new(PathBuf::from(o.files.as_str()), !off_device),
            boot_params,
            devices: DevicesWatch::new(off_device, &drm_edid),
            sticks: SticksWatch::new(off_device),
            drm_edid,
            drawn: 0,
            frame_limit: o.frames,
            no_camera: o.no_camera,
            lens,
        })
    }

    /// The status the process ends with, once an `Order::Exit` has been carried or the panic chord
    /// has been held: 0 to power off, 75 for a lock, 76 to restart the computer. `None` while the
    /// app runs.
    #[must_use]
    pub fn ended(&self) -> Option<u8> {
        self.ended
    }

    /// Puts a frame on the panel: the rows that changed are converted and written
    /// (`docs/SPEED.md` §11.1). An empty `changed` is unknown, and the frame is compared whole.
    pub fn present(&mut self, frame: &Frame<'_>) {
        if self.ended.is_some() {
            return;
        }
        let g = self.geometry;
        let turn = self.turn.get();
        let (fw, fh) = turn.frame_size((g.width, g.height));
        let pixels = usize::from(fw) * usize::from(fh);
        if (frame.width, frame.height) != (fw, fh) || frame.rgba.len() < pixels * 4 {
            self.presenter.skipped();
            // not shown: the stick shell's console, log and timing report; no screen shows it
            self.say("the frame does not match the panel; not drawing");
            return;
        }
        let changed: Vec<Changed> = frame
            .changed
            .iter()
            .filter_map(|r| Changed::of(*r, (fw, fh)))
            .collect();
        // A rectangle outside the frame says nothing about it: unknown, taken whole.
        let known = (!frame.changed.is_empty() && changed.len() == frame.changed.len())
            .then_some(changed.as_slice());
        let known = Known {
            moved: frame.moved.and_then(|m| Moved::of(m, (fw, fh))),
            changed: known,
        };
        let result = self.presenter.present_parts(
            &frame.rgba[..pixels * 4],
            known,
            g,
            turn,
            &self.panel,
            self.timings.as_mut(),
        );
        match result {
            Ok(()) => {
                // The first frame on the panel, by the kernel's clock, for the boot report.
                if let Some(report) = self.boot_report.as_ref() {
                    report.system.first_frame();
                }
                if self.timings.is_some() {
                    self.readback_after = Some(Instant::now());
                }
            }
            // not shown: the stick shell's console, log and timing report; no screen shows it
            Err(e) => self.say(&format!("framebuffer write failed: {e}")),
        }
        let moving = frame.pace == Pace::Moving || self.contact;
        // A pass that drew while something moves sets the grid's step from what it cost, and the
        // CPU clock is raised for as long as something moves (`docs/MOTION.md` §3.2).
        if let Some(began) = self.pass_began.take()
            && frame.pace == Pace::Moving
        {
            self.grid.drew(began.elapsed());
            self.step = self.grid.step();
        }
        if moving {
            let now = Instant::now();
            self.boost.moving(now);
            // The motion's next tick comes a step on, not at the idle tick.
            self.due.moving(now, self.step);
        }
        self.moving = moving;
        self.drawn += 1;
        if self.frame_limit.is_some_and(|n| self.drawn >= n) {
            self.end(0);
        }
    }

    fn say(&self, message: &str) {
        if self.verbose {
            eprintln!("{message}");
        }
    }

    fn frame_size(&self) -> (u16, u16) {
        self.turn
            .get()
            .frame_size((self.geometry.width, self.geometry.height))
    }

    fn display(&self) -> Display {
        let (width, height) = self.frame_size();
        Display {
            width,
            height,
            dpi: self.dpi,
            orientation: if width >= height {
                Orientation::Landscape
            } else {
                Orientation::Portrait
            },
            rotation_offered: self.setup.offered.then(|| self.setup.native()),
            external: self.external,
            preview: None,
        }
    }

    fn time(&self) -> Time {
        Time {
            now_ms: u64::try_from(self.epoch.elapsed().as_millis()).unwrap_or(u64::MAX),
            unix_secs: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
        }
    }

    fn start(&self) -> Start {
        let medium = machine::medium();
        let cores = std::thread::available_parallelism()
            .ok()
            .and_then(|n| u16::try_from(n.get()).ok())
            .unwrap_or(1);
        Start {
            display: self.display(),
            medium,
            abilities: Abilities {
                clipboard: false,
                print: false,
                host_files: false,
                opens: false,
                camera: !self.no_camera,
                names_sticks: true,
                holds_back_input: true,
                restart_computer: true,
                moves_window: false,
                system: false,
                lock_ends_process: true,
            },
            machine: machine::machine(&self.boot_params, &self.drm_edid, cores),
            time: self.time(),
            carried: None,
            settings: None,
            scheme: None,
            root_read_only: if self.off_device {
                None
            } else {
                machine::root_read_only()
            },
        }
    }

    /// The arrow's thread-side handle, once there is a cursor to move.
    fn arrow(&self) -> Option<Arrow> {
        self.cursor.clone().map(|cursor| Arrow {
            cursor,
            panel: self.panel.clone(),
        })
    }

    /// Puts the arrow on the panel where the cursor is, or takes it away when the cursor is
    /// hidden: its rows only, now.
    fn move_arrow(&self) {
        let at = self.cursor.as_ref().and_then(|c| {
            let c = lock(c);
            c.visible().then(|| c.at())
        });
        if let Err(e) = lock(&self.panel).move_arrow(at) {
            // not shown: the stick shell's console, log and timing report; no screen shows it
            self.say(&format!("framebuffer write failed: {e}"));
        }
    }

    /// What the cursor made of a motion, as the port's input, in order.
    fn deliver(&mut self, pointed: Option<Pointed>) {
        for input in pointed.into_iter().flat_map(Pointed::events) {
            if let Input::Touch { phase, .. } = input {
                self.contact = phase != TouchPhase::Up;
            }
            self.queue.push_back(Event::Input(input));
        }
    }

    /// Takes in what the readers sent since the last look, turned into the port's events.
    fn take_wakes(&mut self) {
        let queued = self.queue.len();
        let mut batch: Vec<Wake> = Vec::new();
        while let Ok(wake) = self.rx.try_recv() {
            match wake {
                Wake::Frame | Wake::Work => {}
                Wake::InputEnded(id) => self.input_ended(id),
                // Held back: a device the person has not let in never presses anything.
                Wake::Held(..) => {}
                other => batch.push(other),
            }
            if batch.len() >= WAKES {
                break;
            }
        }
        collapse_moves(&mut batch);
        for wake in batch {
            match wake {
                Wake::Touch(t) => {
                    // A finger on the screen is where the person is looking: the arrow gets out
                    // of the way, and with it whatever it was over.
                    if let Some(c) = self.cursor.clone() {
                        let mut c = lock(&c);
                        if c.visible() {
                            c.hide();
                            drop(c);
                            self.move_arrow();
                            self.queue.push_back(Event::Input(Input::Hover(None)));
                        }
                    }
                    self.contact = t.phase != TouchPhase::Up;
                    self.queue.push_back(Event::Input(Input::Touch {
                        at: Point {
                            x: i32::from(t.x),
                            y: i32::from(t.y),
                        },
                        phase: t.phase,
                    }));
                }
                Wake::Pointed(pointed) => self.deliver(pointed),
                Wake::Pointer(motion) => {
                    let Some(c) = self.cursor.clone() else {
                        continue;
                    };
                    let pointed = lock(&c).apply(motion);
                    self.move_arrow();
                    self.deliver(pointed);
                }
                Wake::Key(key) => self.queue.push_back(Event::Input(Input::Key(key))),
                Wake::KeyUp(key) => self.queue.push_back(Event::Input(Input::KeyUp(key))),
                Wake::Panic(on) => self.panic_timer.chord(on, Instant::now()),
                Wake::Frame | Wake::Work | Wake::InputEnded(_) | Wake::Held(..) => {}
            }
        }
        // A tap's click whose wait for a drag is over comes up now (`docs/MOTION.md` §3.9).
        if let Some(c) = self.cursor.clone() {
            let released = lock(&c).due(Instant::now());
            self.deliver(released);
        }
        // Input is drawn at the grid's next step, with whatever else comes before it, and the
        // CPU clock is raised before the frame it causes is drawn, not after (`docs/MOTION.md`
        // §3.2).
        if self.queue.len() > queued {
            let now = Instant::now();
            self.boost.moving(now);
            self.due.moving(now, self.step);
        }
    }

    /// Takes in what the camera and its scanner have for the app, as input is: it is drawn at the
    /// grid's next step and the CPU clock is raised before the frame it causes is drawn.
    fn take_camera(&mut self) {
        // A camera found after the Start (the laptop's webcam can finish enumerating later) is
        // told as a changed list; sysfs is read once in `CAMERA_RELIST`.
        if !self.no_camera && self.relisted.elapsed() >= CAMERA_RELIST {
            self.relisted = Instant::now();
            self.lens.relist(&mut self.queue);
        }
        if self.lens.pump(&mut self.queue) {
            let now = Instant::now();
            self.boost.moving(now);
            self.due.moving(now, self.step);
        }
    }

    fn input_ended(&mut self, id: u32) {
        // not shown: the stick shell's console, log and timing report; no screen shows it
        self.say("an input device ended");
        if let Some(watch) = self.watch.as_mut() {
            watch.ended(id);
            if !watch.pointing()
                && let Some(c) = self.cursor.clone()
            {
                let mut c = lock(&c);
                if c.visible() {
                    c.hide();
                    drop(c);
                    self.move_arrow();
                }
            }
        }
    }

    /// What input the machine itself holds that can be trusted: a pointer, a keyboard.
    fn trust(&self) -> (bool, bool) {
        match self.watch.as_ref() {
            Some(w) => (w.trusted_points(), w.trusted_types()),
            None => (true, false),
        }
    }

    /// Looks at what was plugged in, closes the start window, and tells the app what input it can
    /// trust.
    fn watch_devices(&mut self) {
        if let Some(watch) = self.watch.as_mut() {
            let window = &mut self.window;
            let found = watch.take(&mut |sys| window.admit(sys));
            self.start_readers(found);
        }
        let every = if self.window.is_open() {
            evdev::RESCAN_AT_START
        } else {
            evdev::RESCAN
        };
        if self.scanned.elapsed() >= every {
            self.scanned = Instant::now();
            // The look is done on a thread of its own: the loop never waits on the kernel for it.
            if let Some(watch) = self.watch.as_mut() {
                watch.ask();
            }
        }
        self.close_window();
        self.tell_boot_usb();
        self.look_at_devices();
        self.queue
            .extend(self.sticks.due().into_iter().map(Event::Sticks));
        let trust = self.trust();
        if self.trust_told != Some(trust) && self.watch.is_some() {
            self.trust_told = Some(trust);
            self.queue.push_back(Event::Devices(DevicesFact::Trust {
                pointer: trust.0,
                keyboard: trust.1,
            }));
        }
    }

    fn start_readers(&mut self, found: Vec<(u32, evdev::Device)>) {
        for (id, device) in found {
            if (device.mouse || device.touchpad) && self.cursor.is_none() {
                let (w, h) = self.frame_size();
                self.cursor = Some(Arc::new(Mutex::new(Cursor::new(w, h, self.pointer_speed))));
            }
            let believed = Arc::new(AtomicBool::new(device.trusted));
            evdev::spawn(
                id,
                device,
                &self.touch_panel,
                self.tx.clone(),
                Direct {
                    arrow: self.arrow(),
                    believed,
                },
            );
        }
    }

    /// The device check's watch: the facts a look makes while `WatchDevices` is on, and a failed
    /// look said in the dev log (it sends nothing).
    fn look_at_devices(&mut self) {
        let facts = self.devices.due();
        if let Some(why) = self.devices.failed {
            self.say(why);
        }
        self.queue.extend(facts.into_iter().map(Event::Devices));
    }

    /// Closes the start window (F202) once the USB device list has been quiet, or at the cap: the
    /// devices found are trusted, and the notice of the external USB devices plugged in is made,
    /// told by [`Self::tell_boot_usb`].
    fn close_window(&mut self) {
        if !self.window.is_open() {
            return;
        }
        if self.watch.is_none() {
            self.window.close();
            return;
        }
        let up = self.epoch.elapsed();
        self.window
            .observe(up, usb::devices(Path::new(machine::USB_DEVICES)));
        if !self.window.ready(up) {
            return;
        }
        // One more look while the window is still open, so a device whose node came just now is
        // found as it is.
        if let Some(watch) = self.watch.as_mut() {
            let window = &mut self.window;
            let found = watch.rescan(&mut |sys| window.admit(sys));
            self.start_readers(found);
        }
        self.window.close();
        self.window.save(Path::new(machine::BOXES));
        let usb = usb::devices(Path::new(machine::USB_DEVICES));
        self.notice = Some(start_window::Notice::new(usb, up));
    }

    /// Tells the app which external USB devices were plugged in at start, once the record of
    /// the medium Faraday started from says which one to leave out (`start_window::Notice`).
    fn tell_boot_usb(&mut self) {
        let Some(notice) = self.notice.as_ref() else {
            return;
        };
        let record = Record::parse(&std::fs::read_to_string(machine::EXCHANGE).unwrap_or_default());
        let Some(names) = notice.names(
            Path::new(machine::USB_DEVICES),
            Path::new(machine::SYS_BLOCK),
            &record,
            self.epoch.elapsed(),
        ) else {
            return;
        };
        self.notice = None;
        if !names.is_empty() {
            let names = names.iter().map(|n| faraday_text::Text::of(n)).collect();
            self.queue
                .push_back(Event::Devices(DevicesFact::BootUsb(names)));
        }
    }

    fn tick_due(&mut self) {
        let now = Instant::now();
        if !self.moving {
            self.boost.still(now);
        }
        if self.due.tick(now, self.moving.then_some(self.step)) {
            self.pass_began = Some(now);
            self.queue.push_back(Event::Time(self.time()));
            self.read_back();
            self.write_timings(false);
            self.write_boot_report(false);
        }
    }

    /// On a dev card, a quarter second after the last frame was put out: waits for the write,
    /// reads the framebuffer back and notes the rows that differ from the frame in the timings.
    /// The rows the arrow is drawn over are left out (`Panel::readback`), so a mouse that moved
    /// and then rested is not taken for a row the frame left wrong. A row that stays wrong after
    /// a scroll shows here and a panel that only shows it wrongly does not.
    fn read_back(&mut self) {
        let Some(at) = self.readback_after else {
            return;
        };
        if self.timings.is_none() || at.elapsed() < READBACK_AFTER {
            return;
        }
        self.readback_after = None;
        let _ = self.presenter.settle(self.timings.as_mut());
        match lock(&self.panel).readback() {
            Ok(Some(rows)) => {
                if let Some(t) = self.timings.as_mut() {
                    // not shown: the stick shell's console, log and timing report; no screen shows it
                    t.readback("the last frame", &rows);
                }
            }
            Ok(None) => {}
            // not shown: the stick shell's console, log and timing report; no screen shows it
            Err(e) => self.say(&format!("framebuffer readback failed: {e}")),
        }
    }

    /// Writes the boot report whole when it is due (`boot_report`): at the first tick, then every
    /// 30 seconds, and at the end. A failure is said once.
    fn write_boot_report(&mut self, last: bool) {
        let elapsed = self.epoch.elapsed();
        let Some(report) = self.boot_report.as_mut() else {
            return;
        };
        if !report.schedule.due(elapsed, last) {
            return;
        }
        let kernel = bootreport::kernel_log(Path::new(bootreport::DMESG));
        let mut blocks = report.system.snapshot().block(kernel.as_deref().ok());
        blocks.push_str(&radios::block(Path::new("/")));
        blocks.push_str(&devnodes::block(Path::new("/")));
        let text = bootreport::compose(&kernel, &report.inventory, &blocks, elapsed);
        let wrote = self.files.write_named(&report.name, text.as_bytes());
        // Tried, whatever came of it: a refused write is tried again with the next one, not every
        // second, since each costs a run of `dmesg` on the loop.
        report.schedule.tried(elapsed, true);
        if let Err(reason) = wrote
            && !std::mem::replace(&mut report.said, true)
        {
            // not shown: the stick shell's console, log and timing report; no screen shows it
            self.say(&format!("no boot report: {reason}"));
        }
    }

    /// Appends a block to the dev card when one is due (`timings`).
    fn write_timings(&mut self, last: bool) {
        let elapsed = self.epoch.elapsed();
        let Some(t) = self.timings.as_mut() else {
            return;
        };
        let block = if last {
            Some(t.last(elapsed, None))
        } else {
            t.due(elapsed, || None)
        };
        if let Some(block) = block
            && let Err(e) = self.files.append_timings(&block)
        {
            self.say(&e);
        }
    }

    /// The process ends: what the panel shows is gone before the power is, and every copy of the
    /// picture is wiped (02 P13).
    fn end(&mut self, status: u8) {
        self.write_timings(true);
        self.write_boot_report(true);
        self.lens.off();
        let _ = self.presenter.settle(None);
        lock(&self.panel).blank();
        self.wipe_copies();
        self.stop.store(true, Ordering::Relaxed);
        self.ended = Some(status);
    }

    /// Wipes the kept frame, its converted copy and the panel's kept copy.
    fn wipe_copies(&mut self) {
        let _ = self.presenter.settle(None);
        self.presenter.wipe();
        lock(&self.panel).wipe();
    }

    fn order(&mut self, order: Order) {
        match order {
            Order::CameraOff => self.lens.off(),
            Order::AimInput(_)
            | Order::DecideInput { .. }
            | Order::ToggleStick(_)
            | Order::Vibrate { .. } => {}
            Order::WatchDevices(on) => self.devices.set(on),
            Order::Clean(on) => {
                if !self.off_device {
                    let put = machine::put_marker(Path::new(machine::CLEAN_MARKER), on, b"clean\n");
                    if let Err(e) = put {
                        // not shown: the stick shell's console, log and timing report; no screen shows it
                        self.say(&format!("the clean marker: {e}"));
                    }
                }
            }
            Order::Turn(chosen) => {
                let turn = self.setup.turn_for(chosen);
                self.turn.set(turn);
                lock(&self.panel).set_turn(turn);
                let (w, h) = self.frame_size();
                if let Some(c) = self.cursor.as_ref() {
                    lock(c).resize(w, h);
                }
                self.presenter.skipped();
                self.queue.push_back(Event::Display(self.display()));
            }
            Order::PreviewSize(_) => self.queue.push_back(Event::Display(self.display())),
            Order::Exit(Exit::End) => self.end(0),
            Order::Exit(Exit::Lock) => self.end(RESTART_CODE),
            Order::Exit(Exit::RestartComputer) => self.end(RESTART_COMPUTER_CODE),
            Order::Exit(Exit::Reset(_)) => {
                // The scope dropped: no copy of the picture outlives it, and the display is sent
                // again (§7.6). The camera is off with it.
                self.lens.off();
                self.wipe_copies();
                self.queue.push_back(Event::Display(self.display()));
                self.sticks.again();
            }
        }
    }

    fn answer(&self, id: AskId, answer: Answer) {
        self.queue_answer(Event::Answer(id, answer));
    }

    fn queue_answer(&self, event: Event) {
        let _ = self.answer_tx.send(event);
        self.waker.wake();
    }

    /// Randomness from `/dev/random`, read on a thread of its own: at an early boot the read may
    /// wait.
    fn entropy(&self, id: AskId) {
        let tx = self.answer_tx.clone();
        let waker = self.waker.clone();
        let verbose = self.verbose;
        let spawned = std::thread::Builder::new()
            .name(String::from("entropy"))
            .spawn(move || {
                let opened = boottime_ms();
                let answer = read_entropy(machine::ENTROPY_SOURCE);
                // The dev image's log (OWN-RANDOMNESS §3.4): when the read was asked and when it
                // returned, by the kernel's boot clock.
                if verbose {
                    eprintln!(
                        "entropy: opened {} at boottime {} ms, read returned at boottime {} ms{}",
                        machine::ENTROPY_SOURCE,
                        ms_text(opened),
                        ms_text(boottime_ms()),
                        if answer.is_ok() { "" } else { " (failed)" },
                    );
                }
                let _ = tx.send(Event::Answer(id, Answer::Entropy(answer)));
                waker.wake();
            });
        if spawned.is_err() {
            self.answer(id, Answer::Entropy(Err(Failure::Unavailable)));
        }
    }
}

/// CLOCK_BOOTTIME in milliseconds, from `/proc/uptime`, which the kernel reads from that clock;
/// centisecond resolution. `None` if unreadable.
fn boottime_ms() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/uptime").ok()?;
    let seconds = text.split_whitespace().next()?;
    let (whole, frac) = seconds.split_once('.')?;
    let frac: String = frac.chars().chain("000".chars()).take(3).collect();
    Some(whole.parse::<u64>().ok()? * 1000 + frac.parse::<u64>().ok()?)
}

fn ms_text(ms: Option<u64>) -> String {
    ms.map_or_else(|| String::from("?"), |ms| ms.to_string())
}

/// 32 bytes from `path`, wiped when it is dropped.
fn read_entropy(path: &str) -> Result<Entropy, Failure> {
    use std::io::Read;
    let mut bytes = Zeroizing::new([0u8; 32]);
    let mut file = std::fs::File::open(path).map_err(|_| Failure::Unavailable)?;
    file.read_exact(&mut bytes[..])
        .map_err(|_| Failure::Unavailable)?;
    Ok(Entropy {
        bytes: EntropyBytes::new(*bytes),
        source: EntropySource::DevRandom,
    })
}

/// Drops every move but the last of a run of them.
///
/// A controller reports a moving finger a hundred times a second and a mouse reports motion as
/// fast as it is polled; only the newest position of a run matters. A pointer's moves are deltas,
/// so the dropped ones are added into the one that is kept.
fn collapse_moves(batch: &mut Vec<Wake>) {
    use crate::pointer::Motion;
    let mut i = 0;
    while i + 1 < batch.len() {
        match (batch[i], batch[i + 1]) {
            (Wake::Touch(a), Wake::Touch(b))
                if a.phase == TouchPhase::Move && b.phase == TouchPhase::Move =>
            {
                batch.remove(i);
            }
            (
                Wake::Pointer(Motion::Move { dx, dy }),
                Wake::Pointer(Motion::Move { dx: bx, dy: by }),
            ) => {
                batch[i + 1] = Wake::Pointer(Motion::Move {
                    dx: dx + bx,
                    dy: dy + by,
                });
                batch.remove(i);
            }
            (
                Wake::Pointer(Motion::Pan { dx, dy }),
                Wake::Pointer(Motion::Pan { dx: bx, dy: by }),
            ) => {
                batch[i + 1] = Wake::Pointer(Motion::Pan {
                    dx: dx + bx,
                    dy: dy + by,
                });
                batch.remove(i);
            }
            // Moves already applied to the arrow: the app wants where it is now.
            (
                Wake::Pointed(Some(Pointed::Hover { .. })),
                Wake::Pointed(Some(Pointed::Hover { .. })),
            ) => {
                batch.remove(i);
            }
            (Wake::Pointed(Some(Pointed::Touch(a))), Wake::Pointed(Some(Pointed::Touch(b))))
                if a.phase == TouchPhase::Move && b.phase == TouchPhase::Move =>
            {
                batch.remove(i);
            }
            _ => i += 1,
        }
    }
}

impl Adapters for Stick {
    fn carry(&mut self, effect: Effect) {
        match effect {
            Effect::Order(order) => self.order(order),
            Effect::Ask(id, ask) => match ask {
                Ask::Entropy => self.entropy(id),
                Ask::Clipboard => self.answer(id, Answer::Clipboard(Err(Failure::Unsupported))),
                Ask::Print(_) => self.answer(id, Answer::Printed(Err(Failure::Unsupported))),
                Ask::Host(ask) => {
                    let no = Failure::Unsupported;
                    let answer = match ask {
                        faraday_port::host::HostAsk::Read { .. } => HostAnswer::Read(Err(no)),
                        faraday_port::host::HostAsk::Save { .. } => HostAnswer::Saved(Err(no)),
                        faraday_port::host::HostAsk::Open(_) => HostAnswer::Opened(Err(no)),
                    };
                    self.answer(id, Answer::Host(answer));
                }
                Ask::Settings(_) => self.answer(id, Answer::Settings(Err(Failure::Unsupported))),
                Ask::Camera(on) => self.lens.on(id, on.camera, &mut self.queue),
                Ask::System(ask) => {
                    if let Some(answer) = system_unsupported(&ask) {
                        self.answer(id, Answer::System(answer));
                    }
                }
                // The storage adapter's: the root routes these there. An ask that reaches here is
                // answered as it would be by a product with no sticks (P9).
                Ask::Storage(ask) => self.answer(id, Answer::Storage(unsupported(&ask))),
                Ask::Keep(carry) => {
                    self.answer(id, Answer::Kept(Err((Failure::Unsupported, carry))));
                }
                Ask::Forget => self.answer(id, Answer::Forgotten(Err(Failure::Unsupported))),
                Ask::Memory => self.answer(id, Answer::Memory(None)),
            },
        }
    }

    fn poll(&mut self) -> Option<Event> {
        if self.ended.is_none() && self.panic_timer.due(Instant::now()) {
            // The panic chord held long enough acts before anything queued is handed on:
            // nothing more is drawn, asked or saved, whatever the app still has waiting.
            self.end(0);
            return None;
        }
        if let Some(event) = self.queue.pop_front() {
            return Some(event);
        }
        if !self.sent_start {
            self.sent_start = true;
            // The cameras there are, right after the Start, so that a screen can offer the camera
            // as a source before any scan opened it.
            if !self.no_camera {
                self.lens.relist(&mut self.queue);
            }
            return Some(Event::Start(self.start()));
        }
        if self.ended.is_some() {
            return None;
        }
        if let Ok(event) = self.answers.try_recv() {
            return Some(event);
        }
        self.take_wakes();
        self.take_camera();
        self.watch_devices();
        self.tick_due();
        self.queue.pop_front()
    }
}

impl Drop for Stick {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.lens.off();
        self.wipe_copies();
    }
}

/// What a system ask is answered on a product that does not carry the system (the stick's
/// `Abilities::system` is false, so the app never asks): the ask's own refusal where it has one.
fn system_unsupported(ask: &SystemAsk) -> Option<SystemAnswer> {
    let no = Reason::NotCarried;
    Some(match ask {
        SystemAsk::WriteStick(_) => SystemAnswer::WriteStick(Err(no)),
        SystemAsk::Install => SystemAnswer::Install(Err(no)),
        SystemAsk::Uninstall => SystemAnswer::Uninstall(Err(no)),
        SystemAsk::RemoveBootEntry => SystemAnswer::RemoveBootEntry(Err(no)),
        SystemAsk::RestartIntoFirmware => SystemAnswer::RestartIntoFirmware(Err(no)),
        SystemAsk::RestartFromStick { .. } => SystemAnswer::RestartFromStick(Err(no)),
        SystemAsk::ReadBitLocker => SystemAnswer::ReadBitLocker(None),
        SystemAsk::ReadRecoveryKey => SystemAnswer::RecoveryKey(Err(no)),
        SystemAsk::PrepareDemoSticks => SystemAnswer::PrepareDemoSticks(Err(no)),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use faraday_port::ask::Request;
    use faraday_port::camera;
    use faraday_port::event::{CameraFact, Key};
    use faraday_text::Text;

    use super::*;
    use crate::touch::Touch;

    struct Woken(AtomicUsize);

    impl Waker for Woken {
        fn wake(&self) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// A stick adapter drawing into a file of the test's own, off the device: 480 by 640, 16 bits.
    fn open(name: &str) -> (Stick, PathBuf) {
        open_with(name, |_| {})
    }

    /// The same, with the options changed by `set` first.
    fn open_with(name: &str, set: impl FnOnce(&mut StickOptions)) -> (Stick, PathBuf) {
        let path =
            std::env::temp_dir().join(format!("faraday-stick-{}-{name}", std::process::id()));
        let dir = std::env::temp_dir();
        let mut options = StickOptions {
            fb: Text::of(path.to_str().unwrap_or_default()),
            size: Some((480, 640)),
            depth: 16,
            dpi: 160,
            native: None,
            mount: Text::of(""),
            pointer_speed: 0,
            touch_grid: None,
            touch_name: None,
            calibration: crate::Calibration::default(),
            files: Text::of(dir.to_str().unwrap_or_default()),
            verbose: false,
            timings: false,
            boot_report: false,
            input: Vec::new(),
            frames: None,
            camera: None,
            no_camera: false,
        };
        set(&mut options);
        let stick = Stick::open(options, Arc::new(Woken(AtomicUsize::new(0)))).expect("opens");
        (stick, path)
    }

    /// Polls until `found` takes an event, and returns it; the events before it are dropped.
    fn until<T>(stick: &mut Stick, mut found: impl FnMut(&Event) -> Option<T>) -> T {
        for _ in 0..400 {
            while let Some(event) = stick.poll() {
                if let Some(t) = found(&event) {
                    return t;
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("the event did not come");
    }

    fn frame(pixel: u8, pace: Pace) -> Vec<u8> {
        let _ = pace;
        vec![pixel; 480 * 640 * 4]
    }

    /// Invariant: a touch and a key from a reader reach the app as the port's `Touch` and `Key`.
    /// Regression: input read but never turned into an event, or a touch delivered at the wrong place.
    /// Owner: adapter
    #[test]
    fn a_touch_and_a_key_become_the_events_the_port_names() {
        let (mut stick, path) = open("input");
        let first = stick.poll().expect("the start");
        let Event::Start(s) = first else {
            panic!("the first event is the start");
        };
        assert_eq!((s.display.width, s.display.height), (480, 640));
        assert!(s.abilities.lock_ends_process && s.abilities.holds_back_input);
        stick
            .tx
            .send(Wake::Touch(Touch {
                x: 10,
                y: 20,
                phase: TouchPhase::Down,
            }))
            .expect("sent");
        stick.tx.send(Wake::Key(Key::Char('a'))).expect("sent");
        let mut seen = Vec::new();
        until(&mut stick, |e| {
            if let Event::Input(i) = e {
                seen.push(*i);
            }
            (seen.len() >= 2).then_some(())
        });
        assert_eq!(
            seen,
            vec![
                Input::Touch {
                    at: Point { x: 10, y: 20 },
                    phase: TouchPhase::Down
                },
                Input::Key(Key::Char('a'))
            ]
        );
        let _ = std::fs::remove_file(path);
    }

    /// Invariant: A touch raises the CPU's lowest clock as it is taken in, before the frame it causes is drawn, and the motion's tick comes a grid step on rather than at the idle tick.
    /// Regression: The clock was raised only after a frame that moved was drawn, so the first frame after a touch was drawn at the idle clock, slowly.
    /// Owner: adapter
    #[test]
    fn a_touch_raises_the_clock_before_its_frame() {
        let (mut stick, path) = open("boost");
        let cpufreq = std::env::temp_dir().join(format!("faraday-cpufreq-{}", std::process::id()));
        let policy = cpufreq.join("policy0");
        std::fs::create_dir_all(&policy).expect("a policy");
        for (name, value) in [
            ("scaling_governor", "schedutil"),
            ("cpuinfo_min_freq", "600000"),
            ("cpuinfo_max_freq", "1800000"),
            ("scaling_min_freq", "600000"),
        ] {
            std::fs::write(policy.join(name), value).expect("written");
        }
        stick.boost = crate::clock::Boost::at(&cpufreq, false);
        let _ = stick.poll();
        stick
            .tx
            .send(Wake::Touch(Touch {
                x: 10,
                y: 20,
                phase: TouchPhase::Down,
            }))
            .expect("sent");
        until(&mut stick, |e| matches!(e, Event::Input(_)).then_some(()));
        let min = std::fs::read_to_string(policy.join("scaling_min_freq")).unwrap_or_default();
        assert_eq!(min.trim(), "1800000", "raised before any frame");
        let _ = std::fs::remove_dir_all(&cpufreq);
        let _ = std::fs::remove_file(path);
    }

    /// Invariant: a frame out is put on the panel, and a frame of another size is not.
    /// Regression: `present` taking a frame and writing nothing, or writing a frame of the wrong size.
    /// Owner: adapter
    #[test]
    fn a_frame_out_is_put_on_the_panel() {
        let (mut stick, path) = open("frame");
        let rgba = frame(0x80, Pace::Rest);
        stick.present(&Frame {
            width: 480,
            height: 640,
            rgba: &rgba,
            changed: &[],
            moved: None,
            regions: &[],
            pace: Pace::Rest,
        });
        let shown = std::fs::read(&path).expect("the panel file");
        assert_eq!(shown.len(), 480 * 640 * 2, "every row written");
        assert!(shown.iter().any(|b| *b != 0));
        let small = vec![0xFFu8; 4 * 4 * 4];
        stick.present(&Frame {
            width: 4,
            height: 4,
            rgba: &small,
            changed: &[],
            moved: None,
            regions: &[],
            pace: Pace::Rest,
        });
        assert_eq!(std::fs::read(&path).expect("the panel file"), shown);
        let _ = std::fs::remove_file(path);
    }

    /// Invariant: the exit orders end the process with the status the root reads: 0 to power off, 75 for a lock, 76 to restart.
    /// Regression: a lock that ends the process with the power-off status, which powers the device off.
    /// Owner: adapter
    #[test]
    fn the_exit_orders_give_the_status_the_root_reads() {
        for (exit, status) in [
            (Exit::End, 0),
            (Exit::Lock, RESTART_CODE),
            (Exit::RestartComputer, RESTART_COMPUTER_CODE),
        ] {
            let (mut stick, path) = open("exit");
            assert_eq!(stick.ended(), None);
            stick.carry(Effect::Order(Order::Exit(exit)));
            assert_eq!(stick.ended(), Some(status));
            let _ = std::fs::remove_file(path);
        }
        let (mut stick, path) = open("reset");
        stick.carry(Effect::Order(Order::Exit(Exit::Reset(1))));
        assert_eq!(stick.ended(), None, "a reset does not end the process");
        let _ = std::fs::remove_file(path);
    }

    /// Invariant: The adapter tells the app, after the Start, that a stick is attached and which medium Faraday started from, a stick put in and pulled later, and both again after a reset of the scope.
    /// Regression: The device's adapters never sent `Attached` or `BootMedium`, so typing beside a stick was not blocked and Files never said the stick Faraday started from was not known.
    /// Owner: adapter
    #[test]
    fn the_sticks_attached_and_the_boot_medium_reach_the_app() {
        use crate::sticks_watch::tests::{Said, Sys, said};
        use faraday_port::storage::BootMedium;

        let sys = Sys::new("stick");
        sys.stick("1-1", "sda", "4");
        sys.record("/dev/sda2 4\n");
        let (mut stick, path) = open("sticks");
        stick.sticks = sys.watch();
        assert!(matches!(stick.poll(), Some(Event::Start(_))));
        let told = |stick: &mut Stick, n: usize| {
            let mut seen = Vec::new();
            until(stick, |e| {
                if let Event::Sticks(f) = e {
                    seen.extend(said([f]));
                }
                (seen.len() >= n).then_some(())
            });
            seen
        };
        assert_eq!(
            told(&mut stick, 2),
            [Said::Attached(false), Said::Medium(BootMedium::Known)]
        );
        sys.stick("1-2", "sdb", "5");
        assert_eq!(told(&mut stick, 1), [Said::Attached(true)]);
        sys.pull("sdb");
        assert_eq!(told(&mut stick, 1), [Said::Attached(false)]);
        stick.carry(Effect::Order(Order::Exit(Exit::Reset(1))));
        assert_eq!(
            told(&mut stick, 2),
            [Said::Attached(false), Said::Medium(BootMedium::Known)]
        );
        let _ = std::fs::remove_file(path);
    }

    /// Invariant: the panic chord held for its time powers the machine off at once, with events still queued for the app.
    /// Regression: a chord that waits behind the app's queued events, so a busy app cannot be powered off.
    /// Owner: adapter
    #[test]
    fn the_panic_chord_ends_the_process_with_events_still_queued() {
        let (mut stick, path) = open("panic");
        assert!(matches!(stick.poll(), Some(Event::Start(_))));
        stick.tx.send(Wake::Key(Key::Char('a'))).expect("sent");
        stick.tx.send(Wake::Key(Key::Char('b'))).expect("sent");
        let _ = stick.poll();
        stick.queue.push_back(Event::Time(stick.time()));
        stick.queue.push_back(Event::Time(stick.time()));
        let held = Instant::now()
            .checked_sub(crate::keyboard::PANIC_HOLD * 2)
            .expect("an earlier time");
        stick.panic_timer.chord(true, held);
        assert!(stick.poll().is_none());
        assert_eq!(stick.ended(), Some(0));
        let _ = std::fs::remove_file(path);
    }

    /// Invariant: at an exit the panel is blank and the copies of the picture the adapter kept are wiped.
    /// Regression: the last screen, a seed's words among it, left in the adapter's buffers and on the panel (main e7410f184)
    /// Owner: adapter
    #[test]
    fn an_exit_blanks_the_panel_and_wipes_every_copy_of_the_picture() {
        let (mut stick, path) = open("wipe");
        let rgba = frame(0xA5, Pace::Rest);
        stick.present(&Frame {
            width: 480,
            height: 640,
            rgba: &rgba,
            changed: &[],
            moved: None,
            regions: &[],
            pace: Pace::Rest,
        });
        assert!(stick.presenter.holds_a_picture());
        assert!(lock(&stick.panel).holds_a_picture());
        stick.carry(Effect::Order(Order::Exit(Exit::Lock)));
        assert!(!stick.presenter.holds_a_picture());
        assert!(!lock(&stick.panel).holds_a_picture());
        let shown = std::fs::read(&path).expect("the panel file");
        assert!(shown.iter().all(|b| *b == 0), "the panel is black");
        let _ = std::fs::remove_file(path);
    }

    /// Invariant: every ask this adapter answers is answered in the variant its own request takes.
    /// Regression: a wrong answer variant, which the runtime reads as the adapter's fault and fails the ask.
    /// Owner: adapter
    #[test]
    fn an_answer_reaches_the_request_that_asked() {
        let (mut stick, path) = open("answers");
        let id = AskId {
            generation: 0,
            n: 7,
        };
        stick.carry(Effect::Ask(id, Ask::Clipboard));
        stick.carry(Effect::Ask(
            AskId {
                generation: 0,
                n: 8,
            },
            Ask::Entropy,
        ));
        let mut clipboard = false;
        let mut entropy = false;
        until(&mut stick, |e| {
            if let Event::Answer(got, answer) = e {
                match got.n {
                    7 => clipboard = true,
                    8 => entropy = true,
                    _ => {}
                }
                let _ = answer;
            }
            (clipboard && entropy).then_some(())
        });
        let answer = Answer::Clipboard(Err(Failure::Unsupported));
        assert!(matches!(
            <faraday_port::ask::Clipboard as Request>::take(answer),
            Ok(Err(Failure::Unsupported))
        ));
        let _ = std::fs::remove_file(path);
    }

    /// A token for the work the stand-in camera's QR code asks, counting nothing.
    #[expect(
        clippy::disallowed_methods,
        reason = "a mint: the stick adapter's tests, which cannot reach faraday-core's testkit"
    )]
    fn compute() -> faraday_crypto::work::Compute {
        faraday_crypto::work::Compute::new(faraday_crypto::work::Hooks {
            count: |_| {},
            stop: || false,
            progress: |_, _| {},
        })
    }

    /// The luma of a camera frame that shows a QR code of `payload`, 1920 by 1080 as the stick asks
    /// for, with the code in the middle on a grey wall.
    fn wall_with_code(payload: &'static [u8]) -> (u16, u16, Vec<u8>) {
        use faraday_codec::qr::{self, Ecc, Payload, QUIET_ZONE};
        let code = qr::encode(&compute(), Payload::Bytes(payload), Ecc::Low).expect("encodes");
        let (cw, ch, code) = code.to_luma(8, QUIET_ZONE);
        let (w, h) = (1920usize, 1080usize);
        let mut wall = vec![128u8; w * h];
        let (x0, y0) = ((w - cw) / 2, (h - ch) / 2);
        for y in 0..ch {
            wall[(y0 + y) * w + x0..(y0 + y) * w + x0 + cw]
                .copy_from_slice(&code[y * cw..(y + 1) * cw]);
        }
        (1920, 1080, wall)
    }

    /// Invariant: with a camera that streams, a press of Scan's `camera::On` is answered Started after the list of cameras, the frames come as the stream's, a code on the wall is read and told, and `CameraOff` ends the facts.
    /// Regression: the stick answered every `camera::On` Unsupported and sent no list, no frame and no code, so Scan was greyed out on the stick.
    /// Owner: adapter
    #[test]
    fn a_streaming_camera_reaches_the_app_as_a_list_a_stream_a_frame_and_a_code() {
        let (mut stick, path) = open("camera-streams");
        let (w, h, luma) = wall_with_code(b"faraday scanner");
        stick.lens = Lens::new(crate::camera::standin::streaming(
            stick.tx.clone(),
            move || faraday_camera::Frame::new(w, h, luma.clone(), None),
        ));
        // The start comes first, and the cameras there are straight after it.
        assert!(matches!(stick.poll(), Some(Event::Start(_))));
        assert!(matches!(
            stick.poll(),
            Some(Event::Camera(CameraFact::Listed(_)))
        ));
        let id = AskId {
            generation: 0,
            n: 11,
        };
        stick.carry(Effect::Ask(id, Ask::Camera(camera::On { camera: None })));
        let (mut listed, mut started, mut frame, mut code) = (false, false, false, None);
        until(&mut stick, |e| {
            match e {
                Event::Camera(CameraFact::Listed(_)) => {
                    assert!(!started, "the list comes before the answer");
                    listed = true;
                }
                Event::Answer(got, answer) if *got == id => {
                    started = matches!(answer, Answer::Camera(Ok(s)) if s.stream == id);
                    assert!(started, "the stream starts");
                }
                Event::Camera(CameraFact::Frame { stream, frame: f }) => {
                    assert_eq!(*stream, id);
                    // The preview is the reduced frame, not the captured one.
                    assert!(
                        f.width > 0
                            && f.width < 1920
                            && usize::from(f.width) * usize::from(f.height)
                                == f.luma.expose().len()
                    );
                    frame = true;
                }
                Event::Camera(CameraFact::Code { stream, bytes }) => {
                    assert_eq!(*stream, id);
                    code = Some(bytes.expose().to_vec());
                }
                _ => {}
            }
            code.as_ref().map(|_| ())
        });
        assert!(listed && started && frame, "{listed} {started} {frame}");
        assert_eq!(code.as_deref(), Some(b"faraday scanner".as_slice()));
        stick.carry(Effect::Order(Order::CameraOff));
        // What was on its way is dropped with the stream: nothing of the camera follows.
        std::thread::sleep(Duration::from_millis(100));
        while let Some(event) = stick.poll() {
            assert!(
                !matches!(
                    event,
                    Event::Camera(CameraFact::Frame { .. } | CameraFact::Code { .. })
                ),
                "a fact after the camera went off"
            );
        }
        let _ = std::fs::remove_file(path);
    }

    /// Invariant: a stick whose camera will not open answers the start and then ends the stream with the reason, which the scan sheet shows as no camera.
    /// Regression: a device that would not open was never reported, so the scan sheet waited for a picture that could not come.
    /// Owner: adapter
    #[test]
    fn a_camera_that_will_not_open_ends_the_stream_with_its_reason() {
        let (mut stick, path) = open("camera-absent");
        stick.lens = Lens::new(crate::camera::standin::absent(
            stick.tx.clone(),
            Some(camera::Failure::NotFound),
        ));
        let id = AskId {
            generation: 0,
            n: 12,
        };
        stick.carry(Effect::Ask(id, Ask::Camera(camera::On { camera: None })));
        let mut started = false;
        let ended = until(&mut stick, |e| match e {
            Event::Answer(got, Answer::Camera(Ok(_))) if *got == id => {
                started = true;
                None
            }
            Event::Camera(CameraFact::Ended { stream, why }) => Some((*stream, *why)),
            _ => None,
        });
        assert!(started);
        assert_eq!(ended, (id, camera::Failure::NotFound));
        let _ = std::fs::remove_file(path);
    }

    /// Invariant: `--no-camera` says the Start carries no camera and sends no list, and an ask for the camera is refused as unavailable; without it the Start carries one.
    /// Regression: the Start said no camera whatever the machine had, and the ask was answered Unsupported with every flag.
    /// Owner: adapter
    #[test]
    fn no_camera_says_so_at_the_start_and_refuses_the_ask() {
        let (mut stick, path) = open_with("camera-off", |o| o.no_camera = true);
        let Some(Event::Start(start)) = stick.poll() else {
            panic!("the first event is the Start");
        };
        assert!(!start.abilities.camera);
        let id = AskId {
            generation: 0,
            n: 13,
        };
        stick.carry(Effect::Ask(id, Ask::Camera(camera::On { camera: None })));
        let mut events = Vec::new();
        until(&mut stick, |e| {
            events.push(matches!(e, Event::Camera(CameraFact::Listed(_))));
            matches!(
                e,
                Event::Answer(got, Answer::Camera(Err(camera::Failure::Unavailable))) if *got == id
            )
            .then_some(())
        });
        assert!(events.iter().all(|listed| !listed), "no list of cameras");
        let _ = std::fs::remove_file(path);
        let (mut stick, path) = open("camera-on");
        let Some(Event::Start(start)) = stick.poll() else {
            panic!("the first event is the Start");
        };
        assert!(start.abilities.camera);
        let _ = std::fs::remove_file(path);
    }

    /// Invariant: a camera the machine finds after the Start is told to the app as a changed list, and an unchanged list is not told again.
    /// Regression: the list was sent once after the Start, so a webcam that finished enumerating later left Scan greyed out for the whole run.
    /// Owner: adapter
    #[test]
    fn a_camera_found_after_the_start_is_listed_when_the_list_changes() {
        let (mut stick, path) = open("camera-late");
        let listed = |stick: &mut Stick| {
            let mut told = 0;
            while let Some(e) = stick.poll() {
                if matches!(e, Event::Camera(CameraFact::Listed(_))) {
                    told += 1;
                }
            }
            told
        };
        assert!(matches!(stick.poll(), Some(Event::Start(_))));
        assert_eq!(listed(&mut stick), 1, "the list comes once after the Start");
        stick.relisted = Instant::now() - CAMERA_RELIST;
        assert_eq!(listed(&mut stick), 0, "an unchanged list is not told again");
        // The app was last told of a camera the machine no longer has: the list changed.
        stick.lens.known = Some(vec![("/dev/video9".to_owned(), "Late camera".to_owned())]);
        stick.relisted = Instant::now() - CAMERA_RELIST;
        assert_eq!(listed(&mut stick), 1, "a changed list is told");
        let _ = std::fs::remove_file(path);
    }

    /// One touch packet as a file of `struct input_event`s, the way `--input` is fed.
    fn touch_file(name: &str, x: i32, y: i32) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("faraday-touch-{}-{name}", std::process::id()));
        let mut bytes = Vec::new();
        for (kind, code, value) in [
            (evdev::EV_ABS, evdev::ABS_MT_POSITION_X, x),
            (evdev::EV_ABS, evdev::ABS_MT_POSITION_Y, y),
            (evdev::EV_ABS, evdev::ABS_MT_TRACKING_ID, 1),
            (evdev::EV_SYN, evdev::SYN_REPORT, 0),
        ] {
            bytes.extend_from_slice(&[0u8; evdev::EVENT_SIZE - 8]);
            bytes.extend_from_slice(&kind.to_le_bytes());
            bytes.extend_from_slice(&code.to_le_bytes());
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        std::fs::write(&path, bytes).expect("written");
        path
    }

    /// The first touch a stick opened with `set` reads from a recorded touch at `(x, y)`.
    fn first_touch(name: &str, x: i32, y: i32, set: impl FnOnce(&mut StickOptions)) -> Point {
        let input = touch_file(name, x, y);
        let flag = Text::of(input.to_str().unwrap_or_default());
        let (mut stick, path) = open_with(name, |o| {
            o.input = vec![flag];
            set(o);
        });
        let at = until(&mut stick, |e| match e {
            Event::Input(Input::Touch {
                at,
                phase: TouchPhase::Down,
            }) => Some(*at),
            _ => None,
        });
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(input);
        at
    }

    /// Invariant: the touch grid and calibration given place a recorded touch on the panel.
    /// Regression: `--touch-grid`, `--touch-swap` or `--touch-invert-x` parsed and then not applied.
    /// Owner: adapter
    #[test]
    fn the_touch_grid_and_calibration_place_a_scripted_touch() {
        // The grid is 960 by 1280: half of it is the panel's middle.
        let grid = |o: &mut StickOptions| o.touch_grid = Some((960, 1280));
        assert_eq!(
            first_touch("grid", 240, 320, grid),
            Point { x: 120, y: 160 }
        );
        assert_eq!(
            first_touch("inv", 239, 320, |o| {
                grid(o);
                o.calibration.invert_x = true;
            }),
            Point { x: 360, y: 160 }
        );
        // Swapped, the controller's x runs along the panel's height.
        assert_eq!(
            first_touch("swap", 240, 640, |o| {
                o.touch_grid = Some((960, 1280));
                o.calibration.swap = true;
            }),
            Point { x: 240, y: 160 }
        );
    }

    /// Invariant: a stick given a frame limit ends once that many frames are drawn, and not before.
    /// Regression: `--frames` parsed and not honoured, so a scripted run never ends.
    /// Owner: adapter
    #[test]
    fn the_frame_limit_ends_the_run() {
        let (mut stick, path) = open_with("limit", |o| o.frames = Some(2));
        let rgba = frame(0x40, Pace::Rest);
        let draw = |stick: &mut Stick| {
            stick.present(&Frame {
                width: 480,
                height: 640,
                rgba: &rgba,
                changed: &[],
                moved: None,
                regions: &[],
                pace: Pace::Rest,
            });
        };
        draw(&mut stick);
        assert_eq!(stick.ended(), None);
        draw(&mut stick);
        assert_eq!(stick.ended(), Some(0));
        let _ = std::fs::remove_file(path);
    }

    /// Invariant: `Order::WatchDevices(true)` makes the stick tell the USB list to the device check, and `false` stops it.
    /// Regression: the order dropped in `Stick::order`, so the device check never sees a device.
    /// Owner: adapter
    #[test]
    fn the_watch_order_reaches_the_device_check() {
        let (mut stick, path) = open("watch");
        let usb = std::env::temp_dir().join(format!("faraday-stick-usb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&usb);
        let put = |dir: &str, name: &str, value: &str| {
            std::fs::create_dir_all(usb.join(dir)).unwrap();
            std::fs::write(usb.join(dir).join(name), format!("{value}\n")).unwrap();
        };
        put("1-3", "idVendor", "1d6b");
        put("1-3", "idProduct", "0104");
        put("1-3", "product", "TinyPilot KVM");
        stick.devices = DevicesWatch::at(usb.clone(), usb.join("no-drm"), false, &[]);
        let isa_usb = |e: &Event| matches!(e, Event::Devices(DevicesFact::Usb(d)) if d.len() == 1);
        stick.order(Order::WatchDevices(true));
        until(&mut stick, |e| isa_usb(e).then_some(()));
        stick.order(Order::WatchDevices(false));
        put("1-4", "idVendor", "046d");
        put("1-4", "idProduct", "c52b");
        // Past two looks of the watch: a watch still on would have told the new device.
        let from = Instant::now();
        while from.elapsed() < crate::devices_watch::EVERY * 2 {
            while let Some(event) = stick.poll() {
                assert!(!matches!(event, Event::Devices(DevicesFact::Usb(_))));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = std::fs::remove_dir_all(&usb);
        let _ = std::fs::remove_file(path);
    }
}
