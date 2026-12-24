//! `Feature`, `Notice`, `route`, and what the top states tell the runtime (03 §2; 05 §1.1).

use crate::cx::{Ctx, FactsChanged, View};
use crate::effects::Effects;
use crate::handle::Gate;
use crate::lock::{AtLock, Carried};
use crate::message::{Message, Public};
use crate::shared;
use crate::words::{Allow, Refused, Withheld};

/// A part of the app with its own state, messages and effects.
pub trait Feature {
    /// Never Clone (L1). Its fields are private to the feature's crate (A7).
    type State: AtLock;
    /// The messages the feature handles.
    type Msg: Message;
    /// What the feature tells its parent (A6).
    type Out: Message;
    /// Why a message is refused before `update` sees it.
    type Refusal: Refused;

    /// The state at a build of the lock scope, from what the last build carried for this
    /// feature.
    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (Self::State, Effects<Self::Msg, Self::Out>);

    /// One message: the state changes, effects come back.
    fn update(
        state: &mut Self::State,
        msg: Self::Msg,
        cx: &Ctx<'_>,
    ) -> Effects<Self::Msg, Self::Out>;

    /// What every feature is told. The default does nothing with any notice, which is what a
    /// feature with nothing on show or under way wants (A47): at `Left` nothing is dropped, at
    /// `Hide` the runtime's `AtLock::hide` that follows takes what was shown off the screen and
    /// keeps it until a lock (A13), and the work a lock stopped runs on. A feature overrides it
    /// only where it does something, and answers there the notices it handles by name.
    fn notice(
        _state: &mut Self::State,
        _notice: &Notice<'_>,
        _cx: &Ctx<'_>,
    ) -> Effects<Self::Msg, Self::Out> {
        Effects::none()
    }

    /// Which of the kernel's own refusals `msg` takes (A26, A32): refused in Practice, refused
    /// while the feature is busy, or neither. Asked before `refuses`, by `route` and by
    /// `present`'s `offer`, so a press marked here is refused with the one line and drawn dimmed
    /// without the feature checking for itself. The default takes every message; a feature says
    /// it with a match over its messages, and `lint-layers` counts the features that do not yet
    /// (`ALLOW`, counts only fall).
    fn allow(_msg: &Self::Msg) -> Allow {
        Allow::ALWAYS
    }

    /// Whether the feature waits now on a job or an answer that keeps its screen live (A26). Read
    /// only for a message `allow` marks `NOT_WHILE_BUSY`.
    fn busy(_state: &Self::State) -> bool {
        false
    }

