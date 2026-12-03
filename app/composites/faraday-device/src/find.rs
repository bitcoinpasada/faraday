//! The one search (`docs/MENU-PAGE.md` §4): the words typed in the bar's field, held here and
//! read by every menu page, and what they find, in the order the results list them: the tools
//! whose names match, Settings' cards that match, then the glossary's words.

use faraday_kernel::{Effects, Show};
use faraday_organisms::{KeyFn, Shown};
use faraday_port::event::Key;
use faraday_present::SearchPress;
use faraday_templates::menu_page::{FindModel, Found};

use crate::{Msg, Out, State};

/// The most characters the field holds.
const FIND_MAX: usize = 40;

impl State {
    /// The words typed in the one search.
    #[must_use]
    pub fn find(&self) -> &faraday_text::Text {
        &self.find
    }

    /// The typing goes to the one search's field.
    #[must_use]
    pub fn find_focused(&self) -> bool {
        self.find_focused
    }

    /// A typed character: a control character is refused and the field holds `FIND_MAX`.
    fn type_char(&mut self, c: char) {
        self.find_focused = true;
        if !c.is_control() && self.find.as_str().chars().count() < FIND_MAX {
            self.find.push(c);
        }
    }
}

/// What a press on the one search does: the field takes the typing, a key edits it, the x
/// clears it, and a result opens what it names (the words stay for when the page is left).
pub(crate) fn pressed(state: &mut State, press: SearchPress) -> Effects<Msg, Out> {
    match press {
        SearchPress::Focus => {
            state.find_focused = true;
            Effects::none()
        }
        SearchPress::Clear => {
            state.find.clear();
            Effects::none()
        }
        SearchPress::Key(typed) => {
            match typed.key {
                Key::Char(c) => state.type_char(c),
                Key::Backspace | Key::Delete => {
                    state.find.pop();
                }
                _ => {}
            }
            Effects::none()
        }
        SearchPress::Tool(tool) => Effects::none().then(Msg::Tools(
            faraday_tools_area::Msg::Press(faraday_tools_area::Press::Catalog(tool)),
        )),
        SearchPress::Setting(_) => Effects::none().out(Out::Settings),
        SearchPress::Word(at) => Effects::none().then(Msg::Guide(
            faraday_guide_sheet::Msg::OpenWord(crate::update::home_place(), at),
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
fn fold(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

fn holds(text: &str, find: &str) -> bool {
    let hay = fold(text);
    find.split_whitespace()
        .all(|word| hay.contains(&fold(word)))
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
    FindModel {
        typed: Shown::plain(state.find()),
        hint: Shown::plain(s.home_search_hint),
        focused: state.find_focused(),
        focus: SearchPress::Focus,
        clear: (SearchPress::Clear, Shown::plain(s.vault_search_clear)),
        keys: KeyFn::new(SearchPress::Key),
        found: tools.chain(cards).chain(guide).collect(),
        none: Shown::plain(s.search_none),
    }
}
