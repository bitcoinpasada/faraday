use faraday_kernel::{Show, View};
use faraday_organisms::guide::{Find, Tab, TabKind, TabsModel};
use faraday_organisms::word_sheet::WordSheetModel;
use faraday_organisms::{ButtonModel, Shown, Style};
use faraday_present::{Present, offer};
use faraday_text::Text;

use crate::{LISTS, Model, Msg, Press, SCROLL, State, TARGET, WordList};

fn gate(state: &State, view: &View<'_>, press: Press) -> faraday_organisms::Offered<Press> {
    offer::<Press, WordList>(state, &Msg::Press(press.clone()), press, view)
}

impl Present for WordList {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        if !state.open() {
            return Model { sheet: None };
        }
        let s = show.strings();
        let list = state.list();
        let words = list.words();
        let tabs = TabsModel {
            kind: TabKind::Secondary,
            items: LISTS
                .iter()
                .enumerate()
                .map(|(k, l)| Tab {
                    label: Shown::plain(l.name(s)),
                    on: usize::from(state.place()) == k,
                    done: false,
                    offered: gate(state, view, Press::List(k as u8)),
                })
                .collect(),
        };
        let searched = !state.find().is_empty();
        let about = if searched {
            Text::fill(s.wordlist_found, &[&Text::num(state.found().len() as u64)])
        } else if let Some(m) = state.mark() {
            Text::fill(
                s.wordlist_words_word,
                &[
                    &Text::num(words.len() as u64),
                    &Text::num(m as u64 + 1),
                    &Text::num(words.len() as u64),
                ],
            )
        } else {
            Text::fill(s.wordlist_words, &[&Text::num(words.len() as u64)])
        };
        Model {
            sheet: Some(WordSheetModel {
                tabs,
                back: ButtonModel::new(
                    Shown::plain(s.wordlist_back),
                    Style::Tonal,
                    gate(state, view, Press::Close),
                ),
                find: Find {
                    typed: Shown::plain(state.find_text()),
                    hint: Shown::plain(list.hint(s)),
                    offered: gate(state, view, Press::Focus),
                    route: None,
                },
                about: Shown::made(about),
                heads: [
                    Shown::plain(s.wordlist_number_column),
                    Shown::plain(list.code_head(s)),
                    Shown::plain(s.wordlist_word),
                ],
                words,
                found: state.found(),
                code: list.code(),
                mark: state.mark().map(|m| m as u16),
                pick: Press::Mark,
                beside: Press::Close,
                close: faraday_organisms::Close::Press(Press::Close),
                scroll: SCROLL,
                target: TARGET,
            }),
        }
    }
}
