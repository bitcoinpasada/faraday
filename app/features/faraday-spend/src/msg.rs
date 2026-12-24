use faraday_kernel::session::{AddRefusal, Followed, NotSigned, Signed};
use faraday_kernel::{Ending, FlowMsg, Message, ScanFor, Ticket};
use faraday_kernel::{FileId, WalletId};
use faraday_keys::Refusal as KeyRefusal;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_present::Pressed;

use crate::Step;

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The flow's own messages.
#[derive(Message)]
pub enum Own {
    /// A press on one of the flow's own controls.
    Press(Press),
    /// A held file is asked for to open as a spend: its bytes come back as `Taken`.
    File(FileId),
    /// As `File`, for a PSBT Import and sign brought in from the stick of this identity: with no
    /// stick in, Lock and write writes to that one (`main`'s `sign_from`).
    FileFrom(FileId, Text),
    /// As `File`, for a PSBT Spend from a backup brings: it never replaces a spend under way. A
    /// copy of the open spend's transaction is collected into it, and another is refused while
    /// the spend is not finished (`main`'s `spend_backup_psbt_for_open_spend`).
    Brought(FileId),
    /// The answer to a held file asked for to open as a spend.
    #[withheld]
    Taken {
        /// The ask it answers.
        ticket: Ticket,
        /// The file asked for.
        file: FileId,
        /// The stick Import and sign brought the file in from, by its identity.
        stick: Option<Text>,
        /// Whether it was [`Own::Brought`], so a spend under way is kept.
        brought: bool,
        /// The file's bytes, or why there are none.
        done: Result<Bytes, KeyRefusal>,
    },
    /// A PSBT or finished transaction of Files read for the review's fee bump: what it spends
    /// (`docs/COMPARE.md` §4.1). Withheld: it carries the file's bytes.
    #[withheld]
    OtherRead(FileId, Result<Bytes, KeyRefusal>),
    /// A finished transaction to take as the previous transaction of the inputs that spend it:
    /// its name and bytes (WALLETS 3.3).
    #[withheld]
    Previous {
        /// The name of the file.
        name: Text,
        /// The raw transaction, as bytes.
        bytes: Bytes,
    },
    /// A PSBT offered to open as a spend: the name of the file or scan it came from, and its
    /// bytes.
    #[withheld]
    Offer {
        /// The name of the file or scan.
        name: Text,
        /// The PSBT's bytes.
        bytes: Bytes,
    },
    /// The session's answer to following an offered PSBT's network.
    #[withheld]
    Followed {
        /// The name of the file or scan it came from.
        name: Text,
        /// The stick Import and sign brought it in from, by its identity.
        stick: Option<Text>,
        /// The PSBT's bytes, as offered.
        bytes: Vec<u8>,
        /// Whether the session moves.
        done: Result<Followed, KeyRefusal>,
    },
    /// Another device's PSBT to merge into the spend: its name and bytes.
    #[withheld]
    Collect {
        /// The name of the file or scan.
        name: Text,
        /// The other device's PSBT, as bytes.
        bytes: Bytes,
    },
    /// The session's answer to a signing: the ticket it was asked under.
    #[withheld]
    Signed {
        /// The ticket the signing was asked under.
        ticket: Ticket,
        /// The signed PSBT, or why nothing was signed.
        done: Result<Signed, NotSigned>,
    },
    /// Spend from a backup starts over or ends, and the spend goes with it: given up as Cancel
    /// does, with no page left.
    GivenUp,
    /// The Outbox took, or refused, a file: the ticket it was put under.
    Put {
        /// The ticket the file was put under.
        ticket: Ticket,
        /// Whether the Outbox took the file.
        ok: bool,
    },
    /// The file waiting in the Outbox under a name, read before one goes beside it.
    #[withheld]
    Waiting {
        /// The ticket the read was asked under.
        ticket: Ticket,
        /// The file's bytes, or why it could not be read.
        got: Result<Bytes, KeyRefusal>,
    },
    /// The session's answer to a key asked from an open vault: the vault's name, and the key or why
    /// it was not loaded.
    VaultKey {
        /// The name the vault shows.
        vault: Text,
        /// The key's fingerprint, or why it was not loaded.
        done: Result<faraday_bip::keys::Fingerprint, faraday_kernel::session::VaultKeyRefusal>,
    },
    /// A file was taken back out of the Outbox.
    TakenBack,
    /// The vaults answered the note of what a signing stated.
    AmountsNoted,
    /// The session marked the spend's wallet checked.
    Marked,
    /// The vaults answered the note of the nonce check's entries.
    NoncesNoted,
    /// A key of the computer's keyboard while the register sheet's name is typed.
    #[withheld]
    Key(Key),
    /// The session answered the wallet the register sheet adds.
    Registered(Result<WalletId, Box<AddRefusal>>),
    /// The session answered the confirmation of that wallet.
    #[withheld]
    Confirmed(Result<WalletId, KeyRefusal>),
    /// A held file's bytes, asked on Collect's pick to merge into the spend (or why there are
    /// none). Taken only for a file this spend asked for.
    #[withheld]
    CollectTaken(FileId, Result<Bytes, KeyRefusal>),
    /// The camera's answer to Collect's Scan a copy: another device's copy, merged as
    /// "Scanned". Taken only while this spend awaits the scan.
    #[withheld]
    Scanned(Bytes),
}

