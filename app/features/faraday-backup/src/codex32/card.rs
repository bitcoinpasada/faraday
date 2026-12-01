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

use super::rules::{Differs, Found, Mark};
use super::set::{Note, SetStep};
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

fn names(list: &[usize]) -> Text {
    let mut out = Text::new();
    for (n, &j) in list.iter().enumerate() {
        if n > 0 {
            out.push_str(", ");
        }
        out.push(index_char(j).to_ascii_uppercase());
    }
    out
}

fn chosen_button<'s>(label: &'static str, press: Press, chosen: bool) -> ButtonModel<'s, Press2> {
    ButtonModel {
        chosen,
        ..button(label, Style::Outlined, press)
    }
}

impl BackUp {
    /// The blocks of the set action under way, or none.
    fn c32_set_blocks<'s>(&'s self, i: usize, blocks: &mut Vec<Block<'s, Press2>>) -> bool {
        let Some(form) = self.c32_form(i) else {
            return false;
        };
        let id = form.id_text();
        let Some(st) = self.codex().item(i) else {
            return false;
        };
        match st.set() {
            SetStep::None => return false,
            SetStep::Typing(j) => {
                let index = Text::from_char_uppercase(index_char(*j));
                blocks.push(Block::Heading(Shown::made(if form.indices.contains(j) {
                    Text::fill(EN.c32_replace, &[index.as_str()])
                } else {
                    Text::fill(EN.c32_adding, &[index.as_str(), id.as_str()])
                })));
            }
            SetStep::Marking(marks) => {
                blocks.push(Block::Heading(Shown::made(Text::fill(
                    EN.c32_rotate_title,
                    &[id.as_str()],
                ))));
                blocks.push(Block::Heading(Shown::plain(EN.c32_rotate_mark)));
                for &(j, now) in marks {
                    blocks.push(Block::Heading(Shown::made(name(j))));
                    blocks.push(Block::Buttons(vec![
                        chosen_button(
                            EN.c32_held,
                            Press::SetMark(j, Mark::Held),
                            now == Mark::Held,
                        ),
                        chosen_button(
                            EN.c32_lost,
                            Press::SetMark(j, Mark::Lost),
                            now == Mark::Lost,
                        ),
                        chosen_button(
                            EN.c32_exposed,
                            Press::SetMark(j, Mark::Exposed),
                            now == Mark::Exposed,
                        ),
                    ]));
                }
                blocks.push(Block::Buttons(vec![button(
                    EN.item_action_continue,
                    Style::Filled,
                    Press::SetCounted,
                )]));
            }
            SetStep::Destroying { held, out } => {
                let all: Vec<usize> = held.iter().map(|&(j, _)| j).collect();
                let line = if out.is_empty() {
                    Text::fill(EN.c32_rotate_destroy_all, &[names(&all).as_str()])
                } else {
                    Text::fill(
                        EN.c32_rotate_destroy,
                        &[
                            names(&all).as_str(),
                            names(out).as_str(),
                            Text::num(form.need() as u64).as_str(),
                            Text::num(form.n() as u64).as_str(),
                        ],
                    )
                };
                blocks.push(Block::Caution(CautionModel {
                    text: Shown::made(line),
                    size: CautionSize::Body,
                }));
                let rows = held
                    .iter()
                    .map(|&(j, destroyed)| RowModel {
                        headline: Shown::made(name(j)),
                        supporting: if destroyed {
                            Shown::made(Text::fill(
                                EN.c32_destroyed,
                                &[Text::from_char_uppercase(index_char(j)).as_str()],
                            ))
                        } else {
                            Shown::plain(EN.c32_held)
                        },
                        trailing: None,
                        offered: if destroyed {
                            Offered::No
                        } else {
                            Offered::Yes(FlowPress::Own(Press::SetDestroyed(j)))
                        },
                        chosen: destroyed,
                        whole: false,
                        chevron: false,
                    })
                    .collect();
                blocks.push(Block::Rows(rows));
            }
        }
        blocks.push(Block::Buttons(vec![button(
            EN.c32_leave,
            Style::Outlined,
            Press::SetLeave,
        )]));
        true
    }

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
        if self.c32_set_blocks(i, &mut blocks) {
            return blocks;
        }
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
                match st.and_then(|s| s.note()) {
                    Some(Note::Full) => blocks.push(Block::Caution(CautionModel {
                        text: Shown::plain(EN.c32_set_full),
                        size: CautionSize::Body,
                    })),
                    Some(Note::NotEnough(maybe)) => blocks.push(Block::Caution(CautionModel {
                        text: Shown::made(Text::fill(
                            EN.c32_rotate_not_enough,
                            &[Text::num(*maybe as u64).as_str(), id.as_str()],
                        )),
                        size: CautionSize::Body,
                    })),
                    None => {}
                }
                blocks.push(Block::Buttons(vec![
                    button(EN.c32_add_a_share, Style::Outlined, Press::SetAdd),
                    button(EN.c32_rotate, Style::Outlined, Press::SetRotate),
                ]));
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
                if let Some(shown) = st.and_then(|s| s.shown()) {
                    blocks.push(Block::Field(FieldModel {
                        label: Some(Shown::plain(EN.codex32_string)),
                        text: Shown::secret(shown),
                        focused: false,
                        error: None,
                        offered: Offered::No,
                    }));
                }
                if st.is_some_and(|s| s.made(j).is_some()) {
                    let shown = st.is_some_and(|s| s.shown().is_some());
                    blocks.push(Block::Buttons(vec![
                        if shown {
                            button(EN.tip_hide, Style::Outlined, Press::HideString)
                        } else {
                            button(EN.tip_show, Style::Outlined, Press::ShowString(j))
                        },
                        button(EN.c32_scan_my_copy, Style::Outlined, Press::ScanCopy),
                    ]));
                }
                blocks.push(Block::Buttons(vec![
                    button(EN.item_action_continue, Style::Filled, Press::StringNext),
                    button(EN.codex32_skip, Style::Outlined, Press::StringSkip),
                    button(EN.c32_all_strings, Style::Outlined, Press::StringList),
                ]));
                if form.indices.contains(&j) && j != SECRET {
                    blocks.push(Block::Buttons(vec![ButtonModel {
                        label: Shown::made(Text::fill(
                            EN.c32_replace,
                            &[Text::from_char_uppercase(index_char(j)).as_str()],
                        )),
                        ..button(EN.c32_replace, Style::Outlined, Press::SetReplace(j))
                    }]));
                }
            }
        }
        blocks
    }
}
