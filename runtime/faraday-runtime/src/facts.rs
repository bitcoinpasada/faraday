//! `Facts` kept from port facts, `View` and `Show` built (05 §4).

use core::cell::Cell;
use faraday_kernel::shared::{Backups, HeldFiles};
use faraday_kernel::{
    AtLock, Clock, Downloads, Facts, FactsChanged, Holds, Memo, Mode, Note, NoteUp, Running,
    SelfTest, Show, Started, Sticks, SystemFacts, View, session, shared, vaults,
};

use faraday_kernel::ClockLent;
use faraday_port as port;
use faraday_port::event::{
    Abilities, CameraFact, Event, HostFact, Machine, SecureBootAtStart, SticksFact, SystemFact,
};
use faraday_port::values::{Display, Medium, Orientation, Pace};

use crate::queue::{Item, Pending};
use crate::root::{Root, Stream, Tops};
use crate::runtime::Runtime;

/// What the process keeps across an in-process rebuild (§4.2): the facts, which belong to the
/// process and not to the scope, and the clean marker's latch.
pub(crate) struct Kept {
    /// Every field of the process's `Start` but `carried`, updated by later facts, and the rest.
    pub(crate) facts: Facts,
    /// The window's own display, as the adapter sent it. `facts.display` is the display the app
    /// is laid out in: this one, or the size a preview of another is shown at.
    pub(crate) window: Display,
    /// The app's last word on `Top::Hiding`; `facts.hiding` is it, or a lock or an end under way.
    pub(crate) hide_asked: bool,
    /// The clean marker's latch (R14): stays set across a rebuild.
    pub(crate) tainted: bool,
    /// The last value of the marker worked out (and sent as `Order::Clean`).
    pub(crate) clean: bool,
    /// Whether the marker was sent once yet: at `Start`, after the model is built (R14).
    pub(crate) clean_sent: bool,
    /// The wall second the last `Notice::Facts(Time)` was sent for.
    pub(crate) last_second: Option<u64>,
    /// Whether the last frame read the clock: it shows the time, and a new wall second draws
    /// the next (§2.5).
    pub(crate) clock_read: Cell<bool>,
}

impl Kept {
    /// Before `Start`: nothing is known and nothing reads it.
    pub(crate) fn new() -> Self {
        let nothing = Display {
            width: 0,
            height: 0,
            dpi: 96,
            orientation: Orientation::Landscape,
            rotation_offered: None,
            external: false,
            preview: None,
        };
        Kept {
            window: nothing,
            facts: Facts {
                display: nothing,
                medium: Medium::Stick,
                abilities: Abilities {
                    clipboard: false,
                    print: false,
                    host_files: false,
                    opens: false,
                    camera: false,
                    names_sticks: false,
                    holds_back_input: false,
                    restart_computer: false,
                    moves_window: false,
                    system: false,
                    lock_ends_process: false,
                },
                machine: Machine {
                    maker: None,
                    product: None,
                    family: None,
                    chassis: None,
                    hypervisor: false,
                    screen: None,
                    secure_boot: SecureBootAtStart::Unknown,
                    memory_total_mib: None,
                    cores: 0,
                },
                root_read_only: None,
                sticks: Sticks {
                    attached: false,
                    listed: Vec::new(),
                    boot_medium: None,
                    problems: Vec::new(),
                },
                cameras: Vec::new(),
                downloads: None,
                entropy_source: None,
                selftest: SelfTest::NotRun,
                clean: true,
                holds: Holds::NONE,
                held_files: HeldFiles::none(),
                backups: Backups::none(),
                lost_by_move: faraday_kernel::Losses::NONE,
                flow_shown: false,
                hiding: false,
                system: SystemFacts {
                    computer: None,
                    disks: Vec::new(),
                    no_writer: false,
                    installed: None,
                    dev_image: None,
                    images_wanted: Vec::new(),
                    concerns: Vec::new(),
                    other_encryption: None,
                    boot_entry: None,
                },
            },
            hide_asked: false,
            tainted: false,
            clean: true,
            clean_sent: false,
            last_second: None,
            clock_read: Cell::new(false),
        }
    }
}

