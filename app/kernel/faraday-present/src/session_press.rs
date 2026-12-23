//! What a press on a row of the session pane names. The pane is the session owner's and a page
//! shows it in its own press, which carries this one (`Press::Session`); the pane's model is
//! generic over its press, so the page's press holds what the owner built.

use faraday_kernel::{
    FileId, KeyId, Line, Public, Refused, SelfTest, Show, Tool, View, WalletId, Worded,
};
use faraday_organisms::Pressed;
use faraday_port::values::Typed;
use faraday_text::Text;

/// What a press on the session pane sends. The session answers none of them: the frame routes
/// each to the feature that opens what it names (the key's, the wallet's, Files), and keeps where
/// the page stood.
#[derive(Clone, PartialEq, Pressed)]
pub enum SessionPress {
    /// A key's row: open the key's details in the page's second pane, or close them when they
    /// stand open.
    Key(KeyId),
    /// An offer of an open key's details: open the tool with the key, by its fingerprint, picked.
    Use(Tool, [u8; 4]),
    /// A wallet's row: open the wallet.
    Wallet(WalletId),
    /// The Files row of the Waiting band.
    Files,
    /// Add a key on the row of this wallet, too few of whose keys are here: with one key slot
    /// empty, open Add a key for that slot's key; with several, Add a key, which takes any.
    AddKey(WalletId),
    /// A waiting PSBT's Sign: open the PSBT in Spend.
    Sign(FileId),
    /// The Backups row of the Wallets group: open the backups list.
    Backups,
    /// A key row's Make a wallet (the compact box, `docs/SESSION-PANE.md` §3): open Make a new
    /// wallet with the key, by its fingerprint, in its slot.
    MakeWallet([u8; 4]),
    /// An Electrum key's details' Load its Electrum wallet (`docs/INTEROP.md` §5): add the
    /// single-key wallet Electrum makes from the key's seed type, the key by its fingerprint.
    ElectrumWallet([u8; 4]),
    /// Back up this key, on an open key's details: the backup of a wallet that keeps its seed.
    BackUpKey(KeyId),
    /// Waiting's **Continue the backup of {key}**: the backup that keeps this key held, on the
    /// screen it was left at.
    FinishBackup(KeyId),
    /// The compact box's All keys row: open Wallets, where the keys are listed.
    AllKeys,
    /// The one search's field or one of its results (it is the frame's, on every menu page).
    Search(SearchPress),
    /// A spend under way's Carry on: Spend's page, where it was left.
    CarryOn,
    /// A locked vault file's Unlock, by its handle: the vault owner's Unlock on it. Waits while a
    /// stick is in the way, as keys do.
    UnlockFile(FileId),
    /// An import put off: the boot stick's list comes up on Files again.
    Import,
    /// A held file's row button: the first of the file's menu in Files, which does what Files'
    /// menu does first.
    FileDo(FileId),
    /// A held file's row: its details open in the page's second pane, or close when they stand open.
    File(FileId),
    /// An open key's details' Start a multisig wallet with this key: Make a new wallet with two
    /// keys, this one in the first slot, by its fingerprint.
    MultisigWith([u8; 4]),
    /// An open key's details' Restore with this key: Restore takes the key in its open slot, by
    /// its fingerprint.
    RestoreWith([u8; 4]),
    /// An offer of a held file's details, by its place in the file's menu: what Files' menu does
    /// for it.
    FileOffer(FileId, u8),
    /// An open key's details' Show xpub QR: the key's account key as a code, by its fingerprint.
    ShowXpub([u8; 4]),
    /// An open key's details' Xpub file: the key's account key file to the Outbox.
    XpubFile([u8; 4]),
    /// An open key's details' Scan my copy: the camera reads a SeedQR of the key's words, by its
    /// fingerprint, and the copy is told to match or to differ.
    ScanCopy([u8; 4]),
    /// An open key's details' Add to vault: the key saved into the one open vault, by the vault
    /// list's own Save.
    SaveKey(KeyId),
    /// A flow in progress's Resume: the page it was left on.
    Resume(faraday_kernel::session::Going),
}

impl SessionPress {
    /// Why the press is refused now: Add a key waits while keys cannot be loaded (the one gate
    /// the row's button is drawn from and the frame answers by, 04 V11).
    #[must_use]
    pub fn refuses(&self, view: &View<'_>) -> Option<SessionRefusal> {
        match self {
            SessionPress::AddKey(_) | SessionPress::UnlockFile(_) => keys_wait(view),
            _ => None,
        }
    }
}

/// Why no key can load now, if none can: the self-test not passed, or a stick in the way.
#[must_use]
pub fn keys_wait(view: &View<'_>) -> Option<SessionRefusal> {
    if !matches!(view.facts.selftest, SelfTest::Passed) {
        Some(SessionRefusal::SelfTest)
    } else if !view.facts.may_load_keys() {
        Some(SessionRefusal::Stick(view.facts.medium))
    } else {
        None
    }
}

/// What a press on the one search sends: the field, a key typed in it, or a result. The frame
/// holds the words and answers each; the pages answer none.
#[derive(Clone, PartialEq, Pressed)]
pub enum SearchPress {
    /// The field is pressed: the typing goes to it.
    Focus,
    /// The field's x.
    Clear,
    /// A key typed in the field.
    Key(Typed),
    /// A press on the field landed between this many characters of the words and the rest: the
    /// caret goes there (`KeyFn::placed`, 04 §12.6.7).
    At(usize),
    /// A second press on the field soon after one that placed its caret: all the words are
    /// selected, or, where all were, the caret goes between this many and the rest.
    All(usize),
    /// A drag that began in the field reached this many characters: the selection runs from where
    /// the drag began.
    Drag(usize),
    /// A result: the tool, to open.
    Tool(Tool),
    /// A result: a Settings card, by its place in Settings' list, to open Settings.
    Setting(u8),
    /// A result: a guide word, by its place in the glossary, to open the guide at it.
    Word(u32),
}

/// Why a press on the session pane is refused.
#[derive(Public)]
pub enum SessionRefusal {
    /// The self-test has not passed: keys load once it has.
    SelfTest,
    /// A stick is in the way; the medium it is.
    Stick(faraday_port::values::Medium),
}

impl Worded for SessionRefusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            SessionRefusal::SelfTest => Line::Fixed(s.vault_load_after_selftest),
            SessionRefusal::Stick(medium) => Line::Filled(Text::fill(
                s.stick_keys_keys_load,
                &[show.medium(*medium).noun()],
            )),
        }
    }
}

impl Refused for SessionRefusal {}
