use faraday_kernel::{Ending, FlowMsg, Gate, Message, ScanFor, SecretOut, Tool};
use faraday_port::event::Key;
use faraday_present::Pressed;

use crate::Step;

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// Whether `msg` is Load as a key, which waits under the Pull sheet while a stick is in, and
/// goes on once it is out (FLOWS, "BIP-85's Load as a key, pressed with a stick in, opens the
/// Pull sheet").
#[must_use]
pub fn loads_a_key(msg: &Msg) -> bool {
    matches!(msg, FlowMsg::Own(Own::Press(Press::Load)))
}

/// The flow's own messages (presses on a step's card, answers).
#[derive(Message)]
pub enum Own {
    /// A press on a drawn control of a step's card.
    Press(Press),
    /// A key typed: digits go to the index on its card.
    #[withheld]
    Key(Key),
    /// The device check's answer to a reveal ask.
    Reveal(faraday_kernel::reveal::Answer),
    /// The open vault's answer to the record put, by the ticket of the ask.
    Put(u32, Result<(), faraday_kernel::vaults::PutRefusal>),
    /// What this computer has free, MiB, after a put refused for want of memory: the ticket of
    /// the ask and the MiB the put needs.
    Memory((u32, u32), Option<u32>),
    /// A key added from Add a key, by its fingerprint: on the Key card it stands picked.
    Took([u8; 4]),
    /// The session's answer to the child added as a key, by the ticket of the ask.
    Loaded(u32, Result<faraday_kernel::KeyId, faraday_keys::Refusal>),
}

/// What the flow tells its parent.
#[derive(Message)]
pub enum Out {
    /// The flow ended.
    Leave(Ending),
    /// Ask for a scan.
    Scan(ScanFor),
    /// A press that would show a secret.
    Reveal(Gate),
    /// The value, offered to the Secret out sheet: moved, never copied. Withheld: it is the
    /// secret.
    #[withheld]
    Secret(Box<SecretOut>),
    /// Open a tool's page: Make a wallet, Explore, or the vaults to make or unlock one.
    Go(Tool),
    /// Make a new wallet from the key with this fingerprint: Create, begun on that key.
    MakeWallet([u8; 4]),
    /// Explore the loaded key at this place (sent before `Go(Tool::Explore)`).
    Explore(u8),
    /// Add a key: the keys area's own page.
    AddKey,
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on one of the flow's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A key of the Key card, by its fingerprint.
    Pick([u8; 4]),
    /// An application, by its place in `App::ALL`.
    App(u8),
    /// The length one step shorter (false) or longer (true).
    Length(bool),
    /// The index one lower (false) or higher (true).
    Index(bool),
    /// The eye.
    Show,
    /// Save the value into the open vault.
    Save,
    /// Load the child words as a key of the session.
    Load,
    /// The answer to "Record it as a child seed?".
    Record(bool),
    /// Start again on the same key.
    Another,
    /// Save the value as a file, through the Secret out sheet.
    File,
    /// "Record it as a child seed?" put away unanswered: nothing goes anywhere.
    Unask,
    /// Make a wallet, after the child words were loaded as a key.
    Wallet,
    /// Explore the key the child words were loaded as.
    Explore,
    /// No vault is open: make one, or unlock one in Files.
    Vault,
    /// The Key card's Add a key.
    AddKey,
    /// The index's box: typing goes to it.
    Field,
    /// A key typed in the field, from the route the runtime sends keys through (04 §12.6.7).
    FieldKey(faraday_port::event::Typed),
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::FieldKey(t) => Own::Key(t.key),
            other => Own::Press(other),
        }
    }
}
