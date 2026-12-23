use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::PassCheck;
use faraday_kernel::{Gate, Message, Public, ScanFor, WalletId};
use faraday_port::event::Key;
use faraday_present::Pressed;

use crate::Page;
use crate::chart::{Field, NoteChange, Say};

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the page's controls.
    Press(Press),
    /// A key of the computer's keyboard, while a new name or a chart's passphrase is typed. A
    /// character of a passphrase is a secret, so withheld.
    #[withheld]
    Key(Key),
    /// A key typed into the chart's passphrase field, on the field's own route: withheld.
    #[withheld]
    PassKey(faraday_port::event::Typed),
    /// The session answered the rename: a refusal where it no longer holds the wallet.
    Renamed(Result<(), faraday_keys::Refusal>),
    /// The session answered the check of the chart's passphrase: its ticket and what it found. An answer of another ticket, or for a chart no longer open,
    /// is dropped.
    PassChecked {
        /// The ticket of the check this answers.
        ticket: u32,
        /// Whether the passphrase makes the key's fingerprint, or a lock stopped the check.
        found: PassCheck,
    },
    /// The keys the person ticked on the register sheet of a wallet just registered: `from` is the
    /// policy the sheet asked about and `ticks` one flag per key of it. Each ticked key marks the
    /// wallet's key that equals it as checked by the person; nothing is added or changed.
    Ticked {
        /// The wallet just registered.
        wallet: WalletId,
        /// The policy the sheet asked about.
        from: Box<WalletPolicy>,
        /// One flag per key of the policy: whether the person ticked it.
        ticks: Vec<bool>,
    },
    /// The session's answer to an Electrum key's wallet added.
    ElectrumAdded(Result<WalletId, Box<faraday_kernel::session::AddRefusal>>),
    /// The session's answer to Remove from session. It answers Ok for a wallet it no longer
    /// holds, and the card goes with the wallet's `WalletGone`, so nothing is worded.
    Removed,
    /// The vaults' answer to the ticks written into them, a sheet's or one set by hand. `main` told
    /// the person nothing of it, so nothing is worded.
    TicksKept(Result<(), faraday_kernel::vaults::TicksRefusal>),
    /// The mark a press asked for is kept: what follows from it is shown, if the sheet it was
    /// pressed on is still open.
    Marked {
        /// The wallet whose chart it is.
        wallet: WalletId,
        /// The node pressed.
        at: faraday_plan::At,
        /// The one thing pressed; none where all the node keeps was.
        what: Option<faraday_plan::What>,
    },
    /// The session's answer to the ticks set on its wallet (`TickKeys`): nothing is worded.
    TicksSet,
    /// The session's answer to the chart's Load from vault: the key loaded, or why not, and the
    /// name of the vault it was asked from.
    VaultKey {
        /// The vault's name, for the note.
        vault: faraday_text::Text,
        /// The key's fingerprint, or why it was not loaded.
        done: Result<Fingerprint, faraday_kernel::session::VaultKeyRefusal>,
    },
}

impl Press {
    /// Make a new wallet from the key whose fingerprint is `fp` (the session pane's compact box
    /// asks it by the four bytes the session pane names a key by).
    #[must_use]
    pub fn from_key(fp: [u8; 4]) -> Press {
        Press::FromKey(Fingerprint(fp))
    }

