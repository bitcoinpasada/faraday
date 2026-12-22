//! Explore's pages: the items of the model drawn from kit blocks. A control is drawn only where its
//! press does something.

use faraday_organisms::content::{Block, Content, EmptyModel};
use faraday_organisms::{
    AddressModel, BODY_M, ButtonModel, CautionModel, CautionSize, FieldModel, FlowText, Offered,
    ProgressLineModel, Shown, Style, TableColumn, TableModel, TableRow, Ui,
};
use faraday_templates::menu_page::draw_beside;

use super::ExplorePress;
use super::SCROLL;
use super::present::{Btn, ExploreModel, Item};
use crate::{Addresses, Press};

fn buttons(list: &[Btn]) -> Block<'_, Press> {
    Block::Buttons(
        list.iter()
            .map(|b| ButtonModel {
                label: Shown::plain(&b.label),
                style: if b.chosen {
                    Style::Filled
                } else {
                    Style::Outlined
                },
                offered: Offered::Yes(Press::Explore(b.press.clone())),
                chosen: b.chosen,
                icon: None,
            })
            .collect(),
    )
}

impl Addresses {
    /// Draws Explore's page.
    pub fn draw_explore(m: &ExploreModel<'_>, ui: &mut Ui<'_, Press>) {
        let mut blocks: Vec<Block<'_, Press>> = Vec::new();
        for item in &m.items {
            match item {
                Item::Heading(t) => blocks.push(Block::Heading(Shown::plain(*t))),
                Item::Para(t) => blocks.push(Block::Para(FlowText {
                    runs: vec![(Shown::plain(t), false)],
                    role: BODY_M,
                })),
                Item::Fact { label, value, mono } => blocks.push(Block::Fact {
                    label: Shown::plain(*label),
                    value: Shown::plain(value),
                    mono: *mono,
                }),
                Item::Secret { label, value } => blocks.push(Block::Fact {
                    label: Shown::plain(label),
                    value: Shown::secret(value.as_str()),
                    mono: true,
                }),
                Item::Field {
                    grouped,
                    label,
                    typed,
                    edit,
                    error,
                    press,
                } => {
                    let typing = faraday_organisms::Typing::Public(
                        faraday_organisms::PublicField::Address,
                    );
                    let keys = match press {
                        ExplorePress::QueryBox(_) => faraday_organisms::KeyFn::new(typing, |t| {
                            Press::Explore(ExplorePress::QueryKey(t))
                        })
                        .of(faraday_organisms::KeyKind::Address)
                        .placed(|p| {
                            Press::Explore(ExplorePress::QueryBox(
                                faraday_text_field::Press::placed(p.to, p.double, p.drag),
                            ))
                        }),
                        _ => faraday_organisms::KeyFn::new(typing, |t| {
                            Press::Explore(ExplorePress::PathKey(t))
                        })
                        .of(faraday_organisms::KeyKind::PathByHand)
                        .placed(|p| {
                            Press::Explore(ExplorePress::PathBox(
                                faraday_text_field::Press::placed(p.to, p.double, p.drag),
                            ))
                        }),
                    };
                    let model = FieldModel {
                        keys,
                        edit: Some(*edit),
                        label: Some(Shown::plain(*label)),
                        text: Shown::secret(typed),
                        focused: true,
                        error: error.as_ref().map(Shown::plain),
                        offered: Offered::Yes(Press::Explore(press.clone())),
                    };
                    blocks.push(if *grouped {
                        Block::AddressField(model)
                    } else {
                        Block::Field(model)
                    });
                }
                Item::Address { label, value, of } => blocks.push(Block::Address(
                    AddressModel {
                        label: Shown::plain(*label),
                        address: Shown::plain(value),
                        mark: None,
                    },
                    Offered::Yes(Press::Explore(ExplorePress::Code(*of))),
                )),
                Item::Found {
                    label,
                    address,
                    mark,
                } => blocks.push(Block::Address(
                    AddressModel {
                        label: Shown::made(label.clone()),
                        address: Shown::made(address.clone()),
                        mark: Some(*mark),
                    },
                    Offered::No,
                )),
                Item::Table { lines, none, .. } if lines.is_empty() => {
                    blocks.push(Block::Empty(EmptyModel {
                        line: Shown::plain(*none),
                        ways: Vec::new(),
                    }));
                }
                Item::Table { heads, lines, .. } => blocks.push(Block::Table(TableModel {
                    columns: vec![
                        TableColumn {
                            heading: Shown::plain(heads.0),
                            end: true,
                            mono: true,
                            muted: false,
                        },
                        TableColumn {
                            heading: Shown::plain(heads.1),
                            end: false,
                            mono: true,
                            muted: false,
                        },
                    ],
                    rows: lines
                        .iter()
                        .map(|l| TableRow {
                            cells: vec![Shown::plain(&l.index), Shown::plain(&l.address)],
                            offered: Offered::No,
                            action: Some(ButtonModel {
                                label: Shown::plain(l.label),
                                style: if l.open {
                                    Style::Filled
                                } else {
                                    Style::Outlined
                                },
                                offered: Offered::Yes(Press::Explore(l.press.clone())),
                                chosen: l.open,
                                icon: None,
                            }),
                        })
                        .collect(),
                })),
                Item::Buttons(list) => {
                    if !list.is_empty() {
                        blocks.push(buttons(list));
                    }
                }
                Item::Good(t) => blocks.push(Block::Good(CautionModel {
                    text: Shown::plain(t),
                    size: CautionSize::Label,
                })),
                Item::Progress(t, done) => blocks.push(Block::Progress(ProgressLineModel {
                    line: Shown::plain(t),
                    done: *done,
                })),
                Item::Lost(t) => blocks.push(Block::Lost(CautionModel {
                    text: Shown::plain(t),
                    size: CautionSize::Label,
                })),
            }
        }
        draw_beside(&m.panes, m.session.as_ref(), &Content(blocks), ui, SCROLL);
    }
}
