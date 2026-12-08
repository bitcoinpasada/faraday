use faraday_kernel::{Ending, FlowMsg, Gate, Message, ScanFor, WalletId};
use faraday_plan::Item;
use faraday_port::event::{Key, Typed};
use faraday_present::Pressed;
use faraday_text::secret::SecretText;

use crate::board::BoardPress;
use crate::{Mark, Page, Step};

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The flow's own messages (presses on a step's card, answers).
#[derive(Message)]
pub enum Own {
    /// Begin Back up of a wallet (03 §6.1).
    Begin {
        /// The wallet to back up.
        wallet: WalletId,
        /// Where the flow was begun from.
        from: From,
    },
    /// The plan is made into the checklist.
    Checklist,
    /// Change the plan: back to its questions from the checklist.
    ChangePlan,
    /// Open the row of this item, by what it is: a press from a frame drawn before the rows
    /// changed opens no other item.
    Open(Item),
    /// This item is done: on to the next.
    Next(Item),
    /// Seed `seed` is to be split again into Seed XOR parts: refused here, before anything is
    /// drawn, where the plan cannot keep the set the key has. The split itself comes with the
    /// Seed XOR card.
    MakeParts {
        /// The seed's place in the plan.
        seed: usize,
    },
    /// The descriptor was shown to the watch-only software.
    Shown,
    /// Seed `seed`'s copy by hand matched.
    Copied {
        /// The seed's place in the plan.
        seed: usize,
    },
    /// Seed `seed`'s passphrase on paper matched.
    Phrased {
        /// The seed's place in the plan.
        seed: usize,
    },
    /// Seed XOR part `part` of seed `seed` was typed back right.
    PartChecked {
        /// The seed's place in the plan.
        seed: usize,
        /// The part's place in the seed's set.
        part: usize,
    },
    /// The vault owner's answer to the plan Make the checklist put in the open vaults.
    PlanSaved(Result<(), faraday_kernel::vaults::PlanRefusal>),
    /// A press on the board.
    Board(BoardPress),
    /// The wallet's flow is past its lock, or no longer: paper and files stay as made.
    PastLock(bool),
    /// Seed `seed` was split again into Seed XOR parts with these master fingerprints, in the
    /// order of the parts: they are the seed's set now, and its old set is kept where the plan
    /// can keep it.
    PartsMade {
        /// The seed's place in the plan.
        seed: usize,
        /// Each part's four-byte checksum.
        parts: Vec<[u8; 4]>,
    },
    /// Seed `seed`'s codex32 strings were made here, each with its share index (a bech32
    /// value): the item compares what is typed back with them, and a scan counts only when it
    /// equals one.
    #[withheld]
    StringsMade {
        /// The seed's place in the plan.
        seed: usize,
        /// Each string with its share index.
        strings: Vec<(usize, SecretText)>,
    },
    /// Place `place`'s name is to be typed (a press on the name while a vault is open).
    Rename(usize),
    /// A message of the open place name's field: a key, a press on its box.
    #[withheld]
    NameField(faraday_text_field::Msg),
    /// String `j` of the open codex32 item is to be typed back.
    OpenString(usize),
    /// A key of the codex32 keyboard on the open string.
    #[withheld]
    StringKey(Key),
    /// What the camera read off the Codex32QR drawn of the open string.
    #[withheld]
    StringScanned(SecretText),
    /// **Continue** on the open string.
    StringNext,
    /// **Skip** on the open string: a first press asks, a second goes on.
    StringSkip,
    /// Back to the codex32 item's list of strings.
    StringList,
    /// **Add a share** to the set.
    SetAdd,
    /// **Replace** the string at this index.
    SetReplace(usize),
    /// **Rotate the set**.
    SetRotate,
    /// Old string `j` of a rotation is marked.
    SetMark {
        /// The old string's index.
        j: usize,
        /// The mark it was given.
        mark: Mark,
    },
    /// The old strings are marked: count them.
    SetCounted,
    /// Old string `j` is destroyed.
    SetDestroyed(usize),
    /// Leave the set action.
    SetLeave,
    /// Show the string made here at this index, once the device check clears the press.
    ShowString(usize),
    /// Hide the string shown.
    HideString,
    /// The device check answered a gate.
    Cleared(Gate),
    /// Scan the drawn copy of the open string.
    ScanCopy,
    /// The new set's threshold, one more or one fewer.
    SetK(i8),
    /// The new set's strings, one more or one fewer.
    SetN(i8),
    /// **Make share E** or **Make the new set**.
    SetMake,
    /// The draw the new set waited for.
    #[withheld]
    SetDrawn(faraday_crypto::Secret<Vec<u8>>),
    /// **Codex32 string** · **Codex32QR**: the string shown as a code to copy by hand, or back.
    Qr,
    /// A block (or, marked by rows, a row) of the Codex32QR marked.
    BlockAt(usize),
    /// The Codex32QR marked row by row (`true`) or block by block.
    Rows(bool),
}

