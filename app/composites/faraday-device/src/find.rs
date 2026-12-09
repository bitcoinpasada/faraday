//! The one search (`docs/MENU-PAGE.md` §4): the words typed in the bar's field, held here and
//! read by every menu page, and what they find, in the order the results list them: the tools
//! whose names match, Settings' cards that match, then the glossary's words.

use faraday_kernel::{AtLock, Ctx, Effects, Holds, Show};
use faraday_organisms::{FieldEdit, KeyFn, Shown};
use faraday_port::event::Key;
use faraday_present::SearchPress;
use faraday_templates::menu_page::{FindModel, Found};
use faraday_text::secret::SecretText;
use faraday_text_field::{Msg as FieldMsg, Press as FieldPress, Rules};

use crate::{Msg, Out, State};

/// The most characters the field holds.
const FIND_MAX: usize = 40;

/// The one search's field: the text field part, with its caret and selection (`docs/TEXT-CURSOR.md`).
/// Its words are not secret: a lock loses them with the scope and the Lock sheet does not name
/// them.
pub(crate) struct Find(faraday_text_field::State);

impl Find {
    /// An empty field: any character but a control character.
    pub(crate) fn new() -> Find {
        Find(faraday_text_field::State::new(Rules::public()))
    }
}

impl AtLock for Find {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            session: !self.0.is_empty(),
            ..Holds::NONE
        }
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        self.0.at_lock();
    }
}

impl State {
    /// The words typed in the one search.
    #[must_use]
    pub fn find(&self) -> &SecretText {
        self.find.0.secret()
    }

    /// The typing goes to the one search's field.
    #[must_use]
    pub fn find_focused(&self) -> bool {
        self.find_focused
    }

    /// One message to the field.
    fn field(&mut self, msg: FieldMsg, cx: &Ctx<'_>) {
        let _ = faraday_text_field::update(&mut self.find.0, msg, cx);
    }

    /// A typed key: the field takes the typing, and a character past `FIND_MAX` (with nothing
    /// selected to take its place) is refused, as a control character is.
    fn key(&mut self, key: Key, cx: &Ctx<'_>) {
        self.find_focused = true;
        let n = self.find.0.chars();
        let full = n >= FIND_MAX && self.find.0.edit().selected(n).is_none();
        if !(full && matches!(key, Key::Char(_))) {
            self.field(FieldMsg::Key(key), cx);
        }
    }
}

/// What a press on the one search does: the field takes the typing, a key edits it at the caret,
/// a press on the words places the caret, the x clears it, and a result opens what it names (the
/// words stay for when the page is left).
pub(crate) fn pressed(state: &mut State, press: SearchPress, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match press {
        SearchPress::Focus => {
            state.find_focused = true;
            state.field(FieldMsg::Press(FieldPress::Field), cx);
            Effects::none()
        }
        SearchPress::Clear => {
            state.field(FieldMsg::Clear, cx);
            Effects::none()
        }
        SearchPress::Key(typed) => {
            state.key(typed.key, cx);
            Effects::none()
        }
        SearchPress::At(to) => {
            state.find_focused = true;
            state.field(FieldMsg::Press(FieldPress::At(to)), cx);
            Effects::none()
        }
        SearchPress::Drag(to) => {
            state.find_focused = true;
            state.field(FieldMsg::Press(FieldPress::Drag(to)), cx);
            Effects::none()
        }
        SearchPress::All(to) => {
            state.find_focused = true;
            state.field(FieldMsg::Press(FieldPress::All(to)), cx);
            Effects::none()
        }
        SearchPress::Tool(tool) => Effects::none().then(Msg::Tools(
            faraday_tools_area::Msg::Press(faraday_tools_area::Press::Catalog(tool)),
        )),
        // The card is shown on Settings, which a typed search would otherwise cover with its results.
        SearchPress::Setting(at) => {
            state.field(FieldMsg::Clear, cx);
            Effects::none().out(Out::SettingsAt(at))
        }
        SearchPress::Word(at) => Effects::none().then(Msg::Guide(
            faraday_guide_sheet::Msg::OpenWord(crate::update::home_place(&cx.view), at),
        )),
    }
}

/// The places in the glossary that hold every word typed; none for nothing typed.
fn words(find: &str) -> Vec<u32> {
    if find.split_whitespace().next().is_none() {
        return Vec::new();
    }
    faraday_guide::glossary()
        .iter()
        .enumerate()
        .filter(|(_, word)| holds(word.word, find))
        .filter_map(|(at, _)| u32::try_from(at).ok())
        .collect()
}

/// Letters, digits and spaces, lower-cased: "bip85" and "bip-85" search alike.
fn fold(s: &str) -> faraday_text::Text {
    let mut out = faraday_text::Text::new();
    for c in s
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .flat_map(char::to_lowercase)
    {
        out.push(c);
    }
    out
}

fn holds(text: &str, find: &str) -> bool {
    let hay = fold(text);
    find.split_whitespace()
        .all(|word| hay.contains(&*fold(word)))
}

/// The one search as the frame fills it into every menu page and the bar: the words, the field's
/// presses and what the words found.
///
/// `cards` are the cards of Settings the words found, which the product names (an owner's crate is
/// named by a product alone): each by its place in Settings' list and its title.
pub fn find_model<'s>(
    state: &'s State,
    show: &Show<'s>,
    cards: Vec<(u8, &'static str)>,
) -> FindModel<'s, SearchPress> {
    let s = show.strings();
    let typed = state.find().as_str();
    let tools = faraday_tools_area::found(s, typed)
        .into_iter()
        .map(|tool| Found {
            name: Shown::plain(faraday_tools_area::tile(s, tool).name),
            kind: Shown::plain(s.search_kind_tool),
            press: SearchPress::Tool(tool),
        });
    let cards = cards.into_iter().map(|(at, title)| Found {
        name: Shown::plain(title),
        kind: Shown::plain(s.search_kind_setting),
        press: SearchPress::Setting(at),
    });
    // The glossary is parsed on its first use: with nothing typed it is not touched.
    let guide = words(typed).into_iter().filter_map(|at| {
        let word = faraday_guide::glossary().get(usize::try_from(at).ok()?)?;
        Some(Found {
            name: Shown::plain(word.word),
            kind: Shown::plain(s.search_kind_word),
            press: SearchPress::Word(at),
        })
    });
    let edit = state.find.0.edit();
    FindModel {
        typed: Shown::made(faraday_text::Text::of(typed)),
        hint: Shown::plain(s.home_search_hint),
        focused: state.find_focused(),
        edit: FieldEdit {
            first: 0,
            caret: edit.caret,
            anchor: edit.anchor,
        },
        focus: SearchPress::Focus,
        clear: (SearchPress::Clear, Shown::plain(s.vault_search_clear)),
        keys: KeyFn::new(
            faraday_organisms::Typing::Public(faraday_organisms::PublicField::Search),
            SearchPress::Key,
        )
        .placed(|p| {
            if p.drag {
                SearchPress::Drag(p.to)
            } else if p.double {
                SearchPress::All(p.to)
            } else {
                SearchPress::At(p.to)
            }
        }),
        found: tools.chain(cards).chain(guide).collect(),
        none: Shown::plain(s.search_none),
    }
}
