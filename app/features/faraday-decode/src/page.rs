//! The Decode page: the landing (held transactions, the ways in, Type it's field) or a
//! transaction taken apart. A control is drawn only where its press does something.

use faraday_organisms::content::{self, Block, Content};
use faraday_organisms::{
    BODY_M, ButtonModel, CautionModel, CautionSize, FieldModel, FlowText, Offered, Role, RowModel,
    Shown, Style, Ui,
};
use faraday_templates::menu_page::page_span;
use faraday_templates::screen::page_room;

use crate::model::{Apart, Landing, Row, Tone};
use crate::{Decode, Model, Press};

fn button<'s>(label: &'static str, style: Style, press: Press) -> ButtonModel<'s, Press> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: Offered::Yes(press),
        chosen: false,
        icon: None,
    }
}

fn para<'s>(text: &'static str) -> Block<'s, Press> {
    Block::Para(FlowText {
        runs: vec![(Shown::plain(text), false)],
        role: BODY_M,
    })
}

fn line_row(l: &Row) -> RowModel<'_, Press> {
    RowModel {
        headline: Shown::plain(&l.head),
        supporting: Shown::plain(&l.under),
        trailing: l
            .amount
            .as_ref()
            .map(|a| (Shown::plain(a), Role::OnSurface.paint())),
        offered: Offered::No,
        chosen: false,
        whole: l.whole,
        chevron: false,
    }
}

fn landing<'a>(l: &'a Landing<'a>) -> Content<'a, Press> {
    let w = &l.words;
    let mut blocks = vec![Block::Heading(Shown::plain(w.heading))];
    match &l.typed {
        Some(t) => {
            blocks.push(Block::Field(FieldModel {
                keys: faraday_organisms::KeyFn::root(),
                edit: Some(t.edit),
                label: Some(Shown::plain(w.field)),
                text: Shown::secret(t.text),
                focused: true,
                error: l.why.as_ref().map(|(_, words)| Shown::plain(*words)),
                // The kit's offered field: the caret, and the end of the text in view.
                offered: Offered::Yes(Press::Field(faraday_text_field::Press::Field)),
            }));
            blocks.push(Block::Buttons(vec![
                button(w.next, Style::Filled, Press::Next),
                button(w.clear, Style::Outlined, Press::Clear),
            ]));
        }
        None => {
            if l.files.is_empty() {
                blocks.push(para(w.none_waiting));
            } else {
                blocks.push(Block::Heading(Shown::plain(w.choose)));
                blocks.push(Block::Rows(
                    l.files
                        .iter()
                        .map(|(id, name)| RowModel {
                            headline: Shown::plain(name),
                            supporting: Shown::plain(""),
                            trailing: None,
                            offered: Offered::Yes(Press::File(*id)),
                            chosen: false,
                            whole: false,
                            chevron: true,
                        })
                        .collect(),
                ));
            }
            blocks.push(Block::Buttons(vec![
                button(w.type_it, Style::Outlined, Press::TypeIt),
                button(w.scan, Style::Outlined, Press::Scan),
            ]));
        }
    }
    Content(blocks)
}

fn result<'a>(r: &'a Apart<'a>) -> Content<'a, Press> {
    let mut blocks = vec![Block::Heading(Shown::plain(r.words.heading))];
    blocks.push(Block::Fact {
        label: Shown::plain(r.words.source_label),
        value: Shown::plain(&r.source),
        mono: false,
    });
    for (label, value, mono) in &r.facts {
        blocks.push(Block::Fact {
            label: Shown::plain(*label),
            value: Shown::plain(value),
            mono: *mono,
        });
    }
    blocks.push(Block::Heading(Shown::plain(&r.inputs_heading)));
    blocks.push(Block::Rows(r.inputs.iter().map(line_row).collect()));
    blocks.push(Block::Heading(Shown::plain(&r.outputs_heading)));
    // An output's "whose" line stands under its row in the warning or good tone, where `main`
    // coloured it: the row's one trailing paint is the amount's.
    for o in &r.outputs {
        blocks.push(Block::Rows(vec![line_row(o)]));
        if let Some((words, tone)) = &o.whose {
            let line = CautionModel {
                text: Shown::plain(words),
                size: CautionSize::Label,
            };
            blocks.push(match tone {
                Tone::Ours => Block::Good(line),
                Tone::Away => Block::Caution(line),
            });
        }
    }
    blocks.push(Block::Buttons(vec![
        button(
            if r.words.hex_shown {
                r.words.hide_hex
            } else {
                r.words.show_hex
            },
            Style::Outlined,
            Press::Hex,
        ),
        button(r.words.another, Style::Outlined, Press::Another),
        button(r.words.back, Style::Text, Press::Back),
    ]));
    if let Some(hex) = r.hex {
        blocks.push(Block::Fact {
            label: Shown::plain(""),
            value: Shown::plain(hex),
            mono: true,
        });
    }
    Content(blocks)
}

impl faraday_present::Page for Decode {
    type Press = Press;

    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        let (cw, _) = page_room(ui);
        let (x, w) = page_span(ui.compact, 0.0, cw);
        let content = match model {
            Model::Landing(l) => landing(l),
            Model::Apart(r) => result(r),
        };
        content::draw(&content, ui, (x, 0.0, w));
    }
}
