use faraday_organisms::viewfinder::{Picture, Seen};
use faraday_organisms::{Offered, Style};
use faraday_text::Text;

use crate::Press;

/// What `present` works out for the screen (04 §2): nothing while no scan is open, else the
/// scan sheet.
pub enum Model<'s> {
    /// No scan is open.
    Closed,
    // Boxed: the sheets are large, and composites hold a `Model` in an enum beside small ones.
    /// The scan sheet.
    Scan(Box<Sheet<'s>>),
    /// The sheet that shows a code.
    Qr(Box<QrSheet<'s>>),
}

/// One row of the Qr sheet's choices: each segment's words and press, and the one in use.
pub struct ChoiceRow {
    pub(crate) items: Vec<(&'static str, Press)>,
    pub(crate) chosen: Option<usize>,
}

/// The Qr sheet: the title, what the codes are, the code on show now and the choices.
pub struct QrSheet<'s> {
    pub(crate) title: Text,
    /// The title with the frame count when there are several, as a small panel draws it.
    pub(crate) counted: Text,
    /// What the codes are, with the frame count when there are several.
    pub(crate) subtitle: Text,
    pub(crate) caution: Option<&'s Text>,
    /// Whether scanning it is safe, said beside the code itself.
    pub(crate) tag: &'static str,
    pub(crate) code: Option<&'s faraday_codec::qr::QrMatrix>,
    /// When the next of several codes goes up.
    pub(crate) next_at: Option<u64>,
    pub(crate) whole: Option<&'s Text>,
    /// Format, part size and speed, each a row, none where there is no choice.
    pub(crate) rows: Vec<ChoiceRow>,
    /// PNG, beside Done, where the code is kept as a picture.
    pub(crate) png: Option<Foot>,
    pub(crate) done: Foot,
}

/// The scan sheet: its title for what was asked, the picture's line and bar, or the read card in
/// place of the picture, and the foot.
pub struct Sheet<'s> {
    pub(crate) title: Text,
    /// The camera's newest frame, borrowed from the scan's state, where one has come.
    pub(crate) picture: Option<Picture<'s>>,
    /// The code the scanner saw in the last few frames, outlined over the picture.
    pub(crate) seen: Option<Seen>,
    /// The keys a wallet's key scanner takes, a line each, under the picture.
    pub(crate) keys: Vec<Text>,
    /// The line inside the picture.
    pub(crate) state: Text,
    /// How far a transfer in parts is, for the bar inside the picture.
    pub(crate) parts: Option<f32>,
    /// The button in the picture's corner that enlarges it, its tooltip and its press; none while
    /// it is enlarged or where a card stands in its place.
    pub(crate) corner: Option<(&'static str, Press)>,
    /// The picture takes the window: only its foot's Put back is drawn beside it.
    pub(crate) enlarged: bool,
    /// The scanner takes a seed and the product is online: the caution against a real one stands
    /// under the picture (`main`'s `seed_scan`).
    pub(crate) never_real: bool,
    /// The cameras to choose among, drawn under the picture where there is more than one.
    pub(crate) cameras: Vec<CameraRow>,
    pub(crate) card: Option<CardView<'s>>,
    /// The scan stands in the session pane's place, not in the sheet.
    pub(crate) pane: bool,
    /// The foot: Scan again (on a card), Cancel or Done, then the ways over, the last filled.
    pub(crate) foot: Vec<Foot>,
    /// Practice's sample pairs this scanner offers (MODES §5.3), each by whether it is the pair
    /// signed elsewhere: handed to the host strip ([`faraday_present::Present::aids`]), never drawn
    /// in the foot.
    pub(crate) samples: Vec<bool>,
    /// Practice's sample on the Krux code item's Scan my copy, the code made there: handed to the
    /// host strip too.
    pub(crate) own_code: bool,
}

impl Model<'_> {
    /// Whether the scan stands in the session pane's place: the frame draws it there, beside the
    /// live page, and not as a sheet over it.
    #[must_use]
    pub fn in_pane(&self) -> bool {
        matches!(self, Model::Scan(s) if s.pane && !s.enlarged)
    }
}

/// One camera of the choice: its name as the adapter gives it, and whether the scan reads it.
pub struct CameraRow {
    pub(crate) name: Text,
    pub(crate) chosen: bool,
    pub(crate) press: Press,
}

/// The read card.
pub struct CardView<'s> {
    pub(crate) label: &'static str,
    /// The kind read, as the card names it.
    pub(crate) kind: &'static str,
    /// The kind read is a secret: its line is in the warning tone.
    pub(crate) secret: bool,
    pub(crate) facts: Vec<Text>,
    /// The unrecognised text, its eye, and whether it is shown.
    pub(crate) masked: Option<(&'s str, bool)>,
    /// What the field shows while the eye is shut.
    pub(crate) mask: &'static str,
    /// The eye's words: show, or hide again.
    pub(crate) eye: &'static str,
    /// The line that says the code is not kept, where it is not.
    pub(crate) not_kept: Option<&'static str>,
    /// The line that says a stick is in the way of a way that loads a key.
    pub(crate) stick_in: Option<&'static str>,
}

/// A button of the foot, its words and whether it is offered.
pub struct Foot {
    pub(crate) label: Text,
    pub(crate) style: Style,
    pub(crate) offered: Offered<Press>,
}