    /// Whether `msg` is refused now, for the feature's own reasons. Called by `route` before
    /// `update`, and by `present` to draw the control that would send it, each after the
    /// kernel's own refusals (`withheld`).
    fn refuses(state: &Self::State, msg: &Self::Msg, view: &View<'_>) -> Option<Self::Refusal>;

    /// At a lock, after the seal and before `at_lock`: put what the next build's `start` needs
    /// into the carry. Most features carry nothing.
    fn carry(_state: &mut Self::State, _into: &mut Carried) {}
}

/// What every feature is told.
pub enum Notice<'a> {
    /// None of this feature's pages is shown any more: a press elsewhere, Back, Home, a sheet's
    /// Cancel. Take what was shown off the screen and drop an ask or a job only the screen
    /// needed; what was typed or made is kept until a lock (A13).
    Left,
    /// Take secrets off the screen now (`AtLock::hide` is called after).
    Hide,
    /// A key, wallet, file or vault came, went or changed.
    Shared(&'a shared::Changed),
    /// A fact in `View::facts` changed: sticks, display, cameras, time.
    Facts(FactsChanged),
    /// A lock began and stopped at the seal: a vault could not be sealed and stays open with its
    /// changes (05 §7.2 step 3). The scope runs on; whatever a lock under way set is undone.
    LockStopped,
}

/// How a composite or root passes a message to a child.
///
/// A refused message gives one `Fx::Refused`, the refusal's words, and nothing else (A9);
/// otherwise it reaches `update`.
pub fn route<F: Feature>(
    state: &mut F::State,
    msg: F::Msg,
    cx: &Ctx<'_>,
) -> Effects<F::Msg, F::Out> {
    if let Some(withheld) = withheld::<F>(state, &msg, &cx.view) {
        return Effects::none().refused(withheld);
    }
    match F::refuses(state, &msg, &cx.view) {
        Some(refusal) => Effects::none().refused(refusal),
        None => F::update(state, msg, cx),
    }
}

/// The kernel's own refusal of `msg`, before the feature's (A26, A32): Practice where `allow`
/// marks the message not in Practice and the mode is Practice, busy where it marks it not while
/// busy and `busy` says so. `route` and `present`'s `offer` ask it, so the one line is given and
/// the control drawn refused alike everywhere.
pub fn withheld<F: Feature>(state: &F::State, msg: &F::Msg, view: &View<'_>) -> Option<Withheld> {
    F::allow(msg).withheld(view.mode.practice, || F::busy(state))
}

/// What a scan read, for `Top::ScanRead`: a wiping text, so the runtime names it without a
/// dependency of its own.
pub use faraday_text::secret::SecretText as ScanText;

/// The title of a code sheet its opener worded, for `Top::SecretCode`: the same text, named so the
/// runtime needs no dependency of its own.
pub use faraday_text::Text as CodeTitle;

/// A vault's passphrase, for `Top::UnlockAsked`: the same wiping text, named so the runtime needs
/// no dependency of its own.
pub use faraday_text::secret::SecretText as UnlockText;

/// The name the Inbox keeps a vault file under, and the words of a refusal, for the unlock's
/// messages: the same text, named so the runtime needs no dependency of its own.
pub use faraday_text::Text as UnlockName;

/// How the vault owner's unlock of a vault the Files area's import brought ended
/// (`Top::UnlockAnswered`).
#[derive(Public)]
pub enum UnlockAnswer {
    /// The vault is open.
    Opened,
    /// The vault owner asks the person something over the page the import is on: **Open this
    /// copy?**, or what the vault, open now, holds to load. `Opened` or `Ended` follows once that
    /// is answered. Only the import is told it.
    Asks,
    /// The passphrase is wrong: the vault stays locked.
    Wrong,
    /// The try ended with nothing to say of the vault: another unlock was under way, the page
    /// was left or the lock stopped. The vault stays locked.
    Ended,
    /// Another refusal (`main`'s `unlock_error`), as a fact: the asker words it. The vault stays
    /// locked.
    Refused(UnlockWhy),
    /// The passphrase opened the file and it is not the vault asked for: where this unlock
    /// opened it, it is closed again unless it was itself edited since. Only a backup flow asks for
    /// one vault (`vaults::FlowUnlock`).
    Another,
    /// The file is an older copy of its vault and the person answered **Open this copy?** with
    /// **Keep locked**: it is closed unread, and the file is given up. Only a backup flow is told
    /// it; the import is told `Ended`.
    KeptLocked,
}

/// Why an unlock of a vault the Files area's import brought stopped, public facts only
/// (`main`'s `unlock_error`): the asker words each, with its own noun for the medium.
#[derive(Public)]
pub enum UnlockWhy {
    /// A stick is in the way, or the self-test has not passed.
    RemoveFirst,
    /// The passphrase is empty.
    TypeThePassphrase,
    /// The vault file is no longer in Files.
    VaultGone,
    /// The key file chosen is no longer in Files: its name.
    KeyGone(UnlockName),
    /// The key file chosen is refused: why, and its name.
    KeyFile(faraday_vault::kdbx::keyfile::KeyFileError, UnlockName),
    /// This computer has not the memory free: what it needs and what it has, MiB.
    Memory {
        /// The memory the vault needs, in MiB.
        need: u32,
        /// The memory the computer has free, in MiB.
        free: u32,
    },
    /// This computer does not say what it has free, and the vault is over Light: its memory, MiB.
    MemoryUnknown {
        /// The computer's memory, in MiB.
        memory: u32,
        /// Light's memory, MiB: the most such a computer unlocks (the vault owner's figure).
        light: u32,
    },
    /// The same vault is open already: its name and the file it was opened from.
    AlreadyOpen {
        /// The name of the vault that is open.
        label: UnlockName,
        /// The file it was opened from.
        file: UnlockName,
    },
    /// The open stopped: the vault crate's reason, and what the computer had free, MiB.
    Stopped(faraday_vault::file::Error, Option<u32>),
}

/// The vault a setup code read elsewhere goes into (`Top::SetupCode`), as the read card's way
/// named it.
#[derive(Message)]
pub enum SetupInto {
    /// **Add to {vault}**: this open vault.
    Open(faraday_keys::vault::VaultId),
    /// **Unlock {vault}**: the vault on this file, by the name Files shows it under, once it is
    /// unlocked; the code waits for that and no longer.
    Locked(crate::FileId, UnlockName),
}

/// What the vault owner did with a setup code or entries (`Top::SetupAnswered`).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum SetupAnswer {
    /// It has them all: in the vault, in its new entry's form, or waiting on the vault's Unlock.
    Taken,
    /// It has none of them, and has said why.
    Refused,
}

