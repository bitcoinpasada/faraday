//! The codex32 item's card: the list of strings placed on paper, and the open string typed back.

use faraday_organisms::content::Block;
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, FieldModel, Offered, RowModel, Shown, Style,
};
use faraday_plan::Item;
use faraday_plan::codex32::{SECRET, index_char};
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_text::Text;

use super::rules::{Differs, Found};
use crate::{BackUp, Press, Step};

type Press2 = FlowPress<Step, Press>;

/// The name of the string at index `j`: the secret, or a share by its index.
fn name(j: usize) -> Text {
    if j == SECRET {
        Text::of(EN.codex32_the_secret)
    } else {
        Text::fill(
            EN.codex32_share_x,
            &[Text::from_char_uppercase(index_char(j)).as_str()],
        )
    }
}

/// What a string typed back was found to be, in words.
pub(crate) fn found_text(found: Found, id: &Text) -> Text {
    match found {
        Found::Holds(j) => Text::fill(
            EN.c32_holds,
            &[
                Text::from_char_uppercase(index_char(j)).as_str(),
                id.as_str(),
            ],
        ),
        Found::Differs(Differs::Box(n)) => {
            Text::fill(EN.codex32_box_differs, &[Text::num(n as u64).as_str()])
        }
        Found::Differs(Differs::Checksum) => Text::of(EN.c32_checksum_fails),
        Found::Differs(Differs::NotOfSet(b)) => Text::fill(
            EN.c32_not_of_set,
            &[Text::num(b as u64).as_str(), id.as_str()],
        ),
        Found::Differs(Differs::NotAString) => Text::of(EN.c32_scanned_not_string),
    }
}

fn button<'s>(label: &'static str, style: Style, press: Press) -> ButtonModel<'s, Press2> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: Offered::Yes(FlowPress::Own(press)),
        chosen: false,
        icon: None,
    }
}

impl BackUp {
    /// The blocks of seed `i`'s codex32 item: the list of its strings, or the open one.
    pub(crate) fn c32_blocks<'s>(&'s self, i: usize, item: Item) -> Vec<Block<'s, Press2>> {
        let Some(form) = self.c32_form(i) else {
            return Vec::new();
        };
        let id = form.id_text();
        let st = self.codex().item(i);
        let checked = &self.marks().strings;
        let skipped = &self.marks().skipped;
        let mut blocks = Vec::new();
        match st.and_then(|s| s.at()) {
            None => {
                let rows = self
                    .paper_of(i)
                    .iter()
                    .map(|&j| {
                        let state = if skipped.contains(&(i, j)) {
                            EN.c32_skipped
                        } else if checked.contains(&(i, j)) {
                            EN.c32_checked
                        } else {
                            EN.c32_not_checked
                        };
                        RowModel {
                            headline: Shown::made(name(j)),
                            supporting: Shown::plain(state),
                            trailing: None,
                            offered: Offered::Yes(FlowPress::Own(Press::OpenString(j))),
                            chosen: false,
                            whole: false,
                            chevron: true,
                        }
                    })
                    .collect();
                blocks.push(Block::Rows(rows));
                match st.and_then(|s| s.rebuilds()) {
                    Some(true) => blocks.push(Block::Good(CautionModel {
                        text: Shown::plain(EN.c32_rebuilds),
                        size: CautionSize::Body,
                    })),
                    Some(false) => blocks.push(Block::Caution(CautionModel {
                        text: Shown::plain(EN.c32_rebuilds_not),
                        size: CautionSize::Body,
                    })),
                    None => {}
                }
                let _ = item;
            }
            Some(j) => {
                let typed = st.map_or("", |s| s.typed());
                blocks.push(Block::Heading(Shown::made(name(j))));
                blocks.push(Block::Field(FieldModel {
                    label: Some(Shown::plain(EN.c32_type_from_paper)),
                    text: Shown::secret(typed),
                    focused: true,
                    error: None,
                    offered: Offered::No,
                }));
                if let Some(found) = st.and_then(|s| s.found()) {
                    let line = Shown::made(found_text(found, &id));
                    let model = CautionModel {
                        text: line,
                        size: CautionSize::Body,
                    };
                    blocks.push(match found {
                        Found::Holds(_) => Block::Good(model),
                        Found::Differs(_) => Block::Caution(model),
                    });
                }
                if st.is_some_and(|s| s.skip_asked()) {
                    blocks.push(Block::Caution(CautionModel {
                        text: Shown::plain(EN.codex32_skip_caution),
                        size: CautionSize::Body,
                    }));
                }
                blocks.push(Block::Buttons(vec![
                    button(EN.item_action_continue, Style::Filled, Press::StringNext),
                    button(EN.codex32_skip, Style::Outlined, Press::StringSkip),
                    button(EN.c32_all_strings, Style::Outlined, Press::StringList),
                ]));
            }
        }
        blocks
    }
}
