use faraday_kernel::{FrameSheet, Message, Public};
use faraday_present::Pressed;
use faraday_text::Text;

/// What the window gives the guide, passed by the parent in the open and follow messages: the
/// feature has no window class, no held flag and no word of what a page keeps for its own.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Room {
    /// The page area holds the pane beside a flow's pair at its narrowest
    /// (`faraday_templates::panes::holds_guide`: 1776 dp of window beside the sidebar).
    pub extra_large: bool,
    /// The small panel's layout.
    pub compact: bool,
    /// The Starter holds the guide as a page under its own top app bar.
    pub held: bool,
    /// The page on show leaves the supporting pane's place free.
    pub place_free: bool,
    /// The window is too narrow for the pane but has the wide layout: the guide stands as the
    /// strip at the window's foot, which opens the sheet (set only where not compact, not held).
    pub narrow: bool,
}

impl Room {
    /// Whether the window holds the guide as a pane beside the page: extra-large, not compact,
    /// not held.
    #[must_use]
    pub fn wide(&self) -> bool {
        self.extra_large && !self.compact && !self.held
    }

    /// Whether the guide stands as the strip when it is open and the sheet is not: a wide-layout
    /// window too narrow for the pane, not held.
    #[must_use]
    pub fn strip(&self) -> bool {
        self.narrow && !self.extra_large && !self.compact && !self.held
    }

    /// Whether the guide stands as the pane now: [`Room::wide`] and the place free.
    #[must_use]
    pub fn pane(&self) -> bool {
        self.wide() && self.place_free
    }
}

/// Where the page on show puts the guide. The parent maps its own page to it, since a feature
/// never names another feature's pages (A5).
#[derive(Public)]
pub struct Place {
    /// The section key: `<place>` or `<place>.<part>` of `faraday_guide`'s pages.
    pub key: Text,
    /// The page's name in the How blocks' screens (`faraday_guide::how`), where it has any.
    pub how_screen: Option<Text>,
    /// The step the page's flow stands at and the flow's steps in order, by number, where the
    /// page's blocks are offered from a step on.
    pub how_step: Option<(u8, Vec<u8>)>,
    /// The build's release, put before each Code entry of a How block.
    pub release: Text,
    /// The room the sheet has.
    pub room: Room,
}

/// What the feature is told.
#[derive(Message)]
pub enum Msg {
    /// The press of a drawn hit on the page.
    Press(Press),
    /// The Guide button: opens the guide at the page on show, or puts the pane away.
    Open(Place),
    /// A glossary word (its place in `faraday_guide::glossary`) from outside the guide: opens
    /// it at the word, or moves an open guide to it.
    OpenWord(Place, u32),
    /// A page of the guide that is no screen's place (Home's Tips, `docs/guide/tips.md`): opens it
    /// at the section key, or moves an open guide to it; the page on show stays the place the
    /// pane or strip follows, so it is not carried back to that page's own section.
    OpenAt(Place, &'static str),
    /// The page on show or the window changed: an open guide follows it.
    Follow(Place),
    /// A key typed on the contents' Find.
    Typed(char),
    /// Backspace in Find.
    Erase,
    /// Escape: clears a Find with something typed, else puts the pane away when no sheet is
    /// over the page.
    Escape,
    /// Cancel (Back, the mouse's back button): a step back inside the guide, else it closes.
    Cancel,
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        use faraday_port::event::Key;
        match press {
            Press::FindKey(t) => match t.key {
                Key::Char(c) => Msg::Typed(c),
                Key::Backspace => Msg::Erase,
                _ => Msg::Press(Press::FindKey(t)),
            },
            press => Msg::Press(press),
        }
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// A frame sheet: the guide as the sheet comes up (`Some`) or goes (`None`).
    Front(Option<FrameSheet>),
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A press on the Guide tab, which shows the guide.
    TabGuide,
    /// A press on the How tab, which shows how the app is used.
    TabHow,
    /// The contents list.
    Contents,
    /// The place's own page, first in the contents.
    Here,
    /// The page in this place of the contents' groups.
    Page(u32),
    /// The glossary word in this place.
    Word(u32),
    /// The contents' Find is pressed: the typing goes to it.
    Focus,
    /// A key typed in Find, from the route the runtime sends keys through (04 §12.6.7).
    FindKey(faraday_port::event::Typed),
    /// The button that empties Find.
    ClearFind,
    /// Done on the sheet, the pane's close button, and the press beside the sheet.
    Close,
    /// The ? on the bar, which carries where the page stands (the bar is rebuilt each frame, so
    /// the press names the window as drawn): opens the guide at the page, or puts the pane or
    /// the strip away.
    Open(Opens),
    /// The strip pressed: the whole guide opens over the page.
    Expand,
    /// The strip's close button: puts the guide away, strip and all.
    Dismiss,
}

/// What the ? on the bar names: the page's section key and the window's room.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Opens {
    /// The section key of the page on show.
    pub key: &'static str,
    /// The room the window gives the guide.
    pub room: Room,
}

impl Opens {
    /// The place the press stands for.
    pub(crate) fn place(&self) -> Place {
        Place {
            key: Text::of(self.key),
            how_screen: None,
            how_step: None,
            release: Text::default(),
            room: self.room,
        }
    }
}
