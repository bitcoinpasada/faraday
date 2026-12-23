//! The product's trait and what it is lent (05 §1).

use core::borrow::Borrow;

use faraday_atoms::{Hit, Pressed, Ui};
use faraday_kernel::{
    Carried, Ctx, Effects, Facts, Feature, Gate, Mode, Never, Public, Show, Top, View, session,
    shared, vaults,
};
use faraday_port as port;
use faraday_port::event::{CameraFact, DevicesFact, HostFact, SystemFact};

use crate::queue::Part;
use crate::runtime::Built;

/// What a product is made of, as the runtime sees it. Its value carries the product's Options.
pub trait Root: Sized + 'static {
    /// The settings owner.
    type Settings: shared::Owner<Out = Top, State: Borrow<faraday_kernel::shared::Settings>>;
    /// The session owner: the one part handed the files a lock carries (05 R21).
    type Session: shared::Owner<Out = Top, State: session::Read> + session::FilesOwner;
    /// The vault owner.
    type Vaults: shared::Owner<Out = Top, State: vaults::Read>;
    /// The frame and the product's composite (06 §4).
    type App: Feature<Out = Top>;
    /// The Starter's own composite, outside the lock scope (§7.9); `Nothing` elsewhere.
    type Outside: Feature<Out = Top>;
    /// One variant per top state's press (kit atoms, 04 §2.1).
    type Press: Pressed;
    /// The product's options.
    type Options: Public;
    /// Whether the root has a part outside the lock scope (the Starter, §7.9): true when
    /// `Outside` is a feature of its own, false for `Nothing` (§1).
    const OUTSIDE: bool;
    /// Whether a whole frame is recorded and painted in bands of rows across the cores on an
    /// ARM target with more than one (the Pi): the device app's. Default false: painted as it
    /// is drawn (`docs/DRAW-COST.md` §6).
    const BANDS_ON_ARM: bool = false;

    /// The mode the scope is built in: the carried one, or the root's own (§7.5).
    fn mode(&self, carried: &mut Carried, facts: &Facts) -> Mode;
    /// A press of the last frame, or a laid fact's message, addressed to its top state.
    fn press(press: Self::Press) -> Addr<Self>;
    /// Input the last frame did not take (Back, Forward, a key with no focus).
    fn input(&self, tops: &Tops<'_, Self>, input: &port::event::Input) -> Option<Addr<Self>>;
    /// A stream fact (devices, camera frames and codes, a host's drop, a write's progress).
    fn fact(&self, tops: &Tops<'_, Self>, fact: Stream) -> Option<Addr<Self>>;
    /// The settings owner asked for a mode change (`Top::ModeLock`): the message that shows the
    /// Lock sheet, which asks first. A root with no mode change has none.
    fn mode_lock_asked(&self, _mode: u8) -> Option<Addr<Self>> {
        None
    }
    /// The mode change's Lock sheet closed without locking (`Top::ModeCancel`): the message that
    /// gives the asked mode up.
    fn mode_cancel_asked(&self) -> Option<Addr<Self>> {
        None
    }
    /// An empty session moves (`Top::ModeMove`, 05 §1.1): the settings owner's message that takes
    /// `mode` as the mode the next build starts in, with no sheet. No default: a root whose
    /// session can move gives the settings owner this message, or the move would lock in the
    /// mode in use.
    fn mode_moved(&self, mode: u8) -> Addr<Self>;
    /// A top state's press would show a secret (`Top::Reveal`, 05 §1.1): the message that asks
    /// the app's device check. Default `None`: no answer comes, so nothing is shown.
    fn reveal_asked(&self, _gate: Gate) -> Option<Addr<Self>> {
        None
    }
    /// The device check cleared a gate (`Top::Cleared`): the message that tells the top state
    /// that asked. Default `None`.
    fn cleared(&self, _gate: Gate) -> Option<Addr<Self>> {
        None
    }
    /// The app's navigation shows a page of the vault owner (`Top::VaultsShown`): the message
    /// that opens it, where the owner holds its page itself. Default `None`.
    fn vaults_shown(&self, _page: faraday_kernel::vaults::Page) -> Option<Addr<Self>> {
        None
    }
    /// Make a new vault was left (`Top::VaultsBack`): the message that puts the bar's menu away
    /// and, where it opened by itself (`alone`), shows the page behind again. Default `None`.
    fn vaults_back(&self, _alone: bool) -> Option<Addr<Self>> {
        None
    }
    /// A vault page asks for Set the time (`Top::SetTime`): the messages that show the settings
    /// page and open Set the time, in order. Default none: the ask is dropped.
    fn set_time_asked(&self) -> Vec<Addr<Self>> {
        Vec::new()
    }
    /// GPG's sign sheet asks for Set the time and to be shown again when it is done
    /// (`Top::SetTimeAndBack`, F63): the messages that remember the page shown, show the settings
    /// page and open Set the time, in order. Default: as `set_time_asked`, with no way back.
    fn set_time_and_back(&self) -> Vec<Addr<Self>> {
        self.set_time_asked()
    }
    /// Set the time was left by its Back, Set or Keep this time (`Top::SetTimeDone`): the
    /// messages that show again the page that asked with `Top::SetTimeAndBack` and tell its owner
    /// it is back, in order. Default none: the person stays on Settings.
    fn set_time_done(&self) -> Vec<Addr<Self>> {
        Vec::new()
    }
    /// A search found one of Settings' cards (`Top::SettingsFound`), by its place in Settings'
    /// list: the messages that show the settings page and give the owner the found card, in
    /// order. Default none: the ask is dropped.
    fn settings_found(&self, _at: u8) -> Vec<Addr<Self>> {
        Vec::new()
    }
    /// The vault owner asks the camera for a code (`Top::ScanAsked`): the message that opens the
    /// app's scan for the ticket's asker. Default `None`: no scan opens and nothing comes back.
    fn scan_asked(
        &self,
        _ticket: faraday_kernel::Ticket,
        _scan: faraday_kernel::ScanFor,
    ) -> Option<Addr<Self>> {
        None
    }
    /// What the scan the vault owner asked for read (`Top::ScanRead`): the message that gives it
    /// to the vault owner, by the ticket. Default `None`: the text is dropped, and wiped.
    fn scan_read(
        &self,
        _ticket: faraday_kernel::Ticket,
        _text: faraday_kernel::feature::ScanText,
    ) -> Option<Addr<Self>> {
        None
    }
    /// The vault owner shows a secret as a code on the code sheet (`Top::SecretCode`): the message
    /// that opens the sheet in the app. Default `None`: nothing opens, and the text is wiped.
    fn secret_code(
        &self,
        _title: faraday_kernel::feature::CodeTitle,
        _text: faraday_kernel::feature::ScanText,
    ) -> Option<Addr<Self>> {
        None
    }
    /// The vault owner offers a secret it made (`Top::SecretOffered`): the message that gives it
    /// to the app's Secret out sheet. Default `None`: the secret is dropped, and wiped.
    fn secret_offered(&self, _secret: Box<faraday_kernel::SecretOut>) -> Option<Addr<Self>> {
        None
    }
    /// The Files area's import asks the vault owner to unlock a vault it brought
    /// (`Top::UnlockAsked`): the message that gives the ask to the vault owner. Default `None`: the
    /// passphrase is dropped, and wiped, and nothing comes back.
    fn unlock_asked(
        &self,
        _ticket: faraday_kernel::Ticket,
        _file: faraday_kernel::FileId,
        _name: faraday_kernel::feature::UnlockName,
        _passphrase: faraday_kernel::feature::UnlockText,
    ) -> Option<Addr<Self>> {
        None
    }
    /// The person cancelled that unlock while it ran (`Top::UnlockStopped`): the message that
    /// tells the vault owner. Default `None`: nothing is stopped.
    fn unlock_stopped(&self, _ticket: faraday_kernel::Ticket) -> Option<Addr<Self>> {
        None
    }
    /// How the vault owner's unlock ended (`Top::UnlockAnswered`): the message that gives it to
    /// the Files area, by the ticket. Default `None`: the answer is dropped.
    fn unlock_answered(
        &self,
        _ticket: faraday_kernel::Ticket,
        _answer: faraday_kernel::feature::UnlockAnswer,
    ) -> Option<Addr<Self>> {
        None
    }
    /// The Files area's stick visit asks for the settings file's text (`Top::SettingsText`): the
    /// message that gives the app the settings owner's text, read from `tops`. Default `None`:
    /// nothing is written.
    fn settings_text(&self, _tops: &Tops<'_, Self>) -> Option<Addr<Self>> {
        None
    }
    /// The stick visit wrote the settings file over the boot stick's (`Top::SettingsWritten`): the
    /// message that tells the settings owner the boot stick holds the settings as they are.
    /// Default `None`: nothing is told.
    fn settings_written(&self) -> Option<Addr<Self>> {
        None
    }
    /// An owner's press needs the stick out (`Top::PullAsked`): the message that raises the app's
    /// Pull sheet. Default `None`: nothing is raised and the press stays held.
    fn pull_asked(&self) -> Option<Addr<Self>> {
        None
    }
    /// The Pull sheet an owner asked for saw the last stick out (`Top::StickOut`): the message
    /// that carries the owner's held press on.
    fn stick_out(&self) -> Option<Addr<Self>> {
        None
    }
    /// A setup code a scan read elsewhere goes into a vault (`Top::SetupCode`): the message that
    /// gives the vault owner the code. Default `None`: the code is dropped, and wiped.
    fn setup_code(
        &self,
        _ticket: faraday_kernel::Ticket,
        _text: faraday_kernel::feature::ScanText,
        _into: faraday_kernel::feature::SetupInto,
    ) -> Option<Addr<Self>> {
        None
    }
    /// The vault owner's answer to it (`Top::SetupAnswered`): the messages that tell the scan and,
    /// where the code was taken, show the vault pages, in order. Default none.
    fn setup_answered(
        &self,
        _ticket: faraday_kernel::Ticket,
        _answer: faraday_kernel::feature::SetupAnswer,
    ) -> Vec<Addr<Self>> {
        Vec::new()
    }
    /// A vault file's line in Files asks the vault owner for the vault on that file
    /// (`Top::VaultFile`): the messages that show the vault pages and give the vault owner the
    /// ask, in order. Default none: the ask is dropped.
    fn vault_file(
        &self,
        _file: faraday_kernel::FileId,
        _name: faraday_kernel::feature::UnlockName,
        _ask: faraday_kernel::feature::VaultAsk,
    ) -> Vec<Addr<Self>> {
        Vec::new()
    }
    /// A Tools tile that opens a vault page was pressed (`Top::VaultTool`): the messages that
    /// show the vault pages and give the vault owner the tile, in order. Default none: the press
    /// is dropped.
    fn vault_tool(&self, _tool: faraday_kernel::Tool) -> Vec<Addr<Self>> {
        Vec::new()
    }
    /// The GPG key tile's Restore from a paperkey (`Top::RestoreGpg`): the messages that show the
    /// vault pages and open the Restore a GPG key sheet, in order. Default none: the press is
    /// dropped.
    fn restore_gpg(&self) -> Vec<Addr<Self>> {
        Vec::new()
    }
    /// The Unlock a page asked for, to come back to it, was left with the vault locked
    /// (`Top::UnlockLeft`): the message that shows that page again. Default `None`: the person
    /// stays on the vaults.
    fn unlock_left(&self) -> Option<Addr<Self>> {
        None
    }
    /// The vault owner opened Make a new vault for the page shown (`Top::VaultsAndBack`): the
    /// message that keeps the page and shows Vaults. Default `None`: the page stays.
    fn vaults_and_back(&self) -> Option<Addr<Self>> {
        None
    }
    /// A page short of a key of this wallet asks for the seeds the open vaults keep with no
    /// passphrase (`Top::VaultSeeds`): the message that opens the vault owner's sheet of them over
    /// the page. Default `None`: no sheet opens.
    fn vault_seeds(&self, _wallet: faraday_kernel::WalletId) -> Option<Addr<Self>> {
        None
    }
    /// A key's details' Add to vault (`Top::VaultSave`): the message that has the vault list save
    /// the key, as its pane's Save does. Default `None`: nothing is saved.
    fn vault_save(&self, _key: faraday_kernel::KeyId, _fp: [u8; 4]) -> Option<Addr<Self>> {
        None
    }
    /// A Secure Boot record of an open vault was chosen (`Top::SecureBoot`): the message that
    /// opens the app's Secure Boot keys sheet over it. Default `None`: no sheet opens.
    fn secure_boot(
        &self,
        _record: faraday_kernel::feature::SecureBootRecord,
    ) -> Option<Addr<Self>> {
        None
    }
    /// The vault owner shows a public text as a code (`Top::PublicCode`): the message that opens
    /// the app's code sheet with it. Default `None`: nothing opens.
    fn public_code(&self, _code: faraday_kernel::PublicCode) -> Option<Addr<Self>> {
        None
    }
    /// Vault contents' Add of a key its backup flow makes, or the backup of one asked on its page
    /// (`Top::KeyFlow`): the message that begins or resumes the flow. Default `None`: nothing
    /// begins.
    fn key_flow(&self, _flow: faraday_kernel::feature::KeyFlow) -> Option<Addr<Self>> {
        None
    }
    /// A record's page in an open vault leads to a page outside it (`Top::VaultLeads`): the
    /// message that opens it. Default `None`: nothing opens.
    fn vault_leads(&self, _lead: faraday_kernel::feature::VaultLead) -> Option<Addr<Self>> {
        None
    }
    /// The messages that keep the app in step with what stands now (the window, the page and
    /// the step on show) after an event's messages are all dispatched and before the frame is
    /// drawn (an open guide follows the page, 06 section 4.4). Worked out from the states and
    /// the view, never while drawing; a message sent changes what the next call answers, so a
    /// root that is in step answers none.
    fn follows(&self, _tops: &Tops<'_, Self>, _view: &View<'_>) -> Vec<Addr<Self>> {
        Vec::new()
    }
    /// Whether a page on show whose content changes in place keeps what was last pressed on it
    /// where it was on screen (`docs/STARTER.md` §3.1d).
    fn keeps_pressed(&self, _tops: &Tops<'_, Self>) -> bool {
        false
    }
    /// A control of the last frame was pressed, and its message `to` is about to be sent: a message
    /// that goes before it (the bar's menu put away, 06 S17). Default `None`.
    fn before_press(&self, _tops: &Tops<'_, Self>, _to: &Addr<Self>) -> Option<Addr<Self>> {
        None
    }
    /// The window's close button, as a message (desktop roots), told the top states as the keys are.
    fn close_asked(&self, tops: &Tops<'_, Self>) -> Option<Addr<Self>>;
    /// Present then draw (04 §1, V5): the app's frame and the page its navigation shows,
    /// presented from the top state that holds it (an owner's page from `tops`).
    fn frame(
        &self,
        tops: &Tops<'_, Self>,
        view: &View<'_>,
        show: &Show<'_>,
        ui: &mut Ui<'_, Self::Press>,
    );
    /// What the host draws in the window round the app's frame while a preview of another size
    /// is shown (`docs/DESKTOP-HOST.md` §10.2): `ui` is the window's, the app's frame already
    /// standing at `frame` in it. The window's own size draws the host in `frame` itself, so a
    /// root with no host draws none here.
    fn host(
        &self,
        _tops: &Tops<'_, Self>,
        _view: &View<'_>,
        _show: &Show<'_>,
        _ui: &mut Ui<'_, Self::Press>,
        _frame: HostFrame,
    ) {
    }
}

/// Where the app's frame stands in the window while a preview of another size is shown, in the
/// window's pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostFrame {
    /// The left edge.
    pub x: i32,
    /// The top edge.
    pub y: i32,
    /// The width.
    pub w: i32,
    /// The height.
    pub h: i32,
}

/// The top states, lent read-only. `None`: the Starter's lock scope is not built.
pub struct Tops<'a, R: Root> {
    settings: &'a OwnerState<R::Settings>,
    session: Option<&'a OwnerState<R::Session>>,
    vaults: Option<&'a OwnerState<R::Vaults>>,
    app: Option<&'a <R::App as Feature>::State>,
    outside: &'a <R::Outside as Feature>::State,
    hits: &'a [Hit<R::Press>],
    /// The top layer the last frame drew, which `hits` alone may not show.
    top: u8,
}