/// A key kept in a vault, by the public value its page is found by.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum KeyMark {
    /// A GPG key's fingerprint.
    Gpg([u8; 20]),
    /// The owner GUID of Secure Boot keys.
    SecureBoot([u8; 16]),
}

/// What a vault file's line in Files asks of the vault owner (`Top::VaultFile`). Each ask is one
/// arm of the vault owner's answer, so a new line of Files that reaches the vault on a file is a
/// new value here and its arm there.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum VaultAsk {
    /// **Unlock** on a vault file no vault open now came from: the vault owner's Unlock on it.
    Unlock,
    /// **Unlock {vault}** where a page is short of a key (Sign a transaction): Unlock on the file,
    /// and the page that asked is shown again once the vault is open, or on Back.
    UnlockAndBack,
    /// **Unlock {vault}** on the Done card of a key's backup: Unlock on the file, then the page of
    /// that key; at once where the vault is open.
    KeyPage(KeyMark),
    /// **View contents** on the file an open vault came from: that vault's contents.
    ViewContents,
    /// **Load wallet with keys** on the file an open vault came from: that vault's contents with
    /// its Load sheet offered again.
    LoadWithKeys,
    /// **Load from {vault}** where a page wants what the open vault of this file holds (Spend from a
    /// backup): that vault's Load sheet over the page that asked, which stays.
    LoadHere,
    /// **Add to vault** on a text or words file, once its sheet said yes: the file kept in the
    /// open vault as a note or a key.
    Add,
}

impl VaultAsk {
    /// Whether the ask shows a vault page: Unlock and the contents do; Add to vault is answered
    /// where it was asked, on Files, and the page stays (`main`'s `vault_add_file` toasted over
    /// Files), and the Load sheet asked for here is over the page that asked.
    pub fn shows_a_vault(self) -> bool {
        !matches!(self, VaultAsk::Add | VaultAsk::LoadHere)
    }
}