/// The display the app is laid out in, given the window's: the window's own, or where a preview
/// of another size is chosen (`docs/DESKTOP-HOST.md` §10.2) that size in dp at the window's
/// density, the window's size and its resizing no part of it.
pub(crate) fn app_display(window: &Display) -> Display {
    let Some((w, h)) = window.preview.and_then(|p| p.chosen) else {
        return *window;
    };
    let px = |dp: u16| {
        let at = (u32::from(dp) * u32::from(window.dpi) + 80) / 160;
        at.clamp(1, u32::from(u16::MAX)) as u16
    };
    let (width, height) = (px(w), px(h));
    Display {
        width,
        height,
        orientation: if width >= height {
            Orientation::Landscape
        } else {
            Orientation::Portrait
        },
        ..*window
    }
}

/// The three places a `View` reads that are not the facts: the settings, and the session and
/// vaults readers (the empty ones where the part has none to read, R13, R26).
pub(crate) struct Lent<'a> {
    pub(crate) settings: &'a shared::Settings,
    pub(crate) session: &'a dyn session::Read,
    pub(crate) vaults: &'a dyn vaults::Read,
}

/// `View` from shared borrows of separate places (§4.1), so a top state can be borrowed `&mut`
/// beside it. The clock's offset and whether it was set are the settings'; the online app's clock is
/// its host's network-synced one and counts as checked whenever it is known (`docs/TOTP.md` §1.3).
pub(crate) fn build_view<'a>(
    lent: Lent<'a>,
    facts: &'a Facts,
    mode: Mode,
    clock: &Clock,
    running: &'a [Running],
    started: Started,
) -> View<'a> {
    noted_view(lent, facts, mode, clock, running, started, None)
}

/// `View` for a frame: its clock notes each read in `read`, which starts unset (§2.5).
pub(crate) fn frame_view<'a>(
    lent: Lent<'a>,
    facts: &'a Facts,
    mode: Mode,
    clock: &Clock,
    running: &'a [Running],
    started: Started,
    read: &'a Cell<bool>,
) -> View<'a> {
    read.set(false);
    noted_view(lent, facts, mode, clock, running, started, Some(read))
}

fn noted_view<'a>(
    lent: Lent<'a>,
    facts: &'a Facts,
    mode: Mode,
    clock: &Clock,
    running: &'a [Running],
    started: Started,
    read: Option<&'a Cell<bool>>,
) -> View<'a> {
    let clock = Clock {
        now_ms: clock.now_ms,
        unix_secs: clock.unix_secs,
        offset_secs: lent.settings.offset_secs,
        set: lent.settings.checked || mode.online,
        last_input_ms: clock.last_input_ms,
        prev_key_ms: clock.prev_key_ms,
    };
    View {
        session: lent.session,
        vaults: lent.vaults,
        settings: lent.settings,
        facts,
        mode,
        clock: match read {
            Some(read) => ClockLent::noted(clock, read),
            None => ClockLent::new(clock),
        },
        running,
        started,
    }
}

/// The settings as they were before a message to the settings owner (R13): every field is
/// `Copy`, so the copy is made field by field.
pub(crate) fn as_was(settings: &shared::Settings) -> shared::Settings {
    shared::Settings {
        idle_lock_min: settings.idle_lock_min,
        idle_off_min: settings.idle_off_min,
        qr_frame_ms: settings.qr_frame_ms,
        zone_min: settings.zone_min,
        offset_secs: settings.offset_secs,
        checked: settings.checked,
        appearance: settings.appearance,
        scale_pct: settings.scale_pct,
        rotation: settings.rotation,
        seal_amounts: settings.seal_amounts,
        nonce_history: settings.nonce_history,
        version: settings.version,
        differs_from_stick: settings.differs_from_stick,
    }
}

/// `Show` for a frame, with the memo, the note up and the refusal kept (§4.1): the wording is
/// the runtime's and goes to `present` alone.
pub(crate) fn show_of<'a>(
    memo: &'a Memo,
    note: Option<NoteUp<'a>>,
    refused: Option<(&'a Note, u8, faraday_port::values::Anchor)>,
) -> Show<'a> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the runtime builds `Show` for each frame (04 §3)"
    )]
    Show::new(&faraday_strings::EN, memo, note, refused)
}