/// What the flow tells its parent.
#[derive(Message)]
pub enum Out {
    /// Show the flow's page: a build after a move opens again the PSBT it carried.
    Open,
    /// The flow ended.
    Leave(Ending),
    /// Ask for a scan: Collect's Scan a copy, whose answer comes back as `Own::Scanned`.
    Scan(ScanFor),
    /// A key this wallet is short of: Add a key opens for it on the form of this code, or its key
    /// scanner where none is given. The key that loads, or Back, comes back to the spend.
    Key {
        /// The spend's wallet.
        wallet: WalletId,
        /// The form to type the key in, by its code in the table of forms; none for the camera.
        form: Option<u8>,
    },
    /// The vault of this file, by its name, is unlocked, and the person comes back to the spend.
    Unlock(FileId, Text),
    /// The vaults: none is held to unlock.
    Vaults,
    /// Files, where the next transaction is.
    Files,
    /// Lock, asked first.
    LockAsk,
    /// Lock and write: these files of the Outbox go to the stick that is in, else to the one of
    /// this identity, which the PSBT came from, once the lock it asks for is over.
    LockWrite(Vec<Text>, Option<Text>),
    /// Power off, asked first.
    PowerOff,
    /// The seeds the open vaults keep with no passphrase, for a key this wallet is short of.
    VaultSeeds(WalletId),
    /// The backup of this wallet, which one of its keys waits for before it signs.
    BackUp(WalletId),
    /// **Bring in from** the stick that is in: its visit, from this page.
    Stick,
    /// The take-away's Write: these files of the Outbox go to the stick.
    Write(Vec<Text>),
    /// Show as QR: this result of the spend as a code, its text beside it (a PSBT in base64).
    Code(faraday_kernel::CodeOf, Text),
    /// Finish's Decode it: Decode opens on this file of the Outbox, the finished transaction.
    Decode(FileId),
    /// The review's **Compare** on a fee bump result: Check a signer opens on this file of Files,
    /// the original, and the PSBT under review (its bytes, named as the spend names it).
    #[withheld]
    Compare(FileId, Bytes, Text),
    /// The register sheet's ticks of the wallet it just registered: the wallets' key checks take
    /// them (`main`'s `merge_key_ticks`).
    Ticked {
        /// The wallet registered.
        wallet: WalletId,
        /// The wallet the sheet asked about.
        from: Box<faraday_bip::policy::WalletPolicy>,
        /// One flag per key of `from`: whether the person ticked it.
        ticks: Vec<bool>,
    },
    /// Review's key block ticked or unticked key `key` of wallet `wallet`: the wallets' key
    /// checks toggle it, as the wallet's card does.
    TickKey {
        /// The wallet the key is of.
        wallet: WalletId,
        /// The key's place among the wallet's keys.
        key: u8,
    },
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on one of the flow's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Hold the holdable dangers on Review (F136).
    Hold {
        /// Those the hold was drawn with: one under way when they change holds nothing.
        shown: Vec<faraday_psbt::WarningKind>,
    },
    /// Sign with the keys held here.
    SignHere,
    /// The signed PSBT to the Outbox.
    SignedToOutbox,
    /// The finished transaction to the Outbox.
    TxToOutbox,
    /// Show Review's table of inputs and outputs, or hide it again.
    ToggleTable,
    /// Open the register sheet.
    RegisterOpen,
    /// The register sheet's name field.
    RegisterField,
    /// A press on the register sheet's name: the caret goes where it landed (the text-field
    /// part's own press).
    RegisterName(faraday_text_field::Press),
    /// A key typed in the register sheet's name field.
    RegisterKey(faraday_port::event::Typed),
    /// The register sheet reads the keys as reading `k`.
    RegisterReading(u8),
    /// Tick key `i` of the register sheet as compared with its own device.
    RegisterTick(u8),
    /// Tick or untick key `i` of the loaded wallet on Review's key block, as compared with its own
    /// device: the wallets' key checks take it (`main`'s `KeyBlockOf::Wallet`).
    ReviewTick(u8),
    /// Register the wallet the spend defines (a hold).
    RegisterHold,
    /// Close the register sheet.
    RegisterCancel,
    /// Collect's pick: merge this held file, another device's copy, into the spend.
    CollectFile(FileId),
    /// Collect's Scan a copy: another device's copy by camera.
    ScanCopy,
    /// **Open Files**, where no transaction is open.
    Files,
    /// **Bring in from** the stick that is in, where no transaction is open.
    Stick,
    /// Finish's Remove of the signed PSBT: it is taken back out of the Outbox.
    RemoveSigned,
    /// Finish's Remove of the finished transaction: it is taken back out of the Outbox.
    RemoveTx,
    /// The take-away's Write: the spend's files waiting in the Outbox go to the stick.
    Write,
    /// A way to bring a key the spend is short of, on Signers and on a single key's Sign.
    Ways(faraday_ways_in::Press),
    /// Load from vault: the spend's key of this fingerprint, which an open vault keeps.
    LoadFromVault(faraday_bip::keys::Fingerprint),
    /// Load with a passphrase: a seed an open vault keeps with no passphrase, for a key not here.
    LoadWithPassphrase,
    /// Finish the backup: the wallet's, which a key made here waits for before it signs.
    FinishBackup,
    /// Finish's Show the raw hex, or Hide the raw hex.
    ToggleHex,
    /// Finish's Sign another: Files, where the next transaction is.
    SignAnother,
    /// Finish's Lock, which asks first.
    Lock,
    /// Finish's Power off, which asks first.
    PowerOff,
    /// Unlock a locked vault: its file in Files.
    Unlock(FileId),
    /// Open a vault, with no vault file held.
    OpenVaults,
    /// Show as QR on Collect and Round 1: the PSBT the next signer takes, as a code.
    QrPart,
    /// Show as QR of the signed PSBT.
    QrSigned,
    /// Show as QR of the finished transaction.
    QrTx,
    /// Finish's Decode it: the finished transaction taken apart on Decode.
    DecodeFinished,
    /// The Path step's choice of way `k`, in the wallet's order of its ways.
    Way(u8),
    /// The review's **Compare** under the fee bump result of this other file of Files.
    Compare(FileId),
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        Own::Press(press)
    }
}