impl<'a, R: Root> Tops<'a, R> {
    /// The runtime's: the top states as built, `None` before the first `Start` has built the
    /// part outside the scope.
    pub(crate) fn lend(built: &'a Built<R>) -> Option<Tops<'a, R>> {
        Some(Tops {
            settings: built.settings.as_ref()?,
            session: built.session.as_ref(),
            vaults: built.vaults.as_ref(),
            app: built.app.as_ref(),
            outside: built.outside.as_ref()?,
            hits: &[],
            top: 0,
        })
    }

    /// The runtime's: the same, with the hits the last frame drew, for a stream fact.
    pub(crate) fn with_hits(self, hits: &'a [Hit<R::Press>], top: u8) -> Tops<'a, R> {
        Tops { hits, top, ..self }
    }

    /// The press drawn at pixel `at` by the last frame (05 §1): of its top layer, the last drawn
    /// first, the one whose control as drawn holds `at`, never a target grown round a control.
    /// `None` beside every control, and outside a stream fact (`Root::fact`), which alone is lent
    /// the hits. What a held device pressed is resolved here: a press the root cannot place on a
    /// control is a press beside it.
    pub fn pressed_at(&self, at: port::values::Point) -> Option<&'a R::Press> {
        let top = self.top;
        self.hits
            .iter()
            .rev()
            .find(|h| h.layer == top && h.rect.contains(at.x, at.y))
            .map(|h| &h.press)
    }

    /// The settings owner's state.
    pub fn settings(&self) -> &'a OwnerState<R::Settings> {
        self.settings
    }

