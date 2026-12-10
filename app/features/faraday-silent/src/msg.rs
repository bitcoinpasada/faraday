use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::AddRefusal;
use faraday_kernel::vaults::{LabelsRefusal, PutRefusal, Unraised};
use faraday_kernel::{Ending, FileId, FlowMsg, Message, Public, ScanFor, SecretOut, WalletId};
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_present::Pressed;

use crate::Step;

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The flow's own messages (presses on a step's card, answers).
#[derive(Message)]
pub enum Own {
    /// A press of the flow's own.
    Press(Press),
    /// A key, a pointer press or what the last frame drew, for the DNS record's name: the
    /// text-field part's own message. Withheld: it carries typed characters.
    #[withheld]
    Name(faraday_text_field::Msg),
    /// The same for the DNS record's domain.
    #[withheld]
    Domain(faraday_text_field::Msg),
    /// A key typed in a DNS box: the box it was routed from. Withheld: it is typed text.
    #[withheld]
    Typed(crate::DnsField, faraday_port::event::Typed),
    /// A silent wallet of the session opened as the page of this flow.
    Wallet(WalletId),
    /// The vault owner's answer to the scan key put in the vault.
    Put(Fingerprint, Result<(), PutRefusal>),
    /// What this computer has free, MiB, after a put refused for want of memory: the MiB the put
    /// needs.
    Memory(u32, Option<u32>),
    /// The session's answer to the record file written: its name, and whether the Outbox took it.
    Written(Text, bool),
    /// The session's answer to a file's bytes asked for, for a check of a payment: none where the
    /// file is gone.
    Taken(FileId, Option<Bytes>),
    /// The vault owner's answer to a label count raised in the open vaults' records: the record
    /// sent, and how it went.
    Raised(Box<WalletPolicy>, Result<(), LabelsRefusal>),
    /// The session's answer to the wallet added.
    Added(Result<WalletId, Box<AddRefusal>>),
    /// The session's answer to its own wallet's label count raised (03 §7.6): told to no one.
    Counted,
}

/// What the flow tells its parent.
#[derive(Message)]
pub enum Out {
    /// The flow ended.
    Leave(Ending),
    /// Ask for a scan.
    Scan(ScanFor),
    /// Show this page: a wallet of the Wallets tab opened as the page.
    Open,
    /// A secret for the Secret out sheet: the scan key, or the `sp()` descriptor that carries it.
    Secret(Box<SecretOut>),
    /// A public value as a code on the QR sheet: what it holds (the address, the record or the
    /// DNS record) and its text.
    Code(faraday_kernel::CodeOf, Text),
    /// The take-away's Write: the record file that waits in the Outbox, by name, for the stick's
    /// visit to write.
    Write(Vec<Text>),
    /// Open a tool's page: the vaults, to make or unlock one; the flow keeps its place for the
    /// way back.
    Go(faraday_kernel::Tool),
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on one of the flow's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A loaded key, by its fingerprint: a change to the list does not move the choice.
    Key(Fingerprint),
    /// The next label.
    LabelUp,
    /// The label before.
    LabelDown,
    /// The address as a code.
    Code,
    /// The record file's text as a code (Record as QR).
    RecordCode,
    /// The address's DNS record as a code (DNS record as QR).
    DnsCode,
    /// The record as a file in the Outbox.
    Record,
    /// The take-away's Write to stick: the record file, where it waits in the Outbox.
    Write,
    /// The take-away's Make another record: the flow begins again at its key.
    Another,
    /// The scan key into the open vault.
    ScanVault,
    /// The scan key through the Secret out sheet.
    ScanOut,
    /// The `sp()` descriptor, which carries the scan key, through the Secret out sheet.
    DescriptorOut,
    /// The vaults page, to make or unlock a vault where none is open.
    Vault,
    /// Add the address as a wallet of the session.
    AddWallet,
    /// Check the transaction in this Inbox file.
    Check(FileId),
    /// The DNS record's Name box: typing goes to it.
    Name(faraday_text_field::Press),
    /// The DNS record's Domain box: typing goes to it.
    Domain(faraday_text_field::Press),
    /// A key typed in a DNS box, as the box's route sends it.
    Typing(crate::DnsField, faraday_port::event::Typed),
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::Name(p) => Own::Name(faraday_text_field::Msg::Press(p)),
            Press::Domain(p) => Own::Domain(faraday_text_field::Msg::Press(p)),
            Press::Typing(field, typed) => Own::Typed(field, typed),
            other => Own::Press(other),
        }
    }
}

/// What a toast says.
#[derive(Public)]
pub enum Toast {
    /// No vault is open to take the record.
    NoVault,
    /// The vault refused the record, and the label of the vault it went to (none where it has none).
    Refused(PutRefusal, Option<Text>),
    /// Memory is short for the record: what it needs and what this computer has free, MiB.
    Short(u32, Option<u32>),
    /// The scan key of this key is in the vault, under its note's title.
    InVault(Fingerprint),
    /// The record was added.
    Added,
    /// The wallet's key is not loaded, so its `sp()` descriptor cannot be written: its
    /// fingerprint.
    NeedsKey(Fingerprint),
    /// The session refused the wallet: its own refusal, worded where it is shown.
    NotAdded(Box<faraday_keys::Refusal>),
    /// The file is no transaction.
    NotATransaction,
    /// The record file waits in the Outbox: its name, and the medium the device boots from.
    Waits(Text, faraday_port::values::Medium),
    /// A vault did not take the label count: its name (none where it has none) and why. Each
    /// refusal is told once.
    NotSaved(Vec<(Option<Text>, Unraised)>),
}
