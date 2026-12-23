use faraday_kernel::session::{NoRandomness, OwnSource};
use faraday_kernel::{Message, Ticket};
use faraday_port::ask::AskId;
use faraday_port::bytes::Bytes;
use faraday_port::camera::{Failure, Started};
use faraday_port::event::Key;
use faraday_present::Pressed;
use faraday_text::secret::SecretText;

use faraday_dice::{Pad, Sim};

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the page's controls.
    Press(Press),
    /// A press that carries what the person rolled, flipped or drew: a die's face, a coin, a
    /// card's rank or suit, a pad face of the dice entry. Withheld from the log (spec rule V6);
    /// `From<Press>` puts these presses here and `Msg::Press` never holds one.
    #[withheld]
    Typed(Press),
    /// A key typed on the page.
    #[withheld]
    Key(Key),
    /// A camera frame's luma, of a stream the holder is told of (06 §6.2).
    #[withheld]
    Frame {
        /// The camera stream the frame belongs to.
        stream: AskId,
        /// The frame's brightness values.
        luma: Bytes,
    },
    /// The camera's answer to being turned on, by the ask's ticket.
    Camera(Ticket, Result<Started, Failure>),
    /// A stream ended without being asked to (`CameraFact::Ended`): the holder's own turns its
    /// camera off; another's is dropped.
    Ended {
        /// The stream that ended.
        stream: AskId,
    },
    /// Another holder took the camera: the camera is off, with no order (the new holder's
    /// stream runs).
    Taken,
    /// The session took a batch.
    Added,
    /// The session's answer to the roller's draw of 32 bytes.
    #[withheld]
    Drew(Result<Bytes, NoRandomness>),
}

impl Msg {
    /// What a camera fact of the stream the holder holds is to the page: a frame's luma, or the
    /// stream's end. A code or a pass is the scan's, and the list the facts'; each is dropped.
    #[must_use]
    pub fn camera(fact: faraday_port::event::CameraFact) -> Option<Msg> {
        use faraday_port::event::CameraFact as F;
        match fact {
            F::Frame { stream, frame } => Some(Msg::Frame {
                stream,
                luma: frame.luma,
            }),
            F::Ended { stream, why: _ } => Some(Msg::Ended { stream }),
            F::Listed(_) | F::Code { .. } | F::Seen { .. } => None,
        }
    }
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        if let Press::RollKey(t) | Press::Dice(Pad::Key(t)) = press {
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
    /// The camera on or off (06 §6.2).
    Camera(bool),
    /// The camera came on for an ask ended since: the host, who knows whether another holds the
    /// camera now, turns it off where none does.
    Late,
    /// Add randomness was left.
    Left,
    /// The dice entry's Use: the words the rolls made for the host's tag, their bits and which
    /// rolls this computer made (`main`'s `dice_entry::Used`).
    #[withheld]
    Used {
        /// The host's tag for the entry.
        tag: usize,
        /// The words the rolls made.
        phrase: SecretText,
        /// The bits of randomness the words hold.
        bits: f32,
        /// Which rolls this computer made.
        sim: Sim,
    },
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Choose a source.
    Source(OwnSource),
    /// A die's face, 1 to 6.
    Roll(u8),
    /// A coin: heads (`true`) or tails.
    Flip(bool),
    /// A card's rank, 0 (ace) to 12 (king), picked before its suit.
    Rank(u8),
    /// A card's suit, 0 to 3, which draws the card.
    Suit(u8),
    /// Take the camera's newest frame.
    Frame,
    /// Dice: the rolls are typed (`true`) or pressed as buttons.
    Typing(bool),
    /// A key typed in the box of rolls, from the route the runtime sends keys through
    /// (04 §12.6.7).
    RollKey(faraday_port::event::Typed),
    /// Pointer and keys' area, pressed: nothing, its moves are what counts.
    Area,
    /// The pointer moved over that area, at this place in the frame's pixels; `None` once it left.
    Moved(Option<(u16, u16)>),
    /// Take back the batch's last entry.
    Undo,
    /// Forget the batch.
    Clear,
    /// Add the batch to the session.
    Add,
    /// After an Add: take another batch, with the same source.
    Another,
    /// Leave.
    Back,
    /// Open the dice entry for the host's tag (Create's passphrase `i`).
    DiceOpen(usize),
    /// A press on the dice entry or its roller.
    Dice(Pad),
}

impl Press {
    /// Whether the press carries what the person rolled, flipped or drew (spec rule V6).
    pub fn secret(&self) -> bool {
        matches!(
            self,
            Press::Roll(_)
                | Press::Flip(_)
                | Press::Rank(_)
                | Press::Suit(_)
                | Press::RollKey(_)
                | Press::Moved(_)
                | Press::Dice(Pad::Face(_) | Pad::Key(_))
        )
    }
}
