use faraday_bip::codex32::Codex32;
use faraday_kernel::session::NoRandomness;
use faraday_kernel::{KeyId, Message, Public, SampleAsk};
use faraday_keys::Refusal as KeysRefusal;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_present::Pressed;

use crate::types::{Begin, Cell, Given};
use faraday_kernel::session::Mark;

/// A message to the codex32 worksheet flow.
#[derive(Message)]
pub enum Msg {
    /// A press on a drawn control that carries nothing typed.
    Press(Press),
    /// A press that carries what the person rolled or typed: a face of the dice pad, a key of the
    /// codex32 keyboard on screen. Withheld from the log (spec rule V6); `From<Press>` puts these
    /// presses here and `Msg::Press` never holds one.
    #[withheld]
    Typed(Press),
    /// A key of the computer's keyboard. A character typed is a secret (the entropy, a share's
    /// character), so the variant is withheld from the log.
    #[withheld]
    Key(Key),
    /// The app's Back: one card back, what the flow holds kept; over the ask, its Keep going.
    Back,
    /// The worksheet is to be put away: Back from its first card, or New key asked for another
    /// way. Entries are asked about first.
    Leave,
    /// The flow begun fresh: the identifiers taken, the scheme fixed or not, the dice kept.
    Begin(Begin),
    /// The flow begun on strings typed into Add a key's codex32 form, and the strongest mark
    /// they carry. The strings are secrets.
    #[withheld]
    Given {
        /// Which strings were given: the kind of the form.
        kind: Given,
        /// The codex32 strings typed in.
        strings: Vec<Codex32>,
        /// The strongest mark the strings carry.
        mark: Option<Mark>,
        /// The strings in all Make the rest starts on, 0 for one more than the threshold.
        rest_n: u8,
        /// How the flow begins.
        begin: Begin,
    },
    /// Practice's sample set, the answer to the ask for it.
    #[withheld]
    Sample(Vec<Codex32>),
    /// The system's randomness for Suggest.
    #[withheld]
    Drawn(Result<Bytes, NoRandomness>),
    /// The session's answer to the key the set makes, asked by Lock in.
    #[withheld]
    Loaded(Result<Option<KeyId>, KeysRefusal>),
    /// The session holds the key made here for its backup.
    Held,
    /// The device check's answer to the Eye's ask.
    Revealed(faraday_kernel::reveal::Answer),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        if let Press::IdentifierKey(t) = press {
            Msg::Key(t.key)
        } else if press.secret() {
            Msg::Typed(press)
        } else {
            Msg::Press(press)
        }
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// Load a published sample.
    Sample(SampleAsk),
    /// The Entropy card went on with shares made by hand: Add a key's codex32 form, Make the
    /// rest on with the Scheme card's strings in all, takes over.
    ByHand(u8),
    /// Done on the loaded key's Made card: the flow is over, and New key's with it.
    Done,
    /// Lock in loaded the key a set made here makes: its plain facts, for the wallet the flow
    /// was begun for.
    Locked(Locked),
    /// Cancel put the worksheet away.
    Cancelled,
    /// The Eye asks the device check before masked values show again (06 §7).
    Reveal(faraday_kernel::Gate),
}

/// The plain facts of a set made here once its key is loaded: no string.
#[derive(Public, PartialEq, Eq)]
pub struct Locked {
    /// The key loaded.
    pub key: KeyId,
    /// The set's four-character identifier, lower case.
    pub identifier: faraday_text::Text,
    /// How many strings rebuild the key.
    pub k: u8,
    /// How many strings were made.
    pub n: u8,
    /// Characters per string, `ms1` included: 48 or 74.
    pub length: usize,
}

/// What a press on this feature's page sends. A press that carries a rolled face or a typed
/// character is `secret()` and reaches `Msg` only as `Typed`.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// The identifier's box: typing goes to it.
    Identifier,
    /// A key typed in the identifier, from the route the runtime sends keys through
    /// (04 §12.6.7).
    IdentifierKey(faraday_port::event::Typed),
    /// A card's press, by its place: opens it when every earlier card is done.
    Card(u8),
    /// The open card's Continue.
    Next,
    /// The length, by its place: 48 or 74 characters.
    Length(u8),
    /// The split, by its place.
    Split(u8),
    /// Other's threshold stepped.
    K(i8),
    /// Other's strings stepped.
    N(i8),
    /// Four characters from this device's randomness for the identifier.
    Suggest,
    /// The way, by its place.
    Way(u8),
    /// A worksheet tab, by its place.
    Tab(u8),
    /// Which worksheet the entry shows beside the dice.
    View(u8),
    /// The small panel's context: 0 the dice, 1 the checksum, 2 the string.
    Panel(u8),
    /// A cell's working opened (§7.4).
    Cell(Cell),
    /// The working closed.
    CellClose,
    /// The working moved to the neighbouring cell of its row.
    CellStep(i8),
    /// The Codex32QR code in place of the string, and back.
    Qr,
    /// The string's typing back skipped: a second press skips.
    Skip,
    /// Check on another device, opened or closed.
    Check,
    /// Lock in: the key loaded from the set.
    Lock,
    /// The eye: the sheets masked, or shown.
    Eye,
    /// The dice's faces, by their place.
    Faces(u8),
    /// The dice sheet's head row.
    DiceSheet,
    /// Die `n`'s colour steps to the next.
    Colour(u8),
    /// Use a sample, in Practice.
    Sample,
    /// Cancel: the worksheet is put away, and everything it held with it (F51).
    Cancel,
    /// Discard, on the ask before entries are lost.
    Discard,
    /// Keep going, on the same ask.
    Keep,
    /// A face of the dice's pad, 1 to the dice's faces.
    Face(u8),
    /// A key of the codex32 keyboard on screen.
    Key(Key),
}

impl Press {
    /// Whether the press carries what the person rolled or typed (spec rule V6).
    pub fn secret(&self) -> bool {
        matches!(
            self,
            Press::Face(_) | Press::Key(_) | Press::IdentifierKey(_)
        )
    }
}
