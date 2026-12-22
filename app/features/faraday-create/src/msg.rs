use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{AddRefusal, Followed, VaultKeyRefusal};
use faraday_kernel::{Ending, FileId, FlowMsg, Gate, KeyId, Message, ScanFor, WalletId};
use faraday_port::bytes::Bytes;
use faraday_present::Pressed;
use faraday_text::Text;

use crate::draft::SharesMade;
use crate::kind::NewKind;
use crate::steps::Step;

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// Whether `msg` begins a key's making on the Keys card: New key on a slot, Other ways, or the
/// count chosen on the card a slot holds. With a stick in, the parent holds it under the Pull
/// sheet and sends it again once the stick is out (FLOWS, Make a new wallet's "Where it opens");
/// it carries no entry.
#[must_use]
pub fn begins_a_making(msg: &Msg) -> bool {
    use faraday_key_making::{Msg as M, Press as P};
    matches!(
        msg,
        FlowMsg::Own(Own::Press(Press::KeyOnCard(_) | Press::OtherWays))
            | FlowMsg::Own(Own::Making(M::Press(P::Words(_))))
    )
}

/// The flow's own messages (presses on a step's card, answers).
#[derive(Message)]
pub enum Own {
    /// A press of the flow's own: a kind, a quorum, a slot, the account, Lock in.
    Press(Press),
    /// A message of the making on the Keys card: an entry, a passphrase key, the generator's
    /// answer. Withheld: it carries entries and typed characters, which are secrets.
    #[withheld]
    Making(faraday_key_making::Msg),
    /// A key or a press on the field for a typed xpub. Withheld: it carries typed characters.
    #[withheld]
    Xpub(faraday_text_field::Msg),
    /// A text a scan answers with, for the slot (from 0) whose Scan its xpub was pressed.
    /// Withheld: a scan may read what is no key.
    #[withheld]
    Offered(u8, Text),
    /// The bytes of the Inbox file pressed for a slot, for the slot (from 0) it was pressed on.
    /// Withheld: a file may read as what is no key.
    #[withheld]
    FileRead(u8, FileId, Result<Bytes, faraday_keys::Refusal>),
    /// A cosigner's key scanned elsewhere, for the slot that waits. Withheld: a code may read as
    /// what is no key.
    #[withheld]
    ScannedElsewhere(Bytes),
    /// The session's answer to that key put in the Inbox: the file and its name.
    Filed(Result<(FileId, Text), faraday_keys::Refusal>),
    /// The filed key's bytes, for the slot (from 0) that waited, and the file's name. Withheld, as
    /// [`Own::FileRead`].
    #[withheld]
    FiledRead(u8, Text, Result<Bytes, faraday_keys::Refusal>),
    /// A seed or a share scanned on a slot's Scan loaded this key, for the slot (from 0) it was
    /// pressed on.
    SlotKey(u8, Fingerprint),
    /// The session's answer to a held key's file put in the Outbox: the name it has there.
    KeyPlaced(Result<Text, faraday_keys::Refusal>),
    /// New wallet from this one: the wallet's kind, quorum and keys, at the next free account.
    From(WalletId),
    /// A Tools tile of one kind of wallet (Single key, Multisig, Taproot multisig, MuSig2): the
    /// flow takes the kind on its Kind card, or holds it ticked under the Vault question.
    OpenOn(NewKind),
    /// Make a wallet to move this one's money to: Kind opens with no row ticked.
    MoveFrom(WalletId),
    /// Make a wallet from this key: a single key's wallet with the held key in its slot, opened
    /// on Keys; the flow's page opens.
    FromKey(Fingerprint),
    /// Start a multisig wallet with this key (`main`'s `KeyWallet(fp, 2)`): a two-key multisig with
    /// the held key in its first slot and the other still to be chosen; the flow's page opens.
    MultisigWith(Fingerprint),
    /// Add a passphrase to this key (Back up's passphrase line, `docs/BACKUP-FLOW.md` §10.3): a
    /// single key's wallet with the key in its slot, opened on Keys with the passphrase's two
    /// fields open; the flow's page opens.
    AddPassphrase(Fingerprint),
    /// A key or a press on the slot's passphrase fields. Withheld: it carries typed characters.
    #[withheld]
    SlotPass(faraday_pass_field::Msg),
    /// The session's answer to the slot's key with the passphrase: the key it made, or why not.
    SlotPassed(
        faraday_kernel::Ticket,
        Result<Fingerprint, faraday_keys::Refusal>,
    ),
    /// Make codex32 shares' Lock in for a single key's slot: the key loaded and its set's plain
    /// facts.
    Codex32Made(SharesMade),
    /// Add a key's codex32 form, opened for a single key's shares made by hand, loaded the key
    /// the shares typed there make: its fingerprint, for the slot.
    Codex32Typed(Fingerprint),
    /// The session's answer to `Follow` for the cosigner key offered for a slot.
    Followed(u8, Text, Result<Followed, faraday_keys::Refusal>),
    /// The session's answer to the key added for a slot: its handle, or why it was refused.
    Added(u8, Result<KeyId, faraday_keys::Refusal>),
    /// The session's answer to an open vault's key loaded for a slot: which load it answers, and
    /// the key's fingerprint or why it was not loaded.
    VaultLoaded(
        crate::vault_keys::VaultAsk,
        Result<Fingerprint, VaultKeyRefusal>,
    ),
    /// The session's answer to the hold put on the key added (made here, so held until backed up).
    Held,
    /// The session's answer to the wallet added.
    WalletAdded(Result<WalletId, Box<AddRefusal>>),
    /// The session's answer to the wallet the person confirmed on the sheet.
    Confirmed(Result<WalletId, faraday_keys::Refusal>),
    /// The session's answer to the wallet marked checked.
    Marked(Result<(), faraday_keys::Refusal>),
    /// The session's answer to the wallet taken back.
    Removed(Result<(), faraday_keys::Refusal>),
    /// Back up was begun on this wallet, from its page, Restore's end card or Check: the wallet
    /// made, if it is that one, can no longer be taken back.
    BackUpBegun(WalletId),
    /// Back up finished: the creation it was handed is over and its keys are kept. The wallets
    /// area sends it when a backup flow ends finished; Create forwards the end up.
    BackedUp,
    /// The device check's answer to the words' Show (the reveal part's own ask).
    Reveal(faraday_kernel::reveal::Answer),
    /// A key typed while the flow's page shows: into the open xpub field, the passphrase pair of
    /// a key made on the card, or that key's entry pad. Withheld: it carries typed characters.
    #[withheld]
    Key(faraday_port::event::Key),
}

