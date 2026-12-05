//! Check an address: the field, the ways in under it, then the result card or what the page says
//! in its place. A control is drawn only where its press does something.

use faraday_organisms::content::{self, Block, Content};
use faraday_organisms::{
    AddressModel, BODY_M, ButtonModel, CautionModel, CautionSize, FieldModel, FlowText, Offered,
    PlainRef, RowModel, Shown, Style, Ui,
};
use faraday_templates::menu_page::page_span;
use faraday_templates::screen::page_room;

use crate::model::{Card, List};
use crate::{Addresses, Model, Press};

fn button<'s>(
    label: impl Into<PlainRef<'s>>,
    style: Style,
    press: Press,
) -> ButtonModel<'s, Press> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: Offered::Yes(press),
        chosen: false,
        icon: None,
    }
}

fn para<'s>(text: impl Into<PlainRef<'s>>) -> Block<'s, Press> {
    Block::Para(FlowText {
        runs: vec![(Shown::plain(text), false)],
        role: BODY_M,
    })
}

fn list<'a>(l: &'a List) -> Vec<Block<'a, Press>> {
    let mut blocks = vec![para(&l.count)];
    blocks.push(Block::Rows(
        l.rows
            .iter()
            .enumerate()
            .map(|(i, r)| RowModel {
                headline: Shown::plain(&r.address),
                supporting: Shown::plain(&r.line),
                trailing: None,
                offered: if r.opens {
                    Offered::Yes(Press::Row(i as u8))
                } else {
                    Offered::No
                },
                chosen: false,
                whole: true,
                chevron: r.opens,
            })
            .collect(),
    ));
    blocks
}

fn card<'a>(c: &'a Card) -> Vec<Block<'a, Press>> {
    let head = CautionModel {
        text: Shown::plain(&c.head),
        size: CautionSize::Label,
    };
    let mut blocks = vec![if c.found {
        Block::Good(head)
    } else {
        Block::Caution(head)
    }];
    for f in &c.facts {
        if f.address {
            for line in &f.lines {
                blocks.push(Block::Address(
                    AddressModel {
                        label: Shown::plain(f.label),
                        address: Shown::plain(line),
                    },
                    Offered::No,
                ));
            }
            continue;
        }
        for (i, line) in f.lines.iter().enumerate() {
            blocks.push(Block::Fact {
                label: Shown::plain(if i == 0 { f.label } else { "" }),
                value: Shown::plain(line),
                mono: f.mono,
            });
        }
    }
    blocks
}

impl faraday_present::Page for Addresses {
    type Press = Press;

    fn draw(m: &Model<'_>, ui: &mut Ui<'_, Press>) {
        let (cw, _) = page_room(ui);
        let (x, w) = page_span(ui.compact, 0.0, cw);
        let wd = &m.words;
        let mut blocks = vec![
            Block::Heading(Shown::plain(wd.title)),
            Block::Field(FieldModel {
                keys: faraday_organisms::KeyFn::root(),
                edit: Some(m.edit),
                label: Some(Shown::plain(wd.field)),
                text: Shown::secret(m.typed),
                focused: true,
                error: m.error.as_ref().map(Shown::plain),
                offered: Offered::Yes(Press::Field(faraday_text_field::Press::Field)),
            }),
        ];
        let mut ways = vec![button(wd.scan, Style::Filled, Press::Scan)];
        if m.can_paste {
            ways.push(button(wd.paste, Style::Outlined, Press::Paste));
        }
        blocks.push(Block::Buttons(ways));
        if m.empty {
            if m.files.is_empty() {
                blocks.push(para(wd.no_address));
            } else {
                blocks.push(Block::Heading(Shown::plain(wd.choose_file)));
            }
        } else if !m.files.is_empty() {
            blocks.push(Block::Heading(Shown::plain(wd.from_file)));
        }
        if !m.files.is_empty() {
            blocks.push(Block::Rows(
                m.files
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
        if m.load_first {
            blocks.push(para(wd.load_first));
        }
        if let Some(l) = &m.list {
            blocks.extend(list(l));
        }
        if let Some(c) = &m.card {
            blocks.extend(card(c));
            let mut ends: Vec<ButtonModel<'_, Press>> = c
                .looks
                .iter()
                .map(|(i, words)| button(words, Style::Filled, Press::LookTo(*i)))
                .collect();
            ends.extend(
                c.ways
                    .iter()
                    .map(|(way, words)| button(*words, Style::Filled, Press::Way(*way))),
            );
            if c.stoppable {
                ends.push(button(wd.stop, Style::Outlined, Press::Stop));
            }
            if !ends.is_empty() {
                blocks.push(Block::Buttons(ends));
            }
        }
        if m.list.is_some() || m.card.is_some() {
            let mut ends = Vec::new();
            if m.row_open {
                ends.push(button(wd.back, Style::Text, Press::Back));
            } else {
                ends.push(button(wd.another, Style::Outlined, Press::Another));
            }
            blocks.push(Block::Buttons(ends));
        }
        content::draw(&Content(blocks), ui, (x, 0.0, w));
    }
}
