use faraday_kernel::{FileId, Gate, KeyId, Message, Public, ScanFor, Ticket};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_present::Pressed;
use faraday_text::Text;

use crate::{FiledFor, Offer};

/// What Add a key was begun for, for the key file its stick visit brings in.
#[derive(Public, Default)]
pub struct KeyFor {
    /// What it takes: a key that is none of it does not load.
    pub wants: faraday_ways_in::Wants,
    /// A slot of Make a new wallet waits for the key: the key says so itself as it fills it, and
    /// nothing is said over it.
    pub slot: bool,
}

/// What read a wallet description that no file is behind: a refusal goes back to it, with the load
/// it was read for, never to whatever is on screen by then.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum ReadBy {
    /// Home's Scan.
    HomeScan,
    /// The sheet that opens a Krux code over a page.
    KruxSheet,
    /// The Krux codes tool's own read.
    KruxTool,
}

/// A message the area's update takes.
#[derive(Message)]
pub enum Msg {
    /// A message from the boot import page.
    BootImport(faraday_boot_import::Msg),
    /// A message from the stick visit page.
    StickVisit(faraday_stick_visit::Msg),
    /// A message from the zeroing page.
    Zeroing(faraday_zeroing::Msg),
    /// A file zeroing deleted from a stick: the boot import's list and the visit's chosen files
    /// drop it, one after the other, and the parent is told for the backup flow.
    ZeroingDeleted {
        /// The stick the file was on.
        stick: faraday_port::storage::StickId,
        /// The stick's label when the delete was asked.
        label: faraday_text::Text,
        /// The stick's volume serial when the delete was asked, if it has one.
        serial: Option<u32>,
        /// The file's name.
        name: faraday_text::Text,
    },
    /// A press on a child's page or the Files page, as it is drawn: `From<Press>` makes the
    /// message the press means.
    Press(Press),
    /// A press on the Files page itself.
    File(FilesPress),
    /// The boot import's list went up: On the stick, where it stands, comes forward (F328 point 1).
    ImportListed,
    /// A key of the computer's keyboard while a new name is typed.
    #[withheld]
    Key(Key),
    /// The session answered the rename the ticket asked: done, or why not in the words a screen
    /// shows. An answer of another ticket, or for a sheet no longer open, leaves the sheet; a file
    /// renamed is told to the stick visit either way.
    Renamed {
        /// The popup's ask.
        ticket: Ticket,
        /// The file's name before.
        from: Text,
        /// The name asked.
        to: Text,
        /// Done, or why not.
        done: Result<(), Text>,
    },
    /// The session answered the read of a file the Details sheet asked for: its bytes, taken for
    /// their size and SHA-256 and dropped, or why not in the words a screen shows. Withheld: an Inbox file can be a seed.
    #[withheld]
    Read(Ticket, FileId, Result<Bytes, Text>),
    /// The session answered whether the file whose menu opened is, byte for byte, what the last
    /// write wrote under its name.
    AsWritten(FileId, faraday_kernel::session::HeldDigest),
    /// The GPG file whose menu opened, read: its menu offers the restore of its key where Faraday
    /// restores it.
    GpgRead(FileId, Result<Bytes, ()>),
    /// A file came in outside a stick visit (a scan, a file another feature made): the Inbox is
    /// asked to hold it. Withheld: the file may be a seed.
    #[withheld]
    Arrive(Text, Bytes),
    /// Home's Scan, or an open of a Krux code, read a wallet description: it is loaded as a wallet
    /// (its confirmation sheet first where the session asks for one) and landed on.
    Described(Text, ReadBy),
    /// Home's Scan read a PSBT or a GPG file: the Inbox is asked to hold it under this name, and
    /// the scan lands on its row.
    /// Withheld: the bytes are the scan's.
    #[withheld]
    TakeScanned(Text, Bytes),
    /// A public code of a kind Home has no row for (a read card's Keep, or what a Krux code held):
    /// the Inbox is asked to hold it under this name, and the person is told it is in Files.
    /// Withheld: the bytes are the scan's.
    #[withheld]
    KeepScanned(Text, Bytes),
    /// A public code a read card's way takes to its flow: the Inbox is asked to hold it under this
    /// name, and the way's offer then opens on the file it became, as on any file of Files
    /// (`main`'s `read_go_file`). Withheld: the bytes are the scan's.
    #[withheld]
    TakeFor(Text, Bytes, FiledFor),
    /// The session answered that file: the name it came with, the offer to open on it, and the
    /// file, or why not in the words a screen shows.
    #[withheld]
    TakenFor(
        Text,
        FiledFor,
        Result<faraday_kernel::shared::session::Arrived, Text>,
    ),
    /// The session answered that file: the name it is kept under, or why not in the words a
    /// screen shows.
    ScannedKept(Result<Text, Text>),
    /// The session answered the file Home's Scan filed under this name: the file, or why not in the words a
    /// screen shows.
    ScannedPut(Text, Result<faraday_kernel::shared::session::Arrived, Text>),
    /// Restore a GPG key's Scan the public key read one: the Inbox is asked to hold it under this
    /// name, and its restore opens.
    /// Withheld: the bytes are the scan's.
    #[withheld]
    TakePublicKey(Text, Bytes),
    /// The session answered that public key: the file, or why not in the words a screen shows.
    PublicKeyPut(Text, Result<faraday_kernel::shared::session::Arrived, Text>),
    /// The session answered an arrival: the name it came with and the name it was kept under
    /// when the Inbox had a different file under its own, nothing when it came as it was, or why
    /// not, in words, when the session did not take it.
    Arrived(Result<Option<(Text, Text)>, Text>),
    /// What the boot import brought: its files go into the Inbox and its wallets and keys load.
    #[withheld]
    Brought(faraday_boot_import::Brought),
    /// The import's page unlocks the vault it brought, by the name Import read it as, with the
    /// passphrase it took: the name the Inbox kept the file under is found, and the vault area is
    /// asked (`Out::Unlock`).
    #[withheld]
    Unlock(faraday_boot_import::Unlock),
    /// The vault owner's answer to the unlock asked with this ticket (`Top::UnlockAnswered`): the
    /// import is told, by the name it read the file as. Dropped for any other ticket.
    UnlockAnswered(Ticket, faraday_kernel::feature::UnlockAnswer),
    /// Keys may load: the seeds of these files, by the names Import read them as.
    AfterPull(Vec<Text>),
    /// The visit's last stick went, with the Inbox files its Import and load brought: they load,
    /// and "Stick removed" is said with the keys the pull loaded.
    VisitPulled {
        /// The files.
        load: Vec<FileId>,
        /// The visit was Add a key's (`Out::KeyCame` answers it).
        for_key: bool,
    },
    /// The visit Files shows is Add a key's, begun for this.
    ForKey(KeyFor),
    /// The visit kept the Inbox files its Import and load brought until the self-test passed, and
    /// hands them on at a fact once it has and no stick is in: they load as a pull's do, with no
    /// "Stick removed" (the stick went before).
    VisitLoad(Vec<FileId>),
    /// The button of a file's row on the visit's In Faraday card: the file's first offer.
    First(FileId),
    /// The session's answer to a file of the import put in the Inbox: the name asked, its kind.
    Put(
        Text,
        faraday_kernel::shared::session::FileKind,
        Result<faraday_kernel::shared::session::Arrived, Text>,
    ),
    /// A file of a key or a wallet the loader loads read back, under the ticket of that load.
    /// Withheld: it may be a seed's.
    #[withheld]
    Fetched(Ticket, Result<Bytes, Text>),
    /// The session's answer to the `AddKey` of the load of this ticket: why not, in words where
    /// the session words it.
    Loaded(Ticket, Result<KeyId, faraday_keys::Refusal>),
    /// The session's answer to the `AddWallet` of the load of this ticket: a wallet of several
    /// keys waits for its confirmation sheet.
    WalletAdded(
        Ticket,
        Result<faraday_kernel::WalletId, Box<faraday_kernel::shared::session::AddRefusal>>,
    ),
    /// The session's answer to the confirmation sheet's hold, under its ticket.
    WalletConfirmed(
        Ticket,
        Result<faraday_kernel::WalletId, faraday_keys::Refusal>,
    ),
    /// Load the seed of this fingerprint, which several Inbox files make only together (the Load of
    /// the sheet its row opens): each file read, then one `AddKey`.
    LoadTogether(faraday_bip::keys::Fingerprint),
    /// A file's Load: the key line or seed words it holds load as a key, and then the wallets of
    /// the Inbox that name the key.
    LoadKey(FileId),
    /// A file of that seed read back, under the ticket of the read. Withheld: it is a seed's.
    #[withheld]
    TogetherRead(Ticket, Result<Bytes, Text>),
    /// The session's answer to that seed's `AddKey`, under its ticket: why not, in words where
    /// the session words it.
    TogetherAdded(Ticket, Result<KeyId, Option<Text>>),
    /// The session answered a remove: why not, in words, when it did not.
    Removed(Result<(), Text>),
    /// The Found panel's Make wallet on the seed of this fingerprint this file gives: its sheet
    /// opens and the file is read.
    MakeWallet(FileId, faraday_bip::keys::Fingerprint),
    /// The Found panel's Make wallet on the account key this file gives: its sheet opens.
    MakeWatchOnly(FileId),
    /// The seed's file of that sheet, read back; withheld, for it holds a secret.
    #[withheld]
    PotentialRead(Ticket, Result<Bytes, Text>),
    /// The key the seed and the passphrase typed make, or why none.
    PotentialWorked(Ticket, Result<faraday_bip::keys::Fingerprint, Text>),
    /// The session's answer to the key that sheet's Make asked for.
    PotentialKey(Ticket, Result<KeyId, faraday_keys::Refusal>),
    /// The session's answer to the wallet that sheet's Make asked for.
    PotentialWallet(
        Ticket,
        Result<faraday_kernel::WalletId, Box<faraday_kernel::shared::session::AddRefusal>>,
    ),
    /// The Files page was left (A13): the menus, the rename, the boot import's typed passphrase and
    /// the visit's sheets go, as at a lock.
    Left,
}

