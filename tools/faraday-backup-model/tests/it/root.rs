//! The app the model drives: the settings, session and vault owners and the wallets area, as every
//! product has them, under a root with no frame. A step's message goes in through `Root::input` and
//! what stands is read in `Root::follows`, so the runtime routes, refuses, runs jobs, locks and
//! carries as it does in a product.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{self, KeyInput};
use faraday_kernel::{
    AtLock, Carried, Ctx, Effects, Facts, Feature, KeyId, Line, Lock, Message, Mode, Modes, Notice,
    Public, Show, Top, View,
};
use faraday_keys::vault::VaultId;
use faraday_organisms::Ui;
use faraday_port::bytes::Bytes;
use faraday_port::event::Input;
use faraday_runtime::{Addr, Nothing, Root, Stream, Tops};
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault_contents::Edit;
use faraday_wallets_area::{Msg as AreaMsg, Out as AreaOut, State as AreaState, Wallets};

use crate::look::{Look, look};

thread_local! {
    /// The messages waiting to go in.
    static QUEUE: RefCell<VecDeque<Addr<Model>>> = const { RefCell::new(VecDeque::new()) };
    /// What stands is to be read after the next event.
    static WANTED: Cell<bool> = const { Cell::new(false) };
    /// What stood when it was last read.
    static LOOKED: RefCell<Option<Look>> = const { RefCell::new(None) };
    /// The lines told since they were last taken: notes and refused presses, in words.
    static TOLD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// The one codex32 string a round last asked Add a key for.
    static ASKED: RefCell<Option<session::WantedString>> = const { RefCell::new(None) };
    /// The record to be moved or copied: the vault it is in, the one it goes to, its place, and
    /// whether it is moved.
    static STAGE: Cell<Option<(VaultId, VaultId, usize, bool)>> = const { Cell::new(None) };
    /// The move or the copy of that record, as the vault's page asks it.
    static STAGED: RefCell<Option<Edit>> = const { RefCell::new(None) };
    /// The last file read for the test.
    static READ: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
}

/// `addr` waits for the next input.
pub fn queue(addr: Addr<Model>) {
    QUEUE.with(|q| q.borrow_mut().push_back(addr));
}

/// Whether a message still waits.
pub fn queued() -> bool {
    QUEUE.with(|q| !q.borrow().is_empty())
}

/// What stands is read after the next event.
pub fn want_look() {
    WANTED.with(|w| w.set(true));
}

/// What was read, once.
pub fn take_look() -> Option<Look> {
    LOOKED.with(|l| l.borrow_mut().take())
}

/// The one codex32 string a round asked Add a key for since this was last read.
pub fn take_asked() -> Option<session::WantedString> {
    ASKED.with(|a| a.borrow_mut().take())
}

/// The lines told since the last call.
pub fn take_told() -> Vec<String> {
    TOLD.with(|t| core::mem::take(&mut *t.borrow_mut()))
}

/// Record `at` of open vault `from` is to be moved to `to`, or with `mv` false copied there: the edit
/// is made at the next look.
pub fn want_staged(from: VaultId, to: VaultId, at: usize, mv: bool) {
    STAGE.with(|s| s.set(Some((from, to, at, mv))));
}

/// That edit, once.
pub fn take_staged() -> Option<Edit> {
    STAGED.with(|s| s.borrow_mut().take())
}

/// The file [`Do::Read`] brought, once.
pub fn take_read() -> Option<Vec<u8>> {
    READ.with(|r| r.borrow_mut().take())
}

/// A person's step in a part of the app the model does not drive by its own messages: the change
/// that part asks of the session.
pub enum Do {
    /// Add a key: what gives it, and its passphrase.
    AddKey(KeyInput, Option<SecretText>),
    /// The key is held for its backup, as a key made here is.
    Hold(KeyId),
    /// Remove a key.
    RemoveKey(KeyId),
    /// Remove every key.
    RemoveAll,
    /// Load a wallet, as one the person has already: its keys need not be here.
    AddWallet(Box<WalletPolicy>, Text),
    /// Read a file of the Inbox or the Outbox.
    Read(faraday_kernel::FileId),
    /// The one codex32 string a round asks for, typed on Add a key with those after it that prove
    /// it: kept, the round is told as Add a key tells it.
    TakeString(session::TakeString),
    /// A file brought in from a stick.
    Bring(Text, Vec<u8>),
}

