use faraday_kernel::session::{
    KefOpened, NoRandomness, OpenFailure as OpenFailed, PlacedPair, SealFailure,
};
use faraday_dice::Pad;
use faraday_kernel::{Ending, FlowMsg, Gate, Message, Public, ScanFor, Ticket};
use faraday_pass_field::{Msg as PassMsg, Press as PassPress};
use faraday_port::bytes::Bytes;
use faraday_present::Pressed;
use faraday_text::secret::SecretText;

use crate::{Field, Slot, Source, Step};

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// Why the contents an open handed up (`Out::Contents`) went nowhere: the read, or the sheet,
/// says it, and never shows them.
#[derive(faraday_kernel::Public, PartialEq, Eq)]
pub enum Handed {
    /// No place here for what they are, read as this kind ("An account key is not taken here.").
    NotTaken(faraday_scan_part::Kind),
    /// A wallet description they held was not loaded, and why, in words.
    NotLoaded(faraday_text::Text),
}

/// The flow's own messages (presses on a step's card, typed keys, answers).
#[derive(Message)]
pub enum Own {
    /// A press of the flow's own.
    Press(Press),
    /// A message of one passphrase field: a key or a press. Withheld: a key's character is a
    /// secret.
    #[withheld]
    Pass(Slot, PassMsg),
    /// A press on the dice entry or its roller. Withheld: a face is a roll.
    #[withheld]
    Pad(Pad),
    /// The words the dice entry's Use made, for the passphrase. Withheld: they are it.
    #[withheld]
    Rolled(SecretText),
    /// The session's answer to a file asked for, with the ticket of the ask that made it.
    /// Withheld: the bytes are a code, and a lock must not find them in a log.
    #[withheld]
    Taken {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// The file's bytes, or the refusal.
        got: Result<Bytes, faraday_keys::Refusal>,
    },
    /// The session's answer to an open, with the ticket of the ask that made it. Withheld: the
    /// contents are a secret.
    #[withheld]
    Opened {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// What the code opened as, or why not.
        got: Result<KefOpened, OpenFailed>,
    },
    /// The session's answer to the stop of an open: nothing to take from it.
    Ended,
    /// The adapter's bytes for a code to be made, with the ticket of the ask that made it.
    /// Withheld: the bytes are the code's salt-to-be.
    #[withheld]
    Drawn {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// The random bytes, or the adapter's refusal.
        got: Result<Bytes, NoRandomness>,
    },
    /// The session's answer to a seal, with the ticket of the ask that made it. Withheld: a lock
    /// must not find a sealed code in a log.
    #[withheld]
    Sealed {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// The sealed code, or why not.
        got: Result<Vec<u8>, SealFailure>,
    },
    /// A scanned code's text, answered to the scan this flow asked for.
    #[withheld]
    Scanned(SecretText),
    /// A code read elsewhere, as its bytes: a scanned code that is no text, and what the sheet
    /// over another page opens. It takes the place of a read that stands. Withheld as `Scanned`.
    #[withheld]
    Code(Bytes),
    /// The device check's answer to a reveal ask.
    Reveal(faraday_kernel::reveal::Answer),
    /// The parent took the contents handed up (`Out::Contents`) nowhere: the read says why.
    Handed(Handed),
    /// A key, a pointer press, Shift or what the last frame drew, for the Rounds or Label field: the
    /// text-field part's own message. Withheld: it carries typed characters.
    #[withheld]
    Field(Field, faraday_text_field::Msg),
    /// The session's answer to the open of Check my code, with the ticket of the ask that made
    /// it. Withheld: a typed text's contents are a secret.
    #[withheld]
    Compared {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// What came of it.
        got: Compared,
    },
    /// The Outbox's answer to the code's picture and file put beside any other, with the ticket of
    /// the put that this answers.
    Saved {
        /// The ticket of the put.
        ticket: Ticket,
        /// Where the files were placed, or why not.
        got: Result<PlacedPair, faraday_keys::Refusal>,
    },
    /// The session's answer to the short timed run, with the ticket of the ask that made it: the
    /// milliseconds it took, none for a run that was stopped or not started.
    Timed {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// The milliseconds the run took, none if stopped or not started.
        got: Option<u64>,
    },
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
    /// A seed an open gave, for the seed sheet (`docs/KEF.md` §6). Withheld: it is the seed.
    #[withheld]
    Seed(Seed),
    /// A note used as a passphrase, carried to the next seed's passphrase fields. Withheld: it
    /// may be a passphrase.
    #[withheld]
    Carry(SecretText),
    /// A code opened to something that is no seed and no note: a note carried is forgotten, as
    /// `main` forgot it when the code opened.
    Forget,
    /// What a code opened to that the scanner reads (a share, a codex32 string, a description, a
    /// PSBT, an extended private key, a code still sealed): the parent takes it where its kind
    /// goes, as `main` handed it to its scanner (`seeds/kef.rs:533-538`). Withheld: it may be a
    /// secret.
    #[withheld]
    Contents(faraday_port::bytes::Bytes),
    /// Generate with dice pressed: the composite opens the dice entry it hosts.
    Dice,
    /// A press on that entry, for the composite to give it. Withheld: a face is a roll.
    #[withheld]
    Pad(Pad),
    /// The take-away's Write: the files of the code that wait in the Outbox, by name, for the
    /// stick's visit to write.
    Write(Vec<faraday_text::Text>),
}