    /// Load the Electrum wallet of the key whose fingerprint is `fp` (an Electrum key's details'
    /// offer, by the four bytes the session pane names a key by).
    #[must_use]
    pub fn electrum(fp: [u8; 4]) -> Press {
        Press::Electrum(Fingerprint(fp))
    }
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        match press {
            Press::ChartPassKey(typed) => Msg::PassKey(typed),
            press => Msg::Press(press),
        }
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// Show one of its pages (06 §4.3).
    Open(Page),
    /// Ask for a scan.
    Scan(ScanFor),
    /// A press that would show a secret.
    Reveal(Gate),
    /// A change to the notes a wallet's plan keeps; the vault writes them.
    Notes(WalletId, NoteChange),
    /// Open a wallet's Public files sheet.
    PublicFiles(WalletId),
    /// Make a new wallet.
    CreateWallet,
    /// Restore an existing wallet.
    RestoreWallet,
    /// Spend from a backup.
    SpendBackup,
    /// Add a key: the keys area's way in.
    AddKey,
    /// Make a new key: the keys area's way in.
    NewKey,
    /// Make a new wallet from a key held that no wallet held uses.
    CreateFromKey(Fingerprint),
    /// A silent payments wallet's own page: Silent payments, opened on the wallet.
    Silent(WalletId),
    /// A tool the card's What you can do opens that another area holds or that opens on its own
    /// page: Spend, Check an address, Sign a message or Explore.
    Go(faraday_kernel::Tool),
    /// Back up, begun on this wallet from its card.
    BackUp(WalletId),
    /// Finish the backup a key of this wallet waits for (`main`'s Finish the backup first).
    FinishBackup(WalletId),
    /// The checklist of this wallet's backup, opened on one of its items from the wallet's chart.
    BackUpItem(WalletId, faraday_plan::Item),
    /// The wallet's descriptor with its checksum, shown as a code on the QR sheet.
    Code(faraday_kernel::CodeOf, faraday_text::Text),
    /// Make a new wallet, begun from this one.
    NewFrom(WalletId),
    /// Make the new wallet this wallet's money moves to: a mark on its chart says someone can spend.
    MoveMoney(WalletId),
    /// Spend from this wallet.
    SpendFrom(WalletId),
    /// Set the time, shown again on this page once it is left: the card's I moved every coin
    /// keeps a date only from a checked clock.
    SetTime,
    /// The vaults' sheet of the seeds they keep with no passphrase, for this wallet (F62).
    VaultSeeds(WalletId),
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A row of the session pane, which the frame filled in: the session answers none, and so
    /// does the page.
    Session(faraday_present::SessionPress),
    /// Make a new wallet.
    Make,
    /// Open a wallet's card on the Wallets page.
    Open(WalletId),
    /// Open a silent payments wallet's page: its address, labels, scan key and `sp()` descriptor.
    Silent(WalletId),
    /// Show the code of a wallet's first receive address, from its card.
    Receive(WalletId),
    /// Scan a key for the wallet shown.
    ScanKey,
    /// Restore an existing wallet.
    Restore,
    /// Spend from a backup.
    SpendBackup,
    /// Add a key.
    AddKey,
    /// Make a new key.
    NewKey,
    /// Make a new wallet from this key, one held that no wallet held uses (the small panel's
    /// keys in no wallet, `docs/MENU-PAGE.md` §8).
    FromKey(Fingerprint),
    /// Load the Electrum wallet of this key, one loaded from Electrum's seed words
    /// (`docs/INTEROP.md` §5): the session adds it, and its card opens.
    Electrum(Fingerprint),
    /// The person's tick of key `key` of a wallet's keys, as compared with its own device. The
    /// wallet is named by its id and the key by its place in that wallet's own keys.
    Tick {
        /// The wallet the key belongs to.
        wallet: WalletId,
        /// The key's place among the wallet's keys.
        key: u8,
    },
    /// Open a wallet's Public files sheet.
    PublicFiles(WalletId),
    /// Rename a wallet: its name opens for typing.
    Rename(WalletId),
    /// One of the wallet card's What you can do (`docs/DESIGN.md` §5, Wallets): what it does, on
    /// the wallet named.
    Act {
        /// The wallet whose card it is.
        wallet: WalletId,
        /// What the row does.
        act: Act,
    },
    /// A key typed into the card's new name, on the field's own route (a name is the person's, no
    /// secret).
    RenameKey(faraday_port::event::Typed),
    /// A key typed into the chart's sheet's name field, on the field's own route (a name is the
    /// person's, no secret).
    ChartKey(faraday_port::event::Typed),
    /// The chart's sheet's name field pressed: the field keeps the typing, nothing changes.
    ChartField,
    /// The chart's sheet's passphrase field: its box, its eye or a place in it.
    ChartPass(faraday_pass_field::Press),
    /// A key typed into the chart's sheet's passphrase field, on the field's own route: it is
    /// taken as [`Msg::PassKey`], which is withheld.
    ChartPassKey(faraday_port::event::Typed),
    /// The chart's sheet keeps the name typed, as Enter does.
    ChartSave,
    /// The chart's sheet closes, keeping nothing, as Escape does.
    ChartCancel,
    /// The card's I moved every coin: today's date kept as the wallet's coins last moved, in the
    /// open vaults that keep its plan (`docs/BACKUP-FLOW.md` §18.4).
    Moved(WalletId),
    /// The card's Set the time, offered in I moved every coin's place while the clock is not
    /// checked.
    SetTime,
    /// A field of a wallet's chart opens: a holder's name, a vault's name or a passphrase to be
    /// compared with a key's.
    Chart {
        /// The wallet whose chart it is.
        wallet: WalletId,
        /// The field that opens.
        field: Field,
    },
    /// The chart's sheet's Mark checked, Lost, Exposed or I destroyed it.
    ChartSay {
        /// The wallet whose chart it is.
        wallet: WalletId,
        /// The node it is said of.
        at: faraday_plan::At,
        /// The one thing it is said of; none for all the node keeps.
        what: Option<faraday_plan::What>,
        /// What is said.
        say: Say,
    },
    /// The chart's sheet's way to an item of the checklist of the wallet's backup (`main`'s
    /// `Step::Item`): the sheet closes, and Back up opens on the item.
    ChartItem {
        /// The wallet whose chart it is.
        wallet: WalletId,
        /// The item.
        item: faraday_plan::Item,
    },
    /// A key node's Mark checked, for a key not held here: its holder said its backup was checked.
    KeyChecked {
        /// The wallet whose chart it is.
        wallet: WalletId,
        /// The key's fingerprint.
        key: [u8; 4],
    },
    /// A key node's Load from vault: the wallet's key of this fingerprint loads from the open
    /// vault that keeps it.
    LoadFromVault {
        /// The wallet whose chart it is.
        wallet: WalletId,
        /// The key's fingerprint.
        key: Fingerprint,
    },
    /// A key node's Load with a passphrase: the vaults' sheet of the seeds they keep with no
    /// passphrase opens for the wallet.
    VaultSeeds(WalletId),
}

/// A row of the wallet card's What you can do, in the card's order (`main`'s `actions.rs`).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Act {
    /// Spend from this wallet: Spend opens.
    Spend,
    /// Add a key, for a wallet whose keys here cannot spend.
    AddKey,
    /// Back up the wallet.
    BackUp,
    /// Finish the backup a key of the wallet waits for, which leads the card while one does.
    FinishBackup,
    /// Check an address.
    CheckAddress,
    /// Sign a message.
    SignMessage,
    /// The wallet's descriptor as a code.
    ShowWallet,
    /// Make a new wallet from this one.
    NewFrom,
    /// Move its money to a new wallet: the chart's sheet after a mark, never a row of the card.
    MoveMoney,
    /// Explore its keys.
    Explore,
    /// Remove the wallet from the session, at once; its keys stay.
    Remove,
}