impl<R: Root> Runtime<R> {
    /// §2.2: the field of `Facts` replaced, then `Notice::Facts` to every top state; the
    /// facts that go to one feature are a stream.
    pub(crate) fn keep_fact(&mut self, event: Event) {
        let facts = &mut self.facts.facts;
        match event {
            Event::Display(display) => {
                self.facts.window = display;
                facts.display = app_display(&display);
                self.notify(Pending::Facts(FactsChanged::Display));
            }
            Event::Sticks(fact) => {
                let was_attached = facts.sticks.attached;
                let was_listed: Vec<_> = facts.sticks.listed.iter().map(|s| s.id.clone()).collect();
                match fact {
                    SticksFact::Attached(attached) => facts.sticks.attached = attached,
                    SticksFact::Listed(listed) => facts.sticks.listed = listed,
                    SticksFact::Problem { stick, read_only } => {
                        match facts
                            .sticks
                            .problems
                            .iter_mut()
                            .find(|(id, _)| *id == stick)
                        {
                            Some(known) => known.1 = read_only,
                            None => facts.sticks.problems.push((stick, read_only)),
                        }
                    }
                    SticksFact::BootMedium(medium) => facts.sticks.boot_medium = Some(medium),
                }
                // A stick arriving is told as itself: every passphrase field empties (KEYS §2).
                let facts = &self.facts.facts;
                let arrived = (facts.sticks.attached && !was_attached)
                    || facts
                        .sticks
                        .listed
                        .iter()
                        .any(|s| !was_listed.contains(&s.id));
                self.notify(if arrived {
                    Pending::Arrived
                } else {
                    Pending::Facts(FactsChanged::Sticks)
                });
            }
            Event::Camera(CameraFact::Listed(cameras)) => {
                facts.cameras = cameras;
                self.notify(Pending::Facts(FactsChanged::Cameras));
            }
            Event::Host(HostFact::Downloads { dir, files }) => {
                facts.downloads = Some(Downloads { dir, files });
                self.notify(Pending::Facts(FactsChanged::Downloads));
            }
            Event::System(fact @ SystemFact::WriteProgress { .. }) => {
                self.stream(Stream::System(fact));
            }
            Event::System(fact) => {
                match fact {
                    SystemFact::Computer(computer) => facts.system.computer = Some(computer),
                    SystemFact::Disks(disks) => facts.system.disks = disks,
                    SystemFact::NoWriter => facts.system.no_writer = true,
                    SystemFact::Installed(installed) => facts.system.installed = installed,
                    SystemFact::DevImage(image) => facts.system.dev_image = Some(image),
                    SystemFact::ImagesWanted(images) => facts.system.images_wanted = images,
                    SystemFact::Concerns(concerns) => facts.system.concerns = concerns,
                    SystemFact::OtherEncryption(other) => facts.system.other_encryption = other,
                    SystemFact::BootEntry(entry) => facts.system.boot_entry = Some(entry),
                    SystemFact::WriteProgress { .. } => {}
                }
                self.notify(Pending::Facts(FactsChanged::System));
            }
            Event::Devices(fact) => self.stream(Stream::Devices(fact)),
            Event::Camera(fact) => {
                if self.stream_check(&fact) {
                    self.stream(Stream::Camera(fact));
                }
            }
            Event::Host(fact) => self.stream(Stream::Host(fact)),
            Event::Start(_)
            | Event::Time(_)
            | Event::Input(_)
            | Event::CloseAsked
            | Event::Answer(..) => {}
        }
    }

    /// `Event::Time`: the clock set; `Notice::Facts` with `time` once each wall second; a frame
    /// is wanted when a note is due, when the caret the last frame drew changes its half of the
    /// blink, when what it drew changes by itself (`Ui::turns_at`), when the last frame said `Pace::Moving`, and at a new wall second when the last
    /// frame read the clock or showed a running job (§2.2, §2.5).
    pub(crate) fn timed(&mut self, time: port::event::Time) {
        self.clock.now_ms = time.now_ms;
        self.clock.unix_secs = time.unix_secs;
        self.give_up_overdue();
        if self.facts.last_second != Some(time.unix_secs) {
            self.facts.last_second = Some(time.unix_secs);
            self.notify(Pending::Facts(FactsChanged::Time));
            if self.facts.clock_read.get() || !self.running.is_empty() {
                self.frame.want();
            }
        }
        self.advance_motion(time.now_ms);
        // A tooltip whose wait is over shows.
        if self.frame.tips.tick(time.now_ms) {
            self.frame.want();
        }
        if self.notes.tick(time.now_ms)
            || self.frame.caret_turned(time.now_ms)
            || self.frame.turned(time.now_ms)
        {
            self.frame.want();
        } else if self.frame.pace() == Pace::Moving && !self.frame.wanted {
            // Motion the store advanced asked for the frame already, and as its own.
            self.frame.want();
        }
    }

