# The runtime: the queue, the memo, the workers, the lock and the restart

**Kind:** Spec
**Open:** what this section's own **Open:** lines name: New key's Make on a system that gives no randomness (§1), the hand-written lists of tops (§7.3), and in §7.4 the Make a new wallet and Restore vault wait entry and what the vaults' seal at a lock still lacks. The runtime is built.

This section gives the runtime (section 01, R1 to R5): the crate that owns the model, takes every
event, dispatches every effect, runs the worker pool, keeps the memo and the last frame, and
carries out a lock, an end and a rebuild of the lock scope. It fixes the order in which an event
and everything it causes are handled (A15), how effects reach the adapters, the pool and the
shared owners, how workers are stopped and their stale answers dropped, where the token for costly
work is minted, what crosses a lock and where it waits while no scope exists, and what Faraday
Demo and the Starter do at a lock. It answers the questions sections 01 to 04 and 06 left for it.
It is written for whoever writes the runtime crate, a product crate's `Root` (section 06), an
adapter's reset, or a feature that carries state across a lock. Rules continue section 01's
runtime numbering: R6 onward.

## 1. The crate and its shape

The runtime is one crate (`layer = "runtime"`). It depends on the kernel, the port, the kit's atoms
(the `Ui`, `FrameOut`, the motion store and the frame), the kit's tokens (`faraday-draw`) and the
domain crates it calls (`faraday-crypto` for `Compute` and the wiping buffer, `faraday-selftest`,
and `faraday-strings` for the `&'static Strings` it holds, §4.1). It does not depend on
the presentation kernel (04 §2): the root's one frame function calls `present` and `draw`. It
names no feature (R1), spawns only its pool's threads and the threads a frame's passes over its
pixels run on in bands, and does no I/O (R3).

Each product crate (`layer = "app"`, `role = "product"`) implements `Root`. A product crate may
depend on the runtime; only roots and tools depend on a product crate (01 §1).

```rust
/// What a product is made of, as the runtime sees it. Its value carries the product's Options.
pub trait Root: Sized + 'static {
    type Settings: shared::Owner<Out = Top, State: Borrow<Settings>>;
    type Session: shared::Owner<Out = Top, State: session::Read>;
    type Vaults: shared::Owner<Out = Top, State: vaults::Read>;
    /// The frame and the product's composite (06 §4).
    type App: Feature<Out = Top>;
    /// The Starter's own composite, outside the lock scope (§7.9); `Nothing` elsewhere.
    type Outside: Feature<Out = Top>;
    /// One variant per top state's press (kit atoms, 04 §2.1).
    type Press: Pressed;
    type Options: Public;
    /// Whether the root has a part outside the lock scope: true for the Starter, false where
    /// `Outside` is `Nothing`. The runtime reads this and never compares types.
    const OUTSIDE: bool;
    /// Whether a whole frame is recorded and painted in bands of rows on an ARM target with
    /// more than one core (the Pi): the device app's. Default false (`docs/DRAW-COST.md` §6).
    const BANDS_ON_ARM: bool = false;

    /// The mode the scope is built in: the carried one, or the root's own (§7.5).
    fn mode(&self, carried: &mut Carried, facts: &Facts) -> Mode;
    /// A press of the last frame, or a laid fact's message, addressed to its top state.
    fn press(press: Self::Press) -> Addr<Self>;
    /// Input the last frame did not take (Back, Forward, a key with no focus).
    fn input(&self, tops: &Tops<'_, Self>, input: &port::Input) -> Option<Addr<Self>>;
    /// A stream fact (devices, camera frames and codes, a host's drop, a write's progress).
    fn fact(&self, tops: &Tops<'_, Self>, fact: Stream) -> Option<Addr<Self>>;
    /// The settings owner asked for a mode change (`Top::ModeLock`, §1.1): the message that
    /// shows the Lock sheet; `mode` is the mode asked, as `Top::ModeLock` carries it. Default
    /// `None`.
    fn mode_lock_asked(&self, mode: u8) -> Option<Addr<Self>> { None }
    /// The mode change's Lock sheet closed without locking (`Top::ModeCancel`): the message that
    /// gives the asked mode up. Default `None`.
    fn mode_cancel_asked(&self) -> Option<Addr<Self>> { None }
    /// An empty session moves (`Top::ModeMove`, §1.1): the settings owner's message that takes
    /// `mode` as the mode the next build starts in, with no sheet. No default: a root whose
    /// session can move gives the settings owner this message, or the move would lock in the
    /// mode in use.
    fn mode_moved(&self, mode: u8) -> Addr<Self>;
    /// A top state's press would show a secret (`Top::Reveal`, §1.1): the message that asks the
    /// app's device check. Default `None`: no answer comes, so nothing is shown.
    fn reveal_asked(&self, gate: Gate) -> Option<Addr<Self>> { None }
    /// The device check cleared a gate (`Top::Cleared`): the message that tells the top state that
    /// asked. Default `None`.
    fn cleared(&self, gate: Gate) -> Option<Addr<Self>> { None }
    /// The app shows a vault page (`Top::VaultsShown`). Default `None`.
    fn vaults_shown(&self, page: vaults::Page) -> Option<Addr<Self>> { None }
    /// Make a new vault was left (`Top::VaultsBack`). Default `None`.
    fn vaults_back(&self, alone: bool) -> Option<Addr<Self>> { None }
    /// A record's page in an open vault leads outside it (`Top::VaultLeads`). Default `None`.
    fn vault_leads(&self, lead: VaultLead) -> Option<Addr<Self>> { None }
    /// The vault owner shows a public text as a code (`Top::PublicCode`). Default `None`.
    fn public_code(&self, code: PublicCode) -> Option<Addr<Self>> { None }
    /// A vault page asks for Set the time (`Top::SetTime`), in order. Default none.
    fn set_time_asked(&self) -> Vec<Addr<Self>> { Vec::new() }
    /// GPG's sign sheet asks for Set the time and to be shown again when it is done
    /// (`Top::SetTimeAndBack`, F63): the messages that keep the page shown, show Settings and open
    /// Set the time, in order. Default: `set_time_asked`'s.
    fn set_time_and_back(&self) -> Vec<Addr<Self>> { self.set_time_asked() }
    /// Set the time was left by its Back, Set or Keep this time (`Top::SetTimeDone`): the messages
    /// that show again the page kept by `set_time_and_back` and tell its owner it is back, in
    /// order. Default none.
    fn set_time_done(&self) -> Vec<Addr<Self>> { Vec::new() }
    /// A search found one of Settings' cards (`Top::SettingsFound`), by its place in Settings'
    /// list: the messages that show Settings and give its owner the card, in order. Default none.
    fn settings_found(&self, at: u8) -> Vec<Addr<Self>> { Vec::new() }
    /// The Files area's stick visit asks for the settings file's text (`Top::SettingsText`): the
    /// message that gives the app the settings owner's text, read from `tops`. Default `None`:
    /// nothing is written.
    fn settings_text(&self, tops: &Tops<'_, Self>) -> Option<Addr<Self>> { None }
    /// The vault owner asks the camera for a code (`Top::ScanAsked`): the message that opens the
    /// app's scan for the ticket's asker. Default `None`: no scan opens and nothing comes back.
    fn scan_asked(&self, ticket: Ticket, scan: ScanFor) -> Option<Addr<Self>> { None }
    /// The vault owner offers a secret it made (`Top::SecretOffered`): the message that gives it to
    /// the app's Secret out sheet. Default `None`: the secret is dropped, and wiped.
    fn secret_offered(&self, secret: Box<SecretOut>) -> Option<Addr<Self>> { None }
    /// What the scan the vault owner asked for read (`Top::ScanRead`): the message that gives it
    /// to the vault owner, by the ticket. Default `None`: the text is dropped, and wiped.
    fn scan_read(&self, ticket: Ticket, text: feature::ScanText) -> Option<Addr<Self>> { None }
    /// The Files area's import asks the vault owner to unlock a vault (`Top::UnlockAsked`): the
    /// message that gives it the ask. Default `None`: the passphrase is dropped, and wiped.
    fn unlock_asked(&self, ticket: Ticket, file: FileId, name: feature::UnlockName,
                    passphrase: feature::UnlockText) -> Option<Addr<Self>> { None }
    /// The import's Cancel of that unlock (`Top::UnlockStopped`): the message that stops it.
    /// Default `None`: nothing is stopped.
    fn unlock_stopped(&self, ticket: Ticket) -> Option<Addr<Self>> { None }
    /// How the vault owner's unlock ended (`Top::UnlockAnswered`): the message that gives it to
    /// the Files area by the ticket. Default `None`: the answer is dropped.
    fn unlock_answered(&self, ticket: Ticket, answer: feature::UnlockAnswer) -> Option<Addr<Self>> { None }
    /// A setup code a scan read elsewhere goes into a vault (`Top::SetupCode`): the message that
    /// gives the owner the code. Default `None`: the code is wiped.
    fn setup_code(&self, ticket: Ticket, text: feature::ScanText, into: feature::SetupInto)
        -> Option<Addr<Self>> { None }
    /// The owner's answer (`Top::SetupAnswered`): the messages given in turn, the scan's by the
    /// ticket and, where the code was taken, the app's Vaults page. Default empty.
    fn setup_answered(&self, ticket: Ticket, answer: feature::SetupAnswer) -> Vec<Addr<Self>> { Vec::new() }
    /// A vault file's line in Files asks the vault owner for the vault on that file
    /// (`Top::VaultFile`): the messages given in turn, the app's Vaults page and the owner's ask.
    /// Default empty: the ask is dropped.
    fn vault_file(&self, file: FileId, name: feature::UnlockName,
                  ask: feature::VaultAsk) -> Vec<Addr<Self>> { Vec::new() }
    /// The Unlock a page asked for, to come back to it, was left with the vault locked
    /// (`Top::UnlockLeft`): the message that shows that page again. Default `None`: the person
    /// stays on the vaults.
    fn unlock_left(&self) -> Option<Addr<Self>> { None }
    /// The vault owner opened Make a new vault for the page shown (`Top::VaultsAndBack`): the
    /// message that keeps the page and shows Vaults. Default `None`: the page stays.
    fn vaults_and_back(&self) -> Option<Addr<Self>> { None }
    /// A page short of a key of this wallet asks for the seeds the open vaults keep with no
    /// passphrase (`Top::VaultSeeds`): the message that opens the vault owner's sheet of them over
    /// the page. Default `None`: no sheet opens.
    fn vault_seeds(&self, wallet: WalletId) -> Option<Addr<Self>> { None }
    /// The window's close button, as a message (desktop roots).
    fn close_asked(&self, tops: &Tops<'_, Self>) -> Option<Addr<Self>>;
    /// Present then draw (04 §1, V5): the app's frame and the page its navigation shows,
    /// presented from the top state that holds it (an owner's page from `tops`).
    fn frame(&self, tops: &Tops<'_, Self>, view: &View<'_>, show: &Show<'_>, ui: &mut Ui<'_, Self::Press>);
    /// Faraday Demo's host, drawn in the window's pixels round the app's frame while a preview of
    /// another size is shown (`Display::preview`'s `chosen`): the runtime lays the app out in a
    /// display of that size (`Facts::display`; the window's own is the runtime's), places the
    /// frame in the window and calls this; the default draws nothing (DESKTOP-HOST §10.2).
    fn host(&self, tops: &Tops<'_, Self>, view: &View<'_>, show: &Show<'_>, ui: &mut Ui<'_, Self::Press>, frame: HostFrame) {}
}

/// The top states, lent read-only. `None`: the Starter's lock scope is not built.
pub struct Tops<'a, R: Root> { /* settings, session, vaults, app, outside, the last frame's hits */ }
impl<'a, R: Root> Tops<'a, R> {
    pub fn settings(&self) -> &'a OwnerState<R::Settings>;
    pub fn session(&self) -> Option<&'a OwnerState<R::Session>>;
    pub fn vaults(&self) -> Option<&'a OwnerState<R::Vaults>>;
    pub fn app(&self) -> Option<&'a <R::App as Feature>::State>;
    pub fn outside(&self) -> &'a <R::Outside as Feature>::State;
    /// Lent to `Root::fact` alone (empty elsewhere): the press the last frame drew at `at`, of
    /// its top layer, the last drawn first, by the control as drawn and never its grown target.
    /// A held device's press (F202) is placed here; `None` is a press beside every control.
    pub fn pressed_at(&self, at: Point) -> Option<&'a R::Press>;
}

/// A message addressed to one top state. The variant names the part it is for.
pub enum Addr<R: Root> {
    Settings(<R::Settings as Feature>::Msg),
    Session(<R::Session as Feature>::Msg),
    Vaults(<R::Vaults as Feature>::Msg),
    App(<R::App as Feature>::Msg),
    Outside(<R::Outside as Feature>::Msg),
}

/// A port fact that goes to one feature, not into `Facts` (§2.2).
pub enum Stream { Devices(DevicesFact), Camera(CameraFact), Host(HostFact), System(SystemFact) }

pub struct Runtime<R: Root> { /* the top states, queue, replies, pool, facts, frame, memo, log */ }

impl<R: Root> Runtime<R> {
    pub fn new(root: R, waker: Arc<dyn port::Waker>, workers: Workers) -> Self;
    /// One port event and everything it causes (§2). Returns the effects for
    /// the root to hand to its adapters, in the order they were made (P18).
    pub fn event(&mut self, event: port::Event) -> Vec<port::Effect>;
    /// The waker woke the loop: worker answers and progress (§5).
    pub fn woken(&mut self) -> Vec<port::Effect>;
    /// The frame to paint, when it changed since the last call (§2.5).
    pub fn frame(&mut self) -> Option<port::Frame<'_>>;
    /// The lock scope's phase (§7).
    pub fn phase(&self) -> Phase;
}

/// Closed: the Starter's scope is not built. Ended: the process is over.
pub enum Phase { Starting, Running, Locking, Ending, Closed, Ended }
pub enum Workers { Threads, Inline }   // Inline: the tour root and runtime tests (§5.1)
```

