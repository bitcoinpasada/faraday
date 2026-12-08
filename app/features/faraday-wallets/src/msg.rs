use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::{Gate, Message, ScanFor, WalletId};
use faraday_port::event::Key;
use faraday_present::Pressed;

use crate::Page;
use crate::chart::{Field, NoteChange};

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the page's controls.
    Press(Press),
    /// A key of the computer's keyboard, while a new name or a chart's passphrase is typed. A
    /// character of a passphrase is a secret, so withheld.
    #[withheld]
    Key(Key),
    /// The session answered the rename. It answers Ok for a wallet it does not hold, so there is
    /// no refusal to word.
    Renamed,
    /// The job that checks the chart's passphrase ended: its ticket and whether the passphrase
    /// makes the key's fingerprint. An answer of another ticket, or for a chart no longer open,
    /// is dropped.
    PassChecked {
        /// The ticket of the check this answers.
        ticket: u32,
        /// Whether the passphrase makes the key's fingerprint.
        matched: bool,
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
    /// The vaults' answer to the ticks written into them. `main` told the person nothing of it,
    /// so nothing is worded.
    TicksKept(Result<(), faraday_kernel::vaults::TicksRefusal>),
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
        Msg::Press(press)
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
    /// A field of a wallet's chart opens: a holder's name, a vault's name or a passphrase to be
    /// compared with a key's.
    Chart {
        /// The wallet whose chart it is.
        wallet: WalletId,
        /// The field that opens.
        field: Field,
    },
}