/// What Check my code's open answered.
pub enum Compared {
    /// A code of typed text: what it opened as, compared here with the text, or why not.
    Text(Result<KefOpened, OpenFailed>),
    /// A code made from a key: whether it holds that key's seed, compared inside the key store
    /// (`CheckKef`), or why it did not open. Nothing of the seed is here.
    Key(Result<bool, OpenFailed>),
}

/// How the seed an open gave was sealed: the seed sheet's title names the form.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Sealed {
    /// As BIP-39 words.
    Words,
    /// As a SeedQR's digits.
    Digits,
    /// As 16 or 32 bytes of entropy, a CompactSeedQR's.
    Entropy,
}

/// A seed an open gave: its words, the form it was sealed in, and the id of the code that held
/// it, for the seed sheet to show beside the key's fingerprint (`docs/KEF.md` §7.3).
pub struct Seed {
    /// The seed's BIP-39 words.
    pub words: SecretText,
    /// The form it was sealed in.
    pub sealed: Sealed,
    /// The id in the code's header, which is public.
    pub id: Vec<u8>,
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on one of the flow's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A file of Files, by its id: it is read, if Files still holds it as a kind a code may be.
    File(faraday_kernel::FileId),
    /// Open: the passphrase is tried.
    Open,
    /// Scan a Krux code.
    Scan,
    /// The offered code inside is not encrypted: its bytes are read as they are.
    NotEncrypted,
    /// The note's or bytes' eye: show them, or hide them.
    Eye,
    /// The note's Use as a passphrase: carried to the next seed's passphrase fields.
    UsePassphrase,
    /// The note's Read as a seed, offered for 16 or 32 bytes: they go to the seed sheet.
    ReadAsSeed,
    /// The passphrase as hex bytes or as text.
    Hex,
    /// Cancel on the read: stops the open under way, else closes the read.
    CancelRead,
    /// Cancel on Make while the bytes are drawn or the seal runs: stops the seal.
    CancelMake,
    /// Generate with dice: the entry opens in the card's place; pressed again, it takes the keys.
    Dice,
    /// A press on the dice entry or its roller.
    Pad(Pad),
    /// A press of a passphrase field.
    Pass(Slot, PassPress),
    /// A key typed in a passphrase field, from the route the runtime sends keys through
    /// (04 §12.6.7).
    Key(Slot, faraday_port::event::Typed),
    /// A version, 20 or 5, in Options.
    Version(u8),
    /// Low error correction, in Options.
    Low,
    /// A sheet side, in modules, in Options.
    Size(u8),
    /// The id: 8 random bytes or 16.
    Id(u8),
    /// The id: the fingerprint of the loaded key's words, with a key picked.
    IdKey,
    /// What the code is made of: the typed text, or a loaded key's words.
    Source(Source),
    /// The id: a label the person types.
    IdLabel,
    /// Check my code, on the Code card: the passphrase is asked once more.
    Check,
    /// Skip, on Check my code: it closes, or stops the open it began.
    CheckSkip,
    /// Copy by hand, or Show the code once pressed, on the Code card.
    CopyByHand,
    /// The take-away's Write to stick: the code's files that wait in the Outbox.
    Write,
    /// The take-away's Make another code: the tool starts again.
    Another,
    /// The copy grid's block, or row, marked.
    Mark(usize),
    /// The copy grid's way of marking: rows (`true`) or blocks.
    ByRows(bool),
    /// A press of the Rounds or Label field's box or caret.
    Field(Field, faraday_text_field::Press),
    /// A key typed in the Rounds or Label field, from the route the runtime sends keys through
    /// (04 §12.6.7).
    Typed(Field, faraday_port::event::Typed),
}

impl Press {
    /// The list the dice entry reads (its place among the entry's lists) and the place of the word
    /// pressed, where this press is a word the rolls made: the frame opens the word list at it.
    #[must_use]
    pub fn dice_word(&self) -> Option<(u8, u16)> {
        match self {
            Press::Pad(Pad::Word(list, word)) => Some((*list, *word)),
            _ => None,
        }
    }
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::Pass(slot, p) => Own::Pass(slot, PassMsg::Press(p)),
            // A typed key can be a secret: it becomes the part's withheld message.
            Press::Key(slot, t) => Own::Pass(slot, PassMsg::Key(t.key, t.by.into())),
            // A face is a roll: it becomes the withheld message.
            Press::Pad(pad) => Own::Pad(pad),
            Press::Field(f, p) => Own::Field(f, faraday_text_field::Msg::Press(p)),
            Press::Typed(f, t) => Own::Field(f, faraday_text_field::Msg::Key(t.key)),
            other => Own::Press(other),
        }
    }
}
