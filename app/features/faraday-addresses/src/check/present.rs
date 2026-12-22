//! Check an address's cards for the flow container: the Address card's field, its ways in and the
//! held text files, and the Result card's answer or list. A control is drawn only where its press
//! does something.

use faraday_kernel::session::FileKind;
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{
    AddressModel, BODY_M, ButtonModel, CautionModel, CautionSize, FieldModel, FlowText, Offered,
    RowModel, Shown, Style,
};
use faraday_present::{ChoiceLine, FlowPress, PressOf, ShowFlow};
use faraday_strings::Strings;
use faraday_templates::flow::FlowModel;
use faraday_text::Text;

use super::update::CheckRefusal;
use super::{Check, CheckPress, CheckStep, Source};
use crate::list::Outcome;
use crate::model::Card;
use crate::present::{card, grouped, row_line, why_words};

/// What `present` works out for the screen: the step-flow template's model (04 §5).
pub type CheckModel<'s> = FlowModel<'s, PressOf<Check>>;

/// A press on a card: Check an address's own, under the flow's.
type Of = FlowPress<CheckStep, CheckPress>;

impl Worded for CheckRefusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match *self {}
    }
}

impl Refused for CheckRefusal {}

fn button<'s>(label: Shown<'s>, style: Style, press: CheckPress) -> ButtonModel<'s, Of> {
    ButtonModel {
        label,
        style,
        offered: Offered::Yes(FlowPress::Own(press)),
        chosen: false,
        icon: None,
    }
}

fn para<'s>(text: Shown<'s>) -> Block<'s, Of> {
    Block::Para(FlowText {
        runs: vec![(text, false)],
        role: BODY_M,
    })
}

/// The answer's card: found where, or the miss with its looks, the ways over and Stop.
fn answer_blocks(c: Card, s: &Strings) -> Vec<Block<'static, Of>> {
    let head = CautionModel {
        text: Shown::made(c.head),
        size: CautionSize::Label,
    };
    let mut blocks = vec![if c.found {
        Block::Good(head)
    } else {
        Block::Caution(head)
    }];
    for f in c.facts {
        if f.address {
            for line in f.lines {
                blocks.push(Block::Address(
                    AddressModel {
                        label: Shown::plain(f.label),
                        address: Shown::made(line),
                        mark: None,
                    },
                    Offered::No,
                ));
            }
            continue;
        }
        for (i, line) in f.lines.into_iter().enumerate() {
            blocks.push(Block::Fact {
                label: Shown::plain(if i == 0 { f.label } else { "" }),
                value: Shown::made(line),
                mono: f.mono,
            });
        }
    }
    let mut ends: Vec<ButtonModel<'static, Of>> = c
        .looks
        .into_iter()
        .map(|(i, words)| button(Shown::made(words), Style::Filled, CheckPress::LookTo(i)))
        .collect();
    ends.extend(
        c.ways
            .into_iter()
            .map(|(way, words)| button(Shown::plain(words), Style::Filled, CheckPress::Way(way))),
    );
    if c.stoppable {
        ends.push(button(
            Shown::plain(s.read_look_stop),
            Style::Outlined,
            CheckPress::Stop,
        ));
    }
    if !ends.is_empty() {
        blocks.push(Block::Buttons(ends));
    }
    blocks
}

impl Check {
    /// Why the text was not checked, or why a find's wallet was not made.
    fn error(&self, s: &Strings) -> Option<Text> {
        self.refusal().map(|w| why_words(s, w)).or_else(|| {
            self.make_why()
                .map(|w| crate::explore::present::make_words(s, w))
        })
    }

