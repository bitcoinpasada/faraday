//! The part's messages: a code read, a pass of the scanner, the card's eye and ways over, Scan
//! again.

use faraday_kernel::{Ctx, Effects, Message, Never, Public, ScanFor};
use faraday_port::bytes::Bytes;

use crate::state::{Note, State};
use crate::{Card, Progress};

/// What a press on this part sends; its owner's `Press` holds it.
#[derive(Public, PartialEq, Eq)]
pub enum Press {
    /// The eye on the card's unrecognised text: shown, or masked again.
    Eye,
    /// Way over `i` from the card.
    Go(usize),
    /// Scan again.
    Again,
}

/// The messages of the scan part.
#[derive(Message)]
pub enum Msg {
    /// A press on the part.
    Press(Press),
    /// A scan begins afresh: the parts, the card and the line of the one before are wiped.
    Begin,
    /// The scan ends: what it held is wiped.
    End,
    /// One code the decoder read, or Paste gave, for a scan asked for `ask`. Withheld: it may be
    /// a seed.
    #[withheld]
    Code {
        /// The bytes of the code scanned.
        code: Bytes,
        /// What the scan was asked for.
        ask: ScanFor,
    },
    /// The clipboard's text, which Paste asked for, for a scan asked for `ask`. Withheld: it may
    /// be a seed.
    #[withheld]
    Paste {
        /// The text pasted.
        text: Bytes,
        /// What the scan was asked for.
        ask: ScanFor,
    },
    /// What one scan pass saw of a code: it read, it looked at the whole frame, and how fine the
    /// modules were in tenths of a pixel.
    Pass {
        /// Whether anything was read.
        read: bool,
        /// Whether the whole of the code was read.
        whole: bool,
        /// The module size read, in tenths of a pixel.
        module_tenths: u16,
    },
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// Handles one message and gives the effects.
pub fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Never> {
    match msg {
        Msg::Begin => state.begin(),
        Msg::End => state.end(),
        Msg::Code { code, ask } => {
            let fed = state.feed(cx.compute, ask, code.expose());
            state.fed = Some(fed);
        }
        Msg::Paste { text, ask } => {
            let fed = state.paste(cx.compute, ask, text.expose());
            state.fed = Some(fed);
        }
        Msg::Pass {
            read,
            whole,
            module_tenths,
        } => state.pass(read, whole, module_tenths),
        Msg::Press(Press::Eye) => {
            if let Some(card) = state.card.as_mut() {
                card.toggle_eye();
            }
        }
        Msg::Press(Press::Go(i)) => {
            let Some(card) = state.card.as_ref() else {
                return Effects::none();
            };
            // A way that loads a key waits for the stick to be out: the card stays, with no note.
            let blocked = card
                .ways()
                .get(i)
                .is_none_or(|w| w.loads_a_key() && !cx.view.facts.may_load_keys());
            if blocked {
                return Effects::none();
            }
            // A code said not to be encrypted is carded again as an unknown one, on this scanner.
            if card.ways().get(i) == Some(&crate::Way::NotEncrypted) {
                state.card = state.card.take().map(|card| card.not_encrypted(cx.compute));
                return Effects::none();
            }
            state.gone = state.card.take().and_then(|card| card.take_way(i));
        }
        Msg::Press(Press::Again) => {
            // It turns the camera on, which a stick in forbids.
            if !cx.view.facts.stick_in() && state.card.take().is_some() {
                state.note = None;
                state.again = true;
            }
        }
    }
    Effects::none()
}

/// The read view the owner's `present` maps to a kit model.
pub struct Read<'s>(&'s State);

impl State {
    /// The view of the sheet.
    pub fn read(&self) -> Read<'_> {
        Read(self)
    }
}

impl<'s> Read<'s> {
    /// The read card, when one is up.
    pub fn card(&self) -> Option<&'s Card> {
        self.0.card.as_ref()
    }

    /// The last thing worth saying: a refusal, how far a transfer in parts is, too fine.
    pub fn note(&self) -> Option<&'s Note> {
        self.0.note.as_ref()
    }

    /// How far a transfer in parts is, as the bar inside the viewfinder shows it.
    pub fn parts_read(&self) -> Option<f32> {
        self.0.parts_read()
    }

    /// The progress of a UR animation, when one is being read.
    pub fn progress(&self) -> Option<&'s Progress> {
        match self.0.note.as_ref() {
            Some(Note::Progress(p)) => Some(p),
            _ => None,
        }
    }
}