/// The model's app.
pub struct App;

/// Its state: the wallets area's.
#[derive(AtLock)]
pub struct AppState {
    #[lock(kept)]
    area: AreaState,
}

impl AppState {
    /// The wallets area.
    pub fn area(&self) -> &AreaState {
        &self.area
    }
}

/// Its messages.
#[derive(Message)]
pub enum Msg {
    /// For the wallets area.
    Area(AreaMsg),
    /// A step of [`Do`].
    #[withheld]
    Do(Box<Do>),
    /// A step that failed says why.
    #[withheld]
    Failed(String),
    /// A file read.
    #[withheld]
    Read(Result<Bytes, faraday_keys::Refusal>),
    /// The one codex32 string a round asks Add a key for.
    Asked(session::WantedString),
    /// The person's Lock.
    Lock,
}

fn out(out: AreaOut) -> faraday_kernel::effects::Route<Msg, Top> {
    use faraday_kernel::effects::Route;
    match out {
        AreaOut::Lock => Route::Up(Top::Lock(Lock {
            seal: true,
            idle: false,
        })),
        AreaOut::TypeString(wanted) => Route::To(Msg::Asked(wanted)),
        // A page, a code or a sheet of another part: the model has none.
        _ => Route::Drop,
    }
}

fn failed<T, E: core::fmt::Debug>(what: &'static str, done: Result<T, E>) -> Msg {
    Msg::Failed(match done {
        Ok(_) => String::new(),
        Err(why) => format!("{what}: {why:?}"),
    })
}

impl Feature for App {
    type State = AppState;
    type Msg = Msg;
    type Out = Top;
    type Refusal = faraday_wallets_area::Refusal;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (AppState, Effects<Msg, Top>) {
        let (area, fx) = Wallets::start(carried, cx);
        (AppState { area }, fx.lift(Msg::Area, out))
    }

    fn update(state: &mut AppState, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Top> {
        let none = Effects::none;
        match msg {
            Msg::Area(m) => Wallets::update(&mut state.area, m, cx).lift(Msg::Area, out),
            Msg::Lock => none().out(Top::Lock(Lock {
                seal: true,
                idle: false,
            })),
            Msg::Failed(why) => {
                if !why.is_empty() {
                    TOLD.with(|t| t.borrow_mut().push(why));
                }
                none()
            }
            Msg::Asked(wanted) => {
                ASKED.with(|a| *a.borrow_mut() = Some(wanted));
                none()
            }
            Msg::Read(got) => {
                READ.with(|r| *r.borrow_mut() = got.ok().map(|b| b.expose().clone()));
                none()
            }
            Msg::Do(step) => match *step {
                Do::AddKey(key, passphrase) => {
                    none().change(session::AddKey { key, passphrase }, false, |_, d| {
                        failed("add a key", d)
                    })
                }
                Do::Hold(key) => {
                    none().change(
                        session::Hold(key),
                        false,
                        |_, ()| Msg::Failed(String::new()),
                    )
                }
                Do::RemoveKey(key) => none().change(session::RemoveKey(key), false, |_, d| {
                    failed("remove a key", d)
                }),
                Do::RemoveAll => none().change(session::RemoveAll, false, |_, d| {
                    failed("remove every key", d)
                }),
                Do::AddWallet(policy, name) => none().change(
                    session::AddKept {
                        policy: *policy,
                        name: Some(name),
                        source: session::WalletSource::Made,
                    },
                    false,
                    |_, d| failed("load a wallet", d),
                ),
                Do::Bring(name, bytes) => none().change(
                    session::PutInbox {
                        name,
                        bytes: Bytes::new(bytes),
                        scanned: false,
                    },
                    false,
                    |_, d| failed("bring a file in", d),
                ),
                Do::TakeString(take) => none().change(take, false, |_, taken| match taken {
                    session::StringTaken::Kept => Msg::Area(AreaMsg::StringKept),
                    why => Msg::Failed(format!("a string of a key loaded: {why:?}")),
                }),
                Do::Read(file) => {
                    none().change(session::ReadFile(file), false, |_, d| Msg::Read(d))
                }
            },
        }
    }

    fn notice(state: &mut AppState, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Top> {
        Wallets::notice(&mut state.area, notice, cx).lift(Msg::Area, out)
    }

    fn refuses(
        state: &AppState,
        msg: &Msg,
        view: &View<'_>,
    ) -> Option<faraday_wallets_area::Refusal> {
        match msg {
            Msg::Area(m) => Wallets::refuses(&state.area, m, view),
            _ => None,
        }
    }

    fn carry(state: &mut AppState, into: &mut Carried) {
        Wallets::carry(&mut state.area, into);
    }
}

/// The root.
pub struct Model;

/// It takes no options.
#[derive(Public)]
pub struct NoOptions;

/// A press: there is no frame, so there is none.
#[expect(
    dead_code,
    reason = "a root names a press type, and this one draws no control"
)]
#[derive(Clone, PartialEq, faraday_atoms::Pressed)]
pub enum Press {
    /// Never drawn.
    None,
}

