use faraday_organisms::{Offered, Style};
use faraday_text::Text;

use crate::Press;

/// What `present` works out for the screen (04 §2): nothing while no scan is open, else the
/// scan sheet.
pub enum Model<'s> {
    Closed,
    Scan(Sheet<'s>),
}

/// The scan sheet: its title for what was asked, the picture's line and bar, or the read card in
/// place of the picture, and the foot.
pub struct Sheet<'s> {
    pub(crate) title: &'static str,
    /// The line inside the picture.
    pub(crate) state: Text,
    /// How far a transfer in parts is, for the bar inside the picture.
    pub(crate) parts: Option<f32>,
    pub(crate) card: Option<CardView<'s>>,
    /// The foot: Scan again (on a card), Cancel or Done, then the ways over, the last filled.
    pub(crate) foot: Vec<Foot>,
}

/// The read card.
pub struct CardView<'s> {
    pub(crate) label: &'static str,
    /// The kind read, as the card names it.
    pub(crate) kind: &'static str,
    pub(crate) facts: Vec<Text>,
    /// The unrecognised text, its eye, and whether it is shown.
    pub(crate) masked: Option<(&'s str, bool)>,
    pub(crate) not_kept: bool,
    /// The line that says a stick is in the way of a way that loads a key.
    pub(crate) stick_in: bool,
}

/// A button of the foot, its words and whether it is offered.
pub struct Foot {
    pub(crate) label: Text,
    pub(crate) style: Style,
    pub(crate) offered: Offered<Press>,
}