    /// The session owner's state, if the product has one.
    pub fn session(&self) -> Option<&'a OwnerState<R::Session>> {
        self.session
    }

    /// The vault owner's state, if the product has one.
    pub fn vaults(&self) -> Option<&'a OwnerState<R::Vaults>> {
        self.vaults
    }

    /// The app's state, if the product has one.
    pub fn app(&self) -> Option<&'a <R::App as Feature>::State> {
        self.app
    }

    /// The state outside the app.
    pub fn outside(&self) -> &'a <R::Outside as Feature>::State {
        self.outside
    }
}

/// A message addressed to one top state. The variant names the part it is for.
pub enum Addr<R: Root> {
    /// A message for the settings owner.
    Settings(<R::Settings as Feature>::Msg),
    /// A message for the session owner.
    Session(<R::Session as Feature>::Msg),
    /// A message for the vault owner.
    Vaults(<R::Vaults as Feature>::Msg),
    /// A message for the app.
    App(<R::App as Feature>::Msg),
    /// A message for the part outside the app.
    Outside(<R::Outside as Feature>::Msg),
}

impl<R: Root> Addr<R> {
    /// The top state this message is for.
    pub(crate) fn part(&self) -> Part {
        match self {
            Addr::Settings(_) => Part::Settings,
            Addr::Session(_) => Part::Session,
            Addr::Vaults(_) => Part::Vaults,
            Addr::App(_) => Part::App,
            Addr::Outside(_) => Part::Outside,
        }
    }
}

