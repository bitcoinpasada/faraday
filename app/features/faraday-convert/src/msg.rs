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
    /// A press on a drawn control of a step's card.
    Press(Press),
    /// A key typed into Check my copy. Withheld: it is typed text.
    #[withheld]
    Typed(Key),
    /// The session's answer to the randomness asked: its ticket, the bytes or why none.
    #[withheld]
    Drew {
        /// The ticket of the draw asked.
        ticket: Ticket,
        /// The bytes drawn, or why there are none.
        answer: Result<Bytes, NoRandomness>,
    },
    /// The device check's answer to a reveal ask.
    Reveal(faraday_kernel::reveal::Answer),
    /// The aezeed's 24 words as typed and its passphrase, to be read as the source: moved on to
    /// the session, which holds the result. Withheld: it is typed text.
    #[withheld]
    ReadAezeed {
        /// The aezeed's 24 words as typed.
        words: SecretText,
        /// The aezeed's passphrase as typed.
        passphrase: SecretText,
    },
    /// The session's answer to the aezeed read: its ticket, the fingerprint of the seed or why
    /// none is held.
    #[withheld]
    Aezeed {
        /// The ticket of the read asked.
        ticket: Ticket,
        /// The fingerprint of the seed read, or why none is held.
        answer: Result<Fingerprint, AezeedRefusal>,
    },
    /// One typed share of a SLIP-39 set, to be held as the source: moved on to the session.
    /// Withheld: it is typed text.
    #[withheld]
    HoldShare(SecretText),
    /// The session's answer to the share given: its ticket, and why none is held.
    #[withheld]
    Share {
        /// The ticket of the share given.
        ticket: Ticket,
        /// Whether the share was held, or why not.
        answer: Result<(), ShareRefusal>,
    },
    /// The session's answer to the vault key asked to load: its ticket, the key's fingerprint or
    /// why none is loaded.
    #[withheld]
    VaultKey {
        /// The ticket of the vault key asked.
        ticket: Ticket,
        /// The fingerprint of the key loaded, or why none is loaded.
        answer: Result<Fingerprint, VaultKeyRefusal>,
    },
    /// The codex32 identifiers the parent knows other sets by, Add a key's strings' and the
    /// backup in progress's: a set made here draws none of them.
    Others(Vec<[u8; 4]>),
    /// The session dropped the source held.
    Forgot,
    /// A key or a press on the text field of the ways in, which types the aezeed's words or a
    /// SLIP-39 share. Withheld: it carries typed characters.
    #[withheld]
    Field(faraday_text_field::Msg),
    /// The clipboard's answer to a paste into the ways-in field. Withheld: it is a secret's copy.
    #[withheld]
    Pasted(Ticket, Result<SecretText, faraday_port::Failure>),
    /// A key or a press on the aezeed's passphrase. Withheld.
    #[withheld]
    Pass(faraday_pass_field::Msg),
    /// Check my copy's scan read this text: a SeedQR's digits. Withheld: it is the secret's copy.
    #[withheld]
    Scanned(SecretText),
    /// Check my copy's scan read this code, which is no text: a CompactSeedQR's bytes. Withheld.
    #[withheld]
    ScannedCode(Bytes),
}

/// What the flow tells its parent.
#[derive(Message)]
pub enum Out {
    /// The flow ended.
    Leave(Ending),
    /// Ask for a scan.
    Scan(ScanFor),
    /// Open Add a key: a key loaded there is a source.
    AddKey,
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
    /// A press on From's ways in: Add a key, Other forms, a SLIP-39 set and the aezeed.
    Ways(faraday_ways_in::Press),
    /// A target under To, by its place (`Target::at`).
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
    Held,
    /// The next or previous share of a result of several.
    Part(i8),
    /// Show or hide the value.
    Show,
    /// Open or close Check my copy.
    Check,
    /// Check my copy's box: typing goes to it.
    Copy,
    /// A key typed in Check my copy, from the route the runtime sends keys through (04 §12.6.7).
    CopyKey(faraday_port::event::Typed),
    /// Compare the typed copy with the result.
    Compare,
    /// Clear the typed copy.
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
    /// The aezeed's passphrase's box or eye.
    Pass(faraday_pass_field::Press),
    /// A key typed in the aezeed's passphrase's box, by the same route.
    PassKey(faraday_port::event::Typed),
    /// A key typed in the ways-in field (the aezeed's words or the share), from the route the
    /// runtime sends keys through (04 §12.6.7).
    FieldKey(faraday_port::event::Typed),
    /// Practice's **Use a sample**, from the host strip: the sample cipher seed's words in the
    /// aezeed's box.
    Sample,
    /// Practice's **Use faraday**, from the host strip: the sample passphrase in the aezeed's
    /// passphrase.
    UseFaraday,
    /// Practice's **Fill words**, from the host strip: the value made, typed into Check my copy
    /// (a public sample's own words).
    FillWords,
    /// Read the aezeed typed.
    Read,
    /// Give the share typed to the set.
    UseShare,
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::Ways(faraday_ways_in::Press::Field(p)) => {
                Own::Field(faraday_text_field::Msg::Press(p))
            }
            Press::Pass(p) => Own::Pass(faraday_pass_field::Msg::Press(p)),
            // A typed key can be a secret: it becomes the part's withheld message.
            Press::CopyKey(t) => Own::Typed(t.key),
            Press::FieldKey(t) => Own::Field(faraday_text_field::Msg::Key(t.key)),
            Press::PassKey(t) => Own::Pass(faraday_pass_field::Msg::Key(t.key, t.by.into())),
            press => Own::Press(press),
        }
    }
}