const MODE: Mode = Mode {
    network: Network::Testnet,
    practice: false,
    online: false,
    samples: None,
    offered: Modes::new(&[1, 2, 3, 4]),
};

impl Root for Model {
    type Settings = faraday_settings::Settings;
    type Session = faraday_session::Session;
    type Vaults = faraday_vaults::Vaults;
    type App = App;
    type Outside = Nothing;
    type Press = Press;
    type Options = NoOptions;
    const OUTSIDE: bool = false;

    fn mode(&self, _carried: &mut Carried, _facts: &Facts) -> Mode {
        MODE
    }

    fn press(_press: Press) -> Addr<Self> {
        Addr::App(Msg::Failed(String::new()))
    }

    fn input(&self, _tops: &Tops<'_, Self>, _input: &Input) -> Option<Addr<Self>> {
        QUEUE.with(|q| q.borrow_mut().pop_front())
    }

    fn fact(&self, _tops: &Tops<'_, Self>, _fact: Stream) -> Option<Addr<Self>> {
        None
    }

    fn mode_moved(&self, mode: u8) -> Addr<Self> {
        Addr::Settings(faraday_settings::Msg::Moved(mode))
    }

    fn close_asked(&self, _tops: &Tops<'_, Self>) -> Option<Addr<Self>> {
        None
    }

    fn follows(&self, tops: &Tops<'_, Self>, view: &View<'_>) -> Vec<Addr<Self>> {
        if WANTED.with(Cell::get)
            && let Some(app) = tops.app()
        {
            WANTED.with(|w| w.set(false));
            let seen = look(app.area(), view);
            LOOKED.with(|l| *l.borrow_mut() = Some(seen));
            if let Some((from, to, at, mv)) = STAGE.with(Cell::take) {
                let store = view.vaults.open();
                let staged = store.stage(from, at, &[], false);
                let edit = staged.map(|record| {
                    if mv {
                        Edit::Move {
                            to,
                            at,
                            version: store.version(from),
                            record,
                        }
                    } else {
                        Edit::Copy(record)
                    }
                });
                STAGED.with(|s| *s.borrow_mut() = edit);
            }
        }
        Vec::new()
    }

    fn frame(
        &self,
        _tops: &Tops<'_, Self>,
        _view: &View<'_>,
        show: &Show<'_>,
        _ui: &mut Ui<'_, Press>,
    ) {
        let said = show.note().map(|n| n.note.words(show));
        let refused = show.refused().map(|(n, _, _)| n.words(show));
        for line in said.into_iter().chain(refused) {
            let line = match line {
                Line::Fixed(s) => s.to_string(),
                Line::Filled(t) => t.to_string(),
            };
            TOLD.with(|t| {
                let mut told = t.borrow_mut();
                if told.last() != Some(&line) {
                    told.push(line);
                }
            });
        }
    }
}
