use faraday_kernel::{Ending, FlowMsg, Gate, KeyId, Message, ScanFor};
use faraday_port::event::Key;
use faraday_present::Pressed;

use crate::Step;

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The flow's own messages (presses on a step's card, answers).
#[derive(Message)]
pub enum Own {
    /// A press of the flow's own: the Start card's choices, Other forms and Lock in.
    Press(Press),
    /// A message of the making: an entry, a passphrase key, the generator's answer. Withheld: it
    /// carries entries and typed characters, which are secrets.
    #[withheld]
    Making(faraday_key_making::Msg),
    /// A key typed on the page: on the Entries step a digit is a roll and Backspace takes the last
    /// entry back, each by the path its tapped press takes. Withheld: it is an entry.
    #[withheld]
    Key(Key),
    /// The session's answer to the key added: its handle, or why it was refused.
    Added(Result<KeyId, faraday_keys::Refusal>),
    /// The session's answer to the hold put on the key added (made here, so held until backed up).
    Held,
    /// The device check's answer to a reveal ask.
    Reveal(faraday_kernel::reveal::Answer),
    /// New key opened on Make SLIP-39 shares (Tools' own tile): the flow begins again with its
    /// Start answered.
    Shares,
    /// New key opened for Make a new wallet's single key backed up as codex32 shares (true), or
    /// that slot's making ended (false): the flow begins again, its Start answered by the Backup
    /// card, offering that one way of making a key and the ways of adding a key already held
    /// (`main`'s New key for a slot, `docs/CODEX32.md` §6.9).
    Codex32Slot(bool),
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
    /// Make codex32 shares was chosen: codex-shares' cards take over.
    Codex32,
    /// A key already held was chosen: Add a key's form, by its code in the forms registry.
    AddKey(u8),
    /// The strip's info button: the Guide opens at this section key.
    Guide(&'static str),
    /// Make a wallet with the key made, by its master fingerprint: Make a new wallet opens with
    /// it picked.
    MakeWallet([u8; 4]),
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on one of the flow's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A choice on the Start card, by its press number (`Start::index`): it moves on.
    Start(u8),
    /// Other forms opened or closed on the Start card.
    Others,
    /// Lock in, on the Key card: adds the key the words make. For SLIP-39 shares the quiz's last
    /// Continue sends the same.
    Lock,
    /// Show the words, on the quiz after a wrong answer: back to the words asked.
    Review,
    /// Make a wallet with this key, on the result card.
    Wallet,
    /// Another key, on the result card: New key begins again at its first step.
    Another,
    /// A press on the making: an entry, an option, the words, the quiz. A press that carries an
    /// entry prints its name only.
    Making(faraday_key_making::Press),
    /// A key typed into the rolls' or flips' box, from the route the runtime sends keys through
    /// (04 §12.6.7): taken as a key typed on the page.
    EntryKey(faraday_port::event::Typed),
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::Making(p) => Own::Making(faraday_key_making::Msg::Press(p)),
            // A typed key is an entry, a secret: it becomes the withheld key message.
            Press::EntryKey(t) => Own::Key(t.key),
            other => Own::Press(other),
        }
    }
}