    /// The Address card: the field, Scan and Paste, then the held text files.
    fn address_card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Vec<Block<'s, Of>> {
        let s = show.strings();
        let (typed, edit) = crate::drawn::drawn(self);
        let mut blocks = vec![Block::AddressField(FieldModel {
            keys: faraday_organisms::KeyFn::new(
                faraday_organisms::Typing::Public(faraday_organisms::PublicField::Address),
                |t| FlowPress::Own(CheckPress::Key(t)),
            )
            .of(faraday_organisms::KeyKind::Address)
            .placed(|p| {
                FlowPress::Own(CheckPress::Field(faraday_text_field::Press::placed(
                    p.to, p.double, p.drag,
                )))
            }),
            edit: Some(edit),
            label: Some(Shown::plain(s.address_check_field)),
            text: Shown::secret(typed),
            focused: true,
            error: self.error(s).map(Shown::made),
            offered: Offered::Yes(FlowPress::Own(CheckPress::Field(
                faraday_text_field::Press::Field,
            ))),
        })];
        let mut ways = vec![button(
            Shown::plain(s.address_check_scan),
            Style::Filled,
            CheckPress::Scan,
        )];
        if view.facts.abilities.clipboard {
            ways.push(button(
                Shown::plain(s.scan_paste),
                Style::Outlined,
                CheckPress::Paste,
            ));
        }
        ways.extend(faraday_present::stick_way::files(
            view,
            show,
            FlowPress::Own(CheckPress::Files),
            FlowPress::Own(CheckPress::Stick),
        ));
        blocks.push(Block::Buttons(ways));
        let files: Vec<RowModel<'s, Of>> = view
            .session
            .inbox()
            .iter()
            .filter(|f| f.kind == FileKind::Text)
            .map(|f| RowModel {
                headline: Shown::plain(&f.name),
                supporting: Shown::plain(""),
                trailing: None,
                offered: Offered::Yes(FlowPress::Own(CheckPress::File(f.id))),
                chosen: false,
                whole: false,
                chevron: true,
            })
            .collect();
        let empty = self.field().is_empty();
        if empty && files.is_empty() {
            blocks.push(para(Shown::plain(s.address_check_no_address)));
        } else if !files.is_empty() {
            blocks.push(Block::Heading(Shown::plain(if empty {
                s.address_check_choose_file
            } else {
                s.address_check_file
            })));
            blocks.push(Block::Rows(files));
        }
        if self.load_first() {
            blocks.push(para(Shown::plain(s.address_check_load_first)));
        }
        blocks
    }

    /// The Result card: a file's list, or the answer of the address checked or of a row opened,
    /// then Back to the list or Check another.
    fn result_card(&self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'static, Of>> {
        let shown = self.list().and_then(|l| l.shown);
        let mut blocks = Vec::new();
        match (self.list(), shown) {
            (Some(l), None) => {
                blocks.push(para(Shown::made(Text::fill(
                    s.address_check_read_count,
                    &[
                        Text::num(l.rows.len() as u64).as_str(),
                        Text::num(l.total as u64).as_str(),
                    ],
                ))));
                blocks.push(Block::Rows(
                    l.rows
                        .iter()
                        .enumerate()
                        .map(|(i, r)| {
                            let (line, opens) = row_line(s, &r.outcome);
                            RowModel {
                                headline: Shown::made(grouped(r.address.as_str())),
                                supporting: Shown::made(line),
                                trailing: None,
                                offered: if opens {
                                    Offered::Yes(FlowPress::Own(CheckPress::Row(i as u8)))
                                } else {
                                    Offered::No
                                },
                                chosen: false,
                                whole: true,
                                chevron: opens,
                            }
                        })
                        .collect(),
                ));
            }
            (list, shown) => {
                let look = match (list, shown) {
                    (Some(l), Some(i)) => l.rows.get(i).and_then(|r| match &r.outcome {
                        Outcome::Checked(look) => Some(&**look),
                        Outcome::Unread(_) => None,
                    }),
                    _ => self.look(),
                };
                if let Some(look) = look {
                    blocks.extend(answer_blocks(card(s, look, view), s));
                }
            }
        }
        if let Some(e) = self.error(s) {
            blocks.push(Block::Refused(Shown::made(e)));
        }
        blocks.push(Block::Buttons(vec![if shown.is_some() {
            button(
                Shown::plain(s.decode_back_back),
                Style::Text,
                CheckPress::List,
            )
        } else {
            button(
                Shown::plain(s.decode_another),
                Style::Outlined,
                CheckPress::Another,
            )
        }]));
        blocks
    }
}

impl ShowFlow for Check {
    type Press = CheckPress;

    /// The Address goes on with Continue; the Result ends with Done.
    fn onward_label(&self, at: CheckStep, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        let s = show.strings();
        match at {
            CheckStep::Address => s.flow_continue,
            CheckStep::Result => s.flow_done,
        }
    }

    fn title(&self, step: CheckStep, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match step {
            CheckStep::Address => s.address_check_title,
            CheckStep::Result => s.address_check_result,
        })
    }

    fn choice(&self, a: &Source, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        ChoiceLine::plain(match a {
            Source::Typed => Line::Fixed(s.address_check_typed),
            Source::Scanned => Line::Fixed(s.address_check_scanned),
            Source::File(name) => Line::Filled(name.duplicate()),
        })
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, Of> {
        let s = show.strings();
        Content(match self.step() {
            CheckStep::Address => self.address_card(view, show),
            CheckStep::Result => self.result_card(view, s),
        })
    }
}
