//! What a press on a row of the session pane names. The pane is the session owner's and a page
//! shows it in its own press, which carries this one (`Press::Session`); the pane's model is
//! generic over its press, so the page's press holds what the owner built.

use faraday_kernel::{KeyId, Tool, WalletId};
use faraday_organisms::{Laid, Placement, Pressed};
use faraday_port::values::Typed;

/// What a press on the session pane sends. The session answers none of them: the frame routes
/// each to the feature that opens what it names (the key's, the wallet's, Files), and keeps where
/// the page stood.
#[derive(Clone, PartialEq, Pressed)]
pub enum SessionPress {
    /// A key's row: open the key's details in the page's second pane, or close them when they
    /// stand open.
    Key(KeyId),
    /// An offer of an open key's details: open the tool with the key, by its fingerprint, picked.
    Use(Tool, [u8; 4]),
    /// A wallet's row: open the wallet.
    Wallet(WalletId),
    /// The Files row of the Waiting band.
    Files,
    /// The one search's field or one of its results (it is the frame's, on every menu page).
    Search(SearchPress),
    /// Where the menu page stood beside the pane (the pane container's `Laid::Placed`): the
    /// frame's navigation keeps a page that stood side by side, and every page after it stands
    /// so until Home is shown (`docs/HUB-LAYOUT.md` §3).
    Placed(Laid),
}

impl SessionPress {
    /// Whether it is a menu page's report that it stood side by side.
    #[must_use]
    pub fn stood_beside(&self) -> bool {
        matches!(self, SessionPress::Placed(Laid::Placed(Placement::Beside)))
    }
}

/// What a press on the one search sends: the field, a key typed in it, or a result. The frame
/// holds the words and answers each; the pages answer none.
#[derive(Clone, PartialEq, Pressed)]
pub enum SearchPress {
    /// The field is pressed: the typing goes to it.
    Focus,
    /// The field's x.
    Clear,
    /// A key typed in the field.
    Key(Typed),
    /// A press on the field landed between this many characters of the words and the rest: the
    /// caret goes there (`KeyFn::placed`, 04 §12.6.7).
    At(usize),
    /// A second press on the field soon after one that placed its caret: all the words are
    /// selected, or, where all were, the caret goes between this many and the rest.
    All(usize),
    /// A drag that began in the field reached this many characters: the selection runs from where
    /// the drag began.
    Drag(usize),
    /// A result: the tool, to open.
    Tool(Tool),
    /// A result: a Settings card, by its place in Settings' list, to open Settings.
    Setting(u8),
    /// A result: a guide word, by its place in the glossary, to open the guide at it.
    Word(u32),
}