impl Msg {
    /// The camera went on or off: a stick put in while it is on is held back by the stick visit
    /// until it is off.
    #[must_use]
    pub fn camera(on: bool) -> Msg {
        Msg::StickVisit(faraday_stick_visit::Msg::Camera(on))
    }

    /// Home's job "Import from {stick}": the boot import put off by Later comes up again.
    #[must_use]
    pub fn reopen_import() -> Msg {
        Msg::BootImport(faraday_boot_import::Msg::Reopen)
    }
}

impl From<Press> for Msg {
    /// A child whose page presses nothing has no press to route (`match p {}`); the ticket that gives a child presses maps them to its message here, and this stops compiling until it does.
    fn from(press: Press) -> Msg {
        match press {
            Press::Files(p) => Msg::File(p),
            Press::BootImport(p) => Msg::BootImport(p.into()),
            Press::StickVisit(p) => Msg::StickVisit(p.into()),
            Press::Zeroing(p) => Msg::Zeroing(p.into()),
        }
    }
}

/// What the composite tells its parent.
#[derive(Message)]
pub enum Out {
    /// Asks for a scan for the given purpose.
    Scan(ScanFor),
    /// Asks for a reveal behind the given gate.
    Reveal(Gate),
    /// A file's menu opens another feature's page for the file: the parent routes it to the
    /// feature that answers.
    Open(Offer),
    /// Restore a GPG key's Scan the public key was filed: the parent opens its restore, or the
    /// sheet again where Faraday does not restore it.
    PublicKeyFiled(FileId),
    /// A wallet was made of a seed or an account key: the wallets page has it open when it is next
    /// shown.
    WalletMade(faraday_kernel::WalletId),
    /// A file's Load loaded its key: the parent shows the wallets.
    KeyLoaded,
    /// A stick came in and the visit is what Files shows: the parent shows the Files page.
    Show,
    /// The boot import's Later: the parent shows Home, the import waiting (F328 point 4).
    Home,
    /// A stick came in while the process holds something a lock loses: the parent shows the Lock
    /// sheet, as `main` did, and the visit is not offered.
    LockFirst,
    /// What Home's Scan brought in is held now: the parent lands on Home with its row marked.
    Landed(faraday_kernel::shared::session::Landed),
    /// The wallet description this read was not loaded, and why, in words: what read it says so
    /// and stays open (F356 point 9).
    ScanRefused(ReadBy, faraday_text::Text),
    /// The keys the person ticked on a wallet's confirmation sheet, for the wallet its hold added:
    /// the wallets' key checks take them.
    Ticked {
        /// The wallet added.
        wallet: faraday_kernel::WalletId,
        /// The policy the sheet listed.
        from: Box<faraday_bip::policy::WalletPolicy>,
        /// One flag per key of `from`: whether the person ticked it.
        ticks: Vec<bool>,
    },
    /// The last stick went.
    Pulled,
    /// Files opens on the visit a page's button asked for: the parent goes back to that page,
    /// whichever it is, once the stick is pulled.
    Asked,
    /// The loads of Add a key's visit are over: the first key that loaded, for what Add a key was
    /// begun for, or none.
    KeyCame(Option<faraday_bip::keys::Fingerprint>),
    /// The visit's Write with the settings file's row ticked asks for the file's text: the
    /// parent asks the settings owner, and the text comes back as
    /// `Msg::StickVisit(faraday_stick_visit::Msg::Settings(text))`.
    SettingsText,
    /// The visit wrote the settings file over the boot stick's: the settings owner is told the
    /// stick now holds the settings as they are.
    SettingsWritten,
    /// The Pull sheet stood when the last stick went: the parent sends again the press it held.
    Resume,
    /// The Pull sheet was cancelled: the parent drops the press it held.
    PullGivenUp,
    /// The import's vault of this file in the Inbox is unlocked with the passphrase typed on the
    /// import's page (`Unlock::vault` is the name the Inbox keeps it under): the parent gives it to
    /// the vault owner with the ticket, and the answer comes back as `Msg::UnlockAnswered`.
    #[withheld]
    Unlock(Ticket, FileId, faraday_boot_import::Unlock),
    /// The Lock card's or the Write out sheet's Lock, and a spend's Lock and write once its write
    /// is kept: the parent asks the lock.
    Lock,
    /// The end card's Sign another: the Files page.
    Files,
    /// The end card's Power off, asked first.
    PowerOff,
    /// Import and sign: Sign a transaction opens on this file, brought in from the stick of this
    /// identity.
    SignFrom(FileId, Text),
    /// Delete files deleted a file from a stick: the parent tells the backup flow, which no
    /// longer counts a copy of it as written.
    Deleted {
        /// The stick the file was on.
        stick: faraday_port::storage::StickId,
        /// The stick's label when the delete was asked.
        label: Text,
        /// The stick's volume serial when the delete was asked, if it has one.
        serial: Option<u32>,
        /// The file's name.
        name: Text,
    },
    /// Zeroing emptied a stick's whole partition, or may have: the parent tells the backup flow,
    /// which no longer counts any copy it wrote there as written.
    Emptied {
        /// The stick that was emptied.
        stick: faraday_port::storage::StickId,
        /// The partition's label.
        label: Text,
        /// The volume serial, if it has one.
        serial: Option<u32>,
    },
}

