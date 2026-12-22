use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{AddRefusal, Searched};
use faraday_kernel::{Ending, FlowMsg, Gate, KeyId, Message, Ticket, WalletId};
use faraday_keys::Refusal as KeysRefusal;
use faraday_present::Pressed;

use crate::Step;

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The flow's own messages (presses on a step's card, answers).
#[derive(Message)]
pub enum Own {
    /// A press of the flow's own.
    Press(Press),
    /// A key, a pointer press, Shift or what the last frame drew, for the Characters field: the
    /// text-field part's own message. Withheld: it carries typed characters.
    #[withheld]
    Field(faraday_text_field::Msg),
    /// The device check's answer to a reveal ask.
    Reveal(faraday_kernel::reveal::Answer),
    /// The search job's answer, with the ask's ticket.
    Searched(Ticket, Searched),
    /// The session's answer to the key the found suffix makes, with the ask's ticket.
    KeyAdded(Ticket, Result<KeyId, KeysRefusal>),
    /// The session's answer to the key held for its backup.
    Held,
    /// The session's answer to a search stopped.
    Stopped,
    /// The session's answer to the wallet added, with the ask's ticket.
    Added(Ticket, Result<WalletId, Box<AddRefusal>>),
}

/// What the flow tells its parent.
#[derive(Message)]
pub enum Out {
    /// The flow ended.
    Leave(Ending),
    /// A press that would show a secret.
    Reveal(Gate),
    /// Add a key: the Key card's button.
    AddKey,
    /// Show the found address as a code on the QR sheet, as the card prints it.
    Code(faraday_kernel::CodeOf, faraday_text::Text),
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on one of the flow's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A loaded key, by its fingerprint.
    Key(Fingerprint),
    /// The dial, by its place in `Dial::ALL`.
    Dial(u8),
    /// The kind of address, by its place in `Kind::ALL`.
    Script(u8),
    /// Stop searching.
    Stop,
    /// Show or hide the passphrase suffix of a find.
    Show,
    /// Open the wallet the find belongs to.
    Use,
    /// Start again on the same key.
    Another,
    /// The Key card's Add a key.
    AddKey,
    /// The found address's row: its code on the QR sheet.
    Code,
    /// The Characters field's box: typing goes to it.
    Field(faraday_text_field::Press),
    /// A key typed in the Characters field, from the route the runtime sends keys through
    /// (04 §12.6.7).
    FieldKey(faraday_port::event::Typed),
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::FieldKey(t) => Own::Field(faraday_text_field::Msg::Key(t.key)),
            Press::Field(p) => Own::Field(faraday_text_field::Msg::Press(p)),
            other => Own::Press(other),
        }
    }
}
