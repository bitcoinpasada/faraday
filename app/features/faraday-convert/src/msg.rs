use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{AezeedRefusal, NoRandomness, ShareRefusal, VaultKeyRefusal};
use faraday_kernel::{Ending, FlowMsg, Gate, Message, ScanFor, SecretOut, Ticket};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_present::Pressed;
use faraday_text::secret::SecretText;

use crate::Step;
use crate::set::SetAct;
use crate::target::Slip;

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The flow's own messages (presses on a step's card, answers).
#[derive(Message)]
pub enum Own {
    Press(Press),
    /// A key typed into Check my copy. Withheld: it is typed text.
    #[withheld]
    Typed(Key),
    /// The session's answer to the randomness asked: its ticket, the bytes or why none.
    #[withheld]
    Drew {
        ticket: Ticket,
        answer: Result<Bytes, NoRandomness>,
    },
    /// The device check's answer to a press that would show the value.
    Cleared(Gate),
    /// The aezeed's 24 words as typed and its passphrase, to be read as the source: moved on to
    /// the session, which holds the result. Withheld: it is typed text.
    #[withheld]
    ReadAezeed {
        words: SecretText,
        passphrase: SecretText,
    },
    /// The session's answer to the aezeed read: its ticket, the fingerprint of the seed or why
    /// none is held.
    #[withheld]
    Aezeed {
        ticket: Ticket,
        answer: Result<Fingerprint, AezeedRefusal>,
    },
    /// One typed share of a SLIP-39 set, to be held as the source: moved on to the session.
    /// Withheld: it is typed text.
    #[withheld]
    HoldShare(SecretText),
    /// The session's answer to the share given: its ticket, and why none is held.
    #[withheld]
    Share {
        ticket: Ticket,
        answer: Result<(), ShareRefusal>,
    },
    /// The session's answer to the vault key asked to load: its ticket, the key's fingerprint or
    /// why none is loaded.
    #[withheld]
    VaultKey {
        ticket: Ticket,
        answer: Result<Fingerprint, VaultKeyRefusal>,
    },
    /// The session dropped the source held.
    Forgot,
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
    /// What was made, offered to the Secret out sheet: moved, never copied. Withheld: it is the
    /// secret.
    #[withheld]
    Secret(Box<SecretOut>),
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on one of the flow's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Choose a loaded key.
    Key(Fingerprint),
    /// Load the key of an open vault, by its fingerprint, and choose it.
    VaultKey(Fingerprint),
    /// Open or close From's Other forms.
    OtherForms,
    /// A row of `ROWS`, by its place.
    To(u8),
    /// More (1) or fewer (-1) Seed XOR parts.
    Parts(i8),
    /// The codex32 threshold, a step up or down.
    K(i8),
    /// The codex32 count.
    N(i8),
    /// A change to the SLIP-39 shape.
    Slip(Slip),
    /// A From row that is the whole answer (the aezeed or the SLIP-39 set held): opens To.
    Onward,
    /// Make the result from the settings.
    Make,
    /// The next or previous share of a result of several.
    Part(i8),
    /// Show or hide the value.
    Show,
    /// Open or close Check my copy.
    Check,
    Compare,
    CheckClear,
    /// The action on the set held.
    SetAct(SetAct),
    /// The next or previous group a share is made for.
    SetGroup(i8),
    /// The next or previous share number.
    SetMember(i8),
    /// More or fewer shares lost or exposed in a group.
    Lost(u8, i8),
    /// A typed share (group, member) pressed destroyed, or not.
    Destroy(u8, u8),
    /// Every other share pressed destroyed, or not.
    DestroyOthers,
    /// Drop the set held and type it again.
    SetAgain,
    /// Offer what was made, as a file or one file for each share, to the Secret out sheet.
    Save,
    /// Start again on the same key.
    Another,
    Done,
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        Own::Press(press)
    }
}