    /// A stream fact: `Root::fact` says which top state it is for.
    fn stream(&mut self, stream: Stream) {
        let Some(tops) = Tops::lend(&self.tops) else {
            self.fault("a fact before the model was built");
            return;
        };
        // The hits the last frame drew, where a held device's press is placed.
        let last = self.frame.last();
        let hits = last.map_or(&[][..], |out| out.hits.as_slice());
        let tops = tops.with_hits(hits, last.map_or(0, |out| out.top_layer()));
        if let Some(addr) = self.root.fact(&tops, stream) {
            self.queue.push(Item::Msg(addr));
        }
    }

    /// R14: `holds()` of every top state read; `Order::Clean` once at `Start`, after the model is
    /// built, then when the value changed.
    pub(crate) fn clean_marker(&mut self) -> Option<port::Effect> {
        if self.phase == crate::runtime::Phase::Starting {
            return None;
        }
        let tops = &self.tops;
        let holds = [
            tops.settings.as_ref().map(AtLock::holds),
            tops.session.as_ref().map(AtLock::holds),
            tops.vaults.as_ref().map(AtLock::holds),
            tops.app.as_ref().map(AtLock::holds),
            tops.outside.as_ref().map(AtLock::holds),
        ];
        // What the features read of `holds` (not latched): set before the marker's own early
        // return, which is about the marker only.
        self.facts.facts.holds = holds.iter().flatten().fold(Holds::NONE, |a, h| a.merge(*h));
        // The files held for something under way, collected afresh: a read of names, kept only
        // here, apart from the clearing of a lock.
        let held = &mut self.facts.facts.held_files;
        held.clear();
        tops.settings.iter().for_each(|t| t.held_files(held));
        tops.session.iter().for_each(|t| t.held_files(held));
        tops.vaults.iter().for_each(|t| t.held_files(held));
        tops.app.iter().for_each(|t| t.held_files(held));
        tops.outside.iter().for_each(|t| t.held_files(held));
        // What the states say of the backups under way, collected afresh beside them.
        let backups = &mut self.facts.facts.backups;
        backups.clear();
        tops.settings.iter().for_each(|t| t.backups(backups));
        tops.session.iter().for_each(|t| t.backups(backups));
        tops.vaults.iter().for_each(|t| t.backups(backups));
        tops.app.iter().for_each(|t| t.backups(backups));
        tops.outside.iter().for_each(|t| t.backups(backups));
        // What a move would lose that a plain lock carries, collected afresh beside `holds`.
        self.facts.facts.lost_by_move = [
            tops.settings.as_ref().map(AtLock::lost_by_move),
            tops.session.as_ref().map(AtLock::lost_by_move),
            tops.vaults.as_ref().map(AtLock::lost_by_move),
            tops.app.as_ref().map(AtLock::lost_by_move),
            tops.outside.as_ref().map(AtLock::lost_by_move),
        ]
        .into_iter()
        .flatten()
        .fold(faraday_kernel::Losses::NONE, |a, l| a.merge(l));
        let busy = holds.iter().flatten().any(|h| h.kept || h.typed);
        if busy {
            self.facts.tainted = true;
        }
        let clean = !self.facts.tainted && self.scope.stream.is_none() && !busy;
        if self.facts.clean_sent && clean == self.facts.clean {
            return None;
        }
        self.facts.clean_sent = true;
        self.facts.clean = clean;
        self.facts.facts.clean = clean;
        Some(port::Effect::Order(port::Order::Clean(clean)))
    }

    /// The self-test, run once per process on the root's thread (§4.2); its outcome is
    /// `Facts::selftest`.
    pub(crate) fn run_selftest(&mut self) {
        let outcome = faraday_selftest::run(&self.compute, self.facts.facts.root_read_only);
        self.facts.facts.selftest = match outcome {
            Ok(_) => SelfTest::Passed,
            Err(name) => SelfTest::Failed(name),
        };
    }
}