`Nothing` is the runtime's feature with no state, no message and no page, the `Outside` of every
root but the Starter. Its state is the unit type `Empty`, which holds nothing and wipes nothing
(`plain_at_lock!`), and its refusal is `Never`, since it has no message to refuse. The assertion that no top state is `Clone` is written in each product crate
over its own types (01 L1), since Rust checks a negative bound only on a concrete type.

**The lock scope** is the part of the model a lock drops and builds again. In the device app and
in Faraday Demo it is the whole model: the three owners and the app. In the Starter it is the
session, the vaults and the app (Faraday Demo's), and the settings owner and `Outside` stand
outside it (§7.9). Only the scope's states are wiped, dropped and built again.

### 1.1 What the top states tell the runtime

**Decision: the `Out` of every top state (the three owners, the app and `Outside`) is the
kernel's `Top`, and the runtime handles it.** A feature asks for a lock, an end or a broadcast by
an `Out` its parents route up, as section 03 routes any out; no new kind of effect is needed.
Reason: a lock must pass through the runtime's order (§7.2) and a broadcast must reach every top
state, and both are already an `Out` in section 03's routing. Turned down: new `Fx` variants for
lock and broadcast, which would give every feature a way to skip its parents.

```rust
/// In the kernel's `feature` module.
pub enum Top {
    /// Every secret on show off the screen now: the idle warning (§2.3).
    Hide,
    /// A hide of real risk begins or ends: the device check holds a device that can capture the
    /// screen (a sheet over the page is not one), or the idle warning's mask stands until the
    /// person returns. The device composite sends it when the answer changes; the runtime keeps
    /// it as `Facts::hiding`, which it also sets itself while a lock or an end runs, and draws
    /// again at the change.
    Hiding(bool),
    /// What an owner holds came, went or changed; broadcast as `Notice::Shared`.
    Shared(shared::Changed),
    /// Begin a lock of the scope (§7.2).
    Lock(Lock),
    /// End the process, or close the Starter's scope (§7.7, §7.9).
    End(End),
    /// The settings owner asks for a mode change: the runtime gives `Root::mode_lock_asked`'s
    /// message to the app, which shows the Lock sheet whether or not anything would be lost.
    /// Carries the mode asked (`Mode::index`: 0 Practice, 1 Mainnet, 2 Testnet, 3 Signet,
    /// 4 Regtest), which the root passes on; the sheet keeps it until it closes or a lock.
    ModeLock(u8),
    /// That Lock sheet closed any other way than by its Lock: `Root::mode_cancel_asked`'s message
    /// gives the asked mode up.
    ModeCancel,
    /// The session owner only: the session is empty and moves to the network of a `Follow`
    /// (section 03, §7.4). Carries the mode (`Mode::index`, never 0). The runtime queues
    /// `Root::mode_moved`'s message, then a lock, behind what is already queued (R27).
    ModeMove(u8),
    /// The app's navigation left the settings owner's page: the runtime gives the settings owner
    /// `Notice::Left` (§2.3), so the frame and the owner's own page stay in step (06 §4.4).
    SettingsLeft,
    /// The app's navigation left the vault owner's pages: the runtime gives the vault owner
    /// `Notice::Left`, then `Notice::Hide` (A13): what its pages show is hidden, and what it
    /// holds stays until a lock.
    VaultsLeft,
    /// Run the self-test again (Settings' Run again).
    SelfTest,
    /// A top state's press would show a secret: the runtime gives `Root::reveal_asked`'s message
    /// to the app, whose device check answers with `Cleared` (06 §7). Carries the top state's gate.
    Reveal(Gate),
    /// The device check cleared a gate: the runtime gives `Root::cleared`'s message to the top
    /// state that asked.
    Cleared(Gate),
    /// The app's navigation shows a page of the vault owner: `Root::vaults_shown`'s message
    /// opens it where the owner holds its page itself (the codes screen), and tells the owner that
    /// Vaults was pressed on another page, so that with no vault file to list Make a new vault
    /// opens (`docs/VAULT.md` §8).
    VaultsShown(vaults::Page),
    /// Make a new vault was left: `Root::vaults_back`'s message puts the bar's menu away (06 S17)
    /// and, where the form opened that way (`true`), shows again the page Vaults was pressed on.
    VaultsBack(bool),
    /// A record's page in an open vault leads to what it loaded, a wallet's page or its backup,
    /// Explore or Convert a seed on a key: `Root::vault_leads`' message to the app opens it.
    VaultLeads(VaultLead),
    /// A vault page asks for Set the time: the messages of `Root::set_time_asked` show Settings
    /// and put the settings owner on Set the time.
    SetTime,
    /// GPG's **Sign with {key}** asks for Set the time and to be shown again when it is done
    /// (F63): the messages of `Root::set_time_and_back` keep the page shown, show Settings and
    /// put the settings owner on Set the time.
    SetTimeAndBack,
    /// The settings owner's Set the time was left by its Back, Set or Keep this time:
    /// `Root::set_time_done`'s messages show again the page kept by `SetTimeAndBack`, if any, and
    /// tell its owner it is back (GPG asks again for the files whose read the trip dropped).
    SetTimeDone,
    /// A search found one of Settings' cards, by its place in Settings' list: the messages of
    /// `Root::settings_found` show Settings and give the settings owner the found card.
    SettingsFound(u8),
    /// The Files area's stick visit writes the settings file and asks for its text, which the
    /// settings owner holds: `Root::settings_text`'s message to the app is made from the settings
    /// owner's state, lent as the other root methods that read the tops are, and gives the text
    /// back to the visit. With no such message nothing is written.
    /// The vault owner asks the camera for a code (the paperkey's, `ScanFor::Paperkey`):
    /// `Root::scan_asked`'s message to the app, which records the ticket with the asking area;
    /// what the scan reads comes back as `ScanRead`.
    ScanAsked(Ticket, ScanFor),
    /// What that scan read, for the ticket that asked: `Root::scan_read`'s message to the vault
    /// owner, which takes it only for the ask it has out. Withheld: the text is a secret.
    #[withheld]
    ScanRead(Ticket, ScanText),
    /// The vault owner offers a secret it made (a GPG key's revocation certificate) to the app's
    /// Secret out sheet: `Root::secret_offered`'s message to the app; with none, it is dropped,
    /// and wiped. Withheld: it is a secret.
    #[withheld]
    SecretOffered(Box<SecretOut>),
    /// The Files area's import asks the vault owner to unlock a vault it brought in: the Inbox
    /// file, the name it keeps it under and the passphrase. `Root::unlock_asked`'s message to the
    /// vault owner, which answers with `UnlockAnswered` and the same ticket. Withheld: the
    /// passphrase is a secret.
    #[withheld]
    UnlockAsked(Ticket, FileId, UnlockName, UnlockText),
    /// The import's Cancel while that unlock runs: `Root::unlock_stopped`'s message to the vault
    /// owner, which opens nothing of it.
    UnlockStopped(Ticket),
    /// How that unlock ended (opened, wrong passphrase, or another refusal in words): the Files
    /// area takes it through `Root::unlock_answered`'s message, only for the ticket it has out.
    /// `Asks` comes first, with the same ticket, where the vault owner asks the person something
    /// over that page (**Open this copy?**, the Load sheet).
    UnlockAnswered(Ticket, UnlockAnswer),
    /// A vault file's line in Files (Unlock, View contents, Load wallet with keys): the file, its
    /// name and the ask, a small enum the vault owner matches once. `Root::vault_file`'s messages
    /// open the Vaults page and give the owner the ask on that file. A spend short of a key asks with
    /// `VaultAsk::UnlockAndBack`: the app keeps the page shown, to show it again. The Done card of
    /// a key's backup asks with `VaultAsk::KeyPage`: the vault opens on that key's page.
    VaultFile(FileId, UnlockName, VaultAsk),
    /// A TOTP setup code or vault entries a scan read on another page (the read card's **Add to
    /// {vault}** and **Unlock {vault}**): the open vault, or the vault file unlocked first, that the
    /// button named. The owner carries the code through that Unlock alone, and answers by the
    /// ticket: the read card stands until it says it took the code. Withheld: a secret.
    SetupCode(Ticket, ScanText, SetupInto),
    /// That answer: all of it taken, or none of it, the owner's note saying why.
    SetupAnswered(Ticket, SetupAnswer),
    /// The Unlock asked for with `VaultAsk::UnlockAndBack` was left with the vault locked (Back,
    /// Escape, Keep locked): `Root::unlock_left`'s message to the app shows again the page that
    /// asked.
    UnlockLeft,
    /// The vault owner opened Make a new vault for the page shown (`vaults::FlowCreate`):
    /// `Root::vaults_and_back`'s message to the app keeps that page and shows Vaults; it is shown
    /// again when the vault is open or `UnlockLeft` is told.
    VaultsAndBack,
    /// Load with a passphrase, from a page short of a key of this wallet: `Root::vault_seeds`'s
    /// message opens the vault owner's sheet of the seeds kept with no passphrase over that page.
    VaultSeeds(WalletId),
    /// The Starter only: build the lock scope, after `PrepareDemoSticks` answers `Ok` (§7.9).
    Open,
}
pub struct Lock { pub seal: bool, pub idle: bool }   // seal: false is "lock without saving"
pub enum End { PowerOff, RestartComputer, Quit }
```

`feature::ScanText` is the kernel's name for `faraday_text::secret::SecretText`, so the runtime names the
scanned text without a dependency of its own.

A mode change is two of them because the settings owner stands beside the app, not under it: it
cannot send the Lock sheet's feature a message, and a lock it began itself would skip the sheet
(`main`'s `mode_act` into `lock_ask`). `Top::ModeLock` carries the mode asked; the power feature
keeps it with the open Lock sheet (`State::mode_change`, public, `AtLock`), draws `main`'s "Change to
X?", the list of what the lock wipes (each key and each wallet with its state, "copy checked", "in
Files", "in <vault>" or "nowhere else", the latter in the error tone and first; the files for the
card or stick; Make a new wallet under way; the same list on the plain Lock sheet, which offers
Cancel and Lock) and "Lock and use X" from it, and drops it when the sheet closes or the device locks.
A change of mode keeps nothing but the mode (§7.3), so its list says more, and calls a thing safe only
where a stick has it or a copy by hand was checked: a key or a wallet is "in <vault>" only where that
vault's file, as it was opened, holds it and is on a stick (`vaults::Read::kept_on_stick`), a wallet "on
the stick" where the file it came from was read from one (`session::Read::read_from_stick`), and "nowhere
else" otherwise, never "in Files"; the files from the stick, and in the error tone those no stick is
known to have; each open vault's changes, or the whole vault as "nowhere else" where no stick has it;
the settings no stick has and a time set by hand; and a backup under way.
**Built:** the vault owner's `Holds::asks_first` names an open vault with changes a seal would write (`Open::holds`, `faraday-vaults`), so the Lock sheet asks first where `main`'s `lock_ask` asked for one (`idle.rs:228`).
**Built:** `main`'s `seal_waits` case: while the pool holds fewer answers than the seals take (at most the pool's size), "Lock without sealing" takes the place of the sealing Lock, with the "Waiting for randomness" line, or "The system gives no randomness" once the seed is a minute late (a state's `holds()` has no view to read the seed by, so an open vault with changes asks whether or not it would seal at once). A vault whose last seal ran short of memory is named, and Lock without saving is offered beside Lock.
**Built:** the Create flow whose keys are kept nowhere (`main`'s `lock_ends_create` and `lock_held`): `faraday-create`'s state sets `Holds::asks_first` (the Lock sheet asks first) and `Holds::holds_idle_off`, a yes or no the kernel merges by or and knows no feature behind. The runtime's facts fold it into `view.facts.holds`, and the idle lock holds off while it is set (`idle.rs`, `lock_held`; a key held for its backup is idle-locked, as in `main`).
**Built:** an open vault with a key or wallet kept nowhere else makes the Lock sheet ask first (`lock_read::kept_nowhere`, `main`'s `unsaved_now` except that a wallet whose file is held in Files is not asked about: the file survives a Lock); the Power sheet's Kept list has a line for each open vault with no changes and a copy outside the Outbox (`vaults::Read::open_names`, `open_sources`), and a vault whose only copy is its Outbox file is on the wiped list; the idle warning counts the open vaults and names the changes the idle lock seals, and lists under Not sealed those it loses (no seed, seals waiting, past the ceiling); the Locked sheet says that a vault's changes were not saved (or, after an idle lock with no randomness, that none was there to seal them with) and that a vault was sealed at its earlier memory step (`vaults::Read::last_seal`); the idle power-off, and the Power sheet's count to it, wait while a step flow is on screen (`main`'s `flow_screen`): the flow template marks the frame's step (`FrameOut::step`), so every flow sets it by being drawn, and the runtime gives it as `Facts::flow_shown`, cleared at a lock; the Lock sheet's line for seals that wait says "The system gives no randomness" in place of "Waiting for randomness" once the seed is a minute late (F102): the session notes it at each tick and screens read it as `session::Read::gives_none`, never once seeded.
**Built:** the Kept lists of `docs/VAULT.md` §6. The vault owner reads where each open vault stands (`vaults::Read::standings`: read-only, changed, and the stick the bytes it was opened from are on), from the sticks the stick visit tells it a vault file's bytes were written to or read from (`vaults::OnStick`, kept until power-off across locks as `vaults.on_stick`; `main`'s receipt and `vault-from`). The Power sheet keeps each open vault with no changes and a copy outside the Outbox as "{vault} · On {label} · current", else "{vault} · Unchanged". The plain Lock sheet's Kept section says what the lock does to each open vault ("Sealed with all its items before the lock" where it has changes the seal keeps, "Read only, closed as it is, nothing to seal", "Already sealed, no changes since, nothing more to seal" where its file waits in the Outbox and no stick holds it, else "Already written, nothing to seal") and keeps the files for the stick, which a plain lock carries; a vault whose changes the lock loses stays under Wiped. Each vault file no open vault came from (`vaults::Read::files_kept`, `main`'s `kept_wiped_now`, which listed every vault file seen) is named on both sheets by where its bytes stand: "{name} · On {label} · current" where a stick holds them, "Never written" for a file in the Outbox alone (listed under Wiped on the Power sheet, which loses it), else "Unchanged".
**Built:** the Power sheet shows, where it ended at once, for a vault with changes (`nothing_waits` reads `asks_first`), as `main`'s Power sheet asked; it names each such vault ("{vault} · Changes not sealed") and takes the hold for them (`main`'s `sheets.rs:1894`), as an end seals nothing (§7.7); the Lock sheet names one only while the seals wait for randomness, and not where its own block line names it; the idle warning, which draws no block lines, names one while the seals wait and also every vault a sealing lock would lose (`main`'s `kept_wiped_now(c, false)`). A Follow move is refused while a vault has changes (03 §7.4). The Power sheet's Secure Boot reminder, the computer's usual BIOS key and the guide's code are built (`faraday-power`, `present.rs`, `secure_boot.rs`), on the PC stick only.

**Open:** New key's Make on a system that gives none says "Not yet" (`keygen_not_yet`, `faraday_present::making::note_line`) where `main` said "The system gives no randomness" (`main`'s `keygen/mod.rs:723`, `:755`, `keygen/area.rs:565`; the read is `session::Read::gives_none`; the making step is the key-making feature's).

**Decision: a move reaches the settings owner as a message through the root, and its lock waits
its turn in the queue.** On `Top::ModeMove(mode)` the runtime pushes `Root::mode_moved(mode)`'s
message (the settings owner's `Msg::Moved(mode)`, which sets the mode asked and marks it pending,
as the Lock sheet's Lock does, and sends nothing) and then a lock item, `Lock { seal: true, idle:
false }` marked as a move, at the back of the queue. The session returns the move after its
`Done`, so in R7's order the asker first reads `Followed::Moves` and keeps its item, the settings
owner then takes the mode, and only then the lock begins (§7.2), whose step 5 carries the item and
the mode. The lock item puts the runtime's moved entry in the carry (§7.4); a Locked sheet is not
shown after it (§7.5). Reason: the two hooks of the mode change, `mode_lock_asked` and
`mode_cancel_asked`, are already messages through the root, which is the one crate that knows the
settings owner's messages, so the runtime names no feature (R1); and a lock begun at once, as
`Top::Lock` is, would drop the asker's answer unread (A23) before it could keep its item. Turned
down: a `Notice::ModeAsked(u8)` from the runtime, a notice every top state would receive and only
the settings owner read, beside two hooks that already do the same work as messages.

- **Rule R6.** Only the runtime emits `Order::Exit`, `Order::Clean`, `Ask::Keep` and
  `Ask::Forget`. No application crate names them (`port::Exit` included), and only an owner's
  crate names `Top::Shared`. Held by `lint-layers`' module rule. A Lock pressed anywhere reaches
  the runtime as `Top::Lock`, so no press can end a scope without the hide, the seal and
  `at_lock` of §7.2, no feature can mark the process clean, and no feature can hand the carry to
  an adapter or erase it.
- **Rule R27.** A move's lock begins only after every message queued before `Top::ModeMove`, and
  the settings owner's `Msg::Moved`, are handled; a `Top::ModeMove` from any part but the session
  owner, with mode 0, with a mode `View::mode.offered` lacks, or while the scope is not `Running`,
  is dropped and noted, and nothing locks. Held by a runtime test over a test root whose session
  answers `Moves` to a recording asker (the asker's answer, then the mode, then `carry`). A
  session that checked `Mode::offered` as section 03 §7.4 says never sends a move the runtime
  drops; if one is dropped, the session goes on refusing with `Moving` until the next lock, so
  nothing comes in on the network it meant to leave.
- A `Top::Lock` or `Top::End` while one is under way is dropped and noted. A `Top::Open` in a
  root whose `Outside` is `Nothing`, or while the scope is built, is dropped and noted.

## 2. The event queue and the order of dispatch

### 2.1 One event at a time

The root hands the runtime one port event at a time (P18). Finished jobs are events of the
runtime's own: each is handled as one event, before the port event the root hands in next, in the
order the jobs ended (§5.3).

Handling one event:

1. The event becomes zero or more addressed messages (§2.2), pushed on the event's queue.
2. The runtime pops the front message, dispatches it to its top state through `route` (A9),
   and walks the effects it returns in order (§3). What they cause is pushed at the back.
3. Step 2 repeats until the queue is empty.
4. The orders and asks collected in steps 2 and 3 are returned to the root, in the order made.
5. The clean marker is worked out (§4.3); at `Start`, and when it changed, `Order::Clean` is
   appended.
6. A frame is drawn if anything was dispatched but a quiet notice of the time (§2.5).

- **Rule R7.** An event and every message it causes (a `Then`, a routed `Out`, a change and its
  `Done`, a notice) are handled before the next event, first in first out, so each message is
  handled in the order it was returned; a frame is drawn only after. This is A15, made exact.
  Held by the runtime and a test of the runtime with a cascade across two features and an owner.
- **Rule R8.** One event's cascade is bounded (10 000 dispatches). Past the bound the runtime
  drops the queued `Then`s and notices, notes a fault for diagnostics and draws. Every queued
  message that answers something (a change's `given`, the asker's message of a `Done` or of an
  answer) is carried into the next event, so no change or ask waits for an answer that cannot come
  (A22, R12); at a lock, a `Close` whose `given` was carried over is given in that event. A lock that reaches the bound goes on, and a vault whose
  Outbox put was dropped is named failed in the vault summaries (§7.4). Reason: a feature that
  sends itself `Then` forever must not stop the screen. Held by a test of the runtime.

### 2.2 What each event becomes

| Event | Becomes |
|---|---|
| `Start` | the model (§7.5); once per process, in `Starting`; a later one is dropped and noted (P17) |
| `Display`, `Sticks(SticksFact::*)`, `Host(HostFact::Downloads)`, `Camera(CameraFact::Listed)`, `System(SystemFact)` but `WriteProgress` | the field of `Facts` replaced (`Facts::system` for the Starter's system facts), then `Notice::Facts` (`Downloads`, `System` for those two) to every top state |
| `Time` | `View::clock` set; `Notice::Facts` with `time` once each wall second, which asks for a frame only when its handler returns an effect that reaches the screen (a `Then`, an `Out`, a note, a view order, `Fx::Shown`), when the last frame read the clock, or when a job runs; a frame each tick while the last frame said `Pace::Moving` (§2.5) |
| `Input::Touch` | the press of the last frame's hit target under it (R9), through `Root::press` |
| `Input::Key` | the time of the key before it kept in `Clock::prev_key_ms`, whoever takes it (03's `Clock`); then the focused control along the last frame's `reach` order (04 §7.1), then `Root::input` (the roots take `Key::Help`, F1, there and open or put away the guide; the runtime's own key handling does not read it, so a focused field keeps its typing and still has the help key) |
| `Input::Scroll`, `Wheel`, `ScrollEnd` | the runtime's motion: the motion store moved against the last frame's `regions` (04 §8.1); no message |
| `Input::Hover` | the pointer state the next frame reads; no message. A frame is wanted when the pointer comes over another control of the last frame's hits or off the one drawn hovered (none while it moves within one, nor with a button down), drawn at the next tick as motion is |
| every other `Input` (`Back`, `Forward`, `KeyUp`, `Shift`, `Focus`) | `Root::input` |
| `Devices(DevicesFact::*)`, `Camera::{Frame, Code, Seen, Ended}`, `Host::{Hovered, Dropped}`, `System(SystemFact::WriteProgress)` | `Root::fact`, after the stream check of §5.5 |
| `Answer(id, answer)` | the kept reply called (§3.1) and its message to the asker |
| `CloseAsked` | `Root::close_asked` |
| a job's end | the job's message to the top state that started it (§5.3) |

Every `Input` is dropped while the scope is `Locking` or `Ending`, for the whole window, the
Starter's own composite included.

- **Rule R9.** A press is hit-tested against the last frame handed to the root, the one the person
  saw, and then passes `refuses` against the current state (A9, A10). A control that became
  refused between the frame and the press is refused. The runtime draws a frame after a press is
  handled before it matches the next press, so a press always meets what the person saw. Held by
  the runtime and a runtime test.

### 2.3 Notices

The runtime sends a notice to each top state in a fixed order (settings, session, vaults, app,
outside), each as one queue item; a state not built gets none. A composite forwards it to its
children (A21).

- `Notice::Facts` follows a change of `Facts` (§2.2). A rise of `attached`, or a stick id listed
  that was not listed before, is an arrival (the queue's `Pending::Arrived`): the runtime calls
  `AtLock::stick_arrived` on each top state, then sends the same `Notice::Facts(Sticks)`. A stick
  leaving, a problem and the boot medium are not arrivals.
- `Notice::Shared(changed)` follows each `Top::Shared` from an owner. The owner that changed
  broadcasts it, by its `Out`.
- `Top::Hiding(on)` sets `Facts::hiding`: what a screen draws from entries on the screen (a key's
  making) reads it, draws none of it while it is set and draws it again with no press when it
  falls (`docs/DESIGN.md` §4.3). It is not a notice: nothing is wiped. The runtime sets it from
  the first step of a lock or an end too, however long a seal runs, and where the lock stops it is
  the app's last word again.
- `Notice::Hide` follows `Top::Hide` and the start of a lock. After each top state's `notice`, the
  runtime calls its `AtLock::hide` (section 03 §2.4).
- `Notice::LockStopped` follows a `Close` answered as stopped (§7.2 step 3), to every top state.
- `Notice::Left` is the app's navigation's (A13); where the page left is the settings owner's
  (a top state beside the app), the app sends `Top::SettingsLeft` and the runtime gives the
  settings owner the notice; where it is the vault owner's, the app sends `Top::VaultsLeft` and
  the runtime gives the vault owner `Notice::Left` and then `Notice::Hide`, as each area of the
  app hides at a leave. One exception: when the runtime closes the
  Starter's lock scope (§7.9), it sends `Notice::Left` to the Starter's own composite
  (`Root::Outside`), whose navigation then leaves the Demo's page.

### 2.4 The Compute token in event handling

- **Rule R10.** `Compute` is minted in shipped code at exactly these places: once in
  `Runtime::new`, on the root's thread, for every `Ctx` of event handling; and once on each pool
  thread as it starts (§5.1); and once as it starts on the thread of an adapter or a helper
  process that draws nothing (docs/COMPUTE.md §3, the sites listed in 09 §5.2). This makes R2
  exact. Held by `costs-lint`, which lists the mint sites by path and refuses any other in a
  shipped crate, and by `clippy.toml`'s `disallowed-methods` on `Compute::new`, allowed at those
  sites under `#[expect(..., reason)]`.

`Compute` stays `!Send`, so the root thread's token never reaches a job.

### 2.5 Frames

After an event that dispatched anything but a quiet notice of the time, at each tick while the
last frame said `Pace::Moving`, and when the note on show changes, the runtime draws one frame, in
this order (04 §1). A notice of a new wall second is quiet when its handler returned nothing that
reaches the screen: a screen at rest draws no frame however long it rests. A new second draws
when the last frame read the clock (the frame's `View::clock` notes each read, `ClockLent`), so a
clock, a countdown and an elapsed time move on, when a job runs, and when a handler that changed
what it shows with no other effect says so with `Fx::Shown`. Reason: every second's notice drew a
whole frame at rest, forever (main's rule: 120 ticks at rest ask for no frame).

1. It builds `View` (§4.1) and `Show` (04 §3) with the memo, the note up and the refusal kept.
2. It builds a `Ui` over the canvas with the last frame's pointer state, the motion store and the
   theme from `view.settings`, and calls `R::frame`, which presents and draws (V5). The screen
   model is a local of `R::frame` and is dropped when it returns. The canvas is kept from frame to
   frame with its glyph and shape caches, its pixels cleared in place at each frame
   (`Canvas::begin_again`); it is made anew only when the display's size or the scale changes
   (`Canvas::made_for`), and dropped at a lock (§7.2 step 7). Reason: a canvas made for each
   frame allocated the display's pixels and filled every glyph on the screen from its outline
   again, every frame.
3. `Ui::finish` gives the `FrameOut` (04 §7.1): hits, the `reach` order, anchors, scrolled
   regions, laid facts, the `secret` flag, the pace, the page's `Anchor` and the sheets' anchors
   the screen template set, and the ink record when it is on (§9).
4. The drawing is painted as each call is made. The passes over the frame's pixels that read and
   write each pixel alone (a kept frame shown over the new one at a change of page, of sheets or
   of theme, `Canvas::show_kept`; a pane's glide, `Canvas::blend_shifted`) run in bands of rows
   across the cores (`runtime/faraday-runtime/src/bands.rs`): as many as the machine has cores,
   at most four, each at least 64 rows and 256 Ki pixels, the first on the root's thread and
   the others on threads started for the pass and joined before it ends (`std::thread::scope`).
   The pixels are the same for any count of bands. A fade's later steps that nothing but the
   fade asks for draw nothing: where one fade runs, the frame drawn showed no secret and the root
   drew it at rest with nothing hovered or pressed, the frame as drawn is kept (wiping, P13)
   with the rows in which it and the kept frame differ, and each later step shows the kept frame
   over it in those rows alone (`Canvas::show_kept_between`, `Painted::step_kept`), the same
   pixels as the frame drawn again; input, a note, a clock read or anything dispatched draws
   the frame. Its last step puts those rows back as drawn. Reason: each step drew the whole
   frame again before blending (47 to 60 ms a step at 4K, where main took 33). The frame drawn is compared with the frame
   buffer (`Secret<Vec<u8>>`, P13) a row at a time, in the same bands, and only the rows that
   differ are copied into it (`runtime/faraday-runtime/src/changed.rs`); they become the frame's
   `changed` list (02 §5), bands of whole rows holding every row the frames drawn since the root
   last took one changed. The first frame, a frame of a new size and the first after a lock say
   the whole display; a frame that changed no row says its first, since an empty list means
   unknown. The window copies, converts, keeps and damages those rows alone, and the stick's panel
   takes them alone, converted or as they are; a frame either did not put out (one made before a
   change of size or scale reached the app, one held for the window's first redraw, one that
   does not fit the panel) makes the next one it puts out compared whole. Reason: such a pass over a large
   window on one thread made every step of the motion slow (main blended in bands too). The
   frame of a root whose `BANDS_ON_ARM` is set (the device app) is recorded as a call list and
   painted in those bands on an ARM target with more than one core (the Pi; `bands::records`,
   `Canvas::record_calls`), as main did; elsewhere it is painted as the calls are made, which
   measured faster on a PC, again after the frame was made cheaper
   (`docs/DRAW-COST.md` §6, §10). A region's rows a frame keeps are taken into the room the rows
   before them were kept in (`Ui::set_spare_rows`), so a frame at rest allocates and wipes none. Threads kept from frame to frame would save
   their start but write borrowed rows, which needs `unsafe` or a new dependency.
5. Each `Fx::View` order waiting (§3) whose anchor this frame drew moves the motion store: a
   `Reveal` glides the region to the anchor's place (at once under Reduce motion), a `Top` sets its
   offset to the top. The next frame draws it moved. An order whose anchor no frame has drawn
   waits, and a lock drops it.
   A template's ask for a part to be brought into view (`FrameOut::bring`, set by `Ui::bring`;
   Settings' found card) is taken after the frame: the innermost scrolled region the part stands
   in glides once for each ask's serial so the part's top is in view, then its first press in
   `reach` takes the keyboard focus once; a scroll the person makes ends it, and a serial is
   never taken twice (a lock forgets it). It differs from step 5: the bring is a template's ask
   made by the frame it draws, and `Fx::View`'s `Reveal` is an owner's effect waiting for its
   anchor.
   Built: `Reveal` and `Top` are carried out after the frame (`carry_views`). `Top` sets the
   region's offset to 0 at once. `Reveal` finds the region the anchor's place is in (of the
   highest layer, the innermost) and glides it until the place is at the view's top, or as far as
   it goes; the place is the rectangle the anchor was drawn at, not cut by the clip (`Ui::anchor_at`),
   so one scrolled out of sight above the screen is as good as one below it. Where the same region
   has a `Top` before the `Reveal`, the glide starts from the top. An order for an anchor no frame
   drew waits, and one made again for the same anchor replaces it.
6. The laid facts are compared with the last one sent for each `Anchor` (V17); the fact of an
   anchor this frame did not draw is forgotten first, so a page drawn again reports afresh. Each
   that differs, or is the first, becomes `Root::press(press)` and is handled as one event after the frame; a
   frame is drawn again if that dispatched anything, at most once more. Facts that change again in
   that second frame are sent only after the next event; in debug builds that is an assertion
   ("layout settles in one frame"). A frame that finds a hold held to its end has the hold's press
   handled after it, with the frame's own facts; the frame that press leads to is a first frame,
   not the second: its facts are sent and settled the same way. Reason: a fact sent every frame
   would make every frame dispatch and draw again (01 V2). A laid fact is an answer of the layout
   and is never refused (03 §2.2).
7. The frame is kept for a sheet's frost only when its `secret` flag is clear, but as
   a fade's source (a step's or a page's), emptied when that fade ends or is cut short (04 V19, F350 point 13).
   Built: `Painted::fade` (`StepFade`) holds that one picture in a wiping buffer, shown in
   `Runtime::seen().kept` while it is read; `Painted::step_fade` begins, runs and ends it in `draw`
   after `Root::frame`, `drop_kept` (a lock, an end, a hide of the scope) and `Top::Hide` on its own (`end_fade`) wipe it. The
   page turn's and the theme change's kept frames (`Painted::turn`, `Painted::shade`) are
   kept the same way and wiped with it.

The frame keeps its hit targets, focus, pointer state and the kit's motion state (K5) until the
next frame. No model or state holds any of them (V3).

- A hold that completes is the runtime's: when the pointer has been down on a hold control for its
  time, the runtime sends the control's press (04 V18).
- Notes: the runtime keeps the queue of 04 §10. A note comes up when the one before it has been
  up for `TOAST_SHOW_MS` by the runtime's clock, and the change draws a frame; the last note goes
  when its time is over with none waiting, and frames are drawn through its fade (its last
  `MOTION_SHORT4` ms). `NoteUp` carries the time left. `Fx::DropNotes(key)`
  withdraws the notes that name that key (04 §10), the next waiting coming up at once.
- A refused press: the runtime keeps the last refused press's reason (`Fx::Refused`) beside the
  note queue, never in it, with the layer of the frame's top hits it was pressed on and what that
  layer showed (the step, else the page; the sheet), and lends it to `Show::refused` (04 §12.6.2);
  the next press, Back (or Escape), a lock and a frame where that layer shows anything else clear
  it, and each change but the last draws a frame (the templates already left it out of that one).
- The motion store keeps a page's own region offset per page `Anchor` for the last 32 pages
  (04 K11). Held by a runtime test: after Back, the page lands where the person was.

## 3. Effect dispatch

The runtime takes a returned list with `Effects::into_list` (its only caller), which gives the
`Fx` in the order they were made, and walks each in order:

| `Fx` | What the runtime does |
|---|---|
| `Order(o)` | appended to the effects for the root (P18); `CameraOff` also ends the running stream (§5.5) |
| `Ask(a)` | `into_parts` (A16); a new `AskId`; the reply kept under it; `Effect::Ask` appended |
| `Change(c)` | a new `ChangeId`; the reply kept; `Owner::given(id, change)` pushed to that owner |
| `Done(id, done)` | the kept reply under `id` called; the asker's message pushed |
| `Job(j)` | `into_parts` (its only caller), to the pool (§5) |
| `Stop(kind)` | to the pool: that part's jobs of that kind stopped (§5.4) |
| `Then(m)` | pushed, to the same top state |
| `Out(top)` | handled as §1.1 says |
| `Note(n)` | kept in the note queue (04 §10) |
| `DropNotes(key)` | the notes naming `key` leave the note queue, the one up and those waiting (04 §10) |
| `Refused(n)` | kept beside the note queue with the layer pressed and what it showed, in place of the one kept, until the next press, Back, a lock or a frame where that layer shows anything else (04 §12.6.2) |
| `View(order)` | kept until a frame draws its anchor (§2.5 step 5) |

### 3.1 Asks and their answers

`AskId { generation, n }`, `ChangeId` and `JobId` carry a generation. The generation counts the
builds of the lock scope in this process, from 1; whatever the part outside the scope asks for,
changes or starts carries generation 0. The reply table maps each id to its reply and its top
state.

- **Rule R11.** Every ask is answered once (section 02, §2.1); on `Event::Answer` the runtime
  removes the reply and calls it. An answer whose id is not in the table (its scope was dropped,
  or it was answered already) is dropped, and its payload wipes as it drops (P9). An answer of the
  wrong kind reaches the feature as the ask's fault and is noted. Held by a test of the runtime:
  an answer of a dropped generation changes nothing, and its `Bytes` are wiped (a test
  allocator).
- **Rule R26.** The part of the model outside the lock scope (the Starter's settings owner and its
  own composite) has generation 0: what it asks for, changes or starts is never stale at a lock,
  never dropped by `Exit::Reset` and never stopped by the scope's end. The runtime lends it the
  empty session and vaults readers (A19) whether or not the scope is built, so no feature of the
  Starter's own reads Faraday Demo's session or vaults. Held by the runtime's dispatch and a
  runtime test over a test root with one scope and one outside part (06 S12).

### 3.2 Changes, served beside asks

A change is served inside the event that made it: the owner's `given` message is pushed on the
same queue, and its `Done`, when the owner answers in the same dispatch, is handled in the same
event. An owner that answers after a job of its own keeps the `ChangeId` in its state and returns
`Done` when the job's answer comes; the runtime keeps the reply until then.

A feature that wants a shared owner to act (a press that begins an owner's page with something
given, such as the file to unlock, 06 §4.3) sends that owner a change through `Fx::Change`. The
runtime serves it as any other change; there is no `Out` for it, and no top state routes another's
message.

- **Rule R12.** A change answer whose id is not in the table is dropped and noted, as R11 drops an
  ask's (A23). A change whose owner has no state (the Starter's scope closed) is noted and
  answered at once with the change's `fault` (03 §7.3), so the part that sent it never waits for
  ever. Held by the test of
  R11 and a runtime test of a change sent while the Starter's scope is closed.
- **Rule R13.** When the runtime dispatches to an owner, the `View` it lends has the empty reader
  in that owner's own slot (the kernel's `shared::Empty`, A19), and for the
  settings owner a copy of the settings as they were before the message. An owner reads itself
  from its own state. Reason: the owner is borrowed `&mut` while the others are lent `&`; Rust
  cannot lend it both ways. Turned down: a `View` per owner type, which makes every feature's
  signature depend on who calls it. Held by the borrow checker and the runtime's dispatch.

### 3.3 Effects of a scope that is locking or ending

Once a lock or an end of the scope has begun (§7), the scope's orders and asks are still carried
until the scope is dropped. What is delivered to a top state meanwhile is R16's rule (§5.4): what
serves `Close`, every answer of generation 0, and, in a lock (not an end), the session's entropy
answers, which refill the pool the seals draw from (a seal takes five answers a vault, six with new entries, so a pool
of twenty-six that could not refill would stop the sixth vault's seal). The answers to a part's asks and
changes that come while a lock goes are set aside; if the lock stops (step 3) they are delivered,
so no part is left waiting for one; if it goes on (step 5), they are dropped and wiped as they
drop. Jobs are not: a job queued, running or started while a lock goes is dropped or stopped and
its answer dropped, whether or not the lock stops and whenever it comes (the runtime keeps the ids of the running jobs it stopped), as `main`'s `job_locked` and `worker.locked()` reset them. Whatever is
under way while an end is, is dropped.

## 4. View and Ctx

### 4.1 How the runtime builds them

For each dispatch and each frame the runtime builds `View` from shared borrows of these places:
the three owners' states (but the one being dispatched to, R13; the empty session and vaults
readers for the part outside the scope, R26), the `Facts` it keeps, the list of running jobs
(`View::running`), and the scope's `Mode`, `Clock` and `View::started` (§7.5). `Ctx` is that
`View` and `&self.compute` (R10).

Until the settings owner is built, the runtime lends the default settings in its slot: to the
settings owner's own `start` (R13, §7.5) and to a frame drawn before it is built. They are the
kernel's one `Settings::default()`, which the settings owner's first start uses too, and are
`main`'s defaults: idle lock 30 minutes, idle off 60 minutes, a QR frame every 500 ms, no time
zone, no offset, the clock not checked, `ThemeId(0)`, light, Standard contrast and text, motion
not chosen, Relaxed speed, scale 100 %, Landscape, neither Remembered choice on.

**Decision: `View` holds no strings. The runtime holds the wording as `&'static Strings` and
gives it only to `present`, in `Show` (04 §3), which it builds for each frame and passes to
`R::frame`.** `Ctx` is `View` plus `Compute`. Reason: an update given the wording could form text,
and A30 would hold only by review. Turned down: strings in `View`, as section 03 first had them.

### 4.2 Facts are the process's

`Facts` belong to the process, not the scope: the runtime keeps them across an in-process rebuild
(§7.6) and lends the same `Facts` to the part outside the scope and to every build of the scope.
They hold no secret. The runtime also keeps every field of the process's `Start` but `carried`
(display, medium, abilities, machine, scheme, the read-only root), updated by later facts, to
build the scope's start in process (§7.5).

The self-test runs once per process, on the root's thread with the runtime's token, as the runtime
handles `Start` and before the first state is built, so no press precedes it; its outcome is
`Facts::selftest`, and `Top::SelfTest` runs it again.

### 4.3 The clean marker

- **Rule R14.** This process is clean while it has never held or typed a secret and the camera is
  off: after each event the runtime reads `holds()` of every top state, sets a latch (`tainted`)
  once `kept` or `typed` is true, and works out `clean = !tainted && no stream runs && !(kept ||
  typed)`. It sends `Order::Clean` with its value once at `Start`, after the model is built, then
when the value changes, and gives it to features as
  `Facts::clean`. A `CameraOff` order ends the stream at once, and the value features read in that
  event is worked out again without it, so a stick held back by the camera is taken in the event
  that turned the camera off; the host hears `Order::Clean` at the event's end. The latch is the process's: it stays set across an in-process rebuild, so a
  rebuilt scope is never clean. Held by a test of the runtime (typed text, then `at_lock`, stays
  not clean) and the stick adapter's hold on sticks (section 02, §8).
- Built: `Facts::holds` is the merge of every top state's `holds()`, set with the marker after each
  event and not latched; the idle lock, the idle warning and the Lock sheet's ask read it (the
  power feature's `lock_asks` and `idle::tick`), so a secret typed with no key loaded still locks.

## 5. Workers

### 5.1 The pool

**Decision: the pool has two lanes, each one thread, each running its jobs one at a time in the
order given.** The heavy lane runs the jobs that ask Argon2id for memory (a vault's stretch, its
seal, the unlock measure); the light lane runs every other job. Reason: two Argon2id memories are
never asked for at once (on the Pi a vault at Strong strength is most of its memory, the reason
`main` has one worker), and a PSBT read or a signing does not wait behind a quiet measure or a
seal. Turned down: one thread, as on `main`; and a thread per core, which could run two stretches
at once.

```rust
impl<M: Message> Job<M> {
    /// The heavy lane. Only the shared owners' crates call it (A35's list).
    pub fn heavy(self) -> Self;
    /// A seal: it runs to its end at a lock, or for five minutes (§7.2). Only the vault owner's crate calls it.
    pub fn seal(self) -> Self;
    /// The runtime's only: the job's parts, for the pool.
    pub fn into_parts(self) -> JobParts<M>;
}
/// A job opened by the runtime: its kind, its lane and flags, and the work to run.
pub struct JobParts<M> {
    pub kind: JobKind, pub quiet: bool, pub heavy: bool, pub seal: bool,
    pub run: Box<dyn FnOnce(&Compute) -> M + Send>,
}
```

- Lane threads start with the runtime and live for the process; each mints its own `Compute`
  (R10).
- The runtime holds each lane's queue on its own thread and hands a lane one job when the lane is
  free, so a job not started is always the runtime's to drop.
- The order of jobs is kept within a lane only. A feature that needs two jobs in order starts the
  second on the first's answer.
- `Workers::Inline` (the tour root, runtime tests) runs each job on the root's thread after the
  cascade that started it, with the root's token, its answer handled as the next event, so a tour
  renders the same every time.
- A job that panics ends the process, in every build: release builds abort (`[profile.release]`'s
  `panic = "abort"`, section 09 §1.3), and a lane in a debug build catches the unwind and aborts
  the process itself, so a lock never waits for an answer that cannot come. No answer stands in
  for it.

### 5.2 Compute on a worker

`Compute` gains two hooks beside `count`, function pointers as `count` is, so `faraday-crypto`
stays `no_std` and the token stays `!Send`:

```rust
// core/faraday-crypto/src/work.rs
pub struct Hooks { pub count: fn(Work), pub stop: fn() -> bool, pub progress: fn(u32, u32) }
impl Compute {
    pub fn new(hooks: Hooks) -> Compute;
    pub fn stop_asked(&self) -> bool;          // the job was asked to stop
    pub fn progress(&self, done: u32, of: u32);
}
```

A lane thread sets its current job's signal (a stop flag and two progress counters, atomics shared
with the runtime) in a thread-local before it runs the job; the hooks read and write it. On the
root's thread `stop` is false and `progress` does nothing. Costly work checks `stop_asked` only
where it already counts pieces (a PSBT's inputs, a stick's zeroing, a seal's records); an
Argon2id pass is one piece and runs to its end.

### 5.3 Answers and progress

A job's answer comes back on a channel with its `JobId { generation, n }`, and the lane calls the
waker. `woken` takes every answer that came and handles each as one event (§2.1). Progress is read
from the signals into `View::running` before each frame, so a job that reports none still shows; the lane wakes the root at most ten times a
second while a job's progress changes.

- **Rule R15.** A job's answer whose generation is neither 0 nor the built scope's is dropped, and
  its payload wipes as it drops. Within a scope, a stale answer is the feature's to drop by its
  ticket (A25). Held by the test of R11 and the features' update tests.

### 5.4 Stopping

`Fx::Stop(kind)` (A27): a queued job of that kind of that part is dropped, its input wiped; a
running one has its stop flag set, and its answer, when it returns, is handled as any answer.

- **Rule R16.** No job's input outlives the scope that made it (A28). When the scope ends, by a
  lock that ends the process or one that does not, by an end or by the Starter's Close, the
  runtime drops every queued job of it (at a lock, but a seal; a job a part starts meanwhile too), sets the stop flag of every running
  one (at a lock, but a seal's), and waits until each has returned (a seal past its limit has not, and is given up: §7.2 step 2). While the scope is `Locking` or `Ending`, one rule
  says what is delivered: what serves `Close` (the vault owner's asks, changes and seal jobs,
  their answers and `Done`s, and `Close`'s own `Done`, which the runtime reads), and every answer
  of generation 0. Every job answer of the scope is dropped unread and wipes as it drops, and
  so is every other answer while the scope ends; while it locks, an ask's or a change's answer is
  set aside, given back to its part if the lock stops (§7.2 step 3) and dropped and wiped at step 4
  if it goes on. So its inputs (a signing job's keys behind the key store's `Arc`, a typed passphrase, a
  MuSig2 round) are gone before the next scope is built, and nothing handled after the hide puts a
  secret back on the screen. This replaces `main`'s rebuild, in which the old app's worker thread
  ran its job to the end beside the new app (`faraday/faraday-core/src/worker.rs`, inventory
  `features/lock.md`). Held by a test of the runtime with a job that blocks until stopped: no
  `start` of the next scope runs before the job has returned, and the job's input is wiped (a test
  allocator).

### 5.5 Stream facts

The runtime knows the running camera stream: the `AskId` of the `camera::On` answered
`Started`. It ends at an `Order::CameraOff` that passes through dispatch, at
`CameraFact::Ended`, at the start of a lock or an end, and when the scope that asked for it drops.

- **Rule R17.** A `CameraFact` whose `stream` is not the running stream is dropped before
  `Root::fact` sees it, and its bytes wipe as they drop (P21). At the start of a lock the runtime
  itself appends `Order::CameraOff` if a stream runs. Held by a test of the runtime: a frame after
  `CameraOff` reaches no feature.
  A camera `Started` that answers while a lock goes is held with the other answers: if the lock
  stops it is given back and its stream is the running one, so the feature that asked holds it
  and the next lock turns it off; if the lock goes on, or the answer comes while the scope ends,
  the runtime orders `CameraOff` for it as it drops. Held by a test of the runtime: a `Started`
  held at a lock that stops is the running stream, and one dropped at a lock that goes on or at
  an end orders `CameraOff`.

## 6. The memo

The memo is 04 §6's: `Memo` is in the kernel's `cx`, reached through `Show`, and the runtime owns
the one instance. 04 §6 gives its API (`Memo::get(slot, key, input, fill)`, `I: Public`); this
section gives the store.

- Entries are keyed by (slot, the value's type, key), and kept while the last frame used them: an
  entry no frame used is dropped at that frame's end.
- The write into the store on a miss cannot be seen by the caller, which is why `&Memo` may hold
  a `RefCell`.
- The debug refill check (V13) runs inside `get`: under `cfg(debug_assertions)`, a hit fills the
  value again from `input` and asserts it equals the kept one, so `get` asks `V: PartialEq` there.
- Nothing the memo reaches holds `Compute` (V2, V14): `fill` is given `input` alone.
- The store is emptied at every lock and every end.
- Three calls are the runtime's only: `Memo::new()` (the one store, empty; there is no `Default`),
  `Memo::end_frame(&self)` (at a frame's end: the entries that frame did not use are dropped) and
  `Memo::clear(&self)` (at every lock and every end: every entry dropped).
- Rule R18 is not used: the memo's entries are `Public` and owned by R5.

## 7. Lock, end and restart

### 7.1 What a lock is for

A lock drops the lock scope and builds it again: on the device the process ends and the kernel
zeroes its pages; in Faraday Demo, in the Starter's Faraday Demo, and after a failed keep, the
next scope is built in the same process. Before either, every secret on show leaves the screen,
the vaults are sealed, each feature puts what the next scope needs into the carry, and every state
of the scope wipes what a lock wipes.

### 7.2 The order of a lock

On `Top::Lock(lock)` from a state of the scope, the phase becomes `Locking`, and:

1. **Hide.** `Notice::Hide` and `AtLock::hide` to every top state (§2.3); `Order::CameraOff` if a
   stream runs (R17); every `Input` is dropped from now on. The frame after this event is painted
   whole, and the motion state of every component is dropped, so no pixel and no fade image of the
   screen before the hide stays in the runtime's frame.
2. **Stop.** Every queued job of the scope but a seal is dropped and never runs, even if the lock
   stops, as `main`'s `job_locked` reset in-flight work; every running one but a seal is
   asked to stop and its answer is dropped whenever it comes, after a stop too (R16). A part whose press was under way at any step ends it on
   `Notice::LockStopped` (Create's make, Unlock). Asks' and changes' answers that come meanwhile
   are kept for a stop. A seal of one vault already running (a passphrase change, a vault made in
   a flow) runs to its end, so its vault is sealed first and the lock then goes on (inventory
   `features/lock.md`). **No wait for a seal is without end** (as on `main`): a seal that has run
   for more than five minutes (`SEAL_LIMIT_MS`, several times the longest honest one) never
   returns. The lock gives it up: the runtime gives the vault owner a second `Close` while the
   first still waits, the owner lets every vault not yet sealed go with its changes lost (the Locked sheet
   says so) and answers the second, and the lock goes on. The lane of the stuck seal is left to
   it, a new one takes its place, and an answer it still gives is dropped. A seal that passes the
   limit with no lock under way begins the idle timer's lock. Held by a test of the runtime and one
   of the vault owner.
3. **Seal.** The runtime gives the vault owner the change `vaults::Close { seal: lock.seal }`,
   which only the runtime gives (03 §7.3), under a reply entry of its own: the runtime reads its
   `Done` and never routes it. The owner seals every changed open vault (one at a time, on the
   heavy lane, into the Outbox through the session's change) and closes each it sealed, and
   answers once (inventory `features/vault-seal.md`). **A failed seal stops the lock** (the
   owner's call of 2026-11-30, matching `main`): in a lock the person asked for, a vault that
   cannot be sealed (no seed, unwritable, past the ceiling, short of memory, any other error, a
   refused Outbox put) stays open with its changes, the vaults after it are not met, a note names
   the vault, and the owner answers `Closed::Stopped`. The runtime then ends the lock where it
   stands: phase `Running`, nothing carried, wiped or kept, every part told by
   `Notice::LockStopped`, the jobs and answers the lock set aside given back to the parts that
   asked. A mode change's asked mode stays asked and the Lock sheet comes up again over it, as
   `main`'s did (the owner's call of 2026-11-30); a move's is given up (`Root::mode_cancel_asked`). An idle lock has no one
   to ask: it lets a vault it cannot seal go and goes on, but stops for a seal short of memory
   (after dropping a new memory step and sealing again at the file's own cost). A Lock without
   sealing never stops. A sealing Lock that finds a vault past the ceiling stops before it seals
   anything; the Lock sheet names such a vault and its overflow, and the seals waiting for
   randomness, and offers Lock without sealing.
4. **Wait.** (Not after a stop.) Until `Close`'s `Done` is read and every job of the scope has returned. Only what
   R16 lets through is delivered meanwhile.
5. **Carry.** `Feature::carry` on the scope's top states and, always, on the settings owner, in the
   fixed order (§7.4). A lock that is the idle timer's (`Lock::idle`) is marked on `Carried` first
   (`mark_idle`), so a part's carry can give up what only a person there would see done.
6. **Wipe.** `AtLock::at_lock` on the scope's top states; in debug builds the runtime asserts
   every `holds()` is all false (A12).
7. **Drop.** Every waiting reply of the scope is dropped (their contexts are `Public`); the memo
   is emptied; the log, the note queue, the refused press's note kept (§3) and the `Fx::View` orders waiting are dropped. The frame's
   output is dropped whole: the call list, the hits, the laid facts and the last laid fact kept
   per `Anchor`, the pointer and focus state, the motion state and the kept images; the frame
   buffer is zeroed, and the canvas kept from frame to frame is dropped with its pixels and its
   glyph and shape caches. The scope's states are dropped.
8. **Keep or not.** Where the lock ends the process (`Abilities::lock_ends_process`, §7.6),
   `Ask::Keep(carry)` is asked and its answer awaited; the runtime holds the carry, and
   `only_copy` aside, until then.
9. **Exit.** `Order::Exit(Exit::Lock)` (the process ends) or, in process,
   `Order::Exit(Exit::Reset(generation))` and the next build (§7.6).

**Decision: the stop comes before the seal, and the seals are the jobs that survive it.** Reason:
a seal is the one job whose result the person would otherwise lose, and every other job's result
belongs to a screen the lock ends. Turned down: waiting for every running job to finish, as
`main` does, which keeps a signing job's copy of the keys live for its whole run.

- **Rule R19.** The steps above run in this order at every lock, by every way a lock is asked
  (Lock, the Lock sheet, the idle lock, a mode change, an empty session's move). Held by a test of the runtime over a test
  root whose features record the calls they get.
- **Rule R20.** The frame buffer is cleared before the scope is dropped (P13): the first frame
  after the hide is painted whole, and at step 7 the buffer is zeroed and the call list (which
  holds the text drawn) and the kept canvas (its pixels and the record of the glyphs drawn)
  dropped. The adapters' copies are theirs (§7.6). Held by the buffer's type
  (`Secret<Vec<u8>>`), a test of the runtime that reads the buffer after a lock, and the device
  and Demo products' tests that read `Seen::canvas` after one.

### 7.3 `Carried`

```rust
/// The kernel's (`lock` module): what one build of the scope leaves the next, by name: `Public`
/// entries alone. The files are not in it (`CarriedFiles`).
pub struct Carried { entries: Vec<(CarryName, Bytes)>, idle: bool }

/// "<feature>.<entry>", a constant of the feature's crate. Compared by `name` alone.
#[derive(Public, Copy)]
pub struct CarryName { name: &'static str, first: bool }
impl PartialEq for CarryName { /* self.name == other.name */ }

/// A carried value: Public, so no secret crosses a lock in an entry.
pub trait CarryValue: Public + Sized {
    fn encode(&self) -> Bytes;
    fn decode(bytes: &[u8]) -> Option<Self>;
}

impl Carried {
    pub fn put<V: CarryValue>(&mut self, name: CarryName, value: &V);
    pub fn take<V: CarryValue>(&mut self, name: CarryName) -> Option<V>;   // once; then None
    /// The runtime's: this lock is the idle timer's (`Lock::idle`); a carry that kept a press a
    /// person made to wait through the lock gives it up. Every constructor starts it false.
    pub fn mark_idle(&mut self);
    pub fn idle(&self) -> bool;
    /// The runtime's: what the carry and its files map onto, and back.
    pub fn into_carry(self, files: CarriedFiles) -> Carry;
    pub fn from_carry(carry: Carry, only_copy: bool) -> (Carried, CarriedFiles);
}

/// The Inbox's and Outbox's files a lock carries. The runtime holds the one that is kept beside
/// `Carried` and hands it to the session owner alone; a feature is never given it.
pub struct CarriedFiles { inbox: Files, outbox: Files, only_copy: bool }
impl CarriedFiles {
    /// A held file, its bytes moved, never copied.
    pub fn put_file(&mut self, to: FileBox, name: Text, bytes: Bytes);
    pub fn take_files(&mut self, from: FileBox) -> Files;
    /// Something carried has no other copy (§7.6).
    pub fn mark_only_copy(&mut self);
    pub fn only_copy(&self) -> bool;
}

/// The session owner's (`session` module): the runtime calls these on `Root::Session` alone, in
/// place of `Feature::start` and `Feature::carry`. The defaults carry no file.
pub trait FilesOwner: Feature {
    fn start_with_files(carried: &mut Carried, files: CarriedFiles, cx: &Ctx<'_>) -> (Self::State, Effects<Self::Msg, Self::Out>);
    fn carry_with_files(state: &mut Self::State, into: &mut Carried, files: &mut CarriedFiles);
}
```

- **Rule R21.** An entry is the encoding of a `Public` value; only the Inbox and Outbox carry
  bytes that may be secret, and only the session owner puts them. Held by the compiler
  (`V: CarryValue`, so `Public`) and by reach: the files are `CarriedFiles`, which the runtime
  hands only to `Root::Session` (`FilesOwner`, a bound of `Root::Session`); every other part is
  given `Carried`, which holds no file.
- **Rule R21a.** A file enters the Outbox only as its put says (`Admit`): `Held`, with a `Consent`
  for those very bytes (it holds their SHA-256), or `Public`, a `PublicFile` that says what the
  file is (a PSBT, a transaction, a signed message, a wallet's public file, a wallet's account key, a wallet's sheet, a
  PGP public block, Secure Boot's enrolment files, an EFI image, a sealed file, a public code's
  picture). A public file is let in only when a parse of the whole file says it is what it says,
  never its header alone, and it does not read as a secret: a PSBT, a transaction, a signed
  message, a sealed file, a PGP key or signature, and a wallet's file (a wallet or a wallet's share,
  nothing else the reader names) as the scan part's reader reads them, or Bitcoin Core's import file of a
  wallet, which no reader takes in, byte for byte as Faraday writes it
  (`faraday_bip::core_import::is_import_file`), as is a wallet's account key
  or its signed key record (`PublicFile::AccountKey`: a public key, nothing else the reader names); an EFI image signed over all
  its bytes by a certificate it carries (`faraday_sb::pe::signer`); an enrolment file read whole as
  a certificate, signature lists of certificates or a signed update of them
  (`faraday_sb::efi::is_enrolment_file`); a picture whose every code, decoded, is a public one
  (`public_code`: a wallet, a split sheet of one, an account key, an address whose checksum holds, a payment
  request to one whose label, message and other parameters hold no secret, a node id, an
  armoured PGP public key or signature, a Krux code). The pictures of one text's parts (`PutOutboxParts`) are read together: the text they join
  to is a public code's, no picture's own file reads as a secret, and all go in or none. A wallet's sheet is put as its text (`PublicFile::Sheet`): the session reads the text for
  a secret (`sheet_holds_secret`) and puts the PDF it makes from it, so a sheet's PDF holds only
  text found clean. Anything else is refused (`Refusal::SecretNotHeld`), so a secret of a format
  no reader names needs the hold. "Reads as a secret" reads the bytes in every common text form
  (SECURITY-MODEL, "What counts as secret text": a byte-order mark dropped, UTF-16, Latin-1, any
  case), and bytes of no kind the reader names that read as no text in any of them read as one; what a picture's
  file holds beside its drawing (`faraday_codec::png::beside_the_drawing`: a remark, bytes after its end) is
  read the same way. A `Consent` is made only from a `HoldDone`,
  which the runtime lends (`Ctx::hold`, once) only to the dispatch of the press a hold held to its
  end sent: not `Clone`, `Public` or `Default`, and its maker `HoldDone::mint` is in the app,
  adapters, owners and roots' `disallowed-methods` (each `clippy.toml`, `app/owners/clippy.toml`
  among them). A held secret in the Outbox crosses every lock until it
  is written, marked by its digest; a carried Outbox file with no mark that reads as a secret is
  dropped at the start. A vault's key file, which Faraday draws, needs the hold too (Make a key file, and Create with a key file drawn for the vault): no completed hold, no draw and no put. A secret file Faraday names carries no fingerprint and no wallet name that Faraday adds (`seed-1.txt`, `seedqr-1.png`); this holds for the stick's Save and the Outbox's senders. A name the person gave stays: the vault's key file is `<vault file stem>.keyx`, the stem being the name they gave their vault, which they need to match a key file to its vault. The backup flow's named files are BACKUP-FLOW §6's, kept as they are. Held by the session's put
  tests and the carry tests (`a_secret_of_no_known_format_enters_the_outbox_only_with_its_hold`,
  `a_public_file_is_let_in_by_what_a_parse_of_it_reads_never_by_its_header`), faraday-sb's
  `only_the_enrolment_files_and_a_signed_image_read_as_what_they_are`, the
  device's `outbox_crossing` journey, the types above and `clippy.toml`'s `disallowed-methods` on
  `HoldDone::mint`.
- **Rule R22.** A start that cannot read an entry starts as if there were none: `take` removes the entry whether or not it reads, and its `decode` gives `None` or a value that holds nothing (the backup flow's unread entry, which only says that one kept backup was dropped; an empty one is `None`). Every entry no start took is dropped, its bytes wiped, after the last start. A renamed
  or removed feature therefore loses its entry and never misreads one. Held by an update test of
  each feature that carries.
- A change of mode the person chose carries nothing but the mode and the input counts: no other
  entry, and no file of the Inbox or the Outbox (`docs/MODES.md` §2, item 6). The kernel names the
  two in one closed list (`KEPT_BY_A_CHANGE`: `MODE_ASKED` and `INPUT_COUNTS`), so no feature can
  let its own entry through. The runtime learns the mode after step 5 of §7.2: it calls
  `Root::mode` over a copy of the entries alone (no file; entries are `Public`), and when that mode
  is not the scope's and the lock is not a move, keeps the list and drops the rest
  (`Carried::keep_for_a_change`). The Lock sheet of the change names what goes (03 §7.4).
- An empty session's move (`Top::ModeMove`) carries every entry and the files, as a lock in the same
  mode does: it is asked by no sheet, so it loses nothing. A move whose lock stopped (§7.2 step 3)
  is over, and a change chosen after it is a chosen one.
- The lock the runtime begins itself for a seal that never returned (§7.2 step 3) gives up a mode a
  Lock sheet still asks for (`Root::mode_cancel_asked`): nobody chose that lock.

`Carried` maps onto the port's `Carry` (02 §4.2) at a Keep and at `Start`:

- The Inbox and Outbox are `Carry::inbox` and `Carry::outbox`.
- Each entry is a file of `Carry::kept`, named by `CarryName::name`. Entries marked `first` come
  first, so that what matters most is written first (`main`'s `backup-gate` and `backup-flow`).
- `only_copy` is not in `Carry`: the runtime holds it aside for the whole Keep, and reads it again
  when `Kept(Err)` hands the carry back (§7.6). A carry read at `Start` is therefore not marked;
  the session's `carry` marks it again at the next lock, before the Keep that reads it.
- At `Start`, each file of `kept` becomes an entry by its name; `take` finds it by name alone, so a
  name rebuilt from a file name matches.

- **Rule R28.** What a feature carries across a lock is one `CarryValue` per record, written and
  read by the kernel's codec; a feature does not write its own byte layout for a carried record. The
  runtime does not name its top states one by one in five places: the list of tops is declared
  once (a derive over the root's `Tops`), and a derive crate that parses tokens by hand fails the
  build when its expansion would give no impl, not silently. Built: `#[derive(CarryValue)]`
  (`faraday-kernel-derive`) writes a record from its fields through the kernel's `CarryField`; a
  record reads whole or not at all, and one with a rule of its own names it (`#[carry(check = ..)]`).
  Written by hand are the records that must give what they can of an entry that does not read whole,
  since to drop it would release a key (`session.held-keys`, `backup_flow.holds`), and the backup flow's and the backups list's own. A derive
  that cannot write its impl fails the build at the item. **Open:** the five hand-written lists of
  tops, and the backup flow's and the backups list's records on the derive.

### 7.4 What each feature carries

`carry` is called on the settings owner, then the session, the vaults and the app composite, which
calls each child's in the order it holds them. Its default carries nothing. A step flow carries
through `StepFlow::carry`, which the kernel's blanket impl forwards (03 §9.1).

| Entry | Put by | Holds | Taken at start by |
|---|---|---|---|
| Inbox files | the session | the files of kinds that cannot hold a secret; the others are dropped at the lock (inventory `features/files-inbox.md`); a sheet (`faraday-sheet 1`) and a PDF are carried whatever their text, as `main` carries them; a picture is kept when its codes, read as a scan for a file reads them, are at least one file and all of them of kinds that cannot hold a secret (`main`'s `picture_holds`: a wallet, a wallet's share, an account key, a PSBT, a transaction, a signed message or a PGP key, in one code or in parts the picture holds all of; an on-chain address or a payment request beside them adds nothing), and no code the search found was left unread (`main` passed over such a code); a picture of an address, a payment request, a silent payments address, a Lightning node's id or a Krux code alone, and one over 8 megapixels, is dropped. The search does not see a code none of whose three corner squares shows, a symbol other than a QR code, a later frame of an animated PNG or words written beside a code. What is kept is told from the bytes when the picture is put, and its SHA-256 is carried beside the Inbox as the `session.public-pictures` entry, so the next process keeps it without reading its codes again. The names of the files read from a stick are carried beside the Inbox as the `session.from-stick` entry: a file it does not name is on no stick that is known | the session |
| Outbox files and their secret marks | the session | every file waiting to go to a stick, each let in held or as a public file said by kind (R21a), vaults sealed at this lock among them; a plain secret the person held to take away (F129) stays, its mark carried beside the Outbox as the `session.secret-out` entry, the SHA-256 of each such file and never its name, so a reused name does not keep it; it crosses every later lock until it is written to a stick (inventory `features/lock.md`) | the session |
| held keys, `first`, `session.held-keys` | the session | the identities (a hash of public values) of the keys the session holds for their backup (keygen's `Hold`), a version line then one line of hex each, with `flow` and the key's fingerprint after it where a wallet's backup flow keeps the hold until its last stick is written, at most 1024, kept whether the key is here or not; a line that does not begin with 64 hex digits is dropped alone, what follows them and is not known leaves an ordinary hold, and an unknown version is read, not dropped (dropping would release the holds). Built: this part of `main`'s `backup-gate` (`features/lock.md`, "Held keys"), and at a vault's unlock the holds its records ask for (03 §7.3). Not here: the backup flows' subjects (GPG, Secure Boot, wallet) and the wallet flows' held lists are the backup flow's own entry (`backup_flow.holds`, next row). A change of mode the person chose drops it, as on `main` | the session: a key typed in again with a carried identity is held again, and a lock carries the hold again until `Release` or, for one a flow keeps, `ReleaseAway` |
| copied keys, `session.copied-keys` | the session | the identities (a hash of public values) of the keys whose backup was written since power-on, so an open vault's mark kept for another passphrase of their words does not hold them; an entry that does not read leaves them held | the session |
| marked files, `vaults.marked-files` | the vault owner | for each key record a lock of this session marked "backup pending": the vault's identifier, the record's id, the SHA-256 of the file its seal wrote and the identities of the keys it was marked for, with each key that waited at a later seal of the vault opened from that file, whether that one wrote a file or not; an entry that does not read leaves every mark | the vault owner, which at an unlock of that very file takes the mark off once each of those keys has its copy |
| checked wallets, `session.checked-wallets` | the session | the id of each wallet whose check passed since power-on (a hash of its descriptor, in hex), never the descriptor; an id that does not read is dropped | the session: a wallet added again with one of these ids reads checked |
| vault summaries | the vault owner | what each vault's file holds, with that file's SHA-256 (public: wallets, plans, seeds by master id; VAULT §11), seal counts, what was sealed or failed, a memory step not raised (`features/vault-seal.md`) | the vault owner; the lock feature's Locked sheet reads them through `vaults::Read` |
| vault files on sticks, `vaults.on_stick` | the vault owner | the SHA-256 of each vault file the stick visit wrote to or read from a stick, with that stick's label, newest last, at most 256 (`main`'s receipt and `vault-from`) | the vault owner, which reads each open vault's standing from it (`vaults::Read::standings`) |
| settings | the settings owner | the person's choices, the clock's offset and whether it was checked (`features/settings-time.md`) | the settings owner |
| mode | the settings owner | always written: the mode asked for once the Lock sheet asked for it (`Top::ModeLock`) and was not closed without its Lock (`Top::ModeCancel`), or the mode an empty session moves to (`Top::ModeMove`, given by `Root::mode_moved`'s message); else the mode in use (`main`'s `next_mode.unwrap_or(in_use)`) | `Root::mode` (§7.5) |
| the backup flow, `backup_flow.kept`, `first` | the backup flow | every backup in progress, the one on screen and each beside it (`main`'s `flows`): the plan, the step, what each stick read and what was written, the sealed copies' SHA-256 and, for a wallet's, its part (`main`'s `WalletFlow`, line for line: checksum, id and name, held fingerprints, shape and seeds, the answers, what each vault was sealed with and held before, the pictures' read-back hashes, the set-up and again state, and the checklist's marks Back up's Lock and write handed over: the presses, each seed's checks, the vaults saved); public values only, never a word, key, passphrase or file. A flow that does not read, or a wallet's that names no wallet once made, is dropped alone, and one notice says so ("A kept backup did not read and was dropped") however many were; an entry that cannot be read (another version, not text) starts as if there were none and says the same notice once (R22; as on `main`), while no entry at all says nothing | the backup flow: the flow shown is the one that was on screen, else the first that reads; the composite lifts the start's notice |
| the backup flow's holds, `backup_flow.holds`, `first` | the backup flow | each key that waits for its backup (made, not all written): its kind, id (a GPG fingerprint, a Secure Boot owner field, a wallet checksum), name, a wallet's held fingerprints and id (`main`'s `backup-gate`); read line by line so one bad line costs only itself, and carried on at every lock until a flow of the key reads or its copies are all written. A change of mode the person chose carries neither entry, so while a key waits (a flow's, or a hold) the backup flow names it in `AtLock::lost_by_move`, which that change's Lock sheet reads; an empty session's move carries both (03 §7.4) | the backup flow: kept beside the flow, so a flow entry that does not read does not release what its key waited for: a GPG or Secure Boot key's hold whose flow did not read stands again as a flow of its own at Where, made and unwritten (`main`'s `gate_restore`), so its page still leads to a backup; a wallet's stays a line. Not built: nothing yet reads a hold for a wallet's held list |
| write waiting | the stick visit | a "Lock and write": names and hashes, no bytes (`features/files-inbox.md`) | the stick visit |
| input counts | the devices feature | kept out, beside presses, wrong letters (`features/devices-inputs.md`) | the devices feature |
| sticks visited, `device.sticks-seen` | the device composite | the id of each stick listed that Files was shown for (one id to a line, at most 64), so a stick still in after a lock does not wear the Files badge's dot again; one pulled is forgotten at the next look (a process's first listing of sticks is that look; before it the carried ids stand) | the device composite |
| the boot stick looked at, `boot_import.looked` | the boot import | that a clean process looked at the boot stick, so its files are not listed again by the process after a lock (F328 point 6); a stick that came in while the process was not clean was not looked at, and the next process lists it | the boot import |
| the last write's receipt, `stick_visit.receipt` | the stick visit | the stick's id and label, the time when known, whether a take-away's write made it, and each file's name, whether it was written and the SHA-256 of its bytes, none for a secret; until the next write replaces it (`main`'s `receipt`) | the stick visit: Files and Home say what was written, and a vault it wrote is unlocked at the pull |
| the names given files For the stick, `stick_visit.renamed` | the stick visit | the new name of each Outbox file the person renamed that no write has put on a stick (`main`'s `renamed`) | the stick visit: the write that takes the file says it was renamed |
| the boot stick looked at, `stick_visit.looked` | the stick visit | that a clean process took the boot stick, so with the stick still in after a lock Files opens on it (`main`); at a first look the page stays as it is | the stick visit |
| what was locked, `power.locked` | the lock feature | whether the idle timer locked and the milliseconds without input it came after (asked: none); the Locked sheet and the idle power-off count on from it until input. The idle warning and the idle lock count from this build's own start, so what it comes to hold with no one there (a stick's files listed) does not lock it again at once. The Locked sheet's other lines are read from the Outbox, which the session carries. Only an idle lock writes the entry for the next build to open on the Locked sheet; a lock the person asked for, a mode change's lock and an entry that cannot be read start on no sheet (`main`: `idle_kept`, `idle_locked`) | the lock feature |
| the wallet offered, `restore.wallet` | Restore, for a whole description of another network, scanned or from Files' Load the wallet (03 §7.4, A36); the other features that take in a wallet send no `Follow` (03 §7.4's Open line) | after `Followed::Moves` only: the wallet's descriptor with its checksum (public keys and their origins) and the name it carried, as lines of tab-separated fields; an entry that does not read whole is none. The step is not kept: a whole description always opens Seeds | Restore, which shows its page and reads the description again on Seeds |
| Spend from a backup, `spend_backup.kept` | Spend from a backup | once something came in, or with the tab on screen: whether it was on screen, the way in, the page open and the pages closed, the chosen wallet's id (the hash of its policy), whether it was entered from a wallet's card, and the names of the files that came in; no seed and no fingerprint | Spend from a backup, which shows its page where the lock found it on screen |
| the cosigner offered, `create.cosigner` | Make a new wallet | after `Followed::Moves` only: the draft's kind, quorum, account and path, its slots (none, later or a cosigner's account key, public), the slot that asked with the key it was offered, and its step; an entry that does not read whole is none | Make a new wallet, which opens at that step and offers the key again |
| the vault waited for, `create.vault_wait` | Make a new wallet and Restore | only from "Lock and start again" at their Vault question (F351): which of the two flows asked, and nothing else (no key, no draft, no answer; the entry is `Public`, R21); a plain lock, a move or an entry that does not read carries none | Make a new wallet or Restore, which opens at Kind with "Vault: <name>" once Files has the stick's vault unlocked, and never before; until then Files shows "Waiting for {stick}" (`docs/FLOWS.md`, the stick in Files). It is a flow that resumes by itself after a lock, and why: a stick's vault opens only with nothing loaded, so the lock is the only way to the question the flow asked |
| the PSBT offered, `spend.psbt` | Spend | after `Followed::Moves` only: the PSBT's bytes as Spend took them in, the name of the file or scan it came from, and the identity of the stick Import and sign brought it in from (none otherwise, and none for one that holds a control character), so Finish's Lock and write still names that stick; an entry whose PSBT does not read opens nothing | Spend, which shows its page (the signing area's `Out::Open`) and opens the PSBT again |
| the signed amounts | the vault owner (`faraday-vaults`, 03 §7.7) | every transaction noted this power-on, written into a vault or not: each one's hash (32 bytes) and the amount each input stated, oldest first, at most 1,000; none of what was read from a vault; no entry when none was noted | the vault owner, taking them in at `start` |
| moved | the runtime | that this lock was a move (`Top::ModeMove`); nothing else | the runtime, which sets `View::started` to `Moved` (§7.5) |

**Built:** the vault owner's seal at a lock (`faraday-vault-seal`, driven by `faraday-vaults` for the runtime's `Close`): every changed open vault is sealed one at a time on the heavy lane (`Job::seal`) from one session `Draw`, the file goes to the Outbox over the copy the vault was opened from (`PutOutboxOver`, the copy told by its SHA-256, replaced in the same change and only after the seal's file read back whole) and over nothing else, any other file of its name keeping it and the seal going under the first name free in the Outbox and the Inbox, the vault closes when the Outbox has it, `Close` is answered when the last is met, and what became of each vault (sealed with its count and digest, closed unwritten, lost and why) is carried as `vault-seal.sealed`; a lock the person asked for stops at a vault it cannot seal (no seed, a short or refused draw, a full or unwritable vault, memory, a refused put) with it open, and the Lock sheet names a vault past the ceiling and the seals waiting for randomness; an idle lock lets such a vault go, or stops for memory after sealing again without a new memory step.
**Built since:** the `vault-summaries` entry carries what each vault's file holds (its wallets by name, shape, checksum and id, the wallets it keeps a plan of and its seeds by their master ids) and the SHA-256 of that one file, read as it is unlocked and as it is sealed, and its highest seal count seen with its file's SHA-256, raised at every unlock and every seal, and an unlock of an older copy asks **Open this copy?** (09, `faraday-vault-unlock`); the passphrase and memory dialogs and the lock of one vault after them (09, `faraday-vault-contents`). The plan's `PLAN_ANSWERS` and `seals` lines are written and read (`faraday-vault-seal`, `plan.rs`; `faraday_plan::text::with_seals`). **Open:** the memory check before a seal (`seal_refusal`: the job's own refusal stands in); a seal of a copy opened from the Inbox, which goes beside the stick's copy in the Outbox and leaves the write-back to replace it; the five-minute limit on a seal (the runtime's bound); the vault card's Lock (the list draws files, not open vaults); the working line while a seal runs.

**Built:** `session.checked-wallets`: the ids of the wallets whose check passed (`faraday_bip`'s `WalletId`, a hash of the whole descriptor, in hex), so a wallet added again after a lock reads checked, as `main`'s did. The descriptor is not carried: its xpubs would cross a lock that wipes the wallet.

**Open:** the `create.vault_wait` entry and the resume it asks for (F351): Make a new wallet and Restore both ask the Vault question (`faraday_present::vault_first`) and draw Lock and start again refused (`VaultWhy::NotBuilt`, which answers "Not yet"), and neither carries the entry or resumes after the lock. `main` has no such lock (it has no Vault question), so F351 alone asks for it.

A feature not in this table carries nothing: what it holds goes with the scope. A feature that
carries has its row here.

The three offered entries are what a move keeps of the person's work (03 §7.4). Each is `Public`
(R21): a wallet's policy holds public keys only, and a PSBT holds no private key. Each is put only
in the build that answered `Moves`, so it crosses one lock, a move, and never a plain lock. Its
feature takes it in again through the session at start, as if just offered; it is never added
from the carry directly. On the device a move is a lock that ends the process (§7.6): if the Keep
fails and nothing is an only copy, the process ends with no carry, the next start is a power-on in
the root's mode, and the item is lost; the person offers it again. Where an only copy is held (a
sealed vault in the Outbox), the scope is rebuilt in process as `Rebuilt`, in the mode moved to, and
the feature takes its item as after a kept carry: it reads its entry, not `View::started`. Decision: the item crosses as an
entry of its feature, not as a file of the Inbox. Reason: an item scanned from a QR code is in no
file, and only the session owner puts files (R21). Turned down: putting each offered item in the
Inbox, which would show a scanned wallet in Files as if the person had saved it.

The session sets `only_copy` in its `carry_with_files` whenever a key is held for its backup or the Outbox
holds a sealed vault, whether sealed at this lock or carried from an earlier one. Held by an
update test of the session's `carry`, with both cases.

In the Starter the settings owner stands outside the scope and is not built again: its mode entry
is read by `Root::mode`, and its other entries are taken by no start and dropped (R22).

### 7.5 Building the scope

On `Start` or in process (§7.6), the runtime:

1. takes the carry: `Start::carried` from the adapter, or the carry it holds;
2. calls `Root::mode`, which takes the mode entry or gives the root's own (the device: Mainnet
   when none or unreadable; Faraday Demo and the Starter's Faraday Demo: Testnet, Practice,
   online, section 03 §11);
3. starts the scope's states in the fixed order (settings, session, vaults, app). Each `start` is
   given the carry and a `View` lending the owners started before it and the empty readers (and
   the default settings, §4.1) for the rest;
4. drops every entry not taken (R22) and handles the starts' effects as one event (R7).

At `Start`, the part outside the scope is built first, with generation 0: in the Starter the
settings owner and `Outside`, after which the phase is `Closed` until `Top::Open` (§7.9). Each
build of the scope takes the next generation.

`View::started` tells features how this build began: `Power` (no carry), `Lock`, `Rebuilt`
(§7.6), or `Moved` (the carry holds the runtime's moved entry, §7.4). After `Lock` the lock feature
opens on the Locked sheet only when the idle timer locked. After a move it shows no Locked sheet:
nothing was locked that the person asked to lock, and the page shown is the feature's whose item
crossed. `Rebuilt` wins over `Moved` where both hold; the Locked sheet then says why.

### 7.6 Where the carry waits, and the rebuild in process

**Decision: the runtime asks `Ask::Keep` only when the lock ends the process; a scope built in
the same process gets the carry from the runtime's hand, moved.** On the device the carry waits in
the stick adapter's RAM directory while no process runs, and the next process's `Start` brings it
(section 02, §4.2). In Faraday Demo and in the Starter's Faraday Demo the carry never leaves the
runtime: it is moved from step 5 of §7.2 into the next build's start. Reason: no adapter holds a
copy of the Inbox when none is needed. Turned down: `Keep` at every lock, which hands the Inbox's
bytes to an adapter only to have them handed back. `Abilities::lock_ends_process` (true on the
device) says which.

**Decision: when the keep fails, the process ends unless the carry holds an only copy; then the
scope is rebuilt in the same process.** A failed Keep has removed every file it wrote before it
answers (02 §4.2). `Answer::Kept(Err((failure, carry)))` hands the carry back. If `only_copy` is
set (a key waiting for its backup, or a sealed vault, sealed at this lock or carried from an
earlier one, whose only copy is in the Outbox), the runtime builds the next scope in process with that carry, marked `Rebuilt` and not
clean (R14); otherwise it drops the carry and sends `Exit::Lock`. Reason: the restart at every
lock, with the kernel zeroing the process's pages, is what the device relies on, so it is given up
only where it would lose a key or a sealed vault; a rebuilt scope gives no stick out until a lock
that restarts (R14). Turned down: a rebuild at every failed keep, which keeps a process that cannot
write a stick when nothing needs it; and ending the process always, which loses the only copy of a
new key.

An answer to `Keep` that is not `Answer::Kept` (02 §4.2, P9) is a failed keep whose carry is empty:
what was carried is lost. `only_copy`, held aside for the whole Keep, still decides: if it is set,
the scope is rebuilt as `Rebuilt`, not clean, and the runtime puts up the note `KeepLost`, a typed
value worded from the strings crate (04 §10); otherwise the runtime sends `Exit::Lock`. Nothing is
retried. A runtime test over a test root holds it.

`Start` is the first event of every process, exactly once. A scope built in process (Faraday
Demo's lock, the Starter's Faraday Demo opened or locked, a failed keep) gets its start from the
runtime's kept facts (§4.2) and the carry; no adapter sends a second `Start`.
`Order::Exit(Exit::Reset(generation))` tells the adapters that the scope of that generation was
dropped in this process. It is sent at every in-process lock, at a failed keep's rebuild and at
the Starter's Close (§7.9). On it each adapter drops what belonged to that generation, drops that
generation's asks it has not begun, unanswered, and sends its state facts again:

| Adapter | Resets on `Exit::Reset(generation)` |
|---|---|
| display (stick framebuffer, window) | the panel blanked; every copy of the picture wiped (P13); the arrow, the cursor and the notice cleared; `Display` sent again |
| input (device) | every held device back to waiting, every believed flag false (the counts come in the carry); `BootUsb` and `Trust` sent again |
| camera | a stream of that generation stopped and its buffers wiped (P28); the camera list sent again |
| storage (device) | every `StorageAsk` of that generation not begun dropped, unanswered; the RAM directory's carry files removed; a new session with the disk process; sticks scanned again and `Attached`, `Listed`, `BootMedium` sent again |
| storage and host (desktop) | every ask of that generation not begun dropped, unanswered (a folder stick's write, `HostAsk::Save`, `Ask::Print`); the sticks folder's pictures, toggles and served lists reset; the folder sticks attached stay; sticks listed again; `Downloads` sent again |
| clean marker | removed, and not written again in this process |

**Decision: a write the dropped scope asked for is not carried out, unless the adapter had begun
it.** At `Exit::Reset` every adapter drops the asks of that generation it has not begun. One
begun ends whole or not at all (P11), its bytes are wiped when it ends, and its answer is dropped
by its generation (R11). Reason: an ask belongs to the scope that made it, and a file counts as
written only on the `Wrote` its asker sees (A34), which no later scope can see; a write cut
half-way would break P11. Turned down: serving the old queue after the rebuild, which writes to a
stick for a scope that no longer exists and can never count the file. A "Lock and write" is not
lost by this: it crosses as the write-waiting entry, and the next scope asks for the write itself.
This settles the inventory's doubt on the stick shell's disk queue (`features/lock.md`, Doubts).
On the device's ordinary lock the process ends; the stick adapter does the same with the disk
process before it exits.

- **Rule R23.** A lock that does not end the process, and the Starter's Close, stop the scope's
  running jobs and drop their inputs (R16), drop the scope, and send `Exit::Reset` before any
  effect of the next scope is carried (P18's order). Nothing the dropped scope held stays reachable
  from the next one or from an adapter: an ask of its generation not begun is dropped, and a write
  begun has its bytes wiped when it ends and counts for no scope. Held by R16's test, runtime tests
  over a test root (a keep that fails while a key waits for its backup; `Exit::Reset` before the
  next scope's first effect), and the stick adapter's test of its reset.

### 7.7 Ending

On `Top::End(end)` the phase becomes `Ending`. A `Top::End(Quit)` from inside the scope in a root
that has an `Outside` closes the scope instead (§7.9). Otherwise:

1. hide, as §7.2 step 1;
2. every job stopped, a seal included, and waited for (R16): an end seals nothing and keeps
   nothing, and the Power sheet has asked first where something would be lost (inventory
   `features/lock.md`);
3. `at_lock` on every top state; the states, the memo, the log and the frame's output dropped as
   §7.2 step 7;
4. where `lock_ends_process` (the device), `Ask::Forget`, which removes every carried file in the
   adapter's keeping, awaited; elsewhere no carry left the runtime, and none is asked;
5. `Order::Exit(Exit::End)` for `PowerOff` and `Quit`, `Order::Exit(Exit::RestartComputer)` for
   `RestartComputer`.

`RestartComputer` follows this order too, with no seal.

### 7.8 Faraday Demo

Faraday Demo's lock does not end the process: §7.2 runs, step 8 is skipped (`lock_ends_process`
is false), the carry passes from hand to hand, and the scope is rebuilt after
`Exit::Reset(generation)`. The mode is the carried one where the person chose a mode, else the
root's (Testnet, Practice, online), so the samples come again. The desktop adapter keeps what is
its own across the rebuild: the folder sticks attached, the preview size, the window.

### 7.9 The Starter's Faraday Demo

**Decision: the Starter has one model, and Faraday Demo is its lock scope, beside the Starter's
own composite.** The scope is the session and vaults owners and the online app (the frame and the
online composite), held by the runtime as top states that exist only while the scope is built.
The Starter's own composite is `Root::Outside`, and the settings owner stands outside the scope
with it (06 §4.1). The runtime knows the part a message is for from its `Addr` variant.

- `Top::Open` from the Starter's composite, after `SystemAsk::PrepareDemoSticks` is answered
  `Ok`, builds the scope with a start the runtime makes from its facts (§7.5), at the next
  generation.
- A lock inside the Demo runs §7.2 over the scope alone and builds it again, as in Faraday Demo
  (§7.8). The settings owner's `carry` is called too, so the mode a person picks inside the Demo
  is carried.
- The Demo's Quit, and the Starter's Back over it, reach the runtime as `Top::End(Quit)` from
  inside the scope: a Close. It follows the end's order (§7.7) over the scope, with no seal and no
  `Ask::Forget` (the carry never left the runtime), then sends `Exit::Reset(generation)`, the
  phase becomes `Closed`, and the runtime sends `Notice::Left` to `Outside` (§2.3), whose
  navigation drops the Demo's page.
- `CloseAsked` and a `Top::End(Quit)` from the Starter's composite end the process as §7.7 does,
  over the scope first if it is built.
- The part outside the scope is never wiped, dropped or rebuilt by these, and its asks never go
  stale (R26).

Reason: once the runtime holds the owners, the Demo's session and vaults can only be its top
states, and the Demo needs real owners, a generation per build so its stale answers drop, and the
lock of §7.2, all of which are the runtime's. With the Demo as the scope, the part outside it is
lent the empty session and vaults by construction (R26); the Demo's frame records live in the
scope and are built again with it; and the Starter names only its page of the Demo, never a type
of Faraday Demo's product. One model keeps one settings owner, one id space, one pool and one
frame, and no edge between roots. Turned down: the Demo as a child state of the Starter's
composite, which would need the lock's whole order rebuilt inside a composite and would lend the
Starter's own features the Demo's owners; and a second model or a second runtime in the Starter,
which would mint ids the adapters cannot tell apart and compose two frames.

## 8. The log

**Decision: the runtime keeps a log only when the root turns it on, holds it in memory, and writes
it nowhere.** A line is the time, the generation, `Event::kind()` or `Effect::kind()` for port
traffic (P15), and for each dispatch `Message::kind()` with `Message::public()` where the variant
is public; a withheld variant logs its kind alone. The log is a ring of 512 lines, dropped at every
lock and end. The roots turn it on for the dev card's verbose run, the tour root and tests
(inventory `features/dev-diagnostics.md`); a root may print it there.

- **Rule R24.** Only kinds and `Public` messages are logged. Held by the compiler: the log takes
  `&dyn Message` and reads only `kind` and `public` (section 03, A14).

**Decision: there is no replay of a session.** A session's answers carry files, frames and typed
text that are not `Public`, so a replay of its public part does not reproduce it, and a replay of
the rest would keep a copy of secrets. Tours drive the tour root through the port from their own
scripts (section 01, R4). Turned down: recording sessions to replay them in tests.

## 9. What a check reads from the runtime

The tour root's screens check and the leak flows (section 07, §5.3 and §6.2) read the runtime's
ordinary output (R4); the runtime has no hook for them.

```rust
impl<R: Root> Runtime<R> {
    /// What the last frame shows and keeps, and what the last event did.
    pub fn seen(&self) -> Seen<'_>;
    /// The last frame's hit list: each press drawn with its message kind and layer. The tour
    /// root reads it to press by kind (`Pressed::kind`, 07 §5.2).
    pub fn hits(&self) -> &[Hit<R::Press>];
    /// Whether a note is on show (04 §10), for a product's test to read.
    pub fn note_shown(&self) -> bool;
    /// Turn the ink record on (04 V21). The tour root's, the leak crate's and test support's
    /// only (clippy `disallowed-methods`).
    pub fn record_ink(&mut self, on: bool);
    /// The frames after this run their passes over the pixels in at most `n` bands of rows
    /// across threads; 1 runs them on the root's thread alone (§2.5). A check's, to compare.
    pub fn paint_in_bands(&mut self, n: usize);
}
pub struct Seen<'a> {
    pub ink: Option<&'a Ink>,        // the last frame's `FrameOut::ink`; None unless the record is on
    pub kept: Vec<KeptImage<'a>>,   // every image the runtime keeps: a sheet's frost, a fade's frame
    pub page: Anchor,                // `FrameOut::page`, set by the screen template
    pub sheets: &'a [Anchor],        // `FrameOut::sheets`, the lowest first
    pub marks: &'a [Mark],           // for the last event
    pub turning: bool,               // the last frame is part way through a fade or a turn
    pub canvas: CanvasSeen,          // the canvas kept from frame to frame (§2.5 step 2)
}
pub struct CanvasSeen { pub made: u64, pub glyphs_found: usize, pub glyphs: usize, pub bands: usize }
pub enum Mark { LockBegun, Hidden, Hides, ModelDropped, ModelBuilt }
pub struct KeptImage<'a> { pub id: ComponentId, pub taken_at: u64, pub secret: bool, pub pixels: &'a [u8] }
```

- `Seen::canvas` says how many canvases were made, the glyphs the last frame found cached as it
  began, and the glyphs cached now: a screen drawn again fills none, and none is left after a
  lock.
- `Seen::kept` holds the step fade's kept picture (§2, `Painted::fade`); nothing built yet keeps a
  sheet's frost.
- The ink record keeps every string the frame drew with its box, secret text too, marked secret
  (04 §11), so the screens check reads both. It is a wiping list, replaced at the next frame and
  dropped at a lock.
- The kept images are the runtime's alone (04 K16), in wiping buffers; `taken_at` is the number
  of the frame they were copied from, so the check knows which frame's text they showed. By V19
  only a fade's source has `secret` set, and only while its fade runs.
- `Mark::Hides` is recorded when the event's press was a hiding press (`Pressed::hides`, from the
  `#[hides]` mark on the press type's variant, 04 V24). A lock and a hide are marks too.
  `Notice::Left` is sent inside the app by its navigation and the runtime does not see it (but the
  one it sends at the Starter's Close, §2.3); leaving a page or a sheet is a change of `page` or `sheets` between two frames, which the check reads
  instead.
- A leak flow runs with `Workers::Inline` (decided 2026-11-27: a runtime lane is a thread the
  scan cannot arm, so a flow's jobs run on the flow's own thread, which the scan lists). After a
  lock that ends the process, `phase()` is `Ended` once the scope is dropped and every job has
  returned (R16), and the scan runs then, over the flow's thread.
  After a lock in Faraday Demo or the Starter, the scan runs again once `ModelBuilt` is marked;
  after the Starter's Close, once `ModelDropped` is.
- **Rule R25.** `seen` is read-only and present in every build. Held by its signature (`&self`)
  and R4.

## 10. What holds each rule

| Rule | What it says, short | Held by |
|---|---|---|
| R6 | only the runtime exits, marks clean, keeps and forgets; a lock reaches it as `Top::Lock` | `lint-layers`' module rule |
| R28 | a carried record is one `CarryValue`; the tops are listed once | review; the kernel's codec |
| R7, R8 | an event settles first in first out before the next; the cascade is bounded, and a message that answers a change or an ask is carried into the next event | a runtime test |
| R9 | a press is hit-tested against the frame seen, then gated by `refuses` | a runtime test |
| R10 | `Compute` minted at two sites | `costs-lint`; `clippy.toml` |
| R11, R12, R15 | stale and wrong answers of asks, changes and jobs dropped and wiped | a runtime test with a test allocator |
| R13 | an owner's own slot in its `View` is empty | the borrow checker; the runtime |
| R14 | the clean latch is the process's | a runtime test; the stick adapter |
| R16 | no job's input outlives its scope; what a locking or ending scope is delivered (a job dropped at a lock for good, an ask's answer given back after a stop) | a runtime test with a job that blocks until stopped |
| R17 | facts of a stopped stream dropped | a runtime test |
| R18 | not used (R5 holds the memo's entries) | |
| R19, R20 | the lock's order; the frame cleared before the scope drops | a runtime test over a recording root; the buffer type |
| R21, R22 | carried entries are `Public` but the held files; an unread entry is dropped | the compiler; `clippy.toml`; update tests |
| R23 | an in-process rebuild or a Close leaves nothing of the old scope reachable | R16's test; runtime tests; a stick adapter test |
| R24 | only kinds and `Public` messages are logged | the compiler |
| R25 | a check reads the frame, its kept images and the marks, never state | the signature; R4 |
| R26 | the part outside the scope has generation 0 and is lent empty readers | the runtime's dispatch; a runtime test with one scope and one outside part |
| R27 | a move's lock waits behind the asker's answer and the settings owner's mode; only the session moves | a runtime test over a recording root |

## Questions for later sections

- Section 07: a row for R27 (a move's lock waits behind the asker's answer and the settings
  owner's mode) in the tests table.
- Section 07: the runtime tests named here (a test root that records calls, a job that blocks
  until stopped, a test allocator that sees wiped bytes, a test root with one scope and one outside
  part) and where they live.
- Section 09: the runtime crate's name and the mint sites `costs-lint` lists.
