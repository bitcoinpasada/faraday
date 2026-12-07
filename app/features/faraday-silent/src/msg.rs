use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::AddRefusal;
use faraday_kernel::vaults::{LabelsRefusal, PutRefusal, Unraised};
use faraday_kernel::{Ending, FileId, FlowMsg, Message, Public, ScanFor, WalletId};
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
}

/// What the flow tells its parent.
#[derive(Message)]
pub enum Out {
    /// The flow ended.
    Leave(Ending),
    /// Ask for a scan.
    Scan(ScanFor),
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
    /// The record as a file in the Outbox.
    Record,
    /// The scan key into the open vault.
    ScanVault,
    /// Add the address as a wallet of the session.
    AddWallet,
    /// Check the transaction in this Inbox file.
    Check(FileId),
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        Own::Press(press)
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
    /// The session refused the wallet: its own refusal, worded where it is shown.
    NotAdded(Box<faraday_keys::Refusal>),
    /// The file is no transaction.
    NotATransaction,
    /// The record file waits in the Outbox: its name, and whether the device boots from a card (else a stick).
    Waits(Text, bool),
    /// A vault did not take the label count: its name (none where it has none) and why. Each
    /// refusal is told once.
    NotSaved(Vec<(Option<Text>, Unraised)>),
}