/// What a press on a child's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A press on the files page.
    Files(FilesPress),
    /// A press on the boot import page.
    BootImport(faraday_boot_import::Press),
    /// A press on the stick visit page.
    StickVisit(faraday_stick_visit::Press),
    /// A press on the zeroing page.
    Zeroing(faraday_zeroing::Press),
}

/// What a press on the Files page itself sends: a file is named by its handle, never by its place
/// in a list (`main`'s menu acted on a place and refused when the file there was another).
#[derive(Clone, PartialEq, Pressed)]
pub enum FilesPress {
    /// A file row's menu opened.
    Menu(FileId),
    /// The menu, the Rename popup or the Details sheet closed with nothing done.
    Close,
    /// **Rename**, of a file waiting for the stick.
    Rename(FileId),
    /// The Rename popup's field, pressed.
    Field,
    /// A press on the Rename popup's name: the caret goes where it landed (the text-field part's
    /// own press).
    Name(faraday_text_field::Press),
    /// A kind chosen on the sheet that makes a wallet of a seed or an account key.
    Kind(crate::potential::Kind),
    /// A press on that sheet's passphrase fields.
    Pass(faraday_pass_field::Press),
    /// A key typed in them.
    PassKey(faraday_port::event::Typed),
    /// Practice's **Use faraday** for them.
    UseFaraday,
    /// That sheet's Make.
    Make,
    /// That sheet's Load of a seed of several files: its key, with no wallet.
    LoadAlone,
    /// A key typed while the Rename popup is up.
    NameKey(faraday_port::event::Typed),
    /// The Rename popup's **Rename**.
    RenameGo,
    /// **Details**.
    Details(FileId),
    /// **Remove** (**Delete** for a file nothing else holds): the file leaves its list, after
    /// the hold for a file whose loss cannot be undone.
    Remove(FileId),
    /// The hold on the Delete sheet, held through.
    DeleteHold,
    /// Add to vault's sheet, **Add to vault**: the file goes to the open vault.
    AddGo,
    /// A per-kind line of the menu: another feature's page for the file.
    Offer(Offer),
    /// A row of the Inbox panel (Load the wallet, Make a wallet): the same, for what the files
    /// give together.
    Found(Offer),
    /// An open vault's row in In Faraday, by the file the vault was opened from: its contents,
    /// the vault owner's View contents, whichever list the file is in.
    Vault(FileId),
    /// One column's tab: On the stick, else In Faraday.
    Tab(bool),
    /// The wallet confirmation sheet's hold, held through: the wallet the loader held back first
    /// is added.
    WalletHold,
    /// The wallet confirmation sheet's Cancel (or its close): that wallet is not added.
    WalletCancel,
    /// A key of the wallet confirmation sheet ticked or unticked, by its place: a key nobody else
    /// vouches for, compared with its own device (F286).
    WalletTick(u8),
    /// The account sheet's choice: that account of the Coldcard export it asks about is added.
    Account(faraday_present::account::Account),
    /// The account sheet's Cancel (or its close): neither account is added.
    AccountCancel,
}