/// Where a backup was begun from (03 §6.1).
#[derive(Message)]
pub enum From {
    /// The wallet done card of Make a new wallet.
    Create,
    /// A wallet's page or the Backups list: Back goes to the wallet.
    Wallet,
    /// A vault's contents: Back goes to the vault.
    Vault,
}

/// What the flow tells its parent.
#[derive(Message)]
pub enum Out {
    /// Show one of its pages (06 §4.3).
    Open(Page),
    /// The flow ended.
    Leave(Ending),
    /// The checklist finished, and the backup was begun from here.
    Finished(From),
    /// Ask for a scan.
    Scan(ScanFor),
    /// A press that would show a secret.
    Reveal(Gate),
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on one of the flow's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Change the plan.
    ChangePlan,
    /// Open the row of this item.
    Open(Item),
    /// A press on the board (boxed: the largest press would otherwise size every page's model).
    Board(Box<BoardPress>),
    /// Place `p`'s name is to be typed.
    Rename(usize),
    /// A press on the open name's box.
    NameBox(faraday_text_field::Press),
    /// A key typed while a name is open.
    NameKey(Typed),
    /// String `j` of the codex32 item is to be typed back.
    OpenString(usize),
    /// Continue on the open string.
    StringNext,
    /// Skip the open string.
    StringSkip,
    /// Back to the list of strings.
    StringList,
    /// Add a share to the set.
    SetAdd,
    /// Replace the string at this index.
    SetReplace(usize),
    /// Rotate the set.
    SetRotate,
    /// Mark old string `j` of a rotation.
    SetMark(usize, Mark),
    /// Count the marks.
    SetCounted,
    /// Old string `j` is destroyed.
    SetDestroyed(usize),
    /// Leave the set action.
    SetLeave,
    /// Show the string made here at this index.
    ShowString(usize),
    /// Hide the string shown.
    HideString,
    /// Scan the drawn copy of the open string.
    ScanCopy,
    /// The new set's threshold, one more or one fewer.
    SetK(i8),
    /// The new set's strings, one more or one fewer.
    SetN(i8),
    /// **Make share E** or **Make the new set**.
    SetMake,
    /// The string shown as a code to copy by hand, or back.
    Qr,
    /// A block (or row) of the Codex32QR marked.
    BlockAt(usize),
    /// The Codex32QR marked by rows or blocks.
    Rows(bool),
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::ChangePlan => Own::ChangePlan,
            Press::Open(n) => Own::Open(n),
            Press::Board(p) => Own::Board(*p),
            Press::Rename(p) => Own::Rename(p),
            Press::NameBox(p) => Own::NameField(faraday_text_field::Msg::from(p)),
            Press::NameKey(t) => Own::NameField(faraday_text_field::Msg::Key(t.key)),
            Press::OpenString(j) => Own::OpenString(j),
            Press::StringNext => Own::StringNext,
            Press::StringSkip => Own::StringSkip,
            Press::StringList => Own::StringList,
            Press::SetAdd => Own::SetAdd,
            Press::SetReplace(j) => Own::SetReplace(j),
            Press::SetRotate => Own::SetRotate,
            Press::SetMark(j, mark) => Own::SetMark { j, mark },
            Press::SetCounted => Own::SetCounted,
            Press::SetDestroyed(j) => Own::SetDestroyed(j),
            Press::SetLeave => Own::SetLeave,
            Press::ShowString(j) => Own::ShowString(j),
            Press::HideString => Own::HideString,
            Press::ScanCopy => Own::ScanCopy,
            Press::SetK(d) => Own::SetK(d),
            Press::SetN(d) => Own::SetN(d),
            Press::SetMake => Own::SetMake,
            Press::Qr => Own::Qr,
            Press::BlockAt(b) => Own::BlockAt(b),
            Press::Rows(r) => Own::Rows(r),
        }
    }
}
