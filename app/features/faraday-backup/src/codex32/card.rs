//! The codex32 item's card: the list of strings placed on paper, and the open string typed back.

use faraday_kernel::View;
use faraday_organisms::content::Block;
use faraday_organisms::qr_grid::{GridWords, QrGridModel, copy_block_name};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, FieldModel, Offered, RevealForm, RowModel, Shown, Style,
};
use faraday_plan::Item;
use faraday_plan::codex32::{SECRET, index_char};
use faraday_present::{FlowPress, refused};
use faraday_strings::EN;
use faraday_text::Text;

use super::copy::printed;
use super::rules::{Differs, Found, Mark};
use super::set::{Note, SetStep};
use crate::{BackUp, Own, Press, Step};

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
        Found::Differs(Differs::NotTheKeys) => Text::of(EN.c32_not_the_keys),
        Found::Differs(Differs::NotAString) => Text::of(EN.c32_scanned_not_string),
        Found::Differs(Differs::Destroyed(j)) => Text::fill(
            EN.c32_string_destroyed,
            &[
                Text::from_char_uppercase(index_char(j)).as_str(),
                id.as_str(),
            ],
        ),
    }
}

/// The route of the item's fields (the open string, a set action's strings, the new identifier):
/// each key typed reaches the item as its own press, and the on-screen keyboard is drawn from it
/// (04 §12.6.7). What is typed is a share, so the field is private.
fn string_keys() -> faraday_organisms::KeyFn<Press2> {
    faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, |t| {
        FlowPress::Own(Press::StringKey(t))
    })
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

/// A button of a press the one gate may refuse (03 Rule A10): drawn refused with the reason.
fn gated<'s>(
    label: &'static str,
    style: Style,
    press: Press,
    view: &View<'_>,
    other_order: bool,
) -> ButtonModel<'s, Press2> {
    let offered = match BackUp::c32_refusal(&Own::from(press.clone()), view, other_order) {
        None => Offered::Yes(FlowPress::Own(press.clone())),
        Some(r) => Offered::Refused(FlowPress::Own(press.clone()), refused(&r)),
    };
    ButtonModel {
        offered,
        ..button(label, style, press)
    }
}

fn names(list: &[usize]) -> Text {
    let mut out = Text::new();
    for (n, &j) in list.iter().enumerate() {
        if n > 0 {
            out.push_str(", ");
        }
        out.push(index_char(j).to_ascii_uppercase()); // public text: a char
    }
    out
}

fn chosen_button<'s>(label: &'static str, press: Press, chosen: bool) -> ButtonModel<'s, Press2> {
    ButtonModel {
        chosen,
        ..button(label, Style::Outlined, press)
    }
}

/// What a set action says, as a caution.
fn note_block<'s>(note: &Note, id: &Text) -> Block<'s, Press2> {
    let text = match note {
        Note::Full => Shown::plain(EN.c32_set_full),
        Note::NotEnough(maybe) => Shown::made(Text::fill(
            EN.c32_rotate_not_enough,
            &[Text::num(*maybe as u64).as_str(), id.as_str()],
        )),
        Note::PastLock => Shown::plain(EN.backup_flow_past_lock),
        Note::TypeMore(more) => Shown::made(Text::fill(
            EN.c32_set_type_more,
            &[Text::num(*more as u64).as_str()],
        )),
        Note::NotThisSeed => Shown::plain(EN.c32_set_not_this_seed),
        Note::Identifier => Shown::plain(EN.c32_set_identifier),
        Note::IdentifierOld => Shown::plain(EN.c32_set_identifier_old),
        Note::NoRandomness => Shown::plain(EN.no_randomness),
        Note::Said(line) => Shown::made(line.clone()),
    };
    Block::Caution(CautionModel {
        text,
        size: CautionSize::Body,
    })
}

