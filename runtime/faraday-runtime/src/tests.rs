//! The runtime's own tests (07 §2.1): `Runtime<R>` over a test root of test features, events in,
//! effects out. The features are one probe, placed in each top state, which logs what it is
//! given. The frame is not drawn: the kit's drawing is not built when these are written, so
//! the tests that read a frame wait for it.

use core::borrow::Borrow;
use core::cell::RefCell;
use core::marker::PhantomData;
use std::sync::Arc;

use faraday_atoms::{Pressed, Ui};
use faraday_bip::keys::{Fingerprint, Network};
use faraday_kernel::settings;
use faraday_kernel::shared::{self, AnyChange, ChangeId, Done, Empty, Owner};
use faraday_kernel::{
    AtLock, Carried, CarryName, CarryValue, Ctx, Edits, Effects, End, Feature, FileBox, Holds, Job,
    JobKind, Lock, Message, Mode, Notice, Public, Show, Top, View, session, vaults,
};
use faraday_port as port;
use faraday_port::event::{Event, Start, Time};
use faraday_port::{Answer, Ask, AskId, Effect, Order, Request};

use crate::facts::Kept;
use crate::root::{Addr, Nothing, Root, Stream, Tops};
use crate::runtime::{Phase, Runtime, Workers};

/// Lets the seal `HoldSeal` runs return.
static SEAL_RETURNS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Lets the job `HoldDeaf` of each number return: a number for each test that uses one.
static DEAF_RETURNS: [std::sync::atomic::AtomicBool; 2] =
    [const { std::sync::atomic::AtomicBool::new(false) }; 2];

/// What a test root draws as its frame (none: nothing).
type Draw = fn(&View<'_>, &mut Ui<'_, Press>);

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static DRAW: core::cell::Cell<Option<Draw>> = const { core::cell::Cell::new(None) };
    /// How many `Close`s the probe's vaults were given since `HoldSeal`'s seal or `locking` began: the
    /// first waits unanswered, as the vault owner's does while a seal runs.
    static CLOSES_HELD: core::cell::Cell<Option<u32>> = const { core::cell::Cell::new(None) };
    /// How many of `Msg::Job`'s jobs ran on this thread.
    static JOBS_RUN: core::cell::Cell<u32> = const { core::cell::Cell::new(0) };
    /// The probes refuse `Fan`, the message every press of the test root sends, as `Busy`.
    static REFUSE_FAN: core::cell::Cell<bool> = const { core::cell::Cell::new(false) };
}

/// The probes' refusal of a press while the test says so.
#[derive(Public, Copy, PartialEq, Eq)]
struct Busy;

impl faraday_kernel::Worded for Busy {
    fn words(&self, _show: &Show<'_>) -> faraday_kernel::Line {
        faraday_kernel::Line::Fixed("busy")
    }
}

impl faraday_kernel::Refused for Busy {}

fn log(line: String) {
    LOG.with(|log| log.borrow_mut().push(line));
}

fn take_log() -> Vec<String> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

enum Msg {
    Fan,
    Ask,
    Chain(u32),
    Given(ChangeId, Box<AnyChange>),
    Serve,
    Served(u32, String),
    Changed(u32),
    Mem(u32, Option<u32>),
    /// An ask for entropy, as the session makes to keep its pool full.
    AskEntropy,
    Entropy(bool),
    /// An ask for the camera, as the randomness feature makes, and whether it started.
    AskCamera,
    Camera(bool),
    CameraOff,
    Typed(bool),
    /// An update that moves the focus to the place the test draws as `HOLD`.
    FocusHold,
    /// An update that brings the place the test draws as `HOLD` into view, and one that takes the
    /// region back to its top.
    RevealHold,
    TopRegion,
    Look,
    Loop,
    Job,
    Hold,
    /// A seal that runs until `SEAL_RETURNS`.
    HoldSeal,
    /// A job that is no seal and runs on past a stop, until the test lets it return.
    HoldDeaf(u8),
    /// The vault part answers the `Close` it held: stopped, or every vault met.
    AnswerClose(vaults::Closed),
    /// A change whose `Given` sits behind more messages than a cascade may dispatch.
    ChangeBehindCascade,
    Stop,
    Held(u32),
    Share,
    Open,
    /// The product says the vault pages were left (`Top::VaultsLeft`).
    LeaveVaults,
    /// A note, then the notes dropped.
    /// A note naming no key.
    Say,
    /// A note naming the key of this first byte.
    SayKey(u8),
    /// The notes naming the key of this first byte are dropped.
    Unsay(u8),
    Lock(Lock),
    /// A hide on its own, as the device sends it when a screen capture may be near (`Top::Hide`).
    Hide,
    /// Whether a hide of real risk stands, as the device check and the idle warning say.
    Hiding(bool),
    End(End),
    /// A carry that holds an only copy, as the session puts (§7.6).
    Hold1,
    /// The session's move to this mode (`Top::ModeMove`).
    Move(u8),
    /// The settings owner's mode moved to, as `Root::mode_moved` gives it.
    Moved(u8),
    /// A move whose item sits behind more messages than a cascade may dispatch.
    MoveBehindCascade(u8),
}

impl Message for Msg {
    fn kind(&self) -> &'static str {
        "test.msg"
    }

    fn public(&self) -> Option<&dyn core::fmt::Debug> {
        match self {
            Msg::Look => Some(&"look"),
            _ => None,
        }
    }
}

/// What the app carries across a lock.
#[derive(Public, Copy, PartialEq, Eq)]
struct Token(u8);

impl CarryValue for Token {
    fn encode(&self) -> faraday_port::bytes::Bytes {
        faraday_port::bytes::Bytes::new(vec![self.0])
    }

    fn decode(bytes: &[u8]) -> Option<Token> {
        match bytes {
            [token] => Some(Token(*token)),
            _ => None,
        }
    }
}

const TOKEN: CarryName = CarryName::new("test.token", false);

thread_local! {
    /// The mode the settings owner was asked for, which its carry gives `Root::mode`.
    static ASKED_MODE: core::cell::Cell<Option<u8>> = const { core::cell::Cell::new(None) };

    /// Whether the session's carry holds a file from the stick and one for it.
    static BOXES: core::cell::Cell<bool> = const { core::cell::Cell::new(false) };
}

/// An ask the test adapter answers with `Answer::Memory`.
struct AskMem;

impl From<AskMem> for Ask {
    fn from(_ask: AskMem) -> Ask {
        Ask::Memory
    }
}

impl Request for AskMem {
    type Answer = Option<u32>;

    fn take(answer: Answer) -> Result<Option<u32>, Answer> {
        match answer {
            Answer::Memory(mib) => Ok(mib),
            other => Err(other),
        }
    }

    /// What a feature is given when the adapter answered with another kind.
    fn fault() -> Option<u32> {
        Some(u32::MAX)
    }
}

trait Place: 'static {
    const NAME: &'static str;
    const INDEX: u32;
}

macro_rules! place {
    ($place:ident, $name:literal, $index:literal) => {
        struct $place;
        impl Place for $place {
            const NAME: &'static str = $name;
            const INDEX: u32 = $index;
        }
    };
}
place!(SettingsAt, "settings", 0);
place!(SessionAt, "session", 1);
place!(VaultsAt, "vaults", 2);
place!(AppAt, "app", 3);
place!(OutsideAt, "outside", 4);

struct Probe<P>(PhantomData<P>);

struct ProbeState<P> {
    typed: bool,
    /// Whether this state marks its carry as holding an only copy.
    only_copy: bool,
    settings: shared::Settings,
    empty: Empty,
    /// The `Close` held unanswered.
    close: Option<ChangeId>,
    place: PhantomData<P>,
}

impl<P: Place> AtLock for ProbeState<P> {
    fn stick_arrived(&mut self) {
        log(format!("{}:stick_arrived", P::NAME));
    }

    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: self.typed,
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    fn hide(&mut self) {
        log(format!("{}:hide", P::NAME));
    }

    fn at_lock(&mut self) {
        log(format!("{}:at_lock", P::NAME));
    }

    fn held_files(&self, into: &mut shared::HeldFiles) {
        if self.typed {
            into.add(P::NAME);
        }
    }

    fn backups(&self, into: &mut shared::Backups) {
        if self.typed {
            into.add_copied(Fingerprint([P::INDEX as u8; 4]));
        }
    }

    fn lost_by_move(&self) -> faraday_kernel::Losses {
        faraday_kernel::Losses::when(
            self.typed,
            faraday_kernel::Loss::new(P::NAME, |s| s.flow_loss_backup_key),
        )
    }
}

impl<P> Borrow<shared::Settings> for ProbeState<P> {
    fn borrow(&self) -> &shared::Settings {
        &self.settings
    }
}

/// The session owner holds a key; every other state reads as the empty reader does.
impl<P: Place> session::Read for ProbeState<P> {
    fn keys(&self) -> &faraday_keys::Keys {
        self.empty.keys()
    }

    fn key(&self, id: faraday_kernel::KeyId) -> Option<session::KeyView<'_>> {
        self.empty.key(id)
    }

    fn wallets(&self) -> &[session::WalletView] {
        self.empty.wallets()
    }

    fn wallet(&self, id: faraday_kernel::WalletId) -> Option<&session::WalletView> {
        self.empty.wallet(id)
    }

    fn waiting(&self) -> &[session::WaitingItem] {
        self.empty.waiting()
    }

    fn inbox(&self) -> &[session::FileView] {
        self.empty.inbox()
    }

    fn outbox(&self) -> &[session::FileView] {
        self.empty.outbox()
    }

    fn seeded(&self) -> bool {
        P::NAME == "session"
    }

    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

impl<P: Place> vaults::Read for ProbeState<P> {
    fn open(&self) -> &faraday_keys::vault::OpenVaults {
        vaults::Read::open(&self.empty)
    }

    fn current(&self) -> Option<faraday_keys::vault::VaultId> {
        None
    }

    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

impl<P: Place> Feature for Probe<P> {
    type State = ProbeState<P>;
    type Msg = Msg;
    type Out = Top;
    type Refusal = Busy;

    fn start(carried: &mut Carried, _cx: &Ctx<'_>) -> (ProbeState<P>, Effects<Msg, Top>) {
        log(format!("{}:start", P::NAME));
        if _cx.view.started == faraday_kernel::Started::Moved {
            log(format!("{}:started moved", P::NAME));
        }
        if P::NAME == "app"
            && let Some(Token(token)) = carried.take::<Token>(TOKEN)
        {
            log(format!("app:carried {token}"));
        }
        (
            ProbeState {
                typed: false,
                only_copy: false,
                settings: shared::Settings::default(),
                empty: Empty::new(),
                close: None,
                place: PhantomData,
            },
            Effects::none(),
        )
    }