/// In the kernel's `feature` module: what the top states tell the runtime.
#[derive(Message)]
pub enum Top {
    /// Every secret on show off the screen now: the idle warning.
    Hide,
    /// Whether a hide of real risk stands: a device that can capture the screen is held by the
    /// device check, or the idle warning has put every secret away and nothing was done since.
    /// The runtime keeps it as `Facts::hiding`, so a screen that draws what a key's entries
    /// make reads it with no state of its own; it is sent when the answer changes.
    Hiding(bool),
    /// What an owner holds came, went or changed; broadcast as `Notice::Shared`.
    Shared(shared::Changed),
    /// Begin a lock of the scope.
    Lock(Lock),
    /// The settings owner asks for a mode change: the root shows the Lock sheet, which always
    /// asks for it, and the lock it then begins seals. Carries the mode asked, as the number the
    /// settings owner carries it by (`Mode::index`: 0 Practice, 1 Mainnet, 2 Testnet, 3 Signet,
    /// 4 Regtest).
    ModeLock(u8),
    /// The Lock sheet that asked for a mode change closed without its Lock: the settings owner
    /// gives the asked mode up.
    ModeCancel,
    /// The session owner only: the session is empty and moves to the network of a `Follow`
    /// (03 §7.4). Carries the mode (`Mode::index`, never 0). The runtime queues
    /// `Root::mode_moved`'s message, then a lock, behind what is already queued (R27).
    ModeMove(u8),
    /// The app's navigation left the settings owner's page (06 §4.4): the settings owner is given
    /// `Notice::Left`, as a feature whose page was left is by the navigation (A13).
    SettingsLeft,
    /// The app's navigation left the vault owner's pages: the runtime gives the vault owner
    /// `Notice::Left`, then `Notice::Hide` (A13), so what its screens showed is hidden and what
    /// it holds stays until a lock.
    VaultsLeft,
    /// End the process, or close the Starter's scope.
    End(End),
    /// Run the self-test again (Settings' Run again).
    SelfTest,
    /// A top state's press would show a secret: the runtime gives `Root::reveal_asked`'s message
    /// to the app, whose device check answers with `Cleared` (06 §7). Carries the top state's own
    /// gate; with no such message, no answer comes and nothing is shown.
    Reveal(Gate),
    /// The device check cleared a gate it was asked (`Reveal`), at once or after the Devices
    /// sheet: the runtime gives `Root::cleared`'s message to the top state that asked.
    Cleared(Gate),
    /// The app's navigation shows a page of the vault owner (06 §4.3): the runtime gives
    /// `Root::vaults_shown`'s message to the vault owner, for a page whose screen the owner has
    /// to open itself (the codes screen).
    VaultsShown(shared::vaults::Page),
    /// A vault page asks for Set the time (the codes screen, an entry's code): the runtime gives
    /// each message of `Root::set_time_asked` in turn, the app's page and the settings owner's
    /// Set the time.
    SetTime,
    /// GPG's **Sign with {key}** asks for Set the time and to be shown again when it is done
    /// (F63): the runtime gives each message of `Root::set_time_and_back` in turn, the app's,
    /// which remembers the page shown, and the settings owner's Set the time.
    SetTimeAndBack,
    /// The settings owner's Set the time was left by its Back, Set or Keep this time: the runtime
    /// gives each message of `Root::set_time_done` in turn: the app's, which shows again the page
    /// that asked with `SetTimeAndBack`, if one did, and the asking owner's, which takes up again
    /// what the trip set aside.
    SetTimeDone,
    /// A search found one of Settings' cards, by its place in Settings' list: the runtime gives
    /// each message of `Root::settings_found` in turn, the app's page and the settings owner's
    /// found card.
    SettingsFound(u8),
    /// The vault owner asks the camera for a code (the paperkey's): the runtime gives
    /// `Root::scan_asked`'s message to the app, which records the ticket with the asking area.
    /// What the scan reads comes back as `ScanRead` with the same ticket; with no such message,
    /// no scan opens and nothing comes back.
    ScanAsked(crate::Ticket, crate::ScanFor),
    /// What the scan the vault owner asked for read, for the ticket that asked: the runtime gives
    /// `Root::scan_read`'s message to the vault owner, which takes it only for the ask it has
    /// out. Withheld: the text is a secret.
    #[withheld]
    ScanRead(crate::Ticket, ScanText),
    /// The vault owner shows a secret as a QR code on the code sheet, marked Secret (an entry's
    /// TOTP secret, `docs/QR.md` §7): the sheet's title and the text the code holds. The runtime
    /// gives `Root::secret_code`'s message to the app; with no such message nothing opens and the
    /// text is dropped, and wiped. Withheld: the text is a secret.
    #[withheld]
    SecretCode(CodeTitle, ScanText),
    /// The vault owner offers a secret it made to the app's Secret out sheet (a GPG key's
    /// revocation certificate): the runtime gives `Root::secret_offered`'s message to the app;
    /// with no such message the secret is dropped, and wiped. Withheld: it is a secret.
    #[withheld]
    SecretOffered(Box<crate::SecretOut>),
    /// The vault owner shows a public text as a code (a GPG public key): the runtime gives
    /// `Root::public_code`'s message to the app, whose code sheet opens with it; with no such
    /// message nothing opens.
    PublicCode(Box<crate::PublicCode>),
    /// The Files area's import asks the vault owner to unlock a vault it brought in: the file the
    /// Inbox holds (with the name it keeps it under) and its passphrase. The runtime gives
    /// `Root::unlock_asked`'s message to the vault owner, which answers with `UnlockAnswered` and
    /// the same ticket; with no such message the passphrase is dropped, and wiped. Withheld: the
    /// passphrase is a secret.
    #[withheld]
    UnlockAsked(crate::Ticket, crate::FileId, UnlockName, UnlockText),
    /// The person cancelled the unlock of this ticket while it ran: the runtime gives
    /// `Root::unlock_stopped`'s message to the vault owner, which opens nothing of it and answers
    /// nothing.
    UnlockStopped(crate::Ticket),
    /// How that unlock ended, for the ticket that asked: the runtime gives
    /// `Root::unlock_answered`'s message to the Files area, which takes it only for the ask it
    /// has out.
    UnlockAnswered(crate::Ticket, UnlockAnswer),
    /// The Files area's stick visit writes the settings file and asks for its text, which the
    /// settings owner holds as a function of the person's choices: the runtime gives
    /// `Root::settings_text`'s message to the app, built from the settings owner's state; with no
    /// such message nothing is written.
    SettingsText,
    /// The Files area's stick visit wrote the settings file over the boot stick's: the runtime
    /// gives `Root::settings_written`'s message to the settings owner, which then holds that the
    /// boot stick has the settings as they are; with no such message nothing is told.
    SettingsWritten,
    /// An owner's press needs the stick out: the runtime gives `Root::pull_asked`'s message to the
    /// app, whose one Pull sheet stands until the last stick is out (F357 point 2). The owner
    /// holds the press.
    PullAsked,
    /// The stick is out that `PullAsked` asked out: the runtime gives `Root::stick_out`'s message
    /// to the owner, whose held press carries on.
    StickOut,
    /// A vault file's line in Files (Unlock, View contents, Load wallet with keys) asks the vault
    /// owner for the vault on that file: the file the Inbox holds, the name Files shows it under,
    /// and what is asked. The runtime gives each message of `Root::vault_file` in turn, the app's
    /// page and the vault owner's ask; with none, the ask is dropped.
    VaultFile(crate::FileId, UnlockName, VaultAsk),
    /// A TOTP setup code or vault entries a scan read elsewhere go into a vault, by a way over of
    /// the read card: the vault owner's own edit, in the vault the way named. The runtime gives
    /// each message of `Root::setup_code` in turn, the app's Vaults page and the vault owner's
    /// ask; with none, the text is dropped, and wiped. Withheld: the text is a secret.
    #[withheld]
    SetupCode(crate::Ticket, ScanText, SetupInto),
    /// The vault owner's answer to `SetupCode`, by its ticket: the runtime gives each message of
    /// `Root::setup_answered` in turn, the scan's answer and, where the code was taken, the app's
    /// Vaults page.
    SetupAnswered(crate::Ticket, SetupAnswer),
    /// A Tools tile that opens a vault page (TOTP codes, Diceware passphrase, GPG key, KeePass
    /// export) was pressed: the runtime gives each message of `Root::vault_tool` in turn, the
    /// app's Vaults page and the vault owner's open of the tile; with none, the press is dropped.
    VaultTool(crate::Tool),
    /// The GPG key tile's question was answered with **Restore from a paperkey**: the runtime
    /// gives each message of `Root::restore_gpg` in turn, the app's Vaults page and the vault
    /// owner's Restore a GPG key sheet; with none, the press is dropped.
    RestoreGpg,
    /// The Unlock asked for with `VaultAsk::UnlockAndBack` was left with the vault locked (Back,
    /// Escape, Keep locked): the runtime gives `Root::unlock_left`'s message to the app, which
    /// shows again the page that asked; with none, the person stays on the vaults.
    UnlockLeft,
    /// The vault owner opened Make a new vault for the page shown (`vaults::FlowCreate`): the
    /// runtime gives `Root::vaults_and_back`'s message to the app, which keeps that page and shows
    /// Vaults, and shows the page again when the vault is open or `UnlockLeft` is told; with none,
    /// the page stays.
    VaultsAndBack,
    /// **Load with a passphrase**, from a page short of a key of this wallet: the vault owner's
    /// sheet of the seeds the open vaults keep with no passphrase opens over that page. The
    /// runtime gives `Root::vault_seeds`'s message to the vault owner; with none, no sheet opens.
    VaultSeeds(crate::WalletId),
    /// A key's details' **Add to vault**: the session key, by its handle and the fingerprint it was
    /// offered at, saved into the one open vault by the vault list's own Save. The runtime gives
    /// `Root::vault_save`'s message to the vault owner; with none, nothing is saved.
    VaultSave(crate::KeyId, faraday_bip::keys::Fingerprint),
    /// A Secure Boot record of an open vault was chosen and its page opened: the open vault and
    /// the record's owner GUID. The runtime gives `Root::secure_boot`'s message to the app, whose
    /// keys area holds the Secure Boot keys sheet; with no such message no sheet opens.
    SecureBoot(SecureBootRecord),
    /// Vault contents' Add of a key the backup flow makes (a GPG key, Secure Boot keys), or the
    /// backup of a GPG key asked on its page: the runtime gives `Root::key_flow`'s message to the app, whose backup flow begins, or the one
    /// in progress resumes; with no such message nothing begins.
    KeyFlow(KeyFlow),
    /// Make a new vault was left: the bar's menu, whose first row is its Cancel on a compact
    /// window, goes (06 S17). Where it opened by itself, as Vaults was pressed with no vault file
    /// to list (`true`), the page Vaults was pressed on is shown again (`Root::vaults_back`).
    VaultsBack(bool),
    /// A record's page in an open vault leads to the page of what it loaded (Open in Wallets,
    /// Open the key, Back it up, Convert). The runtime gives `Root::vault_leads`' message to the
    /// app; with no such message nothing opens.
    VaultLeads(VaultLead),
    /// The Starter only: build the lock scope, after `PrepareDemoSticks` answers `Ok`.
    Open,
}