/// What the flow tells its parent.
#[derive(Message)]
pub enum Out {
    /// Show the flow's page: a build after a move takes in again the cosigner it carried.
    Open,
    /// The flow ended.
    Leave(Ending),
    /// Open a vault on a stick, from the Vault question with nothing loaded: the parent shows
    /// Vaults, and Back there comes back to the question.
    Vaults,
    /// Unlock a locked vault from the Keys card: the file, and the name it goes by. The parent
    /// shows Unlock on it, and the card comes back once the vault is open or Unlock is left.
    Unlock(FileId, Text),
    /// The wallet the confirm sheet's hold added, with the keys the person ticked there: its key
    /// checks keep them.
    Ticked {
        /// The wallet added.
        wallet: WalletId,
        /// The wallet the sheet listed.
        from: Box<WalletPolicy>,
        /// One flag per key of `from`.
        ticks: Vec<bool>,
    },
    /// Ask for a scan.
    Scan(ScanFor),
    /// A press that would show a secret.
    Reveal(Gate),
    /// The wallet was checked (03 §6.1).
    Checked {
        /// The wallet that was checked.
        wallet: WalletId,
    },
    /// Move the money: begin Spend from a backup (03 §6.1).
    MoveMoney {
        /// The wallet whose money is moved.
        from: WalletId,
    },
    /// A public value to show as a code on the QR sheet: what it is, and its text.
    Code(faraday_kernel::CodeOf, faraday_text::Text),
    /// Show a held key's account key as a code on the QR sheet, with its picture.
    PublicCode(Box<faraday_kernel::PublicCode>),
    /// New key on a single key backed up as codex32 shares: the parent opens the worksheet's
    /// cards for the slot, and answers with `Own::Codex32Made`.
    Codex32,
    /// The strip's info button: the Guide opens at this section key.
    Guide(&'static str),
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// How a held key's account key goes out to the cosigners.
#[derive(faraday_kernel::Public, Copy, PartialEq, Eq)]
pub enum KeyOut {
    /// As a code on the QR sheet.
    Code,
    /// As a picture of that code, a PNG in the Outbox.
    Picture,
    /// As a text file in the Outbox.
    File,
}

/// What a press on one of the flow's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A kind's row, by its place in `NewKind::ALL`: it moves on.
    Kind(u8),
    /// More kinds.
    MoreKinds,
    /// A backup form's row, by its form's registry code (`Form::code`): it moves on.
    Backup(u8),
    /// The quorum's m, stepped by the sign.
    M(i8),
    /// The quorum's n, stepped by the sign.
    N(i8),
    /// The Account row: 0 is its Change, which opens the stepper; -1 and +1 step it.
    Account(i8),
    /// The path row's Change.
    PathChange,
    /// The info button of the Shares row's tooltip: the tooltip shows (the app's `Tips`); the
    /// flow changes nothing.
    SharesInfo,
    /// The info button of the path row's tooltip, as [`Press::SharesInfo`].
    PathInfo,
    /// The path choice: BIP-87's (true) or the kind's own.
    Path(bool),
    /// A key the session holds, in slot `n`.
    SlotHere(u8, Fingerprint),
    /// An open vault's key, by fingerprint, loaded from its record into slot `n`.
    SlotVault(u8, Fingerprint),
    /// **Unlock {vault}**: the locked vault of this file of Files is unlocked on the vaults' page,
    /// and its keys then stand under the slot.
    UnlockVault(FileId),
    /// A filled slot opened again to pick its key anew.
    SlotPick(u8),
    /// Slot `n` left for a cosigner.
    SlotLater(u8),
    /// Slot `n` emptied.
    SlotClear(u8),
    /// A key or wallet file of the Inbox, read for a cosigner's key in slot `n`.
    SlotFile(u8, FileId),
    /// Scan a cosigner's xpub, for slot `n`: its answer goes to that slot and no other.
    Scan(u8),
    /// The account key of the held key in slot `n`, out to the cosigners.
    KeyOut(u8, KeyOut),
    /// The field for a typed or pasted xpub, for slot `n`, opened or closed.
    XpubOpen(u8),
    /// The typed xpub taken.
    XpubTake,
    /// A key made on the card, for slot `n`.
    KeyOnCard(u8),
    /// The card for a key made here put away.
    CardAway,
    /// Keep going, on the question another slot opened over rolls or words asks: the making
    /// stays where it is.
    MakingKeep,
    /// Discard, on that question: the making is wiped and the slot pressed opens.
    MakingDiscard,
    /// The card's filled button, Make the wallet on a single key or Lock in on a multisig: adds
    /// the key the words make.
    Lock,
    /// Make again on the card: the words made and the passphrase pair are dropped; the count and
    /// the way stay.
    MakeAgain,
    /// Add a passphrase on the card: the passphrase pair is drawn.
    AddPassphrase,
    /// Other ways on the card: the making's ways are drawn above the pad.
    OtherWays,
    /// A press on the making: an entry, an option, the words. A press that carries an entry
    /// prints its name only.
    Making(faraday_key_making::Press),
    /// A press on the passphrase pair of the key made on the card.
    Pass(faraday_pass_field::Press),
    /// A press on the slot's passphrase fields.
    SlotPass(faraday_pass_field::Press),
    /// A key typed while the slot's passphrase fields are open.
    SlotPassKey(faraday_port::event::Typed),
    /// The slot's key with the passphrase typed: it takes the slot.
    SlotPassAdd,
    /// A key typed in the passphrase pair, from the route the runtime sends keys through (04
    /// §12.6.7), with where it came from: a key typed on hardware waits for the eye.
    PassKey(faraday_port::event::Typed),
    /// A key typed into the rolls' or flips' box of the key made on the card, from the same
    /// route: taken as a key typed on the page.
    EntryKey(faraday_port::event::Typed),
    /// A press on the Vault question, asked first (F351 point 10): the shared part's own.
    Vault(faraday_present::vault_first::VaultPress),
    /// Check's Path Change: the made wallet taken back.
    TakeBack,
    /// Check's Move the money: Spend from a backup, over the old wallet.
    MoveMoney,
    /// Check's descriptor row: the wallet's code, its descriptor whole under it.
    Descriptor,
    /// Check's address row `n` of the wallet's first addresses: its code.
    Address(u8),
    /// The confirm sheet's hold, Hold to add this wallet (F254): the session checks the wallet
    /// again and adds it.
    Confirm,
    /// The confirm sheet's Cancel.
    Decline,
    /// A press on key `n` (from 0) of the confirm sheet: the person compared it with its own
    /// device, or takes that back (F286).
    Tick(u8),
    /// The BIP-85 child seed notice's OK (F166).
    NoticeOk,
}

impl Press {
    /// Whether the press changes what the wallet is made of: its kind, quorum, account, path or a
    /// slot. A reason the last make or key was refused for stands beside what it was given for, so
    /// it goes at such a press.
    pub(crate) fn changes_the_wallet(&self) -> bool {
        matches!(
            self,
            Press::Kind(_)
                | Press::M(_)
                | Press::N(_)
                | Press::Account(_)
                | Press::Path(_)
                | Press::SlotHere(..)
                | Press::SlotLater(_)
                | Press::SlotClear(_)
        )
    }
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::Making(p) => Own::Making(faraday_key_making::Msg::Press(p)),
            // A typed key can be a secret: it becomes the making's withheld message.
            Press::PassKey(t) => Own::Making(faraday_key_making::Msg::Pass(
                faraday_pass_field::Msg::Key(t.key, t.by.into()),
            )),
            Press::EntryKey(t) => Own::Key(t.key),
            Press::SlotPass(p) => Own::SlotPass(faraday_pass_field::Msg::Press(p)),
            Press::SlotPassKey(t) => {
                Own::SlotPass(faraday_pass_field::Msg::Key(t.key, t.by.into()))
            }
            other => Own::Press(other),
        }
    }
}