/// A port fact that goes to one feature, not into `Facts` (§2.2).
pub enum Stream {
    /// A fact from the devices port.
    Devices(DevicesFact),
    /// A fact from the camera port.
    Camera(CameraFact),
    /// A fact from the host port.
    Host(HostFact),
    /// A fact from the system port.
    System(SystemFact),
}

/// Whether the root has a part outside the lock scope (the Starter, §7.9): `Root::OUTSIDE`.
pub(crate) fn has_outside<R: Root>() -> bool {
    R::OUTSIDE
}

/// A top state's state type, by its feature.
pub type OwnerState<F> = <F as Feature>::State;

/// The runtime's feature with no state, no message and no page: the `Outside` of every root but
/// the Starter.
pub struct Nothing;

/// `Nothing`'s state.
pub struct Empty;

// `Empty` holds nothing a lock counts.
faraday_kernel::plain_at_lock!(Empty);

impl Feature for Nothing {
    type State = Empty;
    type Msg = Never;
    type Out = Top;
    type Refusal = Never;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (Empty, Effects<Never, Top>) {
        (Empty, Effects::none())
    }

    fn update(_state: &mut Empty, msg: Never, _cx: &Ctx<'_>) -> Effects<Never, Top> {
        match msg {}
    }

    fn refuses(_state: &Empty, msg: &Never, _view: &View<'_>) -> Option<Never> {
        match *msg {}
    }
}