/// Where a record's page in an open vault leads, as `Top::VaultLeads` names it: a wallet or a key
/// the session holds, on a page outside the vault.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultLead {
    /// The wallet's page in Wallets.
    Wallet(crate::WalletId),
    /// The backup of the wallet the key is in.
    BackUp(crate::WalletId),
    /// Explore, on the key with this fingerprint.
    Explore([u8; 4]),
    /// Convert a seed, on the key with this fingerprint.
    Convert([u8; 4]),
}

/// A Secure Boot record of an open vault, as `Top::SecureBoot` names it: the vault and the
/// record's owner GUID, which names the record whatever place it is at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SecureBootRecord {
    /// The open vault that holds the record.
    pub vault: faraday_keys::vault::VaultId,
    /// The owner GUID.
    pub owner: [u8; 16],
}

/// A key made only by its backup flow, or the backup of one it made, as `Top::KeyFlow` names it.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum KeyFlow {
    /// A GPG key.
    Gpg,
    /// The backup of the GPG key with this fingerprint: the flow that made it, on its step.
    GpgBackup([u8; 20]),
    /// A GPG key restored from its paperkey, for the public key that is this file of Files.
    GpgRestore(crate::FileId),
    /// Secure Boot keys.
    SecureBoot,
}

/// `seal: false` is "lock without saving".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Lock {
    /// Whether the vaults are sealed first.
    pub seal: bool,
    /// Whether the idle timer started the lock.
    pub idle: bool,
}

/// How the app ends.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    /// Power the computer off.
    PowerOff,
    /// Reboots the machine.
    RestartComputer,
    /// Quit the app.
    Quit,
}
