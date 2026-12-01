use faraday_bip::codex32::Codex32;
use faraday_kernel::session::NoRandomness;
use faraday_kernel::{Message, SampleAsk};
use faraday_keys::Refusal as KeysRefusal;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_present::Pressed;

use crate::correct::Mark;
use crate::types::{Begin, Cell, Given};

#[derive(Message)]
pub enum Msg {
    Press(Press),
    /// A key of the computer's keyboard or the codex32 keyboard on screen. A character typed is
    /// a secret (the entropy, a share's character), so the variant is withheld from the log.
    #[withheld]
    Key(Key),
    /// A face pressed on the dice's pad: the entropy itself, so withheld.
    #[withheld]
    Roll(u8),
    /// The flow begun fresh: the identifiers taken, the scheme fixed or not, the dice kept.
    Begin(Begin),
    /// The flow begun on strings typed into Add a key's codex32 form, and the strongest mark
    /// they carry. The strings are secrets.
    #[withheld]
    Given {
        kind: Given,
        strings: Vec<Codex32>,
        mark: Option<Mark>,
        begin: Begin,
    },
    /// Practice's sample set, the answer to the ask for it.
    #[withheld]
    Sample(Vec<Codex32>),
    /// The system's randomness for Suggest.
    #[withheld]
    Drawn(Result<Bytes, NoRandomness>),
    /// The session's 32 bytes for the five dice roller: its faces are made of them.
    #[withheld]
    Drew(Result<Bytes, NoRandomness>),
    /// The session's answer to the key the set makes, asked by Lock in.
    #[withheld]
    Loaded(Result<(), KeysRefusal>),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// Load a published sample.
    Sample(SampleAsk),
    /// Lock in: load the key the finished set makes. The parent reads the set from
    /// `State::make().work()` and answers with `Msg::Loaded`.
    LockIn,
    /// The Entropy card went on with shares made by hand: Add a key's codex32 form, Make the
    /// rest on, takes over.
    ByHand,
}

/// What a press on this feature's page sends. Nothing secret: a typed character or a rolled
/// face is `Msg::Key` or `Msg::Roll`.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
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
    /// The tab before or after.
    TabStep(i8),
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
    /// The five dice roller: roll as much as one click does.
    Roll,
    /// The roller: stop the click's rolls where they are.
    StopRoll,
    /// The roller's reach, by its place: a pass, a character, a share, the end.
    Reach(u8),
}
