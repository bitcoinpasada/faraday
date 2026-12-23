use faraday_kernel::session::AddRefusal;
use faraday_kernel::{Ending, FileId, FlowMsg, Message, Ticket, WalletId};
use faraday_pass_field as pass;
use faraday_port::bytes::Bytes;
use faraday_port::event::Typed;
use faraday_present::Pressed;

use crate::Step;
use crate::state::Done;

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The flow's own messages (presses on a step's card, answers).
#[derive(Message)]
pub enum Own {
    /// A press of the flow's own.
    Press(Press),
    /// A key typed: the character is the passphrase's, so the variant is
    /// withheld from the log.
    #[withheld]
    Key(Typed),
    /// The session's answer to the chosen file's bytes asked for, under the ticket of the ask:
    /// none where the file is gone.
    #[withheld]
    Taken {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// The file's bytes, none where the file is gone.
        got: Option<Bytes>,
    },
    /// The job's answer: what the file read as, under the ticket of the read.
    #[withheld]
    Read {
        /// The ticket of the read that this answers.
        ticket: Ticket,
        /// What the file read as.
        done: Box<Done>,
    },
    /// The session's answer to the wallet confirmed on the sheet, under the ticket of the ask.
    Confirmed {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// The wallet added, or why it was refused.
        done: Result<WalletId, faraday_keys::Refusal>,
    },
    /// The session's answer to the wallet added, under the ticket of the ask.
    Added {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// The wallet added, or why it was refused.
        done: Result<WalletId, Box<AddRefusal>>,
    },
}

/// What the flow tells its parent.
#[derive(Message)]
pub enum Out {
    /// The flow ended.
    Leave(Ending),
    /// A wallet of the file is in the session: its page opens.
    Took(WalletId),
    /// The keys the person ticked on the sheet, for the wallet it added: the wallet's key checks
    /// take them.
    Ticked {
        /// The wallet added.
        wallet: WalletId,
        /// The policy the sheet listed.
        from: Box<faraday_bip::policy::WalletPolicy>,
        /// One flag per key of `from`: whether the person ticked it.
        ticks: Vec<bool>,
    },
    /// **Open Files**: the page of Files is shown.
    Files,
    /// **Bring in from** the stick that is in: its visit, from this page.
    Stick,
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on one of the flow's own controls sends. Read is the flow's Forward.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// This file of Files, from its row.
    File(FileId),
    /// **Open Files**, where a file is brought in.
    Files,
    /// **Bring in from** the stick that is in.
    Stick,
    /// The passphrase field's box and eye.
    Pass(pass::Press),
    /// A key typed in the passphrase field, from the route the runtime sends keys through
    /// (04 §12.6.7).
    PassKey(Typed),
    /// This active pair, by its place in the list, goes to Wallets.
    Take(usize),
    /// The sheet's hold: the wallet of several keys comes in.
    Confirm,
    /// The sheet's Cancel: the wallet is put away unadded.
    Decline,
    /// A key of the sheet ticked or unticked, by its place: a key nobody else vouches for.
    Tick(u8),
    /// The Result's Another: the flow again, with no file chosen.
    Another,
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::PassKey(t) => Own::Key(t),
            other => Own::Press(other),
        }
    }
}