impl BackUp {
    /// The blocks of the set action under way, or none.
    fn c32_set_blocks<'s>(
        &'s self,
        i: usize,
        view: &View<'_>,
        blocks: &mut Vec<Block<'s, Press2>>,
    ) -> bool {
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
                    Text::fill(EN.c32_replacing, &[index.as_str(), id.as_str()])
                } else {
                    Text::fill(EN.c32_adding, &[index.as_str(), id.as_str()])
                })));
                let held = st.all_held().len();
                blocks.push(Block::Heading(Shown::made(Text::fill(
                    EN.c32_typed_in,
                    &[
                        Text::num(held as u64).as_str(),
                        Text::num(form.need() as u64).as_str(),
                        id.as_str(),
                    ],
                ))));
                blocks.push(Block::Field(FieldModel {
                    keys: string_keys(),
                    edit: None,
                    label: Some(Shown::plain(EN.c32_type_from_paper)),
                    text: Shown::secret(st.typed()),
                    focused: true,
                    error: None,
                    offered: Offered::Yes(FlowPress::Own(Press::StringField)),
                }));
                if let Some(found) = st.found() {
                    let model = CautionModel {
                        text: Shown::made(found_text(found, &id)),
                        size: CautionSize::Body,
                    };
                    blocks.push(match found {
                        Found::Holds(_) => Block::Good(model),
                        Found::Differs(_) => Block::Caution(model),
                    });
                }
                if held >= form.need() {
                    blocks.push(Block::Buttons(vec![ButtonModel {
                        label: Shown::made(Text::fill(EN.c32_make_share, &[index.as_str()])),
                        ..gated(
                            EN.c32_make_share,
                            Style::Filled,
                            Press::SetMake,
                            view,
                            self.other_order(),
                        )
                    }]));
                }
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
            SetStep::Scheme(k, n) => {
                blocks.push(Block::Heading(Shown::made(Text::fill(
                    EN.c32_new_set_of,
                    &[id.as_str()],
                ))));
                for (label, value, fewer, more) in [
                    (EN.codex32_threshold, *k, Press::SetK(-1), Press::SetK(1)),
                    (EN.codex32_strings, *n, Press::SetN(-1), Press::SetN(1)),
                ] {
                    blocks.push(Block::Fact {
                        label: Shown::plain(label),
                        value: Shown::made(Text::of(Text::num(u64::from(value)).as_str())),
                        mono: false,
                    });
                    blocks.push(Block::Buttons(vec![
                        button(EN.restore_fewer, Style::Outlined, fewer),
                        button(EN.restore_more, Style::Outlined, more),
                    ]));
                }
                blocks.push(Block::Field(FieldModel {
                    keys: string_keys(),
                    edit: None,
                    label: Some(Shown::plain(EN.c32_new_identifier)),
                    text: Shown::secret(st.typed()),
                    focused: true,
                    error: None,
                    offered: Offered::Yes(FlowPress::Own(Press::StringField)),
                }));
                let label = if st.asked().is_some() {
                    EN.waiting_for_randomness
                } else {
                    EN.c32_make_new_set
                };
                blocks.push(Block::Buttons(vec![gated(
                    label,
                    Style::Filled,
                    Press::SetMake,
                    view,
                    self.other_order(),
                )]));
            }
        }
        if let Some(note) = st.note() {
            blocks.push(note_block(note, &id));
        }
        blocks.push(Block::Buttons(vec![button(
            EN.c32_leave,
            Style::Outlined,
            Press::SetLeave,
        )]));
        true
    }

    /// The blocks of seed `i`'s codex32 item: the list of its strings, or the open one.
    pub(crate) fn c32_blocks<'s>(
        &'s self,
        i: usize,
        item: Item,
        view: &View<'_>,
    ) -> Vec<Block<'s, Press2>> {
        let Some(form) = self.c32_form(i) else {
            return Vec::new();
        };
        let id = form.id_text();
        let st = self.codex().item(i);
        let checked = &self.marks().strings;
        let skipped = &self.marks().skipped;
        let mut blocks = Vec::new();
        if self.c32_set_blocks(i, view, &mut blocks) {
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
                if let Some(note) = st.and_then(|s| s.note()) {
                    blocks.push(note_block(note, &id));
                }
                // The set's actions are a split set's (`main` draws them for a threshold of 2 or
                // more).
                if form.k >= 2 || crate::brk("a_set_that_is_not_split_draws_no_set_actions") {
                    blocks.push(Block::Buttons(vec![
                        gated(
                            EN.c32_add_a_share,
                            Style::Outlined,
                            Press::SetAdd,
                            view,
                            self.other_order(),
                        ),
                        gated(
                            EN.c32_rotate,
                            Style::Outlined,
                            Press::SetRotate,
                            view,
                            self.other_order(),
                        ),
                    ]));
                }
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
                    keys: string_keys(),
                    edit: None,
                    label: Some(Shown::plain(EN.c32_type_from_paper)),
                    text: Shown::secret(typed),
                    focused: true,
                    error: None,
                    offered: Offered::Yes(FlowPress::Own(Press::StringField)),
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
                // The string made here, through the reveal part: the kit's mask while shut, the
                // string lent while it is open; its Codex32QR, once drawn, in its place.
                if st.is_some_and(|s| s.made(j).is_some()) {
                    let shown = self.codex().shown(i);
                    let drawn = st.and_then(|s| s.qr()).filter(|_| shown.is_some());
                    if shown.is_some_and(|s| s.len() == 48)
                        || crate::brk("a_codex32qr_to_copy_is_drawn_only_after_the_device_check")
                    {
                        blocks.push(Block::Buttons(vec![
                            chosen_button(EN.codex32_string, Press::Qr, drawn.is_none()),
                            chosen_button(EN.codex32_codex32qr, Press::Qr, drawn.is_some()),
                        ]));
                    }
                    let form = RevealForm::Button {
                        offered: Offered::Yes(FlowPress::Own(Press::ShowString(j))),
                        show: Shown::plain(EN.tip_show),
                        hide: Shown::plain(EN.tip_hide),
                    };
                    let label = Shown::plain(EN.codex32_string);
                    match (drawn, st) {
                        (Some(code), Some(st)) => {
                            let n = code.size();
                            let pin = st.block();
                            let name = if st.by_rows() {
                                Text::fill(EN.seed_grid_row, &[Text::num(pin as u64).as_str()])
                            } else {
                                Text::fill(
                                    EN.copy_grid_block,
                                    &[copy_block_name(pin, n, true).as_str()],
                                )
                            };
                            let grid = QrGridModel {
                                code,
                                printed: |x, y, _| printed(x, y),
                                lettered: true,
                                rows: st.by_rows(),
                                pin,
                                pick: |b| FlowPress::Own(Press::BlockAt(b)),
                                mode: |r| FlowPress::Own(Press::Rows(r)),
                                words: GridWords {
                                    blocks: Shown::plain(EN.copy_grid_blocks),
                                    rows: Shown::plain(EN.copy_grid_rows),
                                    printed: Shown::plain(EN.copy_grid_printed),
                                    draw: Shown::plain(EN.copy_grid_draw),
                                    previous: Shown::plain(EN.copy_grid_prev),
                                    next: Shown::plain(EN.copy_grid_next),
                                },
                                name: Shown::made(name),
                            };
                            blocks.extend(faraday_present::reveal::qr_block(
                                self.codex().reveal(),
                                (i, j),
                                label,
                                Some(grid),
                                form,
                            ));
                        }
                        _ => blocks.push(faraday_present::reveal::block(
                            self.codex().reveal(),
                            (i, j),
                            vec![(label, shown)],
                            true,
                            form,
                        )),
                    }
                    if self.c32_can_scan() {
                        blocks.push(Block::Buttons(vec![button(
                            EN.c32_scan_my_copy,
                            Style::Outlined,
                            Press::ScanCopy,
                        )]));
                    }
                }
                blocks.push(Block::Buttons(vec![
                    button(EN.codex32_skip, Style::Outlined, Press::StringSkip),
                    button(EN.c32_all_strings, Style::Outlined, Press::StringList),
                ]));
                if form.k >= 2 && form.indices.contains(&j) && j != SECRET {
                    blocks.push(Block::Buttons(vec![ButtonModel {
                        label: Shown::made(Text::fill(
                            EN.c32_replace,
                            &[Text::from_char_uppercase(index_char(j)).as_str()],
                        )),
                        ..gated(
                            EN.c32_replace,
                            Style::Outlined,
                            Press::SetReplace(j),
                            view,
                            self.other_order(),
                        )
                    }]));
                }
            }
        }
        blocks
    }
}