    fn update(state: &mut ProbeState<P>, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Top> {
        let name = P::NAME;
        match msg {
            Msg::Fan => {
                log(format!("{name}:Fan"));
                // What the update is lent of a completed hold: asked twice, as a careless feature
                // might.
                LENT.with(|l| {
                    l.borrow_mut()
                        .extend([("Fan", cx.hold().is_some()), ("again", cx.hold().is_some())]);
                });
                Effects::none()
                    .then(Msg::Chain(1))
                    .change(
                        settings::Set(settings::Choice::SealAmounts(true)),
                        7_u32,
                        |context, ()| Msg::Changed(context),
                    )
                    .ask(AskMem, 5_u32, Msg::Mem)
            }
            Msg::Ask => Effects::none().ask(AskMem, P::INDEX, Msg::Mem),
            Msg::Chain(n) => {
                log(format!("{name}:Chain({n})"));
                LENT.with(|l| l.borrow_mut().push(("Chain", cx.hold().is_some())));
                if n < 3 {
                    Effects::none().then(Msg::Chain(n + 1))
                } else {
                    Effects::none()
                }
            }
            Msg::Given(id, change) => {
                log(format!(
                    "{name}:Given, settings seen seal={}",
                    cx.view.settings.seal_amounts
                ));
                if matches!(*change, AnyChange::Vaults(vaults::Change::Close(_)))
                    && let Some(given) = CLOSES_HELD.get()
                {
                    CLOSES_HELD.set(Some(given + 1));
                    if given == 0 {
                        state.close = Some(id);
                        return Effects::none();
                    }
                }
                let done = match *change {
                    AnyChange::Settings(_) => {
                        state.settings.seal_amounts = false;
                        Done::Settings(settings::Done::Set(()))
                    }
                    AnyChange::Vaults(_) => Done::Vaults(vaults::Done::Put(Ok(()))),
                    // The owner answers a key's removal with the settings' answer: a wrong kind.
                    AnyChange::Session(session::Change::RemoveKey(_)) => {
                        Done::Settings(settings::Done::Set(()))
                    }
                    AnyChange::Session(_) => Done::Session(session::Done::RemoveFile(Ok(()))),
                };
                Effects::none().done(id, done)
            }
            Msg::Serve => Effects::none()
                .change(
                    session::RemoveFile(faraday_kernel::FileId::minted(1)),
                    0_u32,
                    |what, done| Msg::Served(what, format!("{done:?}")),
                )
                .change(
                    vaults::Put {
                        vault: None,
                        record: faraday_vault::Record {
                            kind: 0,
                            fields: Vec::new(),
                        },
                        also: false,
                    },
                    1_u32,
                    |what, done| Msg::Served(what, format!("{done:?}")),
                )
                .change(
                    settings::Set(settings::Choice::SealAmounts(true)),
                    2_u32,
                    |what, done| Msg::Served(what, format!("{done:?}")),
                )
                .change(
                    session::RemoveKey(faraday_kernel::KeyId::minted(1)),
                    3_u32,
                    |what, done| Msg::Served(what, format!("{done:?}")),
                ),
            Msg::Served(what, done) => {
                log(format!(
                    "{name}:Served {} {done}",
                    ["session", "vaults", "settings", "wrong kind"][what as usize]
                ));
                Effects::none()
            }
            Msg::Changed(context) => {
                log(format!(
                    "{name}:Changed({context}), settings seen seal={}",
                    cx.view.settings.seal_amounts
                ));
                Effects::none()
            }
            Msg::AskEntropy => {
                Effects::none().ask(faraday_port::ask::Entropy, 0_u32, |_, answer| {
                    Msg::Entropy(answer.is_ok())
                })
            }
            Msg::Entropy(ok) => {
                log(format!("{name}:Entropy({ok})"));
                Effects::none()
            }
            Msg::AskCamera => Effects::none().ask(
                faraday_port::camera::On { camera: None },
                0_u32,
                |_, answer| Msg::Camera(answer.is_ok()),
            ),
            Msg::Camera(ok) => {
                log(format!("{name}:Camera({ok})"));
                Effects::none()
            }
            Msg::CameraOff => Effects::none().order(Order::CameraOff),
            Msg::Mem(context, mib) => {
                log(format!("{name}:Mem({context}, {mib:?})"));
                Effects::none()
            }
            Msg::Typed(typed) => {
                state.typed = typed;
                Effects::none()
            }
            Msg::FocusHold => Effects::none().view(faraday_kernel::ViewOrder::Focus(HOLD)),
            Msg::RevealHold => Effects::none().view(faraday_kernel::ViewOrder::Reveal(HOLD)),
            Msg::TopRegion => Effects::none().view(faraday_kernel::ViewOrder::Top(REGION)),
            Msg::Look => {
                log(format!(
                    "{name}:Look session seeded={}",
                    cx.view.session.seeded()
                ));
                Effects::none()
            }
            Msg::Loop => Effects::none().then(Msg::Loop),
            Msg::Job => Effects::none().job(Job::new(JobKind("test.job"), 0_u8, |_, _| {
                JOBS_RUN.set(JOBS_RUN.get() + 1);
                Msg::Fan
            })),
            Msg::Hold => Effects::none().job(Job::new(JobKind("test.hold"), 0_u8, |_, compute| {
                compute.progress(2, 5);
                let began = std::time::Instant::now();
                while !compute.stop_asked() && began.elapsed().as_secs() < 10 {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                Msg::Held(u32::from(compute.stop_asked()))
            })),
            Msg::HoldSeal => {
                CLOSES_HELD.set(Some(0));
                Effects::none().job(
                    Job::new(JobKind("test.seal"), 0_u8, |_, _| {
                        while !SEAL_RETURNS.load(std::sync::atomic::Ordering::Acquire) {
                            std::thread::sleep(std::time::Duration::from_millis(1));
                        }
                        Msg::Held(9)
                    })
                    .heavy()
                    .seal(),
                )
            }
            Msg::HoldDeaf(which) => {
                Effects::none().job(Job::new(JobKind("test.deaf"), which, |which, _| {
                    while !DEAF_RETURNS[usize::from(which)]
                        .load(std::sync::atomic::Ordering::Acquire)
                    {
                        std::thread::sleep(std::time::Duration::from_millis(1));
                    }
                    Msg::Held(8)
                }))
            }
            Msg::AnswerClose(closed) => match state.close.take() {
                Some(id) => Effects::none().done(id, Done::Vaults(vaults::Done::Close(closed))),
                None => Effects::none(),
            },
            Msg::ChangeBehindCascade => {
                let mut fx = Effects::none();
                for _ in 0..crate::queue::CASCADE_BOUND {
                    fx = fx.then(Msg::Loop);
                }
                fx.change(
                    settings::Set(settings::Choice::SealAmounts(true)),
                    8_u32,
                    |context, ()| Msg::Changed(context),
                )
            }
            Msg::Stop => Effects::none().stop(JobKind("test.hold")),
            Msg::Held(stopped) => {
                log(format!("{name}:Held({stopped})"));
                Effects::none()
            }
            Msg::Share => Effects::none().out(Top::Shared(shared::Changed::Settings(
                settings::Changed::Choices,
            ))),
            Msg::Open => Effects::none().out(Top::Open),
            Msg::LeaveVaults => Effects::none().out(Top::VaultsLeft),
            Msg::Say => Effects::none().note(crate::lock::KeepLost),
            Msg::SayKey(k) => Effects::none().note(Named(Fingerprint([k, 0, 0, 0]))),
            Msg::Unsay(k) => Effects::none().drop_notes(Fingerprint([k, 0, 0, 0])),
            Msg::Lock(lock) => Effects::none().out(Top::Lock(lock)),
            Msg::Hide => Effects::none().out(Top::Hide),
            Msg::Hiding(on) => Effects::none().out(Top::Hiding(on)),
            Msg::Move(mode) => Effects::none().out(Top::ModeMove(mode)),
            Msg::MoveBehindCascade(mode) => {
                let mut fx = Effects::none();
                for _ in 0..crate::queue::CASCADE_BOUND {
                    fx = fx.then(Msg::Loop);
                }
                fx.out(Top::ModeMove(mode))
            }
            Msg::Moved(mode) => {
                log(format!("{name}:Moved({mode})"));
                ASKED_MODE.set((mode != 0).then_some(mode));
                Effects::none()
            }
            Msg::End(end) => Effects::none().out(Top::End(end)),
            Msg::Hold1 => {
                state.only_copy = true;
                Effects::none()
            }
        }
    }

    fn notice(_state: &mut ProbeState<P>, notice: &Notice<'_>, _cx: &Ctx<'_>) -> Effects<Msg, Top> {
        let what = match notice {
            Notice::Left => "Left".to_string(),
            Notice::Hide => "Hide".to_string(),
            Notice::Shared(_) => "Shared".to_string(),
            Notice::Facts(facts) => format!("Facts({facts:?})"),
            Notice::LockStopped => "LockStopped".to_string(),
        };
        log(format!("{}:notice {what}", P::NAME));
        Effects::none()
    }

    fn refuses(_state: &ProbeState<P>, msg: &Msg, _view: &View<'_>) -> Option<Busy> {
        (matches!(msg, Msg::Fan) && REFUSE_FAN.get()).then_some(Busy)
    }

    fn carry(_state: &mut ProbeState<P>, into: &mut Carried) {
        log(format!("{}:carry", P::NAME));
        if P::NAME == "app" {
            if into.idle() {
                log("app:carry idle".to_string());
            }
            into.put(TOKEN, &Token(7));
        }
        if P::NAME == "settings"
            && let Some(mode) = ASKED_MODE.get()
        {
            into.put(faraday_kernel::MODE_ASKED, &Token(mode));
        }
    }
}

impl<P: Place> faraday_kernel::session::FilesOwner for Probe<P> {
    fn carry_with_files(
        state: &mut ProbeState<P>,
        into: &mut Carried,
        files: &mut faraday_kernel::CarriedFiles,
    ) {
        Self::carry(state, into);
        if state.only_copy {
            files.mark_only_copy();
        }
        if BOXES.get() {
            for (to, name) in [(FileBox::Inbox, "in.txt"), (FileBox::Outbox, "out.txt")] {
                files.put_file(
                    to,
                    faraday_port::Text::of(name),
                    faraday_port::bytes::Bytes::new(vec![1]),
                );
            }
        }
    }
}

impl<P: Place> Owner for Probe<P> {
    fn given(id: ChangeId, change: AnyChange) -> Msg {
        Msg::Given(id, Box::new(change))
    }
}

#[derive(Clone, PartialEq, Debug)]
struct Press(bool);

impl Pressed for Press {
    fn hides(&self) -> bool {
        self.0
    }
}

/// A root whose next message is set by the test, and handed to the runtime at `CloseAsked`.
trait Injected: Root<Vaults = Probe<VaultsAt>, App = Probe<AppAt>> {
    fn slot(&self) -> &RefCell<Option<Addr<Self>>>;
}

macro_rules! test_root {
    ($root:ident, $outside:ty, $has_outside:expr) => {
        struct $root {
            next: RefCell<Option<Addr<$root>>>,
        }

        impl $root {
            fn new() -> Self {
                $root {
                    next: RefCell::new(None),
                }
            }
        }

        impl Injected for $root {
            fn slot(&self) -> &RefCell<Option<Addr<$root>>> {
                &self.next
            }
        }

        impl Root for $root {
            type Settings = Probe<SettingsAt>;
            type Session = Probe<SessionAt>;
            type Vaults = Probe<VaultsAt>;
            type App = Probe<AppAt>;
            type Outside = $outside;
            type Press = Press;
            type Options = bool;
            const OUTSIDE: bool = $has_outside;

            fn mode(&self, carried: &mut Carried, _facts: &faraday_kernel::Facts) -> Mode {
                let asked = carried.take::<Token>(faraday_kernel::MODE_ASKED);
                Mode {
                    network: match asked {
                        Some(Token(2)) => Network::Testnet,
                        _ => Network::Mainnet,
                    },
                    practice: false,
                    online: false,
                    samples: None,
                    offered: faraday_kernel::Modes::new(&[1, 2]),
                }
            }

            fn press(_press: Press) -> Addr<Self> {
                Addr::App(Msg::Fan)
            }

            fn input(
                &self,
                _tops: &Tops<'_, Self>,
                _input: &port::event::Input,
            ) -> Option<Addr<Self>> {
                ROOT_INPUTS.with(|n| n.set(n.get() + 1));
                // Tab is taken (a page's own field) while the test says so.
                (TAKES_TAB.with(std::cell::Cell::get)
                    && matches!(_input, port::event::Input::Key(port::event::Key::Tab)))
                .then_some(Addr::App(Msg::Look))
            }

            fn fact(&self, tops: &Tops<'_, Self>, fact: Stream) -> Option<Addr<Self>> {
                if let Stream::Camera(_) = fact {
                    log("root:camera".to_string());
                }
                // Where a held device pressed, as the root places it.
                if let Stream::Devices(port::event::DevicesFact::Tapped { at, .. }) = fact {
                    PRESSED.with(|p| p.borrow_mut().push(tops.pressed_at(at).cloned()));
                }
                None
            }

            fn mode_moved(&self, mode: u8) -> Addr<Self> {
                Addr::Settings(Msg::Moved(mode))
            }

            fn mode_cancel_asked(&self) -> Option<Addr<Self>> {
                Some(Addr::Settings(Msg::Moved(0)))
            }

            fn close_asked(&self, _tops: &Tops<'_, Self>) -> Option<Addr<Self>> {
                self.next.borrow_mut().take()
            }

            fn frame(
                &self,
                _tops: &Tops<'_, Self>,
                view: &View<'_>,
                _show: &Show<'_>,
                ui: &mut Ui<'_, Press>,
            ) {
                if let Some(draw) = DRAW.get() {
                    draw(view, ui);
                }
            }
        }
    };
}

thread_local! {
    /// How many inputs reached `Root::input` on this thread.
    static TAKES_TAB: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };

    /// What `Tops::pressed_at` gave the test root for each held device's press.
    static PRESSED: RefCell<Vec<Option<Press>>> = const { RefCell::new(Vec::new()) };

    /// Whether each update the test probes was lent a completed hold, by the message's name.
    static LENT: RefCell<Vec<(&'static str, bool)>> = const { RefCell::new(Vec::new()) };

    /// How many inputs reached `Root::input` on this thread.
    static ROOT_INPUTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

test_root!(Device, Nothing, false);
test_root!(Starter, Probe<OutsideAt>, true);

struct NoWake;

impl port::Waker for NoWake {
    fn wake(&self) {}
}

fn start_event() -> Event {
    let kept = Kept::new();
    Event::Start(Start {
        display: kept.facts.display,
        medium: kept.facts.medium,
        abilities: kept.facts.abilities,
        machine: kept.facts.machine.clone(),
        time: Time {
            now_ms: 0,
            unix_secs: 0,
        },
        carried: None,
        settings: None,
        scheme: None,
        root_read_only: None,
    })
}

fn started<R: Injected>(root: R) -> Runtime<R> {
    let mut runtime = Runtime::new(root, Arc::new(NoWake), Workers::Inline);
    runtime.frame.skip = true;
    runtime.event(start_event());
    take_log();
    runtime
}

/// One message to a top state: the root hands it over at `CloseAsked`.
fn send<R: Injected>(runtime: &mut Runtime<R>, addr: Addr<R>) -> Vec<Effect> {
    *runtime.root.slot().borrow_mut() = Some(addr);
    runtime.event(Event::CloseAsked)
}

/// A lock asked for in the app, whose `Close` the vault part holds: the scope is locking.
fn locking<R: Injected>(runtime: &mut Runtime<R>) -> Vec<Effect> {
    CLOSES_HELD.set(Some(0));
    let effects = send(
        runtime,
        Addr::App(Msg::Lock(Lock {
            seal: true,
            idle: false,
        })),
    );
    assert_eq!(runtime.phase(), Phase::Locking);
    take_log();
    effects
}

/// The vault part answers the `Close` it held, and holds no later one.
fn answer_close<R: Injected>(runtime: &mut Runtime<R>, closed: vaults::Closed) -> Vec<Effect> {
    CLOSES_HELD.set(None);
    send(runtime, Addr::Vaults(Msg::AnswerClose(closed)))
}

fn camera_asked(effects: &[Effect]) -> AskId {
    effects
        .iter()
        .find_map(|effect| match effect {
            Effect::Ask(id, Ask::Camera(_)) => Some(*id),
            _ => None,
        })
        .expect("the camera is asked")
}

/// The app asks for the camera and it starts: its stream, and what the start caused.
fn camera_started(runtime: &mut Runtime<Device>) -> (AskId, Vec<Effect>) {
    let id = camera_asked(&send(runtime, Addr::App(Msg::AskCamera)));
    let effects = runtime.event(Event::Answer(id, camera_on(id)));
    take_log();
    (id, effects)
}

fn camera_on(id: AskId) -> Answer {
    Answer::Camera(Ok(port::camera::Started { stream: id }))
}

fn camera_off(effects: &[Effect]) -> Option<usize> {
    effects
        .iter()
        .position(|effect| matches!(effect, Effect::Order(Order::CameraOff)))
}

/// A camera's fact of `stream`, and whether it reached the root.
fn camera_fact_reaches(runtime: &mut Runtime<Device>, stream: AskId) -> bool {
    take_log();
    runtime.event(Event::Camera(port::event::CameraFact::Ended {
        stream,
        why: port::camera::Failure::Unavailable,
    }));
    take_log().contains(&"root:camera".to_string())
}

fn asked(effects: &[Effect]) -> Vec<AskId> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Ask(id, Ask::Memory) => Some(*id),
            _ => None,
        })
        .collect()
}

/// Invariant: What one event causes is handled first in first out, in the order each effect was returned, before anything else.
/// Regression: A queue that handled the newest message first, or a change's answer ahead of the `Then` returned before it, runs a cascade in another order.
/// Owner: runtime
#[test]
fn a_cascade_across_a_feature_and_an_owner_is_handled_in_the_order_made() {
    let mut runtime = started(Device::new());
    send(&mut runtime, Addr::App(Msg::Fan));
    assert_eq!(
        take_log(),
        [
            "app:Fan",
            "app:Chain(1)",
            "settings:Given, settings seen seal=true",
            "app:Chain(2)",
            "app:Changed(7), settings seen seal=false",
            "app:Chain(3)",
        ]
    );
}

/// Invariant: An answer of another kind than the ask's reaches the feature as the ask's fault.
/// Regression: Dropping an answer of the wrong kind once it is noted leaves a screen waiting for an answer that cannot come.
/// Owner: runtime
#[test]
fn an_answer_of_the_wrong_kind_reaches_the_feature_as_the_asks_fault() {
    let mut runtime = started(Device::new());
    let effects = send(&mut runtime, Addr::App(Msg::Ask));
    let ids = asked(&effects);
    runtime.event(Event::Answer(ids[0], Answer::Forgotten(Ok(()))));
    assert_eq!(take_log(), [format!("app:Mem(3, Some({}))", u32::MAX)]);
}

/// Invariant: A change to an owner that is not built is answered at once with the change's fault, a refusal that says it did not finish; a change to an owner that is built is served as ever.
/// Regression: The runtime dropped such a change unanswered, so the screen that sent it waited for ever.
/// Owner: runtime
#[test]
fn a_change_to_an_owner_not_built_is_answered_with_its_fault() {
    let mut runtime = started(Starter::new());
    assert_eq!(runtime.phase(), Phase::Closed);
    send(&mut runtime, Addr::Outside(Msg::Serve));
    let log = take_log();
    for line in [
        "outside:Served session Err(Unfinished)",
        "outside:Served settings ()",
    ] {
        assert!(log.contains(&line.to_string()), "{line} in {log:?}");
    }
}

/// Invariant: The part outside the scope never reads the scope's session, though the scope is built and its own app reads it.
/// Regression: The outside part is lent the readers the app is lent, so the Starter's own pages read Faraday Demo's keys.
/// Owner: runtime
#[test]
fn the_part_outside_the_scope_reads_none_of_the_scopes_session() {
    let mut runtime = started(Starter::new());
    send(&mut runtime, Addr::Outside(Msg::Open));
    take_log();
    send(&mut runtime, Addr::App(Msg::Look));
    send(&mut runtime, Addr::Outside(Msg::Look));
    assert_eq!(
        take_log(),
        [
            "app:Look session seeded=true",
            "outside:Look session seeded=false",
        ]
    );
}

/// Invariant: A stick's arrival, at which every top state empties its passphrase fields and hides what it shows, is a stick attached, a stick of another id (a swap between two scans) or a second stick; a stick leaving, a problem and the same list again are not arrivals.
/// Regression: A runtime that told only a rise of `attached`, or every change of the sticks, left a swapped stick's passphrase fields typed, or emptied them at a stick pulled out.
/// Owner: runtime
#[test]
fn a_stick_arrives_when_one_attaches_swaps_or_joins_and_not_when_one_leaves() {
    use port::event::SticksFact;
    use port::storage::{StickId, StickInfo, StickMake};
    let stick = |name: &str| StickInfo {
        id: StickId(port::Text::of(name)),
        label: port::Text::of(name),
        boot: false,
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: StickMake::default(),
    };
    let mut runtime = started(Device::new());
    let mut told = |fact: SticksFact| {
        runtime.event(Event::Sticks(fact));
        let log = take_log();
        let count = |what: &str| log.iter().filter(|line| line.ends_with(what)).count();
        assert_eq!(count(":hide"), count(":stick_arrived"), "hidden with it");
        count(":stick_arrived")
    };
    let tops = 4;
    assert_eq!(told(SticksFact::Attached(true)), tops, "attached");
    assert_eq!(told(SticksFact::Attached(false)), 0, "detached");
    assert_eq!(told(SticksFact::Listed(vec![stick("a")])), tops, "listed");
    assert_eq!(
        told(SticksFact::Listed(vec![stick("a")])),
        0,
        "the same list"
    );
    assert_eq!(told(SticksFact::Listed(vec![stick("b")])), tops, "a swap");
    assert_eq!(
        told(SticksFact::Listed(vec![stick("b"), stick("c")])),
        tops,
        "a second stick"
    );
    assert_eq!(told(SticksFact::Listed(vec![stick("c")])), 0, "one leaves");
    let problem = SticksFact::Problem {
        stick: StickId(port::Text::of("c")),
        read_only: true,
    };
    assert_eq!(told(problem), 0, "a problem");
}

/// Invariant: The process is not clean once a top state has held or typed a secret, and stays not clean after it lets go of it.
/// Regression: Working the marker out afresh at each event would announce the process clean again after a lock's wipe.
/// Owner: runtime
#[test]
fn the_process_stays_not_clean_once_a_secret_was_typed() {
    let mut runtime = started(Device::new());
    let effects = send(&mut runtime, Addr::App(Msg::Typed(true)));
    assert!(matches!(
        effects.as_slice(),
        [Effect::Order(Order::Clean(false))]
    ));

    let effects = send(&mut runtime, Addr::App(Msg::Typed(false)));
    assert!(effects.is_empty());
    assert!(!runtime.facts.facts.clean);
}

/// Invariant: What each top state holds, the files it has in hand, the backups under way it names and what a move would lose are told to the features while it holds them, and no longer once it lets go.
/// Regression: One top state is left out of one of the four, so the idle lock, the Lock sheet, the stick visit or a move passes over what it holds; or a list is added to at each event and never cleared (main 61647f490).
/// Owner: runtime
#[test]
fn what_each_top_state_holds_is_told_until_it_lets_go() {
    fn told<R: Injected>(runtime: &Runtime<R>, name: &str, index: u32) -> [bool; 4] {
        let facts = &runtime.facts.facts;
        [
            facts.holds.typed,
            facts.held_files.holds(name),
            facts.backups.copied(Fingerprint([index as u8; 4])),
            facts.lost_by_move.iter().any(|l| l.name() == name),
        ]
    }
    /// How a part is sent a message, its name and its number.
    type ToPart = (fn(Msg) -> Addr<Starter>, &'static str, u32);
    let parts: [ToPart; 5] = [
        (Addr::Settings, SettingsAt::NAME, SettingsAt::INDEX),
        (Addr::Session, SessionAt::NAME, SessionAt::INDEX),
        (Addr::Vaults, VaultsAt::NAME, VaultsAt::INDEX),
        (Addr::App, AppAt::NAME, AppAt::INDEX),
        (Addr::Outside, OutsideAt::NAME, OutsideAt::INDEX),
    ];
    for (to, name, index) in parts {
        let mut runtime = started(Starter::new());
        send(&mut runtime, Addr::Outside(Msg::Open));
        assert_eq!(told(&runtime, name, index), [false; 4], "{name} before");
        send(&mut runtime, to(Msg::Typed(true)));
        assert_eq!(told(&runtime, name, index), [true; 4], "{name} holds");
        send(&mut runtime, to(Msg::Typed(false)));
        assert_eq!(told(&runtime, name, index), [false; 4], "{name} let go");
    }
}

/// Invariant: The process is not clean while the camera runs, and is clean again once it is off, where nothing secret was held.
/// Regression: The marker reads only what the top states hold, so a process whose camera is on a code is announced clean.
/// Owner: runtime
#[test]
fn the_process_is_not_clean_while_the_camera_runs() {
    let cleans = |effects: &[Effect]| -> Vec<bool> {
        effects
            .iter()
            .filter_map(|effect| match effect {
                Effect::Order(Order::Clean(clean)) => Some(*clean),
                _ => None,
            })
            .collect()
    };
    let mut runtime = started(Device::new());
    let (_, effects) = camera_started(&mut runtime);
    assert_eq!(cleans(&effects), [false]);
    let effects = send(&mut runtime, Addr::App(Msg::CameraOff));
    assert_eq!(cleans(&effects), [true]);
}

/// Invariant: A process that stays clean sends `Order::Clean(true)` once at `Start`, and nothing for it after.
/// Regression: Sending the marker only on a change leaves the grant helper waiting for ever on a process that never held a secret.
/// Owner: runtime
#[test]
fn a_process_that_stays_clean_says_so_once_at_start() {
    let mut runtime = Runtime::new(Device::new(), Arc::new(NoWake), Workers::Inline);
    runtime.frame.skip = true;
    let at_start = runtime.event(start_event());
    let cleans = |effects: &[Effect]| {
        effects
            .iter()
            .filter(|e| matches!(e, Effect::Order(Order::Clean(true))))
            .count()
    };
    assert_eq!(cleans(&at_start), 1);
    let later = send(&mut runtime, Addr::App(Msg::Look));
    assert!(
        later
            .iter()
            .all(|e| !matches!(e, Effect::Order(Order::Clean(_))))
    );
}

/// Invariant: A job that reports no progress is in `View::running` at the next frame.
/// Regression: Reading the pool only when a lane wakes the root hides the busy line of a job that never reports.
/// Owner: runtime
#[test]
fn a_job_with_no_progress_is_running_at_the_next_frame() {
    let mut runtime = started_on_threads();
    assert!(runtime.running.is_empty());
    send(&mut runtime, Addr::App(Msg::Job));
    assert_eq!(runtime.running.len(), 1);
    assert_eq!(runtime.running[0].kind, JobKind("test.job"));
    woken_until(&mut runtime, |runtime| runtime.pool.running().is_empty());
}

/// Invariant: A feature that sends itself a message for ever does not stop the screen: the cascade is cut and the next event is handled.
/// Regression: With no bound on a cascade, the first message to send itself again hangs the process.
/// Owner: runtime
#[test]
fn a_cascade_with_no_end_is_cut_and_the_next_event_is_handled() {
    let mut runtime = started(Device::new());
    send(&mut runtime, Addr::App(Msg::Loop));
    let effects = send(&mut runtime, Addr::App(Msg::Ask));
    assert_eq!(asked(&effects).len(), 1);
}

/// Invariant: A change still unserved when a cascade is cut is served in the next event, and its answer reaches the feature.
/// Regression: The cut drops all that is queued, so the screen that sent the change waits for ever.
/// Owner: runtime
#[test]
fn a_change_behind_a_cut_cascade_is_answered_in_the_next_event() {
    let mut runtime = started(Device::new());
    send(&mut runtime, Addr::App(Msg::ChangeBehindCascade));
    let changed = |log: Vec<String>| log.iter().any(|line| line.starts_with("app:Changed(8)"));
    assert!(!changed(take_log()), "the cascade was cut before it");
    send(&mut runtime, Addr::App(Msg::Look));
    assert!(changed(take_log()));
}

/// Invariant: An answer to an ask of a scope a lock has dropped reaches nothing in the scope built after it, though that one waits for an answer of its own; what the part outside the scope asked is answered across the lock.
/// Regression: The new scope's asks are numbered as the old one's were, so a late answer is taken for the new scope's; or the outside part's asks are the scope's, so the lock drops them.
/// Owner: runtime
#[test]
fn a_late_answer_reaches_no_scope_but_the_one_that_asked() {
    let mut runtime = started(Starter::new());
    send(&mut runtime, Addr::Outside(Msg::Open));
    let outside = asked(&send(&mut runtime, Addr::Outside(Msg::Ask)));
    let old = asked(&send(&mut runtime, Addr::App(Msg::Ask)));
    send(
        &mut runtime,
        Addr::App(Msg::Lock(Lock {
            seal: false,
            idle: false,
        })),
    );
    assert_eq!(runtime.phase(), Phase::Running);
    let new = asked(&send(&mut runtime, Addr::App(Msg::Ask)));
    take_log();

    runtime.event(Event::Answer(old[0], Answer::Memory(Some(1))));
    assert_eq!(take_log(), Vec::<String>::new(), "the old scope's");
    runtime.event(Event::Answer(new[0], Answer::Memory(Some(2))));
    assert_eq!(take_log(), ["app:Mem(3, Some(2))"]);
    runtime.event(Event::Answer(outside[0], Answer::Memory(Some(3))));
    assert_eq!(take_log(), ["outside:Mem(4, Some(3))"]);
}

/// Invariant: While the scope is locking, its asks are still carried, a job it starts that is not a seal never runs, and an answer is delivered only to the part outside the scope.
/// Regression: Delivering a scope's answer after the hide puts a secret back on the screen; dropping the outside part's answer loses what the Starter asked.
/// Owner: runtime
#[test]
fn a_scope_that_is_locking_gets_only_what_serves_the_lock() {
    let mut runtime = started(Starter::new());
    let outside = asked(&send(&mut runtime, Addr::Outside(Msg::Ask)));
    send(&mut runtime, Addr::Outside(Msg::Open));
    let inside = asked(&send(&mut runtime, Addr::App(Msg::Ask)));
    locking(&mut runtime);

    let more = asked(&send(&mut runtime, Addr::App(Msg::Ask)));
    assert_eq!(more.len(), 1, "the ask is carried");
    send(&mut runtime, Addr::App(Msg::Job));
    assert_eq!(JOBS_RUN.get(), 0, "the job is not run");

    runtime.event(Event::Answer(inside[0], Answer::Memory(Some(1))));
    assert_eq!(take_log(), Vec::<String>::new());
    runtime.event(Event::Answer(outside[0], Answer::Memory(Some(2))));
    assert_eq!(take_log(), ["outside:Mem(4, Some(2))"]);
}

/// Invariant: From the moment a Lock is asked, while its seal still runs, a hide stands, so what a page draws with no eye to close (the rolls and words of a key being made) is off the screen; where the lock stops the hide falls again with no press, unless the app still asks for one.
/// Regression: During a seal a Lock left on screen the secrets a page has no eye for, which stayed drawn until the seal ended (main 6305debeb).
/// Owner: runtime
#[test]
fn a_hide_stands_from_the_lock_asked_until_it_is_over_or_stops() {
    let mut runtime = started(Device::new());
    assert!(!runtime.facts.facts.hiding);
    locking(&mut runtime);
    assert!(runtime.facts.facts.hiding, "the seal runs");
    answer_close(&mut runtime, vaults::Closed::Stopped);
    assert_eq!(runtime.phase(), Phase::Running);
    assert!(!runtime.facts.facts.hiding, "the lock stopped");

    send(&mut runtime, Addr::App(Msg::Hiding(true)));
    locking(&mut runtime);
    answer_close(&mut runtime, vaults::Closed::Stopped);
    assert!(runtime.facts.facts.hiding, "the app still asks for it");
    send(&mut runtime, Addr::App(Msg::Hiding(false)));
    assert!(!runtime.facts.facts.hiding);
}

/// Invariant: While the scope is locking, the session's answers to its entropy asks are still delivered, so the pool the seals draw from keeps refilling.
/// Regression: The session's refill answers were dropped during a lock, so the pool only shrank and the fifth changed vault's seal waited a minute and lost its changes.
/// Owner: runtime
#[test]
fn the_sessions_entropy_answers_are_delivered_while_the_scope_is_locking() {
    use faraday_port::bytes::{Entropy, EntropyBytes, EntropySource};
    let mut runtime = started(Device::new());
    let session: Vec<AskId> = send(&mut runtime, Addr::Session(Msg::AskEntropy))
        .iter()
        .filter_map(|effect| match effect {
            Effect::Ask(id, Ask::Entropy) => Some(*id),
            _ => None,
        })
        .collect();
    locking(&mut runtime);
    runtime.event(Event::Answer(
        session[0],
        Answer::Entropy(Ok(Entropy {
            bytes: EntropyBytes::new([1; 32]),
            source: EntropySource::Os,
        })),
    ));
    assert_eq!(take_log(), ["session:Entropy(true)"]);
}

/// Invariant: An ask's answer that comes while the scope locks is given to the part once the lock stops, and to no one once the lock goes on, the scope built next included.
/// Regression: A part that asked something just before a Lock that stopped never heard the answer and waited for ever; or the answer set aside outlived the scope that asked.
/// Owner: runtime
#[test]
fn an_answer_that_comes_during_a_lock_is_given_only_if_the_lock_stops() {
    let mut runtime = started(Device::new());
    let ask_then_lock = |runtime: &mut Runtime<Device>| {
        let ids = asked(&send(runtime, Addr::App(Msg::Ask)));
        locking(runtime);
        runtime.event(Event::Answer(ids[0], Answer::Memory(Some(9))));
        assert_eq!(take_log(), Vec::<String>::new(), "set aside");
    };
    let given = |log: Vec<String>| log.iter().filter(|l| *l == "app:Mem(3, Some(9))").count();

    ask_then_lock(&mut runtime);
    answer_close(&mut runtime, vaults::Closed::Stopped);
    assert_eq!(runtime.phase(), Phase::Running);
    assert_eq!(given(take_log()), 1, "the lock stopped");

    ask_then_lock(&mut runtime);
    answer_close(&mut runtime, vaults::Closed::All);
    assert_eq!(runtime.generation, 2, "the lock went on");
    // A stop is when what was set aside is given: the next scope's gives nothing of the last's.
    locking(&mut runtime);
    answer_close(&mut runtime, vaults::Closed::Stopped);
    assert_eq!(given(take_log()), 0);
}

/// Invariant: No touch and no key does anything while the scope locks; they work again once the lock stops.
/// Regression: Input is read against the last frame through a lock that waits for a seal, so a press on a page the person can no longer see signs or opens something.
/// Owner: runtime
#[test]
fn no_input_does_anything_while_the_scope_locks() {
    use port::event::Key;
    let mut runtime = drawing(draw_two_buttons);
    at(&mut runtime, 1_000);
    let inputs = |runtime: &mut Runtime<Device>, now_ms| {
        let before = ROOT_INPUTS.with(std::cell::Cell::get);
        tap(runtime, 0, now_ms);
        key(runtime, Key::Char('a'), true);
        (presses(), ROOT_INPUTS.with(std::cell::Cell::get) - before)
    };
    locking(&mut runtime);
    assert_eq!(inputs(&mut runtime, 1_100), (0, 0));
    answer_close(&mut runtime, vaults::Closed::Stopped);
    at(&mut runtime, 1_200);
    take_log();
    assert_eq!(inputs(&mut runtime, 1_300), (1, 1));
}

/// Invariant: A camera that starts while the scope locks is the part's running stream once the lock stops, and is turned off by a lock that goes on and by an end.
/// Regression: The held answer was dropped with no `CameraOff`, or given back unregistered, so the camera ran on past the lock with no part holding its stream.
/// Owner: runtime
#[test]
fn a_camera_started_while_a_lock_goes_is_turned_off_or_kept_running() {
    use std::sync::atomic::Ordering;
    let ask_then_lock = || {
        let mut runtime = started(Device::new());
        let id = camera_asked(&send(&mut runtime, Addr::App(Msg::AskCamera)));
        locking(&mut runtime);
        let effects = runtime.event(Event::Answer(id, camera_on(id)));
        assert!(camera_off(&effects).is_none(), "held while the lock goes");
        (runtime, id)
    };

    let (mut runtime, id) = ask_then_lock();
    answer_close(&mut runtime, vaults::Closed::Stopped);
    assert!(take_log().iter().any(|l| l == "app:Camera(true)"));
    assert!(camera_fact_reaches(&mut runtime, id), "its stream runs");

    let (mut runtime, id) = ask_then_lock();
    let effects = answer_close(&mut runtime, vaults::Closed::All);
    assert!(camera_off(&effects).is_some(), "the lock turns it off");
    assert!(!take_log().iter().any(|l| l.contains("Camera(")));
    assert!(!camera_fact_reaches(&mut runtime, id));

    // It answers while an end waits for a job: no part hears of it, and it is turned off.
    let mut runtime = started_on_threads();
    let id = camera_asked(&send(&mut runtime, Addr::App(Msg::AskCamera)));
    send(&mut runtime, Addr::App(Msg::HoldDeaf(1)));
    send(&mut runtime, Addr::App(Msg::End(End::PowerOff)));
    assert_eq!(runtime.phase(), Phase::Ending);
    let effects = runtime.event(Event::Answer(id, camera_on(id)));
    DEAF_RETURNS[1].store(true, Ordering::Release);
    assert!(camera_off(&effects).is_some(), "the end turns it off");
}

/// Invariant: A Close the vault owner answers as stopped ends the lock where it stands: the scope runs on, nothing is carried, wiped or kept, every part is told, and the next Lock runs the whole order.
/// Regression: A vault that could not be sealed was let go and the lock wiped its changes; or a stopped lock left the scope in Locking, deaf to input, for ever.
/// Owner: runtime
#[test]
fn a_close_answered_as_stopped_leaves_the_scope_running_and_unwiped() {
    let mut runtime = device_that_ends_its_process();
    locking(&mut runtime);
    let effects = answer_close(&mut runtime, vaults::Closed::Stopped);
    let log = take_log();
    assert_eq!(runtime.phase(), Phase::Running);
    assert!(keep_asked(effects).is_none());
    assert!(runtime.tops.app.is_some() && runtime.tops.session.is_some());
    assert!(log.iter().any(|l| l == "session:notice LockStopped"));
    assert!(log.iter().any(|l| l == "app:notice LockStopped"));
    assert!(
        !log.iter()
            .any(|l| l.ends_with(":carry") || l.ends_with(":at_lock"))
    );

    // Nothing is left half done: the next Lock is the whole order.
    let effects = send(
        &mut runtime,
        Addr::App(Msg::Lock(Lock {
            seal: true,
            idle: false,
        })),
    );
    assert!(keep_asked(effects).is_some());
    assert!(runtime.tops.app.is_none());
}

fn started_on_threads() -> Runtime<Device> {
    let mut runtime = Runtime::new(Device::new(), Arc::new(NoWake), Workers::Threads);
    runtime.frame.skip = true;
    runtime.event(start_event());
    take_log();
    runtime
}

/// Waits until `done` holds, and fails after 30 seconds: the bound is for a test that is broken,
/// never what a passing one waits for.
fn wait_until(mut done: impl FnMut() -> bool) {
    let began = std::time::Instant::now();
    while !done() {
        assert!(began.elapsed().as_secs() < 30, "what was waited for came");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

/// Handles what the lanes answer until `done` holds.
fn woken_until(runtime: &mut Runtime<Device>, done: impl Fn(&Runtime<Device>) -> bool) {
    wait_until(|| {
        let come = done(runtime);
        if !come {
            runtime.woken();
        }
        come
    });
}

/// Invariant: A job's answer reaches the top state that started it as the next event, the same on the root's thread and on a lane.
/// Regression: An inline arm that answers in another order than the lanes, or a lane whose answer goes to no one, makes a tour render other than the device runs.
/// Owner: runtime
#[test]
fn a_job_answers_the_scope_that_started_it_inline_and_on_a_lane() {
    let mut inline = started(Device::new());
    send(&mut inline, Addr::App(Msg::Job));
    let on_inline = take_log();
    assert_eq!(on_inline.first().map(String::as_str), Some("app:Fan"));

    let mut threads = started_on_threads();
    send(&mut threads, Addr::App(Msg::Job));
    woken_until(&mut threads, |_| LOG.with(|log| !log.borrow().is_empty()));
    assert_eq!(take_log(), on_inline);
}

/// Invariant: A job's answer of a generation that is neither 0 nor the built scope's is dropped unread, and what it carries wipes as it drops.
/// Regression: A runtime that delivers a stale scope's answer hands a locked scope's job output to the scope built after it (R15).
/// Owner: runtime
#[test]
fn a_job_answer_of_another_scope_is_dropped() {
    use crate::pool::{Answered, JobId};
    use crate::queue::Part;
    let mut runtime = started(Device::new());
    let generation = runtime.generation;
    let answer = |generation: u32| Answered {
        id: JobId { generation, n: 9 },
        part: Part::App,
        seal: false,
        message: Box::new(Addr::<Device>::App(Msg::Fan)),
    };
    runtime.settle_with(|runtime| runtime.job_answered(answer(generation + 4)));
    assert_eq!(take_log(), Vec::<String>::new());
    runtime.settle_with(|runtime| runtime.job_answered(answer(generation)));
    assert_eq!(take_log().first().map(String::as_str), Some("app:Fan"));
}

/// Invariant: A job asked to stop sees the stop, and an answer it returns is handled as any answer; a job not yet started is dropped and answers nothing.
/// Regression: A stop that sets no flag leaves a long job running to its end; one that leaves the queued job in place answers a screen that asked for nothing.
/// Owner: runtime
#[test]
fn stopping_a_job_stops_it_and_a_queued_one_never_answers() {
    let mut runtime = started_on_threads();
    send(&mut runtime, Addr::App(Msg::Hold));
    send(&mut runtime, Addr::App(Msg::Hold));
    woken_until(&mut runtime, |runtime| {
        runtime.pool.running().iter().any(|r| r.done == 2)
    });
    let running = runtime.pool.running();
    assert_eq!((running.len(), running[0].done, running[0].of), (1, 2, 5));
    send(&mut runtime, Addr::App(Msg::Stop));
    woken_until(&mut runtime, |_| LOG.with(|log| !log.borrow().is_empty()));
    assert_eq!(take_log(), ["app:Held(1)"]);
    // A lane that returned takes its next job at once, so one still queued would run now.
    assert!(runtime.pool.running().is_empty());
}

/// Invariant: Of the jobs a lock found, the one running never answers its part, whenever it returns, and the one queued never runs, also where the lock stopped.
/// Regression: A make running when Lock was pressed answered after the lock stopped and the person's next Create, so the vault kept was the old press's file under the new press's name; or a queued Unlock ran after an idle lock stopped and opened its vault on a device left alone.
/// Owner: runtime
#[test]
fn no_job_a_lock_found_answers_after_the_lock_stops() {
    let mut runtime = started_on_threads();
    send(&mut runtime, Addr::App(Msg::Hold));
    send(&mut runtime, Addr::App(Msg::Job));
    locking(&mut runtime);
    answer_close(&mut runtime, vaults::Closed::Stopped);
    assert_eq!(runtime.phase(), Phase::Running);
    woken_until(&mut runtime, |runtime| runtime.pool.running().is_empty());
    let log = take_log();
    assert!(!log.iter().any(|l| l.starts_with("app:Held")), "{log:?}");
    assert!(!log.contains(&"app:Fan".to_string()), "{log:?}");
}

/// Invariant: A lock waits for a seal under way, and goes on without it once it has run five minutes: the vault owner is given a second `Close`, and the scope is wiped. A seal that stays away with no lock asked for begins one itself, which keeps the files and gives up a mode still asked for.
/// Regression: A seal that never finished kept the device open, its keys in memory, for as long as it was powered (main 396702389); or the lock it began took the mode a Lock sheet still asked about, and wiped the files.
/// Owner: runtime
#[test]
fn a_lock_goes_on_without_a_seal_that_never_returns() {
    use std::sync::atomic::Ordering;
    const MINUTE: u64 = 60_000;
    let time = |runtime: &mut Runtime<Device>, now_ms: u64| {
        runtime.event(Event::Time(Time {
            now_ms,
            unix_secs: now_ms / 1000,
        }))
    };
    for asked in [true, false] {
        SEAL_RETURNS.store(false, Ordering::Release);
        let mut runtime = started_on_threads();
        runtime.facts.facts.abilities.lock_ends_process = true;
        send(&mut runtime, Addr::Vaults(Msg::HoldSeal));
        BOXES.set(true);
        ASKED_MODE.set((!asked).then_some(2));
        if asked {
            let lock = Lock {
                seal: true,
                idle: false,
            };
            assert!(keep_asked(send(&mut runtime, Addr::App(Msg::Lock(lock)))).is_none());
        }
        assert!(keep_asked(time(&mut runtime, 5 * MINUTE)).is_none());
        assert!(
            runtime.tops.app.is_some(),
            "under the limit nothing is let go"
        );
        let mut kept = keep_asked(time(&mut runtime, 5 * MINUTE + 1));
        if !asked {
            assert!(kept.is_none() && runtime.phase() == Phase::Locking);
            kept = keep_asked(time(&mut runtime, 5 * MINUTE + 1000));
        }
        let crossed = kept.map(|(_, carry)| crossed(&carry));
        let all = (1, 1, vec!["test.token".to_string()]);
        assert_eq!(crossed, Some(all), "the lock went on, asked: {asked}");
        assert_eq!(CLOSES_HELD.take(), Some(2));
        assert!(runtime.tops.app.is_none() && runtime.tops.vaults.is_none());
        // The lane left to the seal ends with the test.
        SEAL_RETURNS.store(true, Ordering::Release);
    }
}

/// Invariant: A camera fact reaches the root only from the running stream: not from another one, and not once the running one ended or was turned off.
/// Regression: A frame of a stopped stream reaching a feature shows a camera the person turned off, and its bytes outlive it.
/// Owner: runtime
#[test]
fn a_camera_fact_of_another_stream_is_dropped() {
    let mut runtime = started(Device::new());
    let (first, _) = camera_started(&mut runtime);
    let other = AskId {
        n: first.n + 7,
        ..first
    };
    assert!(!camera_fact_reaches(&mut runtime, other));
    assert!(camera_fact_reaches(&mut runtime, first), "it ends");
    assert!(!camera_fact_reaches(&mut runtime, first), "ended");

    let (second, _) = camera_started(&mut runtime);
    send(&mut runtime, Addr::App(Msg::CameraOff));
    assert!(!camera_fact_reaches(&mut runtime, second), "turned off");
}

fn plus_one(input: u32) -> u32 {
    input + 1
}

fn exit_of(effects: &[Effect]) -> Option<&port::Exit> {
    effects.iter().find_map(|effect| match effect {
        Effect::Order(Order::Exit(exit)) => Some(exit),
        _ => None,
    })
}

fn keep_asked(effects: Vec<Effect>) -> Option<(AskId, port::storage::Carry)> {
    effects.into_iter().find_map(|effect| match effect {
        Effect::Ask(id, Ask::Keep(carry)) => Some((id, carry)),
        _ => None,
    })
}

/// What a carry holds: how many files from the stick and for it, and its entries by name, sorted.
fn crossed(carry: &port::storage::Carry) -> (usize, usize, Vec<String>) {
    let mut names: Vec<String> = carry
        .kept
        .iter()
        .map(|(name, _)| name.as_str().to_string())
        .collect();
    names.sort();
    (carry.inbox.len(), carry.outbox.len(), names)
}

fn device_that_ends_its_process() -> Runtime<Device> {
    let mut runtime = started(Device::new());
    runtime.facts.facts.abilities.lock_ends_process = true;
    runtime
}

/// Invariant: A lock runs hide, carry and wipe in that order, asks the adapter to keep the carry, and the process ends with the lock's exit only once the keep is answered; the next process starts from what was carried.
/// Regression: A lock that wipes before it carries loses what the next scope needs; one that exits before the keep is answered loses the carry; one whose carry is not read at the next start rebuilds an empty scope; one that hides after the seal leaves a secret on show for as long as the seal runs (main 502c1fadb, db9a171b1).
/// Owner: runtime
#[test]
fn a_lock_runs_its_order_and_the_process_ends_with_the_lock_after_the_keep() {
    let mut runtime = device_that_ends_its_process();
    let lock = Lock {
        seal: true,
        idle: false,
    };
    let effects = send(&mut runtime, Addr::App(Msg::Lock(lock)));
    let log = take_log();
    let at = |what: &str| {
        log.iter()
            .position(|line| line == what)
            .unwrap_or_else(|| panic!("{what} in {log:?}"))
    };
    assert!(at("session:hide") < at("vaults:Given, settings seen seal=true"));
    assert!(at("vaults:Given, settings seen seal=true") < at("settings:carry"));
    assert!(at("app:carry") < at("settings:at_lock"));
    assert_eq!(runtime.phase(), Phase::Locking);
    assert!(exit_of(&effects).is_none());
    let (id, carry) = keep_asked(effects).expect("the keep is asked");
    assert_eq!(carry.kept.len(), 1);
    assert!(runtime.tops.app.is_none() && runtime.tops.session.is_none());

    let effects = runtime.event(Event::Answer(id, Answer::Kept(Ok(()))));
    assert!(matches!(exit_of(&effects), Some(port::Exit::Lock)));
    assert_eq!(runtime.phase(), Phase::Ended);
    assert!(runtime.event(Event::CloseAsked).is_empty());

    // The next process: its `Start` brings the carry.
    let mut next = Runtime::new(Device::new(), Arc::new(NoWake), Workers::Inline);
    next.frame.skip = true;
    let Event::Start(mut start) = start_event() else {
        return;
    };
    start.carried = Some(carry);
    take_log();
    next.event(Event::Start(start));
    assert!(take_log().contains(&"app:carried 7".to_string()));
    assert_eq!(next.started, faraday_kernel::Started::Lock);
}

/// Invariant: A lock that does not end the process drops the scope, tells the adapters with `Exit::Reset` of the dropped generation before the next scope's first effect, and builds the next scope from the carry in hand with no keep.
/// Regression: An in-process lock that asks `Keep` hands the Inbox to an adapter for nothing; one that sends `Reset` after the next scope's asks lets an adapter drop the new scope's asks.
/// Owner: runtime
#[test]
fn an_in_process_lock_resets_the_adapters_and_rebuilds_from_the_carry() {
    let mut runtime = started(Device::new());
    let before = runtime.generation;
    let effects = send(
        &mut runtime,
        Addr::App(Msg::Lock(Lock {
            seal: false,
            idle: true,
        })),
    );
    assert!(matches!(
        exit_of(&effects),
        Some(port::Exit::Reset(generation)) if *generation == before
    ));
    assert!(keep_asked(effects).is_none());
    assert_eq!(runtime.phase(), Phase::Running);
    assert_eq!(runtime.generation, before + 1);
    assert_eq!(runtime.started, faraday_kernel::Started::Lock);
    assert!(take_log().contains(&"app:carried 7".to_string()));
}

/// Invariant: Every part's `carry` is told whether the lock it carries for is the idle timer's, and only then.
/// Regression: The idle lock was told to no part, so a press waiting through a lock (a "Lock and write") survived a lock nobody pressed.
/// Owner: runtime
#[test]
fn a_part_is_told_when_the_lock_it_carries_for_is_the_idle_timers() {
    for idle in [false, true] {
        let mut runtime = started(Device::new());
        take_log();
        send(
            &mut runtime,
            Addr::App(Msg::Lock(Lock { seal: false, idle })),
        );
        let told = take_log().contains(&"app:carry idle".to_string());
        assert_eq!(told, idle, "idle: {idle}");
    }
}

/// Invariant: A lock whose seals are done still waits for a job that is running: the scope stands until the job has returned, its answer is delivered to no one, and the lock then finishes.
/// Regression: A lock that finishes before the job returns leaves a signing job's copy of the keys live; one that delivers the answer puts a stopped job's result on a screen the lock ended.
/// Owner: runtime
#[test]
fn a_lock_waits_for_a_running_job_and_delivers_no_answer_after_it() {
    use std::sync::atomic::Ordering;
    let mut runtime = started_on_threads();
    send(&mut runtime, Addr::App(Msg::HoldDeaf(0)));
    send(
        &mut runtime,
        Addr::App(Msg::Lock(Lock {
            seal: true,
            idle: false,
        })),
    );
    runtime.woken();
    assert_eq!(runtime.phase(), Phase::Locking, "the job still runs");
    assert_eq!(runtime.generation, 1);
    DEAF_RETURNS[0].store(true, Ordering::Release);
    woken_until(&mut runtime, |runtime| runtime.phase() == Phase::Running);
    assert_eq!(runtime.generation, 2);
    assert!(!take_log().iter().any(|line| line.contains("Held")));
}

/// Invariant: A camera running at a lock is turned off before the seal is waited for, and no fact of it reaches the root afterwards.
/// Regression: A frame of the camera that arrives after the hide puts a code on screen the lock took off.
/// Owner: runtime
#[test]
fn no_camera_frame_comes_after_the_lock_turns_the_camera_off() {
    let mut runtime = started(Device::new());
    let (stream, _) = camera_started(&mut runtime);
    let effects = locking(&mut runtime);
    assert!(camera_off(&effects).is_some());
    assert!(!camera_fact_reaches(&mut runtime, stream));
}

/// Invariant: An end seals nothing and keeps nothing: it hides, wipes, asks the adapter to forget what it holds where the process ends, and exits with the end asked for; where nothing is held it exits at once.
/// Regression: An end that seals writes a vault the person chose to power off without; one that exits before the forget leaves a carry file in the RAM directory.
/// Owner: runtime
#[test]
fn an_end_runs_without_a_seal_and_forgets_the_carry_before_it_exits() {
    let mut runtime = device_that_ends_its_process();
    let effects = send(&mut runtime, Addr::App(Msg::End(End::PowerOff)));
    let log = take_log();
    assert!(log.contains(&"app:at_lock".to_string()));
    assert!(!log.iter().any(|line| line.starts_with("vaults:Given")));
    assert!(!log.iter().any(|line| line.ends_with(":carry")));
    assert!(exit_of(&effects).is_none());
    let forget = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::Ask(id, Ask::Forget) => Some(*id),
            _ => None,
        })
        .expect("the forget is asked");
    let effects = runtime.event(Event::Answer(forget, Answer::Forgotten(Ok(()))));
    assert!(matches!(exit_of(&effects), Some(port::Exit::End)));
    assert_eq!(runtime.phase(), Phase::Ended);

    let mut restart = started(Device::new());
    let effects = send(&mut restart, Addr::App(Msg::End(End::RestartComputer)));
    assert!(matches!(
        exit_of(&effects),
        Some(port::Exit::RestartComputer)
    ));
}

/// Invariant: When the keep fails the process ends, unless the carry holds an only copy: then the scope is built again in the process from the carry handed back, marked rebuilt; an answer that is not a keep's loses the carry and the rebuilt scope puts up a note.
/// Regression: A failed keep that always ends the process loses a key waiting for its backup; one that always rebuilds keeps a process that cannot write a stick (main 0b5a4d79c).
/// Owner: runtime
#[test]
fn a_failed_keep_ends_the_process_unless_an_only_copy_is_held() {
    let fails = |runtime: &mut Runtime<Device>| {
        let effects = send(
            runtime,
            Addr::App(Msg::Lock(Lock {
                seal: true,
                idle: false,
            })),
        );
        let (id, carry) = keep_asked(effects).expect("the keep is asked");
        runtime.event(Event::Answer(
            id,
            Answer::Kept(Err((port::Failure::Adapter, carry))),
        ))
    };
    let mut plain = device_that_ends_its_process();
    let effects = fails(&mut plain);
    assert!(matches!(exit_of(&effects), Some(port::Exit::Lock)));

    let mut held = device_that_ends_its_process();
    send(&mut held, Addr::Session(Msg::Hold1));
    take_log();
    let effects = fails(&mut held);
    assert!(matches!(exit_of(&effects), Some(port::Exit::Reset(1))));
    assert_eq!(held.phase(), Phase::Running);
    assert_eq!(held.started, faraday_kernel::Started::Rebuilt);
    assert!(take_log().contains(&"app:carried 7".to_string()));

    let mut lost = device_that_ends_its_process();
    send(&mut lost, Addr::Session(Msg::Hold1));
    let effects = send(
        &mut lost,
        Addr::App(Msg::Lock(Lock {
            seal: true,
            idle: false,
        })),
    );
    let (id, _carry) = keep_asked(effects).expect("the keep is asked");
    lost.event(Event::Answer(id, Answer::Memory(None)));
    assert_eq!(lost.started, faraday_kernel::Started::Rebuilt);
    assert!(lost.notes.up(lost.clock.now_ms).is_some());
    assert!(!take_log().contains(&"app:carried 7".to_string()));
}

/// Invariant: The Starter's Quit from inside the scope closes the scope alone: no seal, no forget, `Exit::Reset`, the phase Closed, and the part outside the scope is told it was left and keeps its state.
/// Regression: A Close that ends the process takes the Starter down with its Demo; one that wipes the Starter's own part loses its page.
/// Owner: runtime
#[test]
fn the_starters_close_drops_the_scope_and_leaves_the_part_outside() {
    let mut runtime = started(Starter::new());
    send(&mut runtime, Addr::Outside(Msg::Open));
    take_log();
    let effects = send(&mut runtime, Addr::App(Msg::End(End::Quit)));
    let log = take_log();
    assert!(matches!(exit_of(&effects), Some(port::Exit::Reset(1))));
    assert_eq!(runtime.phase(), Phase::Closed);
    assert!(runtime.tops.app.is_none());
    assert!(runtime.tops.outside.is_some() && runtime.tops.settings.is_some());
    assert!(log.contains(&"outside:notice Left".to_string()));
    assert!(!log.contains(&"outside:at_lock".to_string()));
    assert!(!log.iter().any(|line| line.starts_with("vaults:Given")));
}

/// Invariant: A lock and an end empty the memo, and the log is dropped with them; the log keeps the kind of every message and the message itself only where it is public.
/// Regression: A memo that outlives a lock hands a value of the old scope to the next; a log that keeps a withheld message keeps a secret.
/// Owner: runtime
#[test]
fn the_memo_is_empty_after_a_lock_and_an_end_and_the_log_holds_only_public_messages() {
    use faraday_kernel::Slot;
    let slot = Slot("test.memo");
    // The same key with another input: an entry still kept answers with its old value (and a
    // debug build refuses it), an empty memo fills from the input.
    let get =
        |runtime: &Runtime<Device>, input: u32| *runtime.memo.get(slot, 1_u32, input, plus_one);

    let mut runtime = started(Device::new());
    runtime.log(true);
    send(&mut runtime, Addr::App(Msg::Look));
    send(&mut runtime, Addr::App(Msg::Fan));
    let lines: Vec<(String, Option<String>)> = runtime
        .log_lines()
        .map(|line| (line.kind.clone(), line.public.clone()))
        .collect();
    assert!(lines.contains(&("test.msg".to_string(), Some("\"look\"".to_string()))));
    assert!(lines.contains(&("test.msg".to_string(), None)));

    assert_eq!(get(&runtime, 1), 2);
    send(
        &mut runtime,
        Addr::App(Msg::Lock(Lock {
            seal: false,
            idle: false,
        })),
    );
    assert!(runtime.log_lines().all(|line| line.generation == 2));
    assert_eq!(get(&runtime, 5), 6);

    runtime.log(true);
    send(&mut runtime, Addr::App(Msg::Look));
    send(&mut runtime, Addr::App(Msg::End(End::PowerOff)));
    assert_eq!(runtime.log_lines().count(), 0);
    assert_eq!(get(&runtime, 9), 10);
}

// What a person sees of the frame: a scrolled region's bar, a hold, a sheet's frost. The root
// draws what the test sets (`DRAW`) on a display of 360 by 480.

const PAGE: faraday_atoms::Anchor = faraday_atoms::Anchor {
    scope: "test",
    n: 1,
};
const SHEET: faraday_atoms::Anchor = faraday_atoms::Anchor {
    scope: "test",
    n: 2,
};
const REGION: faraday_atoms::Anchor = faraday_atoms::Anchor {
    scope: "test",
    n: 3,
};
const HOLD: faraday_atoms::Anchor = faraday_atoms::Anchor {
    scope: "test",
    n: 4,
};

fn draw_region(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    ui.set_page(PAGE);
    let view = faraday_draw::geom::Rect::new(0, 0, 200, 200);
    ui.region(faraday_atoms::region::Region::new(REGION, view), |_| {
        400.0_f32
    });
}

/// A sheet over the page with a region taller than it shows, while `ROOM` is 1.
fn draw_scrolled_sheet(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    ui.set_page(PAGE);
    if ROOM.get() != 1 {
        return;
    }
    ui.add_sheet(SHEET);
    ui.layer += 1;
    let view = faraday_draw::geom::Rect::new(0, 0, 200, 200);
    ui.region(faraday_atoms::region::Region::new(REGION, view), |_| {
        400.0_f32
    });
}

/// A sheet over the page whose region holds a scroll of `ROOM` units past its view.
fn draw_sheet_of_room(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    ui.set_page(PAGE);
    ui.add_sheet(SHEET);
    ui.layer += 1;
    let view = faraday_draw::geom::Rect::new(0, 0, 200, 200);
    ui.region(faraday_atoms::region::Region::new(REGION, view), |_| {
        f32::from(ROOM.get())
    });
}

/// Two controls on the page, one a hiding press.
fn draw_two_buttons(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    ui.set_page(PAGE);
    ui.press_box(10.0, 10.0, 100.0, 60.0, Press(true));
    ui.press_box(10.0, 200.0, 100.0, 60.0, Press(false));
}

/// A control on the page, and from the fifth second a sheet over it that takes it out of reach.
fn draw_button_then_sheet(view: &View<'_>, ui: &mut Ui<'_, Press>) {
    draw_two_buttons(view, ui);
    if view.clock.now_ms >= 5_000 {
        ui.clear_hits();
        ui.backdrop(SHEET);
        ui.add_sheet(SHEET);
        ui.layer += 1;
        ui.press_box(10.0, 400.0, 100.0, 60.0, Press(false));
    }
}

/// Two controls on the page, and from the fifth second a menu over them, its two items the same
/// presses.
fn draw_buttons_then_menu(view: &View<'_>, ui: &mut Ui<'_, Press>) {
    draw_two_buttons(view, ui);
    if view.clock.now_ms >= 5_000 {
        ui.clear_hits();
        ui.layer += 1;
        ui.press_box(10.0, 300.0, 100.0, 48.0, Press(true));
        ui.press_box(10.0, 348.0, 100.0, 48.0, Press(false));
        ui.menu_close(faraday_atoms::Close::Press(Press(false)));
    }
}

/// A button, then a hold under it.
fn draw_button_and_hold(view: &View<'_>, ui: &mut Ui<'_, Press>) {
    draw_hold(view, ui);
    ui.press_box(10.0, 400.0, 100.0, 60.0, Press(true));
}

fn draw_hold(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    ui.set_page(PAGE);
    let model = faraday_atoms::hold::HoldModel {
        label: faraday_atoms::Shown::plain("Erase"),
        tone: faraday_atoms::hold::HoldTone::Error,
        id: HOLD,
        offered: faraday_atoms::Offered::Yes(Press(false)),
    };
    faraday_atoms::hold::draw(&model, ui, (10.0, 10.0, 200.0));
}

/// A sheet over a page, in the scope as it was built at power on only.
fn draw_sheet(view: &View<'_>, ui: &mut Ui<'_, Press>) {
    ui.set_page(PAGE);
    if view.started == faraday_kernel::Started::Power {
        ui.backdrop(SHEET);
        ui.add_sheet(SHEET);
        ui.layer += 1;
    }
}

thread_local! {
    /// The room the page reports, and the room it was last drawn for.
    static ROOM: core::cell::Cell<u16> = const { core::cell::Cell::new(0) };
    static TOLD: core::cell::Cell<u16> = const { core::cell::Cell::new(0) };
}

/// A sheet over a page as wide as the room it was last told: it reports the room, and draws by
/// it from the next pass.
fn draw_told_a_frame_late(view: &View<'_>, ui: &mut Ui<'_, Press>) {
    let width = TOLD.replace(ROOM.get().max(TOLD.get()));
    ui.set_page(PAGE);
    ui.fill(
        0.0,
        0.0,
        100.0 * f32::from(width),
        200.0,
        0.0,
        faraday_tokens::palette::Role::Primary.paint(),
    );
    if ROOM.get() > 0 {
        ui.laid_press(SHEET, faraday_atoms::Laid::Rows(ROOM.get()), Press(false));
    }
    draw_sheet(view, ui);
}

/// The same over a page that shows a secret.
fn draw_sheet_over_secret(view: &View<'_>, ui: &mut Ui<'_, Press>) {
    ui.showing(&faraday_atoms::Shown::secret("abandon"), |_| {});
    draw_sheet(view, ui);
}

fn drawing(draw: Draw) -> Runtime<Device> {
    DRAW.set(Some(draw));
    let mut runtime = Runtime::new(Device::new(), Arc::new(NoWake), Workers::Inline);
    let Event::Start(mut start) = start_event() else {
        panic!("a start");
    };
    start.display.width = 360;
    start.display.height = 480;
    // One pixel to the unit, so the sizes these tests draw and measure are the same in both: 160
    // dpi, and no side under 360 units (F342).
    start.display.dpi = 160;
    runtime.event(Event::Start(start));
    take_log();
    runtime
}

/// The clock at `now_ms`, and a frame drawn at it.
fn at(runtime: &mut Runtime<Device>, now_ms: u64) {
    runtime.frame.wanted = true;
    runtime.event(Event::Time(Time {
        now_ms,
        unix_secs: now_ms / 1000,
    }));
}

fn touch(runtime: &mut Runtime<Device>, at: port::values::Point, phase: port::event::TouchPhase) {
    runtime.event(Event::Input(port::event::Input::Touch { at, phase }));
}

fn pixels(runtime: &mut Runtime<Device>) -> Vec<u8> {
    runtime
        .frame()
        .map(|frame| frame.rgba.to_vec())
        .unwrap_or_default()
}

fn presses() -> usize {
    take_log().iter().filter(|line| *line == "app:Fan").count()
}

/// Invariant: A sheet closed after it was scrolled opens at its top the next time.
/// Regression: The sheet's offset stayed with the runtime, so a reopened sheet could hide its first lines (main c7f92d46c).
/// Owner: runtime
#[test]
fn a_sheet_opens_at_its_top_each_time() {
    let mut runtime = drawing(draw_scrolled_sheet);
    ROOM.set(1);
    at(&mut runtime, 1_000);
    wheel(&mut runtime, 48);
    for i in 1..=60 {
        at(&mut runtime, 1_000 + 16 * i);
    }
    assert!(region_state(&runtime).0 > 0.0, "the sheet scrolls");
    ROOM.set(0);
    at(&mut runtime, 3_000);
    ROOM.set(1);
    at(&mut runtime, 4_000);
    assert_eq!(region_state(&runtime).0, 0.0);
}

/// Invariant: A sheet scrolled down whose content then becomes shorter stands at the new content's end in that same frame.
/// Regression: The sheet kept the scroll of the longer content, so a one-line answer to a long form was off its top and the sheet looked empty.
/// Owner: runtime
#[test]
fn a_sheet_whose_content_shrinks_shows_what_is_left() {
    let mut runtime = drawing(draw_sheet_of_room);
    ROOM.set(400);
    at(&mut runtime, 1_000);
    wheel(&mut runtime, 48);
    for i in 1..=60 {
        at(&mut runtime, 1_000 + 16 * i);
    }
    assert!(region_state(&runtime).0 > 20.0, "the sheet scrolls");
    ROOM.set(20);
    at(&mut runtime, 3_000);
    assert_eq!(region_state(&runtime).0, 20.0);
    ROOM.set(0);
    at(&mut runtime, 4_000);
    assert_eq!(region_state(&runtime).0, 0.0);
}

/// The page `PAGE`, or `REGION` when `TURNED`, each with a region taller than it shows.
fn draw_scrolled_pages(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    ui.set_page(if TURNED.get() { REGION } else { PAGE });
    let view = faraday_draw::geom::Rect::new(0, 0, 200, 200);
    ui.region(faraday_atoms::region::Region::new(REGION, view), |_| {
        400.0_f32
    });
}

/// Invariant: A page left and come back to stands where the person had scrolled it, and the page between them at its own top.
/// Regression: A region's place is dropped at the first frame that does not draw it, as a sheet's is, so Back from a row lands at the top of a long list.
/// Owner: runtime
#[test]
fn a_page_come_back_to_stands_where_it_was_left() {
    let here = |runtime: &Runtime<Device>, page| {
        runtime
            .motion
            .offset_of(&faraday_atoms::ComponentId(page, REGION))
    };
    TURNED.set(false);
    let mut runtime = drawing(draw_scrolled_pages);
    let mut now_ms = 1_000;
    at(&mut runtime, now_ms);
    wheel_over(&mut runtime, &mut now_ms, 48);
    let left = here(&runtime, PAGE);
    assert!(left > 0.0);
    TURNED.set(true);
    at(&mut runtime, now_ms + 1_000);
    at(&mut runtime, now_ms + 2_000);
    assert_eq!(here(&runtime, REGION), 0.0, "the other page at its top");
    TURNED.set(false);
    at(&mut runtime, now_ms + 3_000);
    assert_eq!(here(&runtime, PAGE), left);
}

/// Invariant: A scrolled region shows its scrollbar once its content has moved, keeps asking frames while it shows, and draws it no more after it has faded.
/// Regression: Nothing writes the region's offset and the time it moved, so the overlay bar never shows; or the bar is drawn for ever and the screen never rests.
/// Owner: runtime
#[test]
fn a_scrolled_region_shows_its_bar_after_a_scroll_and_it_fades() {
    use port::values::Pace;
    let mut runtime = drawing(draw_region);
    at(&mut runtime, 1_000);
    let before = pixels(&mut runtime);
    assert_eq!(runtime.frame.pace(), Pace::Rest);
    runtime.event(Event::Input(port::event::Input::Scroll {
        at: port::values::Point { x: 50, y: 50 },
        dx: 0,
        dy: 40,
    }));
    refresh(&mut runtime);
    let shown = pixels(&mut runtime);
    assert_ne!(before, shown, "the scroll draws");
    assert_eq!(runtime.frame.pace(), Pace::Moving);
    at(&mut runtime, 11_000);
    let gone = pixels(&mut runtime);
    assert_ne!(shown, gone, "the bar is gone");
    assert_eq!(runtime.frame.pace(), Pace::Rest);
    at(&mut runtime, 12_000);
    assert_eq!(
        pixels(&mut runtime),
        gone,
        "the page at rest does not change"
    );
}

/// Invariant: A press within 16 units of a scrolled region's right edge takes its scrollbar: on the track it brings the thumb's middle to the press, on the thumb it keeps where the thumb was taken, the page follows the pointer until the lift, and a press elsewhere in the region does not take it.
/// Regression: The grab strip has no caller, so a press at the edge pans or presses and the bar cannot be held; or the bar keeps following after the lift.
/// Owner: runtime
#[test]
fn a_press_at_a_regions_right_edge_holds_the_scrollbar_until_the_lift() {
    use port::event::TouchPhase::{Down, Move, Up};
    use port::values::Point;
    let mut runtime = drawing(draw_region);
    at(&mut runtime, 1_000);
    // On the track below the thumb: the content jumps well on, and the pointer at the top
    // brings it back to the start.
    touch(&mut runtime, Point { x: 195, y: 100 }, Down);
    let (track, _) = region_state(&runtime);
    assert!(track > 20.0, "a press on the track takes the bar: {track}");
    touch(&mut runtime, Point { x: 195, y: 0 }, Move);
    assert!(
        region_state(&runtime).0 < 1.0,
        "the page follows the pointer up"
    );
    touch(&mut runtime, Point { x: 195, y: 0 }, Up);
    // On the thumb: it does not jump to the press, it moves by what the pointer moved.
    touch(&mut runtime, Point { x: 195, y: 14 }, Down);
    assert!(
        region_state(&runtime).0 < 1.0,
        "taken on the thumb where it is"
    );
    touch(&mut runtime, Point { x: 195, y: 24 }, Move);
    let (thumb, _) = region_state(&runtime);
    assert!(
        thumb > 5.0 && thumb < track,
        "moved with the pointer: {thumb}"
    );
    touch(&mut runtime, Point { x: 195, y: 24 }, Up);
    touch(&mut runtime, Point { x: 195, y: 90 }, Move);
    assert_eq!(
        region_state(&runtime).0,
        thumb,
        "after the lift it follows no more"
    );
    // Not in the strip: a drag pans the content as before, the bar is not taken.
    touch(&mut runtime, Point { x: 50, y: 150 }, Down);
    touch(&mut runtime, Point { x: 50, y: 100 }, Move);
    assert!(
        region_state(&runtime).0 > thumb,
        "a drag in the content pans it"
    );
}

/// Invariant: The scrollbar of a region shows in full while the pointer is over its right edge and is gone again when the pointer leaves, though the content never moved.
/// Regression: The bar is drawn only after a scroll, so a person cannot see where to take it.
/// Owner: runtime
#[test]
fn the_bar_shows_while_the_pointer_is_over_the_regions_right_edge() {
    use port::values::Point;
    let mut runtime = drawing(draw_region);
    at(&mut runtime, 1_000);
    let rest = pixels(&mut runtime);
    runtime.event(Event::Input(port::event::Input::Hover(Some(Point {
        x: 195,
        y: 100,
    }))));
    let over = pixels(&mut runtime);
    assert_ne!(over, rest, "the bar is drawn");
    runtime.event(Event::Input(port::event::Input::Hover(Some(Point {
        x: 50,
        y: 100,
    }))));
    assert_eq!(
        pixels(&mut runtime),
        rest,
        "and gone when the pointer leaves"
    );
}

/// A control drawn smaller than a touch, so its target grows past it.
fn draw_small_press(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    ui.set_page(PAGE);
    ui.press(
        faraday_atoms::Shape::new(100.0, 100.0, 10.0, 10.0, 0.0),
        faraday_tokens::palette::Role::OnSurface.paint(),
        Press(false),
    );
}

/// Invariant: A held device's press is placed on a control only where the control is drawn: a press on the control gives its press, one in the target grown round it gives none.
/// Regression: The root placed a held press by the grown target, so a blind device pressing near a target was let in as if it had pressed it.
/// Owner: runtime
#[test]
fn a_held_press_is_placed_on_the_control_as_drawn_never_its_grown_target() {
    let mut runtime = drawing(draw_small_press);
    at(&mut runtime, 1_000);
    let hit = &runtime.hits()[0];
    let (rect, target) = (hit.rect, hit.target);
    assert!(target.w > rect.w, "the target grows past the control");
    let tapped = |x, y| {
        Event::Devices(port::event::DevicesFact::Tapped {
            id: port::devices::InputId(1),
            at: port::values::Point { x, y },
        })
    };
    PRESSED.with(|p| p.borrow_mut().clear());
    runtime.event(tapped(rect.x + rect.w / 2, rect.y + rect.h / 2));
    runtime.event(tapped(target.x + 1, target.y + 1));
    let pressed = PRESSED.with(|p| p.borrow_mut().split_off(0));
    assert_eq!(pressed, vec![Some(Press(false)), None]);
}

/// Invariant: A held device's press and a finger's tap over a sheet none of whose controls is on screen land on nothing: the page's control under the sheet is not pressed.
/// Regression: The top layer is taken from the controls drawn alone, so a sheet with no control on screen reads as the page and a press on it reaches the page's control under it.
/// Owner: runtime
#[test]
fn a_press_over_a_sheet_with_no_control_on_screen_reaches_nothing_under_it() {
    use port::event::TouchPhase::{Down, Up};
    let mut runtime = drawing(draw_sheet_without_a_control);
    at(&mut runtime, 1_000);
    let rect = runtime.hits()[0].rect;
    let on = port::values::Point {
        x: rect.x + rect.w / 2,
        y: rect.y + rect.h / 2,
    };
    PRESSED.with(|p| p.borrow_mut().clear());
    runtime.event(Event::Devices(port::event::DevicesFact::Tapped {
        id: port::devices::InputId(1),
        at: on,
    }));
    assert_eq!(PRESSED.with(|p| p.borrow_mut().split_off(0)), vec![None]);
    take_log();
    touch(&mut runtime, on, Down);
    at(&mut runtime, 1_050);
    touch(&mut runtime, on, Up);
    at(&mut runtime, 1_100);
    assert_eq!(presses(), 0, "the finger lands on the sheet");
}

/// Invariant: A hold sends its press once when it is held to its end, sends nothing when the contact lifts before, and sends nothing more when it lifts after.
/// Regression: A hold that sends on lift fires when let go early; one sent at its end and again at the lift fires twice.
/// Owner: runtime
#[test]
fn a_hold_sends_its_press_once_when_held_to_its_end_and_never_when_let_go_early() {
    use port::event::TouchPhase::{Down, Up};
    let mut runtime = drawing(draw_hold);
    at(&mut runtime, 1_000);
    let rect = runtime.hits()[0].rect;
    let on = port::values::Point {
        x: rect.x + rect.w / 2,
        y: rect.y + rect.h / 2,
    };
    take_log();
    touch(&mut runtime, on, Down);
    at(&mut runtime, 1_050);
    touch(&mut runtime, on, Up);
    at(&mut runtime, 20_000);
    assert_eq!(presses(), 0, "let go early");

    touch(&mut runtime, on, Down);
    at(&mut runtime, 20_050);
    assert_eq!(presses(), 0, "not yet");
    at(&mut runtime, 30_000);
    at(&mut runtime, 30_020);
    assert_eq!(presses(), 1, "held to its end");
    at(&mut runtime, 40_000);
    touch(&mut runtime, on, Up);
    assert_eq!(presses(), 0, "once for the contact");
}

/// A hold, and once its own press has been handled a page that lays a fact.
fn draw_hold_then_fact(view: &View<'_>, ui: &mut Ui<'_, Press>) {
    draw_hold(view, ui);
    if LENT.with(|l| l.borrow().contains(&("Fan", true))) {
        ui.laid_press(SHEET, faraday_atoms::Laid::Rows(1), Press(false));
    }
}

/// Invariant: A fact first laid by the page a completed hold's press leads to is sent in the event that completed the hold, and a hold that changes no fact draws two frames.
/// Regression: The frame after a completed hold was drawn as the settling frame, so what it laid was not sent, and debug builds stopped on "layout settles in one frame".
/// Owner: runtime
#[test]
fn a_fact_the_page_after_a_hold_lays_is_sent_with_the_hold() {
    use port::event::TouchPhase::Down;
    for (draw, handled) in [(draw_hold as Draw, 1), (draw_hold_then_fact as Draw, 2)] {
        LENT.with(|l| l.borrow_mut().clear());
        let mut runtime = drawing(draw);
        at(&mut runtime, 1_000);
        let rect = runtime.hits()[0].rect;
        let on = port::values::Point {
            x: rect.x + rect.w / 2,
            y: rect.y + rect.h / 2,
        };
        touch(&mut runtime, on, Down);
        at(&mut runtime, 1_050);
        at(&mut runtime, 30_000);
        assert_eq!(presses(), 0, "not yet");
        let drawn = runtime.frame.canvas_seen().drawn;
        at(&mut runtime, 30_020);
        assert_eq!(presses(), handled, "the hold's press and the fact's");
        // The frame that finds the hold full, the one its press leads to and, where that one
        // laid a fact, the one the fact leads to.
        assert_eq!(
            runtime.frame.canvas_seen().drawn - drawn,
            1 + handled as u64
        );
    }
}

thread_local! {
    /// What stands under the finger in `draw_hold_replaced`: 0 the hold, 1 another control's hold
    /// in its place, 2 the hold with a sheet over it that has a control of its own.
    static REPLACED: core::cell::Cell<u32> = const { core::cell::Cell::new(0) };
}

/// The hold of `draw_hold`, or what `REPLACED` puts in its place.
fn draw_hold_replaced(view: &View<'_>, ui: &mut Ui<'_, Press>) {
    if REPLACED.get() != 1 {
        draw_hold(view, ui);
    } else {
        ui.set_page(PAGE);
        let model = faraday_atoms::hold::HoldModel {
            label: faraday_atoms::Shown::plain("Erase"),
            tone: faraday_atoms::hold::HoldTone::Error,
            id: HOLD,
            offered: faraday_atoms::Offered::Yes(Press(true)),
        };
        faraday_atoms::hold::draw(&model, ui, (10.0, 10.0, 200.0));
    }
    if REPLACED.get() == 2 {
        ui.backdrop(SHEET);
        ui.add_sheet(SHEET);
        ui.layer += 1;
        ui.press_box(10.0, 400.0, 100.0, 60.0, Press(true));
    }
}

/// Invariant: A hold sends nothing once another control's hold stands in its place under the finger, a sheet has come over it, or the device locked, also where it was already drawn full.
/// Regression: The press sent at the hold's end is taken from what is under the finger then, or is kept from the frame that drew it full, so a person who held one thing erases or signs another.
/// Owner: runtime
#[test]
fn a_hold_sends_nothing_once_its_control_is_replaced_covered_or_locked() {
    use port::event::TouchPhase::Down;
    for full in [false, true] {
        for what in ["replaced", "covered", "locked"] {
            REPLACED.set(0);
            let mut runtime = drawing(draw_hold_replaced);
            at(&mut runtime, 1_000);
            let rect = runtime.hits()[0].rect;
            let on = port::values::Point {
                x: rect.x + rect.w / 2,
                y: rect.y + rect.h / 2,
            };
            touch(&mut runtime, on, Down);
            at(&mut runtime, 1_050);
            if full {
                at(&mut runtime, 30_000);
            }
            assert_eq!(presses(), 0);
            match what {
                "replaced" => REPLACED.set(1),
                "covered" => REPLACED.set(2),
                _ => {
                    send(
                        &mut runtime,
                        Addr::App(Msg::Lock(Lock {
                            seal: false,
                            idle: true,
                        })),
                    );
                }
            }
            for now_ms in [30_020, 30_040, 60_000, 60_020] {
                at(&mut runtime, now_ms);
            }
            assert_eq!(presses(), 0, "{what}, drawn full before: {full}");
        }
    }
}

/// Invariant: The person's completed hold is lent to the one update that handles the hold's own press, once: a tap on a plain control, a hold let go early, a second ask in the same update and a message that update sends on see none.
/// Regression: A hold was lent to every press, to none, or to the messages a held press set off, so a consent to save a secret came from a tap or was lost before the save.
/// Owner: runtime
#[test]
fn a_completed_hold_is_lent_only_to_its_own_press() {
    use port::event::TouchPhase::{Down, Up};
    let mut runtime = drawing(draw_button_and_hold);
    at(&mut runtime, 1_000);
    let hits = runtime.hits();
    let [hold, button] = [true, false].map(|upper| {
        let rect = hits
            .iter()
            .find(|h| (h.rect.y < 300) == upper)
            .expect("the hold above, the button below")
            .rect;
        port::values::Point {
            x: rect.x + rect.w / 2,
            y: rect.y + rect.h / 2,
        }
    });
    let lent = || LENT.with(|l| l.borrow_mut().split_off(0));
    let _ = lent();

    // A tap on the plain control.
    touch(&mut runtime, button, Down);
    at(&mut runtime, 1_050);
    touch(&mut runtime, button, Up);
    at(&mut runtime, 1_100);
    let seen = lent();
    assert!(seen.iter().any(|(m, _)| *m == "Fan"), "the tap pressed");
    assert!(seen.iter().all(|(_, held)| !held), "a tap is lent no hold");

    // The hold let go early.
    touch(&mut runtime, hold, Down);
    at(&mut runtime, 2_050);
    touch(&mut runtime, hold, Up);
    at(&mut runtime, 20_000);
    assert!(lent().iter().all(|(_, held)| !held), "let go early");

    // Held to its end: its press alone is lent the hold, once.
    touch(&mut runtime, hold, Down);
    at(&mut runtime, 20_050);
    at(&mut runtime, 30_000);
    at(&mut runtime, 30_020);
    touch(&mut runtime, hold, Up);
    at(&mut runtime, 30_100);
    let seen = lent();
    assert_eq!(
        seen.iter().filter(|(m, _)| *m == "Fan").count(),
        1,
        "the hold pressed once"
    );
    assert_eq!(
        seen.iter().filter(|(_, held)| *held).collect::<Vec<_>>(),
        vec![&("Fan", true)],
        "only the hold's own press, asked first, is lent it: {seen:?}"
    );
    assert!(seen.iter().any(|(m, _)| *m == "Chain"), "the press sent on");
}

/// Invariant: A hold held to its end is drawn full in a frame of its own before its press is sent, so the person sees it complete; the press goes with the next frame, once.
/// Regression: The press was sent in the same event as the first full frame, so the next frame drew what the press did and the hold's completion was never on screen.
/// Owner: runtime
#[test]
fn a_hold_is_drawn_complete_before_its_press_is_sent() {
    use port::event::TouchPhase::Down;
    let mut runtime = drawing(draw_hold);
    at(&mut runtime, 1_000);
    let rect = runtime.hits()[0].rect;
    let on = port::values::Point {
        x: rect.x + rect.w / 2,
        y: rect.y + rect.h / 2,
    };
    take_log();
    touch(&mut runtime, on, Down);
    at(&mut runtime, 1_050);
    at(&mut runtime, 30_000);
    let full = runtime.frame.out.as_ref().map(|out| out.held.len());
    assert_eq!(full, Some(1), "the frame handed out draws the hold full");
    assert_eq!(presses(), 0, "its press waits for the next frame");
    assert_eq!(
        runtime.frame.pace(),
        port::values::Pace::Moving,
        "the next frame is asked for"
    );
    at(&mut runtime, 30_020);
    assert_eq!(presses(), 1, "then it is sent");
}

fn key(runtime: &mut Runtime<Device>, key: port::event::Key, down: bool) {
    runtime.event(Event::Input(if down {
        port::event::Input::Key(key)
    } else {
        port::event::Input::KeyUp(key)
    }));
}

/// Invariant: While the self-test has failed no key reaches the root, so no page behind the failed page moves or takes typing; with it passed the same keys do reach the root.
/// Regression: A failed self-test left the root taking Escape, Back and typed characters for pages that are not drawn.
/// Owner: runtime
#[test]
fn a_failed_self_test_gives_the_root_no_key() {
    use port::event::{Input, Key};
    let keys = [
        Input::Back,
        Input::Forward,
        Input::Key(Key::Escape),
        Input::Key(Key::Char('a')),
        Input::Key(Key::Tab),
        Input::Key(Key::Enter),
    ];
    let inputs = |read_only: Option<bool>| {
        let mut runtime = Runtime::new(Device::new(), Arc::new(NoWake), Workers::Inline);
        runtime.frame.skip = true;
        let Event::Start(mut start) = start_event() else {
            panic!("a start")
        };
        start.root_read_only = read_only;
        runtime.event(Event::Start(start));
        let before = ROOT_INPUTS.with(std::cell::Cell::get);
        for input in &keys {
            runtime.event(Event::Input(*input));
        }
        ROOT_INPUTS.with(std::cell::Cell::get) - before
    };
    assert_eq!(inputs(Some(false)), 0);
    assert!(inputs(None) > 0);
}

/// Invariant: No key sets off a hold (04 V31): Tab passes over it, and Enter or Space held down on a hold that has the focus sends nothing, however long it is held.
/// Regression: Enter or Space fills a hold as a held pointer does, so a key held down (or one stuck) signs, deletes or erases with no hand on the hold.
/// Owner: runtime
#[test]
fn no_key_sets_off_a_hold_and_tab_passes_over_it() {
    use port::event::Key;
    let mut runtime = drawing(draw_button_and_hold);
    at(&mut runtime, 1_000);
    key(&mut runtime, Key::Tab, true);
    assert_eq!(runtime.frame.pointer.focused, Some(Press(true)));
    key(&mut runtime, Key::Tab, true);
    assert_eq!(
        runtime.frame.pointer.focused,
        Some(Press(true)),
        "Tab passes over the hold"
    );

    runtime.frame.pointer.focused = Some(Press(false));
    take_log();
    key(&mut runtime, Key::Enter, true);
    at(&mut runtime, 30_000);
    key(&mut runtime, Key::Enter, false);
    key(&mut runtime, Key::Char(' '), true);
    at(&mut runtime, 60_000);
    key(&mut runtime, Key::Char(' '), false);
    assert_eq!(presses(), 0, "a key held on the hold sends nothing");
}

/// Invariant: A control the person had focused is not pressed by Enter once a sheet is over it: the focus is dropped and the key goes to the root, which is how the idle warning takes it.
/// Regression: Enter presses a control under the idle warning, or under any sheet, while the warning stays up.
/// Owner: runtime
#[test]
fn enter_does_not_press_a_control_a_sheet_has_covered_and_goes_to_the_root() {
    use port::event::Key;
    let mut runtime = drawing(draw_button_then_sheet);
    at(&mut runtime, 1_000);
    key(&mut runtime, Key::Tab, true);
    assert_eq!(runtime.frame.pointer.focused, Some(Press(true)));
    // The page's control is pressed by Enter while it is on offer.
    take_log();
    key(&mut runtime, Key::Enter, true);
    assert_eq!(presses(), 1);

    at(&mut runtime, 6_000);
    let before = ROOT_INPUTS.with(std::cell::Cell::get);
    take_log();
    key(&mut runtime, Key::Enter, true);
    assert_eq!(presses(), 0, "the control under the sheet is not pressed");
    assert_eq!(runtime.frame.pointer.focused, None);
    assert_eq!(ROOT_INPUTS.with(std::cell::Cell::get), before + 1);

    // Tab reaches the root first, so a sheet that takes the next input takes it.
    key(&mut runtime, Key::Tab, true);
    assert_eq!(ROOT_INPUTS.with(std::cell::Cell::get), before + 2);
}

/// Invariant: Tab goes to the root first: where the root takes it (a page's own fields) the focus ring stays, and where the root takes nothing the ring moves along the Tab order.
/// Regression: Tab moves the ring and also reaches the root, so Set the time's fields switch while the ring walks off them.
/// Owner: runtime
#[test]
fn tab_moves_the_focus_only_where_the_root_takes_nothing() {
    use port::event::Key;
    let mut runtime = drawing(draw_two_buttons);
    at(&mut runtime, 1_000);
    TAKES_TAB.with(|t| t.set(true));
    key(&mut runtime, Key::Tab, true);
    assert_eq!(runtime.frame.pointer.focused, None, "the root took Tab");
    TAKES_TAB.with(|t| t.set(false));
    key(&mut runtime, Key::Tab, true);
    assert_eq!(runtime.frame.pointer.focused, Some(Press(true)));
    key(&mut runtime, Key::Tab, true);
    assert_eq!(runtime.frame.pointer.focused, Some(Press(false)));
}

/// Two controls on the page, and from the fifth second the place named `HOLD` drawn.
fn draw_buttons_then_place(view: &View<'_>, ui: &mut Ui<'_, Press>) {
    draw_two_buttons(view, ui);
    if view.clock.now_ms >= 5_000 {
        ui.anchor(HOLD);
    }
}

/// Invariant: An update that asks to focus a place moves the focus ring to a control drawn in it once the frame draws the place, and an order for a place not yet drawn waits for the frame that draws it.
/// Regression: `ViewOrder::Focus` is kept and never carried out, so a page that moves the focus after an update leaves the ring where it was.
/// Owner: runtime
#[test]
fn an_update_moves_the_focus_to_the_place_it_names_once_it_is_drawn() {
    let mut runtime = drawing(draw_buttons_then_place);
    at(&mut runtime, 1_000);
    send(&mut runtime, Addr::App(Msg::FocusHold));
    at(&mut runtime, 2_000);
    assert_eq!(
        runtime.frame.pointer.focused, None,
        "the place is not drawn"
    );
    at(&mut runtime, 6_000);
    assert_eq!(runtime.frame.pointer.focused, Some(Press(true)));
}

/// Invariant: Over an open menu Up and Down move the keyboard between its items, round at the ends, and reach neither the root nor the page's scroll; with no menu up they move no focus.
/// Regression: Up and Down scroll the region under an open menu, as they do on a page, so the keyboard cannot walk a menu's rows.
/// Owner: runtime
#[test]
fn up_and_down_move_between_an_open_menus_items() {
    use port::event::Key;
    let mut runtime = drawing(draw_buttons_then_menu);
    at(&mut runtime, 1_000);
    key(&mut runtime, Key::Down, true);
    assert_eq!(
        runtime.frame.pointer.focused, None,
        "no menu: Down moves no focus"
    );

    at(&mut runtime, 6_000);
    let before = ROOT_INPUTS.with(std::cell::Cell::get);
    key(&mut runtime, Key::Down, true);
    assert_eq!(runtime.frame.pointer.focused, Some(Press(true)));
    key(&mut runtime, Key::Down, true);
    assert_eq!(runtime.frame.pointer.focused, Some(Press(false)));
    key(&mut runtime, Key::Down, true);
    assert_eq!(
        runtime.frame.pointer.focused,
        Some(Press(true)),
        "round at the end"
    );
    key(&mut runtime, Key::Up, true);
    assert_eq!(runtime.frame.pointer.focused, Some(Press(false)));
    assert_eq!(ROOT_INPUTS.with(std::cell::Cell::get), before);
}

/// The region's offset and stretch the store holds, units.
fn region_state(runtime: &Runtime<Device>) -> (f32, f32) {
    match runtime
        .motion
        .get(&faraday_atoms::ComponentId(PAGE, REGION))
    {
        Some(faraday_atoms::Motion::Region {
            offset, stretch, ..
        }) => (*offset, *stretch),
        _ => (0.0, 0.0),
    }
}

fn scroll(runtime: &mut Runtime<Device>, dy: i16) {
    runtime.event(Event::Input(port::event::Input::Scroll {
        at: port::values::Point { x: 50, y: 50 },
        dx: 0,
        dy,
    }));
}

fn scroll_end(runtime: &mut Runtime<Device>) {
    runtime.event(Event::Input(port::event::Input::ScrollEnd {
        at: port::values::Point { x: 50, y: 50 },
    }));
}

/// Invariant: A flick lifted off a scrolled region keeps the content moving the way it went, slows, and stops; fingers that stopped before they lifted leave it where it is.
/// Regression: The content stops dead when the fingers lift; or the coast never ends and frames are asked for ever.
/// Owner: runtime
#[test]
fn a_flick_keeps_the_content_moving_and_stops() {
    use port::values::Pace;
    let mut runtime = drawing(draw_region);
    at(&mut runtime, 1_000);
    for i in 1..=5 {
        at(&mut runtime, 1_000 + 16 * i);
        scroll(&mut runtime, 2);
    }
    let lifted = region_state(&runtime).0;
    scroll_end(&mut runtime);
    at(&mut runtime, 1_200);
    let a = region_state(&runtime).0;
    assert!(a > lifted, "it keeps moving after the lift");
    at(&mut runtime, 1_400);
    let b = region_state(&runtime).0;
    assert!(b > a, "and still moves");
    for i in 0..60 {
        at(&mut runtime, 1_600 + 100 * i);
    }
    let end = region_state(&runtime).0;
    at(&mut runtime, 8_000);
    assert_eq!(region_state(&runtime).0, end, "it stopped");
    assert!(end < 200.0, "within the region");
    at(&mut runtime, 20_000);
    assert_eq!(runtime.frame.pace(), Pace::Rest);

    let mut runtime = drawing(draw_region);
    at(&mut runtime, 1_000);
    for i in 1..=5 {
        at(&mut runtime, 1_000 + 16 * i);
        scroll(&mut runtime, 2);
    }
    at(&mut runtime, 1_500);
    scroll_end(&mut runtime);
    let held = region_state(&runtime).0;
    at(&mut runtime, 1_800);
    assert_eq!(region_state(&runtime).0, held, "no coast after a pause");
}

/// Invariant: A pull past an end stretches the content, more slowly the farther it goes, and it springs back to the end when the fingers lift.
/// Regression: The content is clamped dead at the end with no stretch; or it stays stretched after the fingers lift.
/// Owner: runtime
#[test]
fn a_pull_past_the_end_springs_back() {
    let mut runtime = drawing(draw_region);
    at(&mut runtime, 1_000);
    scroll(&mut runtime, -30);
    let (offset, pulled) = region_state(&runtime);
    assert_eq!(offset, 0.0);
    assert!(pulled < 0.0, "the top is pulled down");
    scroll(&mut runtime, -30);
    let (_, more) = region_state(&runtime);
    assert!(more < pulled && more > 2.0 * pulled, "slower the farther");
    scroll_end(&mut runtime);
    for i in 1..=40 {
        at(&mut runtime, 1_000 + 16 * i);
    }
    assert_eq!(region_state(&runtime), (0.0, 0.0), "back at its end");
}

const INNER: faraday_atoms::Anchor = faraday_atoms::Anchor {
    scope: "test",
    n: 5,
};
const OVER: faraday_atoms::Anchor = faraday_atoms::Anchor {
    scope: "test",
    n: 6,
};

/// Where the region `id` of the page stands, units.
fn offset_of(runtime: &Runtime<Device>, id: faraday_atoms::Anchor) -> f32 {
    runtime
        .motion
        .offset_of(&faraday_atoms::ComponentId(PAGE, id))
}

/// A page region with a control under it, and a sheet over both whose own region draws no
/// control at all (the dice sheet's tracks on the small panel).
fn draw_sheet_without_a_control(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    ui.set_page(PAGE);
    ui.region(
        faraday_atoms::region::Region::new(REGION, faraday_draw::geom::Rect::new(0, 0, 200, 200)),
        |ui| {
            ui.press_box(10.0, 10.0, 100.0, 60.0, Press(true));
            600.0_f32
        },
    );
    ui.backdrop(SHEET);
    ui.add_sheet(SHEET);
    ui.layer += 1;
    ui.region(
        faraday_atoms::region::Region::new(OVER, faraday_draw::geom::Rect::new(0, 0, 200, 200)),
        |_| 600.0_f32,
    );
}

/// The wheel turned over (50, 50), `dy` pixels, and the clock let run until the glide ends.
fn wheel_over(runtime: &mut Runtime<Device>, now_ms: &mut u64, dy: i16) {
    wheel(runtime, dy);
    for _ in 0..40 {
        *now_ms += 16;
        at(runtime, *now_ms);
    }
}

/// A page region holding a smaller one, both with room to scroll.
fn draw_nested_regions(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    ui.set_page(PAGE);
    ui.region(
        faraday_atoms::region::Region::new(REGION, faraday_draw::geom::Rect::new(0, 0, 200, 400)),
        |ui| {
            ui.region(
                faraday_atoms::region::Region::new(
                    INNER,
                    faraday_draw::geom::Rect::new(20, 20, 160, 160),
                ),
                |_| 120.0_f32,
            );
            800.0_f32
        },
    );
}

/// A region with a smaller one in it, and in the inner one the place `HOLD`, far down.
fn draw_far_place(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    ui.set_page(PAGE);
    ui.region(
        faraday_atoms::region::Region::new(REGION, faraday_draw::geom::Rect::new(0, 0, 200, 400)),
        |ui| {
            ui.region(
                faraday_atoms::region::Region::new(
                    INNER,
                    faraday_draw::geom::Rect::new(20, 20, 160, 160),
                ),
                |ui| {
                    let place = ui.rect(20.0, 420.0, 100.0, 40.0);
                    ui.anchor_at(HOLD, place);
                    800.0_f32
                },
            );
            800.0_f32
        },
    );
}

/// Invariant: An update that asks for a place out of sight brings it into view by moving the region it is in, and no region round that one; one that asks for a region's top takes it there.
/// Regression: The order is kept and never carried out, or moves the page and not the list in it, so what a press opened stays out of sight.
/// Owner: runtime
#[test]
fn a_place_asked_for_is_brought_into_view() {
    let mut runtime = drawing(draw_far_place);
    at(&mut runtime, 1_000);
    let seen = |runtime: &Runtime<Device>| {
        let out = runtime.frame.last().expect("a frame");
        let (_, place) = out
            .anchors
            .iter()
            .find(|(a, _)| *a == HOLD)
            .expect("the place");
        place.y >= 20 && place.y < 180
    };
    assert!(!seen(&runtime), "out of sight at first");
    send(&mut runtime, Addr::App(Msg::RevealHold));
    for i in 1..=100 {
        at(&mut runtime, 1_000 + 16 * i);
    }
    assert!(seen(&runtime));
    assert_eq!(offset_of(&runtime, REGION), 0.0, "the page stands");

    let mut runtime = drawing(draw_region);
    at(&mut runtime, 1_000);
    scroll(&mut runtime, 60);
    assert!(region_state(&runtime).0 > 0.0);
    send(&mut runtime, Addr::App(Msg::TopRegion));
    at(&mut runtime, 1_100);
    assert_eq!(region_state(&runtime).0, 0.0);
}

/// Invariant: The wheel over a region inside another goes to the inner one while it can still move that way, and to the one outside it once the inner is at its end; turned back, it goes to the inner one again.
/// Regression: The wheel goes to the innermost region with any room even at its end, so a worksheet with its own scroll area keeps the page from moving.
/// Owner: runtime
#[test]
fn the_wheel_passes_outward_at_a_regions_end() {
    let mut runtime = drawing(draw_nested_regions);
    let mut now_ms = 1_000;
    at(&mut runtime, now_ms);
    wheel_over(&mut runtime, &mut now_ms, 48);
    let first = offset_of(&runtime, INNER);
    assert!(first > 0.0, "the inner region scrolls first");
    assert_eq!(offset_of(&runtime, REGION), 0.0, "the outer one stays");
    for _ in 0..4 {
        wheel_over(&mut runtime, &mut now_ms, 48);
    }
    assert_eq!(offset_of(&runtime, INNER), 120.0, "the inner at its end");
    assert!(
        offset_of(&runtime, REGION) > 0.0,
        "the outer takes the rest"
    );
    let outer = offset_of(&runtime, REGION);
    wheel_over(&mut runtime, &mut now_ms, -48);
    assert!(
        offset_of(&runtime, INNER) < 120.0,
        "turned back, the inner moves"
    );
    assert_eq!(offset_of(&runtime, REGION), outer, "and the outer holds");
}

/// Invariant: A display narrower than 360 units across at its own density is laid out at 360 units across its shorter side, to a whole dpi; a wider one at its own density, times the Display scale.
/// Regression: The Pi's 480 × 640 panel at its 286 dpi is laid out at 268 × 358 units, where the keyboard leaves no room for the field it types into.
/// Owner: runtime
#[test]
fn a_panel_under_360_units_across_is_laid_out_at_360() {
    let Event::Start(start) = start_event() else {
        panic!("a start");
    };
    let display = |width, height, dpi| port::values::Display {
        width,
        height,
        dpi,
        ..start.display
    };
    let pi = crate::frame::units(&display(480, 640, 286), 100);
    let across = 480.0 / pi;
    assert!((358.0..=360.0).contains(&across), "{across}");
    assert!(640.0 / pi < 480.0, "and stays short");
    let laptop = crate::frame::units(&display(2560, 1600, 320), 100);
    assert!((laptop - 2.0).abs() < 0.001);
    let scaled = crate::frame::units(&display(480, 640, 286), 200);
    assert!((scaled - 2.0 * pi).abs() < 0.001);
}

/// Invariant: Page Down moves a scrolled list on by most of a page and never past what was seen, End to its end and Home to its top.
/// Regression: The keys reach no region, so a keyboard cannot scroll a long list.
/// Owner: runtime
#[test]
fn page_down_moves_a_scrolled_list_by_a_page() {
    use port::event::Key;
    let mut runtime = drawing(draw_region);
    at(&mut runtime, 1_000);
    key(&mut runtime, Key::PageDown, true);
    for i in 1..=60 {
        at(&mut runtime, 1_000 + 16 * i);
    }
    // The view is 200 units tall.
    let page = region_state(&runtime).0;
    assert!(page > 100.0 && page < 200.0, "a line is still seen: {page}");
    key(&mut runtime, Key::End, true);
    for i in 61..=300 {
        at(&mut runtime, 1_000 + 16 * i);
    }
    let end = region_state(&runtime).0;
    assert!(end > page, "End goes on past the page: {end}");
    key(&mut runtime, Key::Down, true);
    for i in 301..=340 {
        at(&mut runtime, 1_000 + 16 * i);
    }
    assert_eq!(region_state(&runtime).0, end, "and stops hard at the end");
    key(&mut runtime, Key::Home, true);
    for i in 341..=700 {
        at(&mut runtime, 1_000 + 16 * i);
    }
    assert_eq!(region_state(&runtime).0, 0.0, "Home goes back to the top");
}

fn draw_typed_in_region(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    ui.set_page(PAGE);
    let view = faraday_draw::geom::Rect::new(0, 0, 200, 200);
    ui.region(faraday_atoms::region::Region::new(REGION, view), |ui| {
        let model = faraday_atoms::field::FieldModel {
            edit: None,
            label: None,
            text: faraday_atoms::Shown::plain("abc"),
            focused: true,
            error: None,
            offered: faraday_atoms::Offered::Yes(Press(false)),
            keys: faraday_atoms::KeyFn::root(faraday_atoms::Typing::Private),
        };
        faraday_atoms::field::draw(&model, ui, (10.0, 10.0, 150.0));
        400.0_f32
    });
}

/// Invariant: A focused typed line takes End and the arrows first, so they leave the region it is in where it is; the same keys scroll the region when no typed line is focused.
/// Regression: Home and End scroll the page while the person edits a line, so the caret cannot be moved to an end.
/// Owner: runtime
#[test]
fn end_in_a_focused_typed_line_leaves_the_region_where_it_is() {
    use port::event::Key;
    let mut runtime = drawing(draw_typed_in_region);
    at(&mut runtime, 1_000);
    runtime.frame.pointer.focused = Some(Press(false));
    key(&mut runtime, Key::End, true);
    key(&mut runtime, Key::Down, true);
    for i in 1..=100 {
        at(&mut runtime, 1_000 + 16 * i);
    }
    assert_eq!(region_state(&runtime).0, 0.0, "the line took them");
    runtime.frame.pointer.focused = None;
    key(&mut runtime, Key::End, true);
    for i in 101..=300 {
        at(&mut runtime, 1_000 + 16 * i);
    }
    assert!(
        region_state(&runtime).0 > 0.0,
        "and the page scrolls without one"
    );
}

/// Invariant: The caret of the focused field blinks evenly from the last key or press: a tick asks a frame only when the caret turns, a key brings it back on for a whole half, and under Reduce motion no tick asks a frame for it.
/// Regression: The caret never blinked (the frame drew it on always), or a blinking caret asked a frame at every tick and kept the panel drawing.
/// Owner: runtime
#[test]
fn the_caret_blinks_from_the_last_key_and_asks_a_frame_only_as_it_turns() {
    use port::event::Key;
    const TICK: u64 = 10;
    // The ticks after `from` that drew a frame. The wall second stays the first one, so only the
    // caret can ask it.
    let turns = |runtime: &mut Runtime<Device>, from: u64, to: u64| -> Vec<u64> {
        let _ = runtime.frame();
        (from + TICK..=to)
            .step_by(TICK as usize)
            .filter(|&now_ms| {
                runtime.event(Event::Time(Time {
                    now_ms,
                    unix_secs: 1,
                }));
                runtime.frame().is_some()
            })
            .collect()
    };
    let typed_at = |now_ms: u64| {
        let mut runtime = drawing(draw_typed_in_region);
        at(&mut runtime, now_ms);
        key(&mut runtime, Key::Right, true);
        at(&mut runtime, now_ms);
        runtime
    };
    let mut runtime = typed_at(1_000);
    let seen = turns(&mut runtime, 1_000, 5_000);
    assert!(seen.len() >= 3, "it blinks: {seen:?}");
    let half = seen[0] - 1_000;
    assert!(half > 10 * TICK, "and rests between: {seen:?}");
    for pair in seen.windows(2) {
        assert!((pair[1] - pair[0]).abs_diff(half) <= TICK, "{seen:?}");
    }
    // A key while it is off brings it on at once, and it stays on for a whole half.
    let mut runtime = typed_at(1_000);
    let typed = seen[0] + half / 2;
    let _ = turns(&mut runtime, 1_000, typed);
    key(&mut runtime, Key::Right, true);
    let after = turns(&mut runtime, typed, typed + half + TICK);
    assert_eq!(after.len(), 2, "on, then off: {after:?}");
    assert_eq!(after[0], typed + TICK);
    assert!((after[1] - typed).abs_diff(half) <= TICK, "{after:?}");

    let mut runtime = drawing(draw_typed_in_region);
    runtime
        .tops
        .settings
        .as_mut()
        .expect("settings")
        .settings
        .appearance
        .motion = settings::Motion::Off;
    at(&mut runtime, 1_000);
    let steady = turns(&mut runtime, 1_000, 5_000);
    assert!(steady.is_empty(), "steady under Reduce motion: {steady:?}");
}

/// A frame that changes by itself every half second, as an animated code does.
fn draw_turning(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    ui.set_page(PAGE);
    let next = (ui.now_ms() / 500 + 1) * 500;
    ui.turns_at(next + 5_000);
    ui.turns_at(next);
}

/// Invariant: What says when it changes next (an animated code) is drawn again at the first tick at or after that moment, inside one wall second too, and no tick before asks a frame for it.
/// Regression: Nothing asked the frame, so an animated code turned only with the wall second: at two codes a second every other one was never shown, and the set could not be read.
/// Owner: runtime
#[test]
fn what_turns_by_itself_is_drawn_as_it_turns() {
    let mut runtime = drawing(draw_turning);
    at(&mut runtime, 1_000);
    let _ = runtime.frame();
    let mut drawn = Vec::new();
    for now_ms in (1_050..=2_600).step_by(50) {
        // The wall second stays the first one, so only the turn can ask the frame.
        runtime.event(Event::Time(Time {
            now_ms,
            unix_secs: 1,
        }));
        if runtime.frame().is_some() {
            drawn.push(now_ms);
        }
    }
    assert_eq!(drawn, [1_500, 2_000, 2_500]);
}

/// A routed field drawn focused, of one line or of several (`lines`).
fn draw_routed(ui: &mut Ui<'_, Press>, lines: bool) {
    ui.set_page(PAGE);
    let keys = faraday_atoms::KeyFn::new(faraday_atoms::Typing::Private, |_| Press(true));
    ui.press_box(10.0, 10.0, 150.0, 40.0, Press(false));
    ui.fields.push(faraday_atoms::field::FieldAt {
        action: Press(false),
        first: 0,
        edges: Vec::new(),
        band: lines.then_some((10, 50)),
        keys: keys.clone(),
        reach: None,
        caret: None,
    });
    ui.typing_here(Press(false), keys);
}

fn draw_one_line(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    draw_routed(ui, false);
}

fn draw_lines(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    draw_routed(ui, true);
}

thread_local! {
    /// The field of `draw_two_fields` its page has focused.
    static FOCUS: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

/// Two routed fields, the one `FOCUS` names drawn focused.
fn draw_two_fields(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    ui.set_page(PAGE);
    for (field, y) in [(true, 10.0), (false, 60.0)] {
        let keys = faraday_atoms::KeyFn::new(faraday_atoms::Typing::Private, |_| Press(true));
        let m = faraday_atoms::field::FieldModel {
            keys,
            label: None,
            text: faraday_atoms::Shown::plain("abcde"),
            focused: FOCUS.get() == field,
            error: None,
            offered: faraday_atoms::Offered::Yes(Press(field)),
            edit: None,
        };
        faraday_atoms::field::draw(&m, ui, (10.0, y, 200.0));
    }
}

/// Invariant: With the focus ring on a field, a key its page answers by focusing another field takes the ring to that one; a key that leaves the page's focus where it was leaves the ring too.
/// Regression: The ring stayed on the field Enter had left and typing follows the ring, so a passphrase typed next went into the field before it.
/// Owner: runtime
#[test]
fn a_key_that_moves_the_pages_focus_takes_the_ring_along() {
    use port::event::Key;
    FOCUS.set(true);
    let mut runtime = drawing(draw_two_fields);
    at(&mut runtime, 1_000);
    runtime.frame.pointer.focused = Some(Press(true));
    key(&mut runtime, Key::Char('a'), true);
    at(&mut runtime, 1_050);
    assert_eq!(runtime.frame.pointer.focused, Some(Press(true)));
    // The frame the key asks for is drawn with the page's answer.
    FOCUS.set(false);
    key(&mut runtime, Key::Enter, true);
    at(&mut runtime, 1_100);
    assert_eq!(runtime.frame.pointer.focused, Some(Press(false)));
}

/// One control drawn twice, then another.
fn draw_one_twice(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    ui.set_page(PAGE);
    ui.press_box(10.0, 10.0, 150.0, 40.0, Press(true));
    ui.press_box(10.0, 60.0, 150.0, 40.0, Press(true));
    ui.press_box(10.0, 110.0, 150.0, 40.0, Press(false));
}

/// Invariant: Tab goes past a control drawn in two places to the one after it.
/// Regression: The walk went on from the control's first place each time, so Tab never left the eye two passphrase boxes share.
/// Owner: runtime
#[test]
fn tab_goes_past_a_control_drawn_twice() {
    use port::event::Key;
    let mut runtime = drawing(draw_one_twice);
    at(&mut runtime, 1_000);
    key(&mut runtime, Key::Tab, true);
    assert_eq!(runtime.frame.pointer.focused, Some(Press(true)));
    key(&mut runtime, Key::Tab, true);
    assert_eq!(runtime.frame.pointer.focused, Some(Press(false)));
}

/// A field of "abcde" whose owner keeps the caret (`placed`), or one that keeps none.
fn draw_field(ui: &mut Ui<'_, Press>, placed: bool) {
    ui.set_page(PAGE);
    let keys = faraday_atoms::KeyFn::root(faraday_atoms::Typing::Private);
    let m = faraday_atoms::field::FieldModel {
        keys: if placed {
            keys.placed(|_| Press(false))
        } else {
            keys
        },
        label: None,
        text: faraday_atoms::Shown::plain("abcde"),
        focused: true,
        error: None,
        offered: faraday_atoms::Offered::Yes(Press(false)),
        edit: Some(faraday_atoms::field::FieldEdit::default()),
    };
    faraday_atoms::field::draw(&m, ui, (10.0, 10.0, 200.0));
}

fn draw_placed_field(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    draw_field(ui, true);
}

fn draw_plain_field(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    draw_field(ui, false);
}

/// Invariant: A press on a field whose owner keeps the caret sends the field's own press and then the press that puts the caret where it landed; a field whose owner keeps none gets its own press alone.
/// Regression: The runtime sends a field only its own press, so the caret stays where it was and the next character goes in at the end, not where the person pressed (TEXT-CURSOR).
/// Owner: runtime
#[test]
fn a_press_on_a_field_that_keeps_its_caret_places_it() {
    use port::event::TouchPhase;
    let on = port::values::Point { x: 40, y: 38 };
    for (draw, sent) in [(draw_placed_field as Draw, 2), (draw_plain_field, 1)] {
        let mut runtime = drawing(draw);
        at(&mut runtime, 1_000);
        let _ = presses();
        touch(&mut runtime, on, TouchPhase::Down);
        touch(&mut runtime, on, TouchPhase::Up);
        at(&mut runtime, 1_050);
        assert_eq!(presses(), sent);
    }
}

thread_local! {
    /// The last place a field's place route was handed.
    static PLACED: std::cell::Cell<Option<faraday_atoms::Place>> = const { std::cell::Cell::new(None) };
}

fn noted(place: faraday_atoms::Place) -> Press {
    PLACED.set(Some(place));
    Press(false)
}

/// A field of "abcde" whose place route notes the place it is handed.
fn draw_noted_field(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    ui.set_page(PAGE);
    let m = faraday_atoms::field::FieldModel {
        keys: faraday_atoms::KeyFn::root(faraday_atoms::Typing::Private).placed(noted),
        label: None,
        text: faraday_atoms::Shown::plain("abcde"),
        focused: true,
        error: None,
        offered: faraday_atoms::Offered::Yes(Press(false)),
        edit: Some(faraday_atoms::field::FieldEdit::default()),
    };
    faraday_atoms::field::draw(&m, ui, (10.0, 10.0, 200.0));
}

/// Invariant: A second press on a field that placed its caret, soon after the first, is handed to the field as a double press; a third press, or a second one late, is a single press again.
/// Regression: Every press on a field is a single press, so a double press cannot select the field, or a third press keeps toggling the selection.
/// Owner: runtime
#[test]
fn a_second_press_soon_after_on_a_field_is_a_double_press() {
    use port::event::TouchPhase;
    let on = port::values::Point { x: 40, y: 38 };
    let mut runtime = drawing(draw_noted_field);
    let mut press_at = |ms| {
        at(&mut runtime, ms);
        touch(&mut runtime, on, TouchPhase::Down);
        touch(&mut runtime, on, TouchPhase::Up);
        PLACED.take().map(|p| p.double)
    };
    assert_eq!(press_at(1_000), Some(false));
    assert_eq!(press_at(1_200), Some(true));
    assert_eq!(press_at(1_400), Some(false), "a third press starts again");
    assert_eq!(press_at(3_000), Some(false), "late: a single press");
}

/// Invariant: Up and Down go to the focused field only where it holds several lines; a one-line field leaves them to the page or the menu, and takes a character.
/// Regression: The route sent Up and Down to any routed field, so a page with a one-line passphrase or path focused could not be moved by them.
/// Owner: runtime
#[test]
fn up_and_down_reach_only_a_field_of_several_lines() {
    use port::event::Key;
    for (draw, lines) in [(draw_one_line as Draw, false), (draw_lines, true)] {
        let mut runtime = drawing(draw);
        at(&mut runtime, 1_000);
        take_log();
        key(&mut runtime, Key::Char('a'), true);
        assert!(presses() > 0, "the field takes typing");
        for k in [Key::Up, Key::Down] {
            key(&mut runtime, k, true);
            assert_eq!(presses() > 0, lines, "{k:?}, several lines: {lines}");
        }
    }
}

/// Invariant: A wheel notch glides to its target over some frames and ends where a jump would have; with Reduce motion on it is the jump.
/// Regression: The wheel jumps at once, or glides to a different offset than it was asked for.
/// Owner: runtime
#[test]
fn the_wheels_glide_ends_at_the_offset_a_jump_would() {
    use port::values::Pace;
    let mut runtime = drawing(draw_region);
    runtime
        .tops
        .settings
        .as_mut()
        .expect("settings")
        .settings
        .appearance
        .motion = settings::Motion::Off;
    at(&mut runtime, 1_000);
    wheel(&mut runtime, 48);
    wheel(&mut runtime, 48);
    let jump = region_state(&runtime).0;
    assert!(jump > 0.0, "at once");

    let mut runtime = drawing(draw_region);
    at(&mut runtime, 1_000);
    wheel(&mut runtime, 48);
    wheel(&mut runtime, 48);
    at(&mut runtime, 1_016);
    let part = region_state(&runtime).0;
    assert!(part > 0.0 && part < jump, "on its way: {part}");
    for i in 2..=60 {
        at(&mut runtime, 1_000 + 16 * i);
    }
    assert!((region_state(&runtime).0 - jump).abs() < 0.01);
    at(&mut runtime, 5_000);
    assert_eq!(runtime.frame.pace(), Pace::Rest);
}

/// Invariant: The frost under a sheet is made once when the sheet opens, kept while it stays over the same page, and gone when the sheet closes.
/// Regression: The page is blurred again at every frame the sheet is up; or a frost outlives its sheet in the runtime's memory.
/// Owner: runtime
#[test]
fn the_frost_under_a_sheet_is_made_once_and_gone_when_the_sheet_closes() {
    let mut runtime = drawing(draw_sheet);
    at(&mut runtime, 1_000);
    assert_eq!(runtime.seen().kept.len(), 1);
    at(&mut runtime, 2_000);
    let seen = runtime.seen();
    assert_eq!(seen.kept.len(), 1);
    assert_eq!(seen.kept[0].taken_at, 1_000, "not made again");
    assert!(!seen.kept[0].secret);
    assert!(seen.kept[0].pixels.iter().any(|&b| b != 0));
    DRAW.set(Some(|_, ui| ui.set_page(PAGE)));
    at(&mut runtime, 3_000);
    // The frost goes with its sheet; the frame the sheet blends out from is kept for the blend,
    // and the page as drawn for the blend's later steps.
    let kept = runtime.seen().kept;
    assert_eq!(kept.len(), 2);
    assert!(
        kept.iter()
            .all(|k| k.id == faraday_atoms::ComponentId(PAGE, PAGE)),
        "the sheet's blend alone"
    );
    at(&mut runtime, 3_000 + faraday_atoms::motion::SHEET_FADE_MS);
    assert!(runtime.seen().kept.is_empty());
}

/// Invariant: A sheet frosts the page as the frame drawn again shows it, not as it stood when the frame reported the fact that changed it.
/// Regression: The frost of the first pass is kept and put back over the second, so the page under the sheet shows its old self (main bf7d68120).
/// Owner: runtime
#[test]
fn a_frame_drawn_again_frosts_the_page_as_it_then_is() {
    let mut runtime = drawing(draw_told_a_frame_late);
    ROOM.set(1);
    at(&mut runtime, 1_000);
    ROOM.set(2);
    at(&mut runtime, 2_000);
    let shown = pixels(&mut runtime);

    let mut fresh = drawing(draw_told_a_frame_late);
    TOLD.set(2);
    at(&mut fresh, 2_000);
    assert!(shown == pixels(&mut fresh), "the page under the sheet");
}

/// Invariant: Once a lock has dropped the scope, nothing of the last frame is left in the frame buffer.
/// Regression: The states are wiped and the picture of them is not, so what the last page showed stays in memory while the carry is kept.
/// Owner: runtime
#[test]
fn the_frame_buffer_is_blank_once_a_lock_dropped_the_scope() {
    let mut runtime = drawing(draw_sheet_over_secret);
    runtime.facts.facts.abilities.lock_ends_process = true;
    at(&mut runtime, 1_000);
    assert!(
        pixels(&mut runtime).iter().any(|&b| b != 0),
        "the page is drawn"
    );
    // A frame the shell has not taken when the lock comes.
    at(&mut runtime, 2_000);
    let effects = send(
        &mut runtime,
        Addr::App(Msg::Lock(Lock {
            seal: true,
            idle: false,
        })),
    );
    assert!(keep_asked(effects).is_some());
    let left = pixels(&mut runtime);
    assert!(!left.is_empty() && left.iter().all(|&b| b == 0));
}

/// Invariant: No frost is kept of a page that shows a secret, and none outlives a lock.
/// Regression: A kept copy of a frame that showed a secret is on the heap after the secret left the screen.
/// Owner: runtime
#[test]
fn no_frost_of_a_secret_is_kept_and_none_outlives_a_lock() {
    let mut runtime = drawing(draw_sheet_over_secret);
    at(&mut runtime, 1_000);
    assert!(runtime.seen().kept.is_empty(), "a secret page");

    let mut runtime = drawing(draw_sheet);
    at(&mut runtime, 1_000);
    assert_eq!(runtime.seen().kept.len(), 1);
    send(
        &mut runtime,
        Addr::App(Msg::Lock(Lock {
            seal: false,
            idle: true,
        })),
    );
    assert!(runtime.seen().kept.is_empty());
    at(&mut runtime, 2_000);
    assert!(
        runtime.seen().kept.is_empty(),
        "the scope built after the lock draws no sheet"
    );
}

// A step's fade through (04 §8.3, V19, F337).

thread_local! {
    /// The step the test flow draws, and the steps (by bit) that show a secret.
    static STEP_N: core::cell::Cell<u32> = const { core::cell::Cell::new(0) };
    static SECRET_STEPS: core::cell::Cell<u32> = const { core::cell::Cell::new(0) };
    /// The flow's page is another page.
    static PAGE_LEFT: core::cell::Cell<bool> = const { core::cell::Cell::new(false) };
    /// A sheet is drawn over the flow.
    static STEP_SHEET: core::cell::Cell<bool> = const { core::cell::Cell::new(false) };
}

/// A step flow's page: its step anchor set, a picture that differs from step to step.
fn draw_step(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    let n = STEP_N.get();
    ui.set_page(if PAGE_LEFT.get() { REGION } else { PAGE });
    ui.set_step(faraday_atoms::Anchor {
        scope: "test step",
        n,
    });
    ui.shadow(20.0, 20.0, 100.0 + 40.0 * n as f32, 200.0, 8.0, 4);
    if SECRET_STEPS.get() & (1 << n) != 0 {
        ui.showing(&faraday_atoms::Shown::secret("abandon"), |_| {});
    }
    if STEP_SHEET.get() {
        ui.backdrop(SHEET);
        ui.add_sheet(SHEET);
        ui.layer += 1;
    }
}

/// A runtime on step 0, drawn at 1 000 ms, with the steps in `secret` showing a secret.
fn on_a_step(secret: &[u32]) -> Runtime<Device> {
    STEP_N.set(0);
    PAGE_LEFT.set(false);
    STEP_SHEET.set(false);
    SECRET_STEPS.set(secret.iter().fold(0, |m, n| m | (1 << n)));
    let mut runtime = drawing(draw_step);
    at(&mut runtime, 1_000);
    runtime
}

/// Moves to step `n` at `now_ms`.
fn to_step(runtime: &mut Runtime<Device>, n: u32, now_ms: u64) {
    STEP_N.set(n);
    at(runtime, now_ms);
}

/// How many kept images show a secret, and how many there are.
fn kept_secret(runtime: &Runtime<Device>) -> (usize, usize) {
    let kept = runtime.seen().kept;
    (kept.iter().filter(|k| k.secret).count(), kept.len())
}

/// Invariant: A step change away from a card that shows a secret fades through: while it fades out the screen shows the old card from the one kept picture (the Motion speed setting, Relaxed here, does not lengthen it), at the end of that the picture is empty and the live card fades in, and at the end of the fade the card is shown whole.
/// Regression: The step is drawn at once, so the first frame after the change is the new card; or the fade out is scaled by a time of the Motion setting so the picture is kept past it; or the picture is kept for the whole fade.
/// Owner: runtime
#[test]
fn a_step_change_fades_out_from_one_kept_picture_and_then_in() {
    use faraday_atoms::motion::{STEP_FADE_MS, STEP_FADE_OUT_MS};
    let mut runtime = on_a_step(&[0]);
    let old = pixels(&mut runtime);
    to_step(&mut runtime, 1, 2_000);
    let first = pixels(&mut runtime);
    assert_eq!(first, old, "the old card is shown at the change");
    assert_eq!(kept_secret(&runtime), (1, 1));
    at(&mut runtime, 2_000 + STEP_FADE_OUT_MS / 2);
    let mid = pixels(&mut runtime);
    assert_ne!(mid, old, "faded");
    assert!(
        runtime.frame.last().is_some_and(|out| out.secret),
        "the frame faded from a secret card counts as one that shows a secret"
    );
    assert_eq!(kept_secret(&runtime), (1, 1), "still read half way out");
    at(&mut runtime, 2_000 + STEP_FADE_OUT_MS - 1);
    assert_eq!(kept_secret(&runtime), (1, 1), "still read to the end of it");
    at(&mut runtime, 2_000 + STEP_FADE_OUT_MS);
    assert_eq!(
        kept_secret(&runtime),
        (0, 0),
        "emptied when the fade out ends"
    );
    assert_eq!(
        runtime.frame.pace(),
        port::values::Pace::Moving,
        "the fade in goes on"
    );
    at(&mut runtime, 2_000 + STEP_FADE_MS / 2);
    let into = pixels(&mut runtime);
    at(&mut runtime, 2_000 + STEP_FADE_MS);
    let live = pixels(&mut runtime);
    assert_ne!(into, live, "not yet whole half way");
    assert_eq!(runtime.frame.pace(), port::values::Pace::Rest);
    assert_ne!(live, old);
}

/// A refresh at `now_ms` and nothing else: the clock moves on.
fn refresh_at(runtime: &mut Runtime<Device>, now_ms: u64) {
    runtime.event(Event::Time(Time {
        now_ms,
        unix_secs: now_ms / 1000,
    }));
}

/// Invariant: A step's fade through, its fade out from the kept picture and its fade in, takes every step after the change with nothing drawn, and each frame is pixel for pixel the one drawing each step shows, to the step at rest.
/// Regression: Every step of a step's fade drew the page again; or a step taken without drawing faded from the card as the step before left it, not as it was drawn.
/// Owner: runtime
#[test]
fn a_steps_fade_steps_without_drawing_and_shows_what_drawing_shows() {
    let mut runs = [on_a_step(&[]), on_a_step(&[])];
    runs[1].draw_each_step(true);
    for run in &mut runs {
        pixels(run);
        to_step(run, 1, 2_000);
    }
    let shown: Vec<Vec<u8>> = runs.iter_mut().map(pixels).collect();
    assert!(shown[0] == shown[1], "the change");
    let drawn = runs[0].seen().canvas.drawn;
    for ms in (2_016..=2_304).step_by(16) {
        let shown: Vec<Vec<u8>> = runs
            .iter_mut()
            .map(|run| {
                refresh_at(run, ms);
                pixels(run)
            })
            .collect();
        assert!(!shown[0].is_empty(), "a frame at {ms}");
        assert!(shown[0] == shown[1], "the frame at {ms}");
    }
    assert_eq!(runs[0].frame.pace(), port::values::Pace::Rest);
    assert_eq!(runs[0].seen().canvas.drawn, drawn, "no step drawn");
    assert!(runs[0].seen().kept.is_empty(), "nothing kept at rest");
}

/// Invariant: The kept picture of a step's fade out is empty when the fade is cut short by a lock, an end of the scope, or the page left.
/// Regression: A fade cut short leaves its picture of the secret card on the heap until its 300 ms is up.
/// Owner: runtime
#[test]
fn a_fade_cut_short_leaves_no_kept_picture() {
    let mut runtime = on_a_step(&[0]);
    to_step(&mut runtime, 1, 2_000);
    PAGE_LEFT.set(true);
    at(&mut runtime, 2_010);
    // The step's own picture is gone; the page's change holds its one copy, in the wiping buffer
    // (F350 point 13), which is empty again when that turn is over.
    assert_eq!(
        kept_secret(&runtime),
        (1, 1),
        "the page left: the page's turn"
    );
    assert!(
        runtime.seen().kept.iter().all(|k| k.id.0 == k.id.1),
        "no step's picture"
    );
    at(&mut runtime, 2_010 + faraday_atoms::motion::PAGE_TURN_MS);
    assert_eq!(kept_secret(&runtime), (0, 0), "the turn over");

    let mut runtime = on_a_step(&[0]);
    to_step(&mut runtime, 1, 2_000);
    assert_eq!(kept_secret(&runtime), (1, 1));
    locking(&mut runtime);
    assert_eq!(kept_secret(&runtime), (0, 0), "a lock, its seal under way");

    let mut runtime = on_a_step(&[0]);
    to_step(&mut runtime, 1, 2_000);
    assert_eq!(kept_secret(&runtime), (1, 1));
    send(&mut runtime, Addr::App(Msg::End(End::PowerOff)));
    assert_eq!(kept_secret(&runtime), (0, 0), "an end hides the scope");
}

/// Invariant: A hide on its own (a screen capture may be near, a sheet comes over the page) cuts a step's fade short: the kept picture of the secret card is empty at once and the next frame does not draw it.
/// Regression: `Top::Hide` leaves the fade running, so the secret card is still drawn and kept for up to 48 ms after the hide.
/// Owner: runtime
#[test]
fn a_hide_ends_the_step_fade_and_empties_its_picture() {
    let mut runtime = on_a_step(&[0]);
    to_step(&mut runtime, 1, 2_000);
    assert_eq!(kept_secret(&runtime), (1, 1));
    send(&mut runtime, Addr::App(Msg::Hide));
    assert_eq!(kept_secret(&runtime), (0, 0), "emptied by the hide");
    at(&mut runtime, 2_010);
    assert_eq!(kept_secret(&runtime), (0, 0));
    assert!(
        runtime.frame.last().is_some_and(|out| !out.secret),
        "the secret card is not drawn"
    );
}

/// Invariant: A second step change within the fade out from a secret card keeps no copy of the card's faded picture: nothing secret is kept 48 ms after the first change.
/// Regression: The second change copies the faded frame again and reads it for another 48 ms, so a run of presses keeps the secret on screen.
/// Owner: runtime
#[test]
fn a_second_change_in_the_fade_out_keeps_no_secret_copy() {
    let mut runtime = on_a_step(&[0]);
    to_step(&mut runtime, 1, 2_000);
    assert_eq!(kept_secret(&runtime), (1, 1));
    to_step(&mut runtime, 2, 2_030);
    assert_eq!(kept_secret(&runtime), (0, 0), "no fresh copy");
    to_step(&mut runtime, 1, 2_040);
    assert_eq!(kept_secret(&runtime).0, 0);
    at(&mut runtime, 2_048);
    assert_eq!(
        kept_secret(&runtime).0,
        0,
        "nothing secret 48 ms after the first change"
    );
}

/// Invariant: A step change towards a card that shows a secret fades through, the incoming card drawn live, and no copy of it is kept.
/// Regression: The fade from a plain card towards a secret one keeps a picture of the secret card, or does not run.
/// Owner: runtime
#[test]
fn a_fade_towards_a_secret_card_keeps_no_copy_of_it() {
    use faraday_atoms::motion::{STEP_FADE_MS, STEP_FADE_OUT_MS};
    let mut runtime = on_a_step(&[1]);
    let old = pixels(&mut runtime);
    to_step(&mut runtime, 1, 2_000);
    assert_eq!(pixels(&mut runtime), old, "the fade runs");
    for ms in (0..STEP_FADE_MS + 100).step_by(8) {
        at(&mut runtime, 2_000 + ms);
        // The plain card before, while it fades out; of the card coming in, nothing.
        let kept = usize::from(ms < STEP_FADE_OUT_MS);
        assert_eq!(kept_secret(&runtime), (0, kept), "at {ms} ms");
    }
    assert!(runtime.frame.last().is_some_and(|out| out.secret));
}

/// Invariant: A frame faded out from a secret card is not kept as a frost under a sheet drawn during the fade, and no frame is kept past the fade's end.
/// Regression: A sheet opened during the fade keeps the faded secret card as its frost.
/// Owner: runtime
#[test]
fn no_frost_is_kept_of_a_fade_from_a_secret_card() {
    let mut runtime = on_a_step(&[0]);
    to_step(&mut runtime, 1, 2_000);
    STEP_SHEET.set(true);
    at(&mut runtime, 2_010);
    let kept = runtime.seen().kept;
    assert!(kept.iter().all(|k| k.id.1.scope == "test step"), "no frost");
    assert_eq!(runtime.frame.frosts.len(), 0);
}

// A change of page or of the sheets over it (04 §8.3, V19, `docs/MOTION.md`).

thread_local! {
    /// The page the test draws: `PAGE` or, when set, `REGION`.
    static TURNED: core::cell::Cell<bool> = const { core::cell::Cell::new(false) };
    /// The pages (`PAGE` bit 0, `REGION` bit 1) that show a secret.
    static TURN_SECRET: core::cell::Cell<u32> = const { core::cell::Cell::new(0) };
    /// A sheet is drawn over the page.
    static TURN_SHEET: core::cell::Cell<bool> = const { core::cell::Cell::new(false) };
}

/// Two pages that differ in what they draw, either of which may show a secret or have a sheet
/// over it.
fn draw_turn(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    let turned = TURNED.get();
    ui.set_page(if turned { REGION } else { PAGE });
    ui.fill(
        0.0,
        300.0,
        100.0,
        100.0,
        0.0,
        faraday_tokens::palette::Role::Surface.paint(),
    );
    let x = if turned { 160.0 } else { 20.0 };
    ui.shadow(x, 20.0, 120.0, 200.0, 8.0, 4);
    if TURN_SECRET.get() & (1 << u32::from(turned)) != 0 {
        ui.showing(&faraday_atoms::Shown::secret("abandon"), |_| {});
    }
    if TURN_SHEET.get() {
        ui.backdrop(SHEET);
        ui.add_sheet(SHEET);
        ui.layer += 1;
        ui.shadow(40.0, 300.0, 200.0, 100.0, 8.0, 4);
    }
}

/// A runtime on `PAGE`, drawn at 1 000 ms, with the pages in `secret` showing a secret, under
/// `motion`.
fn on_a_page(secret: u32, motion: settings::Motion) -> Runtime<Device> {
    TURNED.set(false);
    TURN_SHEET.set(false);
    TURN_SECRET.set(secret);
    let mut runtime = drawing(draw_turn);
    runtime
        .tops
        .settings
        .as_mut()
        .expect("settings")
        .settings
        .appearance
        .motion = motion;
    at(&mut runtime, 1_000);
    runtime
}

/// Invariant: A change of page under Motion On turns from a copy of the page before: the frame part way is neither page, the screen asks frames until the end, and at the end the new page is drawn whole and no copy is kept; under Off the new page is drawn at once and nothing is kept.
/// Regression: The turn's copy is never shown, or is kept after the turn; or a person who turned motion off still sees the old page.
/// Owner: runtime
#[test]
fn a_change_of_page_turns_from_a_kept_frame_unless_motion_is_off() {
    use faraday_atoms::motion::PAGE_TURN_MS;
    let mut runtime = on_a_page(0, settings::Motion::On);
    let old = pixels(&mut runtime);
    TURNED.set(true);
    at(&mut runtime, 2_000);
    assert_eq!(pixels(&mut runtime), old, "the old page at the change");
    assert!(kept_secret(&runtime).1 > 0, "from a copy");
    at(&mut runtime, 2_000 + PAGE_TURN_MS / 2);
    let mid = pixels(&mut runtime);
    assert_eq!(runtime.frame.pace(), port::values::Pace::Moving);
    at(&mut runtime, 2_000 + PAGE_TURN_MS);
    let new = pixels(&mut runtime);
    assert_ne!(mid, old);
    assert_ne!(mid, new);
    assert_ne!(new, old);
    assert_eq!(kept_secret(&runtime), (0, 0), "no copy past the turn");
    assert_eq!(runtime.frame.pace(), port::values::Pace::Rest);

    let mut runtime = on_a_page(0, settings::Motion::Off);
    TURNED.set(true);
    at(&mut runtime, 2_000);
    let at_once = pixels(&mut runtime);
    assert_eq!(at_once, new, "the new page at once");
    assert_eq!(kept_secret(&runtime), (0, 0));
}

thread_local! {
    /// How the pane test's two pages report the session pane: whether the page turned to is a
    /// flow's (its pane is Your choices) and whether the page turned from is one.
    static PANE_FLOW: core::cell::Cell<(bool, bool)> = const { core::cell::Cell::new((false, false)) };
}

/// Two pages each with a coloured box standing for the session pane, at its place left on the
/// first and right on the second, reported as a menu page's pane or a flow's by `PANE_FLOW`.
fn draw_pane_turn(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    let turned = TURNED.get();
    ui.set_page(if turned { REGION } else { PAGE });
    let (x, flow) = if turned {
        (200.0, PANE_FLOW.get().1)
    } else {
        (20.0, PANE_FLOW.get().0)
    };
    ui.fill(
        x,
        40.0,
        100.0,
        100.0,
        0.0,
        faraday_tokens::palette::Role::Primary.paint(),
    );
    ui.session_pane_at((x, 40.0, 100.0, 100.0), flow);
}

/// The pixel of the frame at unit `(x, y)` (360 pixels wide, one to the unit).
fn pixel_at(frame: &[u8], x: usize, y: usize) -> [u8; 4] {
    let i = (y * 360 + x) * 4;
    [frame[i], frame[i + 1], frame[i + 2], frame[i + 3]]
}

/// Invariant: A change of page into or out of a flow shows the session pane part way between its two places, its own pixels moved and the page fading through around it; a change between two menu pages never moves it, and with motion Off the pane is at its new place at once.
/// Regression: The pane stays at its old place and fades, or jumps, on a change into a flow; or it glides between two menu pages, where it stands still.
/// Owner: runtime
#[test]
fn the_session_pane_glides_into_a_flow_and_not_between_menu_pages() {
    let mid = |flows: (bool, bool), motion| {
        TURNED.set(false);
        PANE_FLOW.set(flows);
        let mut runtime = drawing(draw_pane_turn);
        runtime
            .tops
            .settings
            .as_mut()
            .expect("settings")
            .settings
            .appearance
            .motion = motion;
        at(&mut runtime, 1_000);
        let first = pixels(&mut runtime);
        let ink = pixel_at(&first, 70, 90);
        TURNED.set(true);
        at(&mut runtime, 2_000);
        at(&mut runtime, 2_300);
        let part = pixels(&mut runtime);
        (ink, part)
    };
    // The pane is between its places, by the eased turn, at 300 of 600 ms.
    let e = faraday_atoms::motion::turn_ease(0.5);
    let between = (20.0 + 180.0 * e) as usize + 50;
    let (ink, part) = mid((false, true), settings::Motion::On);
    assert_eq!(
        pixel_at(&part, between, 90),
        ink,
        "the pane between its places"
    );
    assert_ne!(pixel_at(&part, 25, 90), ink, "not at its old place");
    assert_ne!(pixel_at(&part, 295, 90), ink, "nor at its new one");
    // Out of a flow it glides as well.
    let (ink, part) = mid((true, false), settings::Motion::On);
    assert_eq!(pixel_at(&part, between, 90), ink, "out of a flow");
    // Between two menu pages it stands still: nothing is drawn between the places.
    let (ink, part) = mid((false, false), settings::Motion::On);
    assert_ne!(
        pixel_at(&part, between, 90),
        ink,
        "no glide between menu pages"
    );
    // Motion Off: the new page at once, the pane at its new place.
    let (ink, part) = mid((false, true), settings::Motion::Off);
    assert_eq!(pixel_at(&part, 250, 90), ink, "at once under Off");
    assert_ne!(pixel_at(&part, 25, 90), ink);
}

/// Dark mode set on the runtime's settings.
fn go_dark(runtime: &mut Runtime<Device>) {
    runtime
        .tops
        .settings
        .as_mut()
        .expect("settings")
        .settings
        .appearance
        .dark = true;
}

/// Invariant: A change of mode cross-fades the whole frame from a copy of the one before over 350 ms: the frame at the change is the old one, the frame part way is neither, the screen asks frames until the end and then draws the new look whole and keeps no copy; under Off the new look is there at once; from a frame that showed a secret it is there at once and nothing is copied.
/// Regression: A change of theme jumps in though motion is on; the faded copy is kept after the fade; a secret frame is copied to blend from; or Off still fades.
/// Owner: runtime
#[test]
fn a_change_of_mode_cross_fades_unless_motion_is_off_or_a_secret_shows() {
    let mut runtime = on_a_page(0, settings::Motion::On);
    let old = pixels(&mut runtime);
    go_dark(&mut runtime);
    at(&mut runtime, 2_000);
    assert_eq!(pixels(&mut runtime), old, "the old look at the change");
    assert_eq!(runtime.frame.pace(), port::values::Pace::Moving);
    at(&mut runtime, 2_150);
    let mid = pixels(&mut runtime);
    at(&mut runtime, 2_400);
    let new = pixels(&mut runtime);
    assert_ne!(mid, old);
    assert_ne!(mid, new);
    assert_ne!(new, old);
    assert!(runtime.frame.shade.is_none(), "no copy past the fade");
    assert_eq!(runtime.frame.pace(), port::values::Pace::Rest);

    let mut runtime = on_a_page(0, settings::Motion::Off);
    go_dark(&mut runtime);
    at(&mut runtime, 2_000);
    assert_eq!(pixels(&mut runtime), new, "at once under Off");
    assert!(runtime.frame.shade.is_none());

    let mut runtime = on_a_page(1, settings::Motion::On);
    go_dark(&mut runtime);
    at(&mut runtime, 2_000);
    assert!(runtime.frame.shade.is_none(), "no copy of a secret frame");
    assert_eq!(runtime.frame.pace(), port::values::Pace::Rest, "at once");
}

/// Invariant: A second change of mode, after the first fade ended, cross-fades from the frame on screen at that change: the buffer the first fade kept is reused and holds nothing of the first fade's picture.
/// Regression: A reused fade buffer is not emptied, so the second fade blends from the first fade's old picture, or from a stale tail of it.
/// Owner: runtime
#[test]
fn a_second_change_of_mode_fades_from_the_frame_then_on_screen() {
    let mut runtime = on_a_page(0, settings::Motion::On);
    let light = pixels(&mut runtime);
    go_dark(&mut runtime);
    at(&mut runtime, 2_000);
    at(&mut runtime, 2_400);
    let dark = pixels(&mut runtime);
    assert!(runtime.frame.shade.is_none());
    runtime
        .tops
        .settings
        .as_mut()
        .expect("settings")
        .settings
        .appearance
        .dark = false;
    at(&mut runtime, 3_000);
    assert_eq!(
        pixels(&mut runtime),
        dark,
        "the dark look at the change back"
    );
    at(&mut runtime, 3_150);
    let mid = pixels(&mut runtime);
    assert_ne!(mid, dark);
    assert_ne!(mid, light);
    at(&mut runtime, 3_400);
    assert_eq!(pixels(&mut runtime), light, "the light look whole after it");
}

/// Invariant: A change of page from a page that showed a secret turns like any other, from the one copy in the wiping buffer, the frames of the turn counting as showing a secret; the copy is empty when the turn ends and when a lock or a hide cuts it short; a change to a page that shows one turns from the page before, which showed none, and the frames of the turn count as showing one.
/// Regression: A change away from a secret card is shown at once while every other change fades (F318 point 7); or the copy outlives its turn, a lock or a hide.
/// Owner: runtime
#[test]
fn a_change_of_page_from_a_secret_page_turns_from_a_copy_that_is_wiped() {
    let mut runtime = on_a_page(1, settings::Motion::On);
    let old = pixels(&mut runtime);
    TURNED.set(true);
    at(&mut runtime, 2_000);
    assert_eq!(pixels(&mut runtime), old, "the old page at the change");
    assert_eq!(kept_secret(&runtime), (1, 1), "from a secret page");
    assert!(runtime.frame.last().is_some_and(|out| out.secret));
    assert_eq!(runtime.frame.pace(), port::values::Pace::Moving, "a turn");
    at(&mut runtime, 2_300);
    let mid = pixels(&mut runtime);
    assert_ne!(mid, old, "part way");
    at(&mut runtime, 2_000 + faraday_atoms::motion::PAGE_TURN_MS);
    assert_eq!(kept_secret(&runtime), (0, 0), "no copy past the turn");
    assert_eq!(runtime.frame.pace(), port::values::Pace::Rest);
    assert!(runtime.frame.last().is_some_and(|out| !out.secret));

    for cut in ["lock", "hide"] {
        let mut runtime = on_a_page(1, settings::Motion::On);
        TURNED.set(true);
        at(&mut runtime, 2_000);
        assert_eq!(kept_secret(&runtime), (1, 1), "{cut}: from a secret page");
        if cut == "lock" {
            send(
                &mut runtime,
                Addr::App(Msg::Lock(Lock {
                    seal: false,
                    idle: true,
                })),
            );
        } else {
            send(&mut runtime, Addr::App(Msg::Hide));
        }
        assert_eq!(kept_secret(&runtime), (0, 0), "{cut} empties the copy");
    }

    let mut runtime = on_a_page(2, settings::Motion::On);
    TURNED.set(true);
    at(&mut runtime, 2_000);
    assert_eq!(kept_secret(&runtime), (0, 1), "to a secret page");
    assert!(runtime.frame.last().is_some_and(|out| out.secret));
    send(
        &mut runtime,
        Addr::App(Msg::Lock(Lock {
            seal: false,
            idle: true,
        })),
    );
    assert_eq!(kept_secret(&runtime), (0, 0), "a lock wipes the copy");
}

/// Invariant: A sheet blends in over 200 ms, linear, whatever the page's time: the frame part way is neither the page alone nor the page under the sheet; a sheet over a page that shows a secret closes at once, with no copy kept.
/// Regression: A sheet opens at once though motion is on, or takes the page's time; or the frame under a secret is copied to blend the sheet out.
/// Owner: runtime
#[test]
fn a_sheet_blends_in_and_out_and_a_secret_one_closes_at_once() {
    let mut runtime = on_a_page(0, settings::Motion::On);
    let page = pixels(&mut runtime);
    TURN_SHEET.set(true);
    at(&mut runtime, 2_000);
    at(&mut runtime, 2_100);
    let mid = pixels(&mut runtime);
    at(&mut runtime, 2_000 + faraday_atoms::motion::SHEET_FADE_MS);
    let sheet = pixels(&mut runtime);
    assert_ne!(mid, page);
    assert_ne!(mid, sheet);
    assert_eq!(
        runtime.frame.pace(),
        port::values::Pace::Rest,
        "over at 200 ms"
    );

    let mut runtime = on_a_page(1, settings::Motion::On);
    TURN_SHEET.set(true);
    at(&mut runtime, 2_000);
    at(&mut runtime, 3_000);
    TURN_SHEET.set(false);
    at(&mut runtime, 4_000);
    assert_eq!(kept_secret(&runtime), (0, 0), "no copy of the secret page");
    assert_eq!(
        runtime.frame.pace(),
        port::values::Pace::Rest,
        "closed at once"
    );
}

// Moved frames (04 K16): a scroll that only moves a region puts back the rows it kept and paints
// the strip the move uncovered.

/// A list of rows whose shadows reach into each other, in a region that moves.
fn draw_rows(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    ui.set_page(PAGE);
    let view = faraday_draw::geom::Rect::new(0, 0, 200, 300);
    ui.region(
        faraday_atoms::region::Region::new(REGION, view).moves(),
        |ui| {
            for i in 0..40_u8 {
                let y = 8.0 + f32::from(i) * 41.0;
                ui.shadow(12.0, y, 150.0, 28.0, 8.0, 2 + i % 3);
                ui.press_box(12.0, y, 150.0, 28.0, Press(i % 2 == 0));
            }
            1700.0_f32
        },
    );
}

/// The same list on a page that shows a secret once the list is drawn.
fn draw_rows_over_secret(view: &View<'_>, ui: &mut Ui<'_, Press>) {
    draw_rows(view, ui);
    ui.showing(&faraday_atoms::Shown::secret("abandon"), |_| {});
}

/// The same list, in the scope as it was built at power on only.
fn draw_rows_at_power(view: &View<'_>, ui: &mut Ui<'_, Press>) {
    if view.started == faraday_kernel::Started::Power {
        draw_rows(view, ui);
    } else {
        ui.set_page(PAGE);
    }
}

fn wheel(runtime: &mut Runtime<Device>, dy: i16) {
    runtime.event(Event::Input(port::event::Input::Wheel {
        at: port::values::Point { x: 50, y: 50 },
        dx: 0,
        dy,
    }));
    refresh(runtime);
}

/// The screen's next refresh, at once: the tick a window sends after input, which draws what
/// the input moved (05 §2.5).
fn refresh(runtime: &mut Runtime<Device>) {
    let now_ms = runtime.clock.now_ms;
    runtime.event(Event::Time(Time {
        now_ms,
        unix_secs: now_ms / 1000,
    }));
}

/// The press targets of the last frame, as text.
fn targets(runtime: &Runtime<Device>) -> Vec<String> {
    runtime
        .hits()
        .iter()
        .map(|hit| format!("{:?} {}", hit.rect, hit.press.0))
        .collect()
}

/// Invariant: A list scrolled by steps that are not whole rows draws the pixels and takes the presses a frame drawn whole draws, and the moved path was taken.
/// Regression: A moved frame leaves a seam at the strip's edge, a shadow cut short, or a row that takes no press; or no frame is ever moved and the saving is lost.
/// Owner: runtime
#[test]
fn a_scrolled_list_draws_what_a_full_redraw_draws() {
    let mut moved = drawing(draw_rows);
    let mut whole = drawing(draw_rows);
    whole.frame.whole_only = true;
    at(&mut moved, 1_000);
    at(&mut whole, 1_000);
    assert_eq!(pixels(&mut moved), pixels(&mut whole));
    for dy in [7, 7, 13, -5, -9, 31, -40, 3, 90, -90, -2] {
        wheel(&mut moved, dy);
        wheel(&mut whole, dy);
        assert_eq!(pixels(&mut moved), pixels(&mut whole), "after {dy}");
        assert_eq!(targets(&moved), targets(&whole), "after {dy}");
    }
    assert!(
        moved.frame.moved >= 8,
        "frames moved: {}",
        moved.frame.moved
    );
    assert_eq!(whole.frame.moved, 0);
}

/// Invariant: Scrolls that come faster than the screen refreshes draw no frame of their own; the next tick draws one frame, the list where the last of them left it, as one scroll of the whole distance draws it; a key that scrolls waits for the tick too, and a press is drawn at once.
/// Regression: Each wheel, trackpad or finger event drew and handed out a whole frame at once, several between two refreshes, so motion stuttered behind the input.
/// Owner: runtime
#[test]
fn a_burst_of_scrolls_is_drawn_once_at_the_next_tick() {
    let scroll = |runtime: &mut Runtime<Device>, dy| {
        runtime.event(Event::Input(port::event::Input::Scroll {
            at: port::values::Point { x: 50, y: 50 },
            dx: 0,
            dy,
        }));
    };
    let mut burst = drawing(draw_rows);
    let mut once = drawing(draw_rows);
    at(&mut burst, 1_000);
    at(&mut once, 1_000);
    let rest = pixels(&mut burst);
    let _ = pixels(&mut once);
    for _ in 0..5 {
        scroll(&mut burst, 7);
        assert!(burst.frame().is_none(), "a scroll drew a frame of its own");
    }
    scroll(&mut once, 35);
    refresh(&mut burst);
    refresh(&mut once);
    let drawn = pixels(&mut burst);
    assert_ne!(drawn, rest, "the tick draws the list moved");
    assert_eq!(drawn, pixels(&mut once), "where the last scroll left it");
    assert!(burst.frame().is_none(), "one frame for the burst");
    burst.event(Event::Input(port::event::Input::Key(
        port::event::Key::Down,
    )));
    assert!(
        burst.frame().is_none(),
        "a key that scrolls waits for the tick"
    );
    refresh(&mut burst);
    assert!(burst.frame().is_some(), "and the tick draws it");
    touch(
        &mut burst,
        port::values::Point { x: 50, y: 50 },
        port::event::TouchPhase::Down,
    );
    assert!(burst.frame().is_some(), "a press is drawn at once");
}

/// Invariant: No row of a frame that showed a secret is kept for a moved frame, and none outlives a lock.
/// Regression: A moved frame pastes the rows of a frame that showed a secret, or they stay in memory after a lock.
/// Owner: runtime
#[test]
fn no_rows_of_a_secret_frame_are_reused_and_none_outlive_a_lock() {
    let mut runtime = drawing(draw_rows_over_secret);
    at(&mut runtime, 1_000);
    assert!(runtime.seen().kept.is_empty(), "a secret page");
    wheel(&mut runtime, 20);
    assert_eq!(runtime.frame.moved, 0);

    let mut runtime = drawing(draw_rows_at_power);
    at(&mut runtime, 1_000);
    assert_eq!(runtime.seen().kept.len(), 1);
    assert!(!runtime.seen().kept[0].secret);
    wheel(&mut runtime, 20);
    assert_eq!(runtime.frame.moved, 1);
    send(
        &mut runtime,
        Addr::App(Msg::Lock(Lock {
            seal: false,
            idle: true,
        })),
    );
    assert!(runtime.seen().kept.is_empty());
}

/// A frame taken, with what it says of the rows it moved.
fn taken(runtime: &mut Runtime<Device>) -> Option<(Vec<u8>, Option<port::frame::Moved>)> {
    runtime
        .frame()
        .map(|frame| (frame.rgba.to_vec(), frame.moved))
}

/// Invariant: A list scrolled under a pointer at rest on a control is drawn as moved frames, the display's pixels after each equal those of a whole frame, and each frame says the rows it moved: the rows of the frame before, moved so, are the rows now.
/// Regression: A hovered control makes every scrolled frame whole; or the frame names a move the pixels do not make, so a display that moves rows shows a seam; or none says anything and the display copies it all.
/// Owner: runtime
#[test]
fn a_scrolled_list_under_a_resting_pointer_says_what_it_moved() {
    let mut moved = drawing(draw_rows);
    let mut whole = drawing(draw_rows);
    whole.frame.whole_only = true;
    for runtime in [&mut moved, &mut whole] {
        at(runtime, 1_000);
        runtime.event(Event::Input(port::event::Input::Hover(Some(
            port::values::Point { x: 50, y: 50 },
        ))));
        at(runtime, 1_001);
    }
    let (mut last, _) = taken(&mut moved).expect("a frame");
    assert_eq!(taken(&mut whole).map(|f| f.0), Some(last.clone()));
    let width = usize::from(moved.facts.facts.display.width);
    let mut said = 0;
    for dy in [7, 13, 13, -5, -9, 31, 4, 9, 2] {
        wheel(&mut moved, dy);
        wheel(&mut whole, dy);
        let (now, plan) = taken(&mut moved).expect("a frame");
        let (all, none) = taken(&mut whole).expect("a frame");
        assert_eq!(now, all, "after {dy}");
        assert_eq!(none, None);
        if let Some(m) = plan {
            said += 1;
            let (x, y) = (m.band.x as usize, m.band.y as usize);
            let (h, dy) = (m.band.h as isize, isize::from(m.dy));
            // Rows well clear of the strip and the shadows beside it, and of the scrollbar.
            let rows = if dy > 0 {
                (y as isize + dy + 60)..(y as isize + h)
            } else {
                (y as isize)..(y as isize + h + dy - 60)
            };
            for r in rows {
                let from = (r - dy) as usize;
                let r = r as usize;
                assert_eq!(
                    now[(r * width + x) * 4..(r * width + x + 100) * 4],
                    last[(from * width + x) * 4..(from * width + x + 100) * 4],
                    "row {r} after {dy}"
                );
            }
        }
        last = now;
    }
    assert!(said >= 6, "frames that said what they moved: {said}");
}

/// Invariant: A move from the session to an offered mode gives the settings owner the mode, then locks, and the next build began as `Moved`; a move from any other part, to Practice or to a mode the product does not offer, locks nothing.
/// Regression: A move lock begun at once drops the asker's answer unread; one that any part may begin, or that goes to a mode not offered, restarts the device where the person asked nothing.
/// Owner: runtime
#[test]
fn a_move_from_the_session_locks_after_the_mode_is_given_and_the_next_build_began_moved() {
    let mut runtime = started(Device::new());
    let before = runtime.generation;
    for (part, mode) in [(true, 2), (false, 0), (false, 3)] {
        let addr = if part {
            Addr::App(Msg::Move(mode))
        } else {
            Addr::Session(Msg::Move(mode))
        };
        send(&mut runtime, addr);
        assert_eq!(runtime.generation, before);
        assert_eq!(runtime.phase(), Phase::Running);
    }
    take_log();
    send(&mut runtime, Addr::Session(Msg::Move(2)));
    let log = take_log();
    let at = |what: &str| log.iter().position(|line| line == what);
    assert!(at("settings:Moved(2)") < at("settings:carry"));
    assert!(at("settings:Moved(2)").is_some());
    assert_eq!(runtime.generation, before + 1);
    assert_eq!(runtime.started, faraday_kernel::Started::Moved);
    assert!(log.contains(&"app:started moved".to_string()));
}

/// Invariant: A lock in the same mode and an empty session's move carry every entry and the files; a change of mode the person chose carries the mode alone and no file, also after a move whose lock stopped.
/// Regression: The files and the entries of a feature crossed a change of mode, which says that it keeps nothing but the mode; or an empty session lost its files by a move; or a move that stopped left the next chosen change to carry everything.
/// Owner: runtime
#[test]
fn a_chosen_change_of_mode_carries_the_mode_alone_and_a_move_carries_everything() {
    BOXES.set(true);
    let lock = || {
        Addr::App(Msg::Lock(Lock {
            seal: true,
            idle: false,
        }))
    };
    let kept = |runtime: &mut Runtime<Device>, addr| {
        let (_, carry) = keep_asked(send(runtime, addr)).expect("the keep is asked");
        crossed(&carry)
    };
    let names = |names: &[&str]| names.iter().map(|n| (*n).to_string()).collect::<Vec<_>>();
    let mode_alone = (0, 0, names(&["settings.mode"]));

    let mut runtime = device_that_ends_its_process();
    assert_eq!(kept(&mut runtime, lock()), (1, 1, names(&["test.token"])));

    let mut runtime = device_that_ends_its_process();
    send(&mut runtime, Addr::Settings(Msg::Moved(2)));
    assert_eq!(kept(&mut runtime, lock()), mode_alone);

    ASKED_MODE.set(None);
    let mut runtime = device_that_ends_its_process();
    assert_eq!(
        kept(&mut runtime, Addr::Session(Msg::Move(2))),
        (
            1,
            1,
            names(&["runtime.moved", "settings.mode", "test.token"])
        )
    );

    ASKED_MODE.set(None);
    let mut runtime = device_that_ends_its_process();
    CLOSES_HELD.set(Some(0));
    assert!(keep_asked(send(&mut runtime, Addr::Session(Msg::Move(2)))).is_none());
    answer_close(&mut runtime, vaults::Closed::Stopped);
    assert_eq!(runtime.phase(), Phase::Running);
    send(&mut runtime, Addr::Settings(Msg::Moved(2)));
    assert_eq!(kept(&mut runtime, lock()), mode_alone);
}

/// Invariant: A move whose cascade reaches the bound before its item runs still gives the settings owner its mode and restarts in it.
/// Regression: The settings owner's message queued as a plain message is dropped at the bound while the lock is carried on, so the device restarts as a move in the mode it was in.
/// Owner: runtime
#[test]
fn a_move_past_the_cascade_bound_still_gives_its_mode_before_the_lock() {
    let mut runtime = started(Device::new());
    let before = runtime.generation;
    send(&mut runtime, Addr::Session(Msg::MoveBehindCascade(2)));
    assert_eq!(runtime.generation, before);
    take_log();
    send(&mut runtime, Addr::App(Msg::Look));
    let log = take_log();
    let at = |what: &str| log.iter().position(|line| line == what);
    assert!(at("settings:Moved(2)").is_some());
    assert!(at("settings:Moved(2)") < at("settings:carry"));
    assert_eq!(runtime.generation, before + 1);
    assert_eq!(runtime.started, faraday_kernel::Started::Moved);
}

/// Invariant: The app's `Top::VaultsLeft` reaches the vault part as `Notice::Left` and then `Notice::Hide`, and no other part.
/// Regression: The runtime's step from the product's note that the vault pages were left to the vault owner's notice was held by no test, so a shown secret could stay in the vault owner's state while Home was up.
/// Owner: runtime
#[test]
fn a_note_that_the_vault_pages_were_left_gives_the_vault_part_its_notice() {
    let mut runtime = started(Device::new());
    take_log();
    send(&mut runtime, Addr::App(Msg::LeaveVaults));
    let log = take_log();
    let at = |what: &str| log.iter().position(|line| line == what);
    assert!(at("vaults:notice Left").is_some());
    assert!(
        at("vaults:notice Hide") > at("vaults:notice Left"),
        "the vault part hides after it is told it was left: {log:?}"
    );
    assert!(!log.contains(&"settings:notice Left".to_string()));
    assert!(!log.contains(&"settings:notice Hide".to_string()));
}

/// A note about a key, as a key added says.
#[derive(Public, Copy, PartialEq, Eq)]
struct Named(Fingerprint);

impl faraday_kernel::Worded for Named {
    fn words(&self, _show: &Show<'_>) -> faraday_kernel::Line {
        faraday_kernel::Line::Fixed("named")
    }

    fn names_key(&self) -> Option<Fingerprint> {
        Some(self.0)
    }
}

/// Invariant: A note stays up for its time and then goes, with a frame drawn at its end and through its fade, whether or not another waits; a note waiting comes up then.
/// Regression: The last note stayed up forever because only a waiting note ever replaced it, and the fade's frames were never wanted so it vanished or froze.
/// Owner: runtime
#[test]
fn a_note_goes_when_its_time_is_over_and_a_frame_is_wanted_at_its_end() {
    use crate::frame::{MOTION_SHORT4, TOAST_SHOW_MS};
    // Whether the tick at `now_ms` draws a frame, and the note on show after it.
    let tick = |runtime: &mut Runtime<Device>, now_ms: u64| {
        let _ = runtime.frame();
        refresh_at(runtime, now_ms);
        let drawn = runtime.frame().is_some();
        (drawn, runtime.notes.up(now_ms).map(|up| up.id))
    };
    let mut runtime = drawing(|_, ui| ui.set_page(PAGE));
    at(&mut runtime, 1_000);
    send(&mut runtime, Addr::App(Msg::Say));
    let end = 1_000 + TOAST_SHOW_MS;
    let (drawn, first) = tick(&mut runtime, end - MOTION_SHORT4 - 1);
    assert!(!drawn && first.is_some(), "it stands, and nothing is drawn");
    assert_eq!(tick(&mut runtime, end - 1), (true, first), "it fades");
    assert_eq!(tick(&mut runtime, end), (true, None), "drawn gone");

    send(&mut runtime, Addr::App(Msg::Say));
    send(&mut runtime, Addr::App(Msg::Say));
    let first = runtime.notes.up(end).map(|up| up.id);
    let (drawn, second) = tick(&mut runtime, end + TOAST_SHOW_MS);
    assert!(drawn && second.is_some() && second != first, "the next");
}

/// Invariant: Dropping the notes of a key withdraws the notes that name it, the one on show and the ones waiting, and no other: the note on show goes and the next waiting comes up at once, a note that names no key keeps its turn, and a dropped note never comes up later.
/// Regression: A drop that emptied the whole queue lost notes about other things unseen, or one that left a dropped note waiting showed a key that was gone once the time had passed.
/// Owner: runtime
#[test]
fn a_note_about_a_removed_key_is_withdrawn_and_the_others_wait_their_turn() {
    let mut runtime = started(Device::new());
    // On show: a note about key 1. Waiting: a note about no key, then another about key 1.
    send(&mut runtime, Addr::App(Msg::SayKey(1)));
    send(&mut runtime, Addr::App(Msg::Say));
    send(&mut runtime, Addr::App(Msg::SayKey(1)));
    send(&mut runtime, Addr::App(Msg::Unsay(1)));
    // The one that names no key is on show now, at once.
    let up = runtime
        .notes
        .up(runtime.clock.now_ms)
        .expect("the next note comes up at once");
    assert!(up.note.names_key().is_none());
    // Once its time passes nothing else comes up: the second note of key 1 was withdrawn too.
    at(&mut runtime, crate::frame::TOAST_SHOW_MS);
    assert!(runtime.notes.up(runtime.clock.now_ms).is_none());
    // A note about another key is not touched, and a note queued after the drop is shown.
    send(&mut runtime, Addr::App(Msg::SayKey(2)));
    send(&mut runtime, Addr::App(Msg::Unsay(1)));
    send(&mut runtime, Addr::App(Msg::SayKey(1)));
    let up = runtime
        .notes
        .up(runtime.clock.now_ms)
        .expect("key 2's note comes up in its turn");
    assert_eq!(up.note.names_key(), Some(Fingerprint([2, 0, 0, 0])));
}

/// A region as tall as its view and wider than it: 400 units of content across a 200 wide view.
fn draw_wide_region(_view: &View<'_>, ui: &mut Ui<'_, Press>) {
    ui.set_page(PAGE);
    let view = faraday_draw::geom::Rect::new(0, 0, 200, 200);
    ui.region(faraday_atoms::region::Region::new(REGION, view), |_| {
        faraday_atoms::region::Extent {
            down: 0.0,
            across: 400.0,
        }
    });
}

/// How far the region is panned across, units.
fn across_state(runtime: &Runtime<Device>) -> f32 {
    runtime
        .motion
        .across_of(&faraday_atoms::ComponentId(PAGE, REGION))
}

fn wheel_dx(runtime: &mut Runtime<Device>, dx: i16, dy: i16) {
    runtime.event(Event::Input(port::event::Input::Wheel {
        at: port::values::Point { x: 50, y: 50 },
        dx,
        dy,
    }));
    refresh(runtime);
}

/// Invariant: A wheel or a trackpad with a sideways part pans a region whose content is wider than its view, at once and within its content, shows its bar along the foot until it fades, and moves a region that fits not at all.
/// Regression: The sideways part of the input is dropped by the runtime, so a sheet wider than the view keeps its right part out of reach for good; or a page that fits is moved or redrawn by it.
/// Owner: runtime
#[test]
fn a_sideways_wheel_pans_a_wide_region_and_a_region_that_fits_ignores_it() {
    let mut runtime = drawing(draw_wide_region);
    at(&mut runtime, 1_000);
    let before = pixels(&mut runtime);
    wheel_dx(&mut runtime, 48, 0);
    assert!(across_state(&runtime) > 0.0, "a notch across pans it");
    let shown = pixels(&mut runtime);
    assert_ne!(before, shown, "the pan draws, with its bar along the foot");
    at(&mut runtime, 11_000);
    assert_ne!(shown, pixels(&mut runtime), "the bar along the foot fades");
    for _ in 0..20 {
        wheel_dx(&mut runtime, 48, 0);
    }
    assert!(
        (across_state(&runtime) - 400.0).abs() < 1.0,
        "it stops at the end of its content: {}",
        across_state(&runtime)
    );
    wheel_dx(&mut runtime, -48, 0);
    assert!(across_state(&runtime) < 400.0, "and comes back");
    runtime.event(Event::Input(port::event::Input::Scroll {
        at: port::values::Point { x: 50, y: 50 },
        dx: -2000,
        dy: 0,
    }));
    assert_eq!(across_state(&runtime), 0.0, "a trackpad too, to the start");

    let mut runtime = drawing(draw_region);
    at(&mut runtime, 1_000);
    let before = pixels(&mut runtime);
    wheel_dx(&mut runtime, 96, 0);
    runtime.event(Event::Input(port::event::Input::Scroll {
        at: port::values::Point { x: 50, y: 50 },
        dx: 90,
        dy: 0,
    }));
    assert_eq!(across_state(&runtime), 0.0);
    assert!(
        pixels(&mut runtime).is_empty(),
        "nothing moved, so no frame was asked for"
    );
    assert!(!before.is_empty());
}

/// Invariant: Right and Left pan the region that is wider than its view by a notch with no typed line to take them, and a finger dragged sideways on it pans it with the finger.
/// Regression: Only a wheel pans across, so a keyboard or a touch screen cannot reach the part of a wide sheet that is out of view.
/// Owner: runtime
#[test]
fn the_arrow_keys_and_a_dragging_finger_pan_a_wide_region() {
    use port::event::{Key, TouchPhase};
    let mut runtime = drawing(draw_wide_region);
    at(&mut runtime, 1_000);
    runtime.event(Event::Input(port::event::Input::Key(Key::Right)));
    let one = across_state(&runtime);
    assert!(one > 0.0, "Right pans");
    runtime.event(Event::Input(port::event::Input::Key(Key::Left)));
    assert_eq!(across_state(&runtime), 0.0, "Left brings it back");
    let start = port::values::Point { x: 150, y: 100 };
    touch(&mut runtime, start, TouchPhase::Down);
    touch(
        &mut runtime,
        port::values::Point { x: 100, y: 100 },
        TouchPhase::Move,
    );
    touch(
        &mut runtime,
        port::values::Point { x: 60, y: 100 },
        TouchPhase::Move,
    );
    touch(
        &mut runtime,
        port::values::Point { x: 60, y: 100 },
        TouchPhase::Up,
    );
    assert!(
        across_state(&runtime) > 40.0,
        "dragging left pans right: {}",
        across_state(&runtime)
    );
}

/// The reason the runtime keeps for the last refused press, as `present` reads it: the words and
/// the layer.
fn refused(runtime: &Runtime<Device>) -> Option<(String, u8)> {
    let memo = faraday_kernel::Memo::new();
    let show = crate::facts::show_of(&memo, None, runtime.notes.refused());
    show.refused().map(|(note, layer, _)| {
        let words = match note.words(&show) {
            faraday_kernel::Line::Fixed(text) => text.to_string(),
            faraday_kernel::Line::Filled(text) => text.as_str().to_string(),
        };
        (words, layer)
    })
}

/// A touch down and up at the middle of the `n`th hit of the last frame.
fn tap(runtime: &mut Runtime<Device>, n: usize, now_ms: u64) {
    use port::event::TouchPhase::{Down, Up};
    let rect = runtime.hits()[n].rect;
    let on = port::values::Point {
        x: rect.x + rect.w / 2,
        y: rect.y + rect.h / 2,
    };
    touch(runtime, on, Down);
    touch(runtime, on, Up);
    at(runtime, now_ms);
}

/// Invariant: A refused press's reason is kept, with the layer pressed, until the next press: 0 on the page, 1 on a sheet over it; it is never put in the note queue, and a note sent while it is kept still goes to the queue.
/// Regression: A refusal sent as a note reached no screen (the frames show no snackbar) or was gone in seconds on the Pi; one kept after the next press stood under a control that was no longer refused.
/// Owner: runtime
#[test]
fn a_refused_press_is_kept_with_its_layer_until_the_next_press_and_never_queued() {
    let mut runtime = drawing(draw_button_then_sheet);
    at(&mut runtime, 1_000);
    REFUSE_FAN.set(true);
    tap(&mut runtime, 1, 1_100);
    REFUSE_FAN.set(false);
    assert_eq!(refused(&runtime), Some(("busy".to_string(), 0)));
    assert!(
        runtime.notes.up(runtime.clock.now_ms).is_none(),
        "a refusal is not a note"
    );
    // A note meanwhile goes to the queue; the refusal stays where it is.
    send(&mut runtime, Addr::App(Msg::Say));
    assert!(runtime.notes.up(runtime.clock.now_ms).is_some());
    assert_eq!(refused(&runtime), Some(("busy".to_string(), 0)));
    // The next press, not refused, takes it away.
    tap(&mut runtime, 1, 1_200);
    assert_eq!(refused(&runtime), None);
    // On the sheet over the page, it is kept with the sheet's layer.
    at(&mut runtime, 5_000);
    REFUSE_FAN.set(true);
    tap(&mut runtime, 0, 5_100);
    REFUSE_FAN.set(false);
    assert_eq!(refused(&runtime), Some(("busy".to_string(), 1)));
    take_log();
}

/// Invariant: A refused press's reason goes with Back, with Escape and with a lock.
/// Regression: A reason kept past Back stood on the page it was not pressed on; one kept past a lock outlived the scope.
/// Owner: runtime
#[test]
fn a_refused_press_goes_with_back_escape_and_a_lock() {
    use port::event::{Input, Key};
    let refuse = |runtime: &mut Runtime<Device>| {
        REFUSE_FAN.set(true);
        tap(runtime, 1, 1_100);
        REFUSE_FAN.set(false);
        assert!(refused(runtime).is_some());
    };
    let mut runtime = drawing(draw_two_buttons);
    at(&mut runtime, 1_000);
    refuse(&mut runtime);
    runtime.event(Event::Input(Input::Back));
    assert_eq!(refused(&runtime), None, "Back");
    refuse(&mut runtime);
    key(&mut runtime, Key::Escape, true);
    assert_eq!(refused(&runtime), None, "Escape");
    refuse(&mut runtime);
    send(
        &mut runtime,
        Addr::App(Msg::Lock(Lock {
            seal: true,
            idle: false,
        })),
    );
    assert_eq!(refused(&runtime), None, "a lock");
    take_log();
}

thread_local! {
    /// The way out the sheet of `draw_closing_sheet` records: none (no sheet), a press, or held.
    static CLOSE: std::cell::Cell<Option<faraday_atoms::Close<bool>>> =
        const { std::cell::Cell::new(None) };
}

/// A control on the page, and over it the sheet `CLOSE` asks for, recording its way out.
fn draw_closing_sheet(view: &View<'_>, ui: &mut Ui<'_, Press>) {
    draw_two_buttons(view, ui);
    if let Some(close) = CLOSE.get() {
        ui.clear_hits();
        ui.backdrop(SHEET);
        ui.add_sheet(SHEET);
        ui.layer += 1;
        ui.press_box(10.0, 400.0, 100.0, 60.0, Press(false));
        ui.close(close.lifted(Press));
    }
}

/// Invariant: Back, Escape and the mouse's back button over an open sheet send the sheet's close press and reach no root: the sheet goes and the page under it stays; a held sheet takes them and sends nothing; with no sheet up they are the root's back.
/// Regression: Back over a sheet leaves the page behind it (each product's own back missed a sheet), or a held sheet such as a wipe in progress is closed by Back.
/// Owner: runtime
#[test]
fn back_and_escape_close_the_top_sheet_first_and_a_held_one_takes_them() {
    use port::event::{Input, Key};
    let mut runtime = drawing(draw_closing_sheet);
    let roots = || ROOT_INPUTS.with(std::cell::Cell::get);
    for (n, input) in [Input::Back, Input::Key(Key::Escape)]
        .into_iter()
        .enumerate()
    {
        let now = 1_000 * (n as u64 + 1);
        CLOSE.set(Some(faraday_atoms::Close::Press(false)));
        at(&mut runtime, now);
        take_log();
        let before = roots();
        runtime.event(Event::Input(input));
        assert_eq!(presses(), 1, "{input:?} over a sheet presses its close");
        assert_eq!(
            roots(),
            before,
            "{input:?} over a sheet is not the root's back"
        );

        CLOSE.set(Some(faraday_atoms::Close::Held));
        at(&mut runtime, now + 300);
        take_log();
        runtime.event(Event::Input(input));
        assert_eq!(presses(), 0, "{input:?} over a held sheet sends nothing");
        assert_eq!(
            roots(),
            before,
            "{input:?} over a held sheet is not the root's back"
        );

        CLOSE.set(None);
        at(&mut runtime, now + 600);
        runtime.event(Event::Input(input));
        assert_eq!(presses(), 0);
        assert_eq!(
            roots(),
            before + 1,
            "{input:?} with no sheet is the root's back"
        );
    }
    take_log();
}

thread_local! {
    /// Whether `draw_way_back` draws the page's way back.
    static WAY_BACK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A control on the page, recorded as the page's way back while `WAY_BACK` says so.
fn draw_way_back(view: &View<'_>, ui: &mut Ui<'_, Press>) {
    draw_two_buttons(view, ui);
    if WAY_BACK.get() {
        ui.back(Press(true));
    }
}

/// Invariant: With no sheet up, Back, Escape and the mouse's back button press the way back the page drew in its top app bar, and reach no root; a page with no way back drawn leaves them to the root's back.
/// Regression: Escape on a page below a destination goes to the navigation's back while the bar's chevron goes elsewhere (a vault item's way back, a flow's step before), so the two ways back disagree.
/// Owner: runtime
#[test]
fn back_and_escape_press_the_pages_way_back_where_one_is_drawn() {
    use port::event::{Input, Key};
    let mut runtime = drawing(draw_way_back);
    let roots = || ROOT_INPUTS.with(std::cell::Cell::get);
    for (n, input) in [Input::Back, Input::Key(Key::Escape)]
        .into_iter()
        .enumerate()
    {
        let now = 1_000 * (n as u64 + 1);
        WAY_BACK.set(true);
        at(&mut runtime, now);
        take_log();
        let before = roots();
        runtime.event(Event::Input(input));
        assert_eq!(presses(), 1, "{input:?} presses the way back");
        assert_eq!(
            roots(),
            before,
            "{input:?} with a way back is not the root's"
        );

        WAY_BACK.set(false);
        at(&mut runtime, now + 300);
        take_log();
        runtime.event(Event::Input(input));
        assert_eq!(presses(), 0);
        assert_eq!(
            roots(),
            before + 1,
            "{input:?} with none is the root's back"
        );
    }
    WAY_BACK.set(false);
    take_log();
}

/// A routed field drawn focused on a page with a way back, and over it the sheet `CLOSE` asks for.
fn draw_field_with_way_back(view: &View<'_>, ui: &mut Ui<'_, Press>) {
    draw_routed(ui, false);
    ui.back(Press(true));
    if let Some(close) = CLOSE.get() {
        ui.clear_hits();
        ui.backdrop(SHEET);
        ui.add_sheet(SHEET);
        ui.layer += 1;
        ui.press_box(10.0, 400.0, 100.0, 60.0, Press(false));
        ui.close(close.lifted(Press));
    }
    let _ = view;
}

/// Invariant: Escape closes the open sheet first, then leaves the field typing goes to (it takes no key and the page stays), and with no field left is the page's way back; a press on the field makes it take keys again.
/// Regression: Escape in a focused field went to the page's way back at once and left the page with what was typed in it.
/// Owner: runtime
#[test]
fn escape_closes_a_sheet_then_leaves_the_field_then_leaves_the_page() {
    use port::event::Key;
    let mut runtime = drawing(draw_field_with_way_back);
    let on_field = port::values::Point { x: 40, y: 38 };

    // A sheet over the focused field: Escape closes the sheet, the field is still the one typed in.
    CLOSE.set(Some(faraday_atoms::Close::Press(false)));
    at(&mut runtime, 1_000);
    take_log();
    key(&mut runtime, Key::Escape, true);
    assert_eq!(presses(), 1, "Escape over a sheet presses its close");
    CLOSE.set(None);
    at(&mut runtime, 1_300);
    key(&mut runtime, Key::Char('a'), true);
    assert_eq!(presses(), 1, "the field under the sheet still takes keys");

    // No sheet: Escape leaves the field and the page stays.
    key(&mut runtime, Key::Escape, true);
    assert_eq!(presses(), 0, "Escape in a field is not the way back");
    at(&mut runtime, 1_600);
    key(&mut runtime, Key::Char('a'), true);
    assert_eq!(presses(), 0, "the field left takes no key");
    // The next Escape finds no field: the page's way back.
    key(&mut runtime, Key::Escape, true);
    assert_eq!(presses(), 1, "a second Escape is the page's way back");

    // A press on the field reaches it again.
    let mut runtime = drawing(draw_field_with_way_back);
    at(&mut runtime, 1_000);
    key(&mut runtime, Key::Escape, true);
    at(&mut runtime, 1_300);
    take_log();
    touch(&mut runtime, on_field, port::event::TouchPhase::Down);
    touch(&mut runtime, on_field, port::event::TouchPhase::Up);
    at(&mut runtime, 1_600);
    take_log();
    key(&mut runtime, Key::Char('a'), true);
    assert_eq!(presses(), 1, "a press on the field takes it back");
    take_log();
}

/// The page and its step at first; from the fifth second the flow is on another step; from the
/// ninth, another page with a sheet over it; from the thirteenth, the same page with no sheet.
fn draw_changing(view: &View<'_>, ui: &mut Ui<'_, Press>) {
    const STEPS: [faraday_atoms::Anchor; 2] = [
        faraday_atoms::Anchor {
            scope: "test.step",
            n: 1,
        },
        faraday_atoms::Anchor {
            scope: "test.step",
            n: 2,
        },
    ];
    const OTHER: faraday_atoms::Anchor = faraday_atoms::Anchor {
        scope: "test.other",
        n: 0,
    };
    let now = view.clock.now_ms;
    if now < 9_000 {
        draw_two_buttons(view, ui);
        ui.set_step(STEPS[usize::from(now >= 5_000)]);
        return;
    }
    ui.set_page(OTHER);
    ui.press_box(10.0, 10.0, 100.0, 60.0, Press(true));
    ui.press_box(10.0, 200.0, 100.0, 60.0, Press(false));
    if now < 13_000 {
        ui.clear_hits();
        ui.backdrop(SHEET);
        ui.add_sheet(SHEET);
        ui.layer += 1;
        ui.press_box(10.0, 400.0, 100.0, 60.0, Press(false));
    }
}

/// Invariant: A refused press's reason goes, with no press, once its layer shows something else: the flow on another step, another page, or the sheet it was pressed on closed.
/// Regression: A press refused while a step's job ran stayed at the foot after the job's answer moved the flow on, and on the page the flow returned to.
/// Owner: runtime
#[test]
fn a_refused_press_goes_when_its_layer_shows_something_else() {
    let mut runtime = drawing(draw_changing);
    let refuse = |runtime: &mut Runtime<Device>, n: usize, now_ms: u64| {
        REFUSE_FAN.set(true);
        tap(runtime, n, now_ms);
        REFUSE_FAN.set(false);
    };
    at(&mut runtime, 1_000);
    refuse(&mut runtime, 1, 1_100);
    at(&mut runtime, 2_000);
    assert!(refused(&runtime).is_some(), "the same step still shows");
    at(&mut runtime, 5_000);
    assert_eq!(refused(&runtime), None, "the flow on another step");
    refuse(&mut runtime, 1, 5_100);
    assert!(refused(&runtime).is_some());
    at(&mut runtime, 9_000);
    assert_eq!(refused(&runtime), None, "another page");
    refuse(&mut runtime, 0, 9_100);
    assert_eq!(refused(&runtime), Some(("busy".to_string(), 1)));
    at(&mut runtime, 13_000);
    assert_eq!(refused(&runtime), None, "the sheet closed");
    take_log();
}

/// Invariant: A drag that goes down on a field whose owner keeps the caret places the caret where it began and then hands the field the places it is dragged to, as a drag; a drag on a field that keeps none sends nothing and pans.
/// Regression: A drag on a field pans the page and selects nothing, or one on a plain field is handed to it as a selection.
/// Owner: runtime
#[test]
fn a_drag_on_a_field_that_keeps_its_caret_selects() {
    use port::event::TouchPhase;
    let (from, to) = (
        port::values::Point { x: 40, y: 38 },
        port::values::Point { x: 90, y: 38 },
    );
    let mut runtime = drawing(draw_noted_field);
    at(&mut runtime, 1_000);
    let _ = PLACED.take();
    let _ = presses();
    touch(&mut runtime, from, TouchPhase::Down);
    touch(&mut runtime, to, TouchPhase::Move);
    assert!(PLACED.take().is_some_and(|p| p.drag), "a drag place");
    touch(&mut runtime, to, TouchPhase::Up);
    at(&mut runtime, 1_050);
    assert!(presses() >= 3, "the field's press, the place, the drag");

    let mut runtime = drawing(draw_plain_field);
    at(&mut runtime, 1_000);
    let _ = presses();
    touch(&mut runtime, from, TouchPhase::Down);
    touch(&mut runtime, to, TouchPhase::Move);
    touch(&mut runtime, to, TouchPhase::Up);
    at(&mut runtime, 1_050);
    assert_eq!(presses(), 0);
}

/// What the frame the shell takes says it changed: the whole display, or the rows it names.
fn said_changed(runtime: &mut Runtime<Device>) -> (bool, Vec<port::frame::Rect>) {
    let frame = runtime.frame().expect("a frame");
    assert!(
        frame.rgba.iter().all(|&b| b == 0),
        "the page draws nothing: no row differs from a zeroed buffer"
    );
    let whole = frame.changed
        == [port::frame::Rect {
            x: 0,
            y: 0,
            w: i32::from(frame.width),
            h: i32::from(frame.height),
        }];
    (whole, frame.changed.to_vec())
}

/// Invariant: The frame the shell takes says the whole display changed for the first frame, for the first frame at a new size and for the first frame after a lock, even where the frame differs from nothing kept; a frame drawn again over the same picture says only its first row.
/// Regression: With the changed rows found only by comparing against the frame buffer, a new size or a lock (which zero the buffer) said only the rows the page paints, so a window or panel keeping its old picture showed the rest of it stale.
/// Owner: runtime
#[test]
fn the_first_frame_a_new_size_and_a_lock_say_the_whole_display() {
    let mut runtime = drawing(|_, ui| ui.set_page(PAGE));
    at(&mut runtime, 1_000);
    assert!(said_changed(&mut runtime).0, "the first frame");
    at(&mut runtime, 2_000);
    let (whole, said) = said_changed(&mut runtime);
    assert!(!whole, "a frame drawn again: {said:?}");
    let mut display = runtime.facts.facts.display;
    display.width = 400;
    runtime.event(Event::Display(display));
    at(&mut runtime, 3_000);
    assert!(said_changed(&mut runtime).0, "a new size");
    at(&mut runtime, 4_000);
    assert!(!said_changed(&mut runtime).0, "drawn again at that size");
    send(
        &mut runtime,
        Addr::App(Msg::Lock(Lock {
            seal: false,
            idle: true,
        })),
    );
    assert_eq!(runtime.phase(), Phase::Running, "the scope built again");
    at(&mut runtime, 5_000);
    assert!(said_changed(&mut runtime).0, "the first frame after a lock");
}
