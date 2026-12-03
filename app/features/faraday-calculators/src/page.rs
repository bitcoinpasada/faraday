//! The calculators' page: the calculators, the open one's field and ways in, and what it worked
//! out. A control is drawn only where its press does something.

use faraday_organisms::content::{self, Block, Content};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, FieldModel, Offered, RowModel, Shown, Style, Ui,
};
use faraday_templates::menu_page::page_span;
use faraday_templates::screen::page_room;

use faraday_text::Text;

use crate::model::Choice;
use crate::{Calculators, Card, Model, Press};

fn buttons<'a>(choices: &'a [Choice]) -> Block<'a, Press> {
    Block::Buttons(
        choices
            .iter()
            .map(|c| ButtonModel {
                label: Shown::plain(&c.label),
                style: Style::Outlined,
                offered: Offered::Yes(c.press.clone()),
                chosen: c.chosen,
                icon: None,
            })
            .collect(),
    )
}

/// Choices two to a row, so a small panel spends two rows on three and not a row on each.
fn pairs<'a>(b: &mut Vec<Block<'a, Press>>, choices: &'a [Choice]) {
    for pair in choices.chunks(2) {
        b.push(buttons(pair));
    }
}

fn button<'a>(label: &'static str, style: Style, press: Press) -> ButtonModel<'a, Press> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: Offered::Yes(press),
        chosen: false,
        icon: None,
    }
}

fn row<'a>(label: &'a Text, press: Press) -> RowModel<'a, Press> {
    RowModel {
        headline: Shown::plain(label),
        supporting: Shown::plain(""),
        trailing: None,
        offered: Offered::Yes(press),
        chosen: false,
        whole: false,
        chevron: true,
    }
}

fn content<'a>(m: &'a Model<'a>) -> Content<'a, Press> {
    // The page's title names the calculators; no heading of its own spends a row of a small panel.
    let mut b = Vec::new();
    // Units' unit row goes under its amount, so the amount, what is typed and its field are drawn
    // before the unit buttons push them off a small panel.
    let units = m.tool == crate::Tool::Units;
    if !units {
        pairs(&mut b, &m.modes);
    }
    if !m.amounts.is_empty() {
        // The amounts and the ways to add or drop one share rows, two to a row.
        let mut all: Vec<ButtonModel<'a, Press>> = m
            .amounts
            .iter()
            .map(|c| ButtonModel {
                label: Shown::plain(&c.label),
                style: Style::Outlined,
                offered: Offered::Yes(c.press.clone()),
                chosen: c.chosen,
                icon: None,
            })
            .collect();
        if m.can_add {
            all.push(button(
                m.words.add_amount,
                Style::Outlined,
                Press::AddAmount,
            ));
        }
        if let Some(p) = &m.remove {
            all.push(button(m.words.remove_amount, Style::Text, p.clone()));
        }
        while !all.is_empty() {
            let rest = all.split_off(all.len().min(2));
            b.push(Block::Buttons(std::mem::replace(&mut all, rest)));
        }
    }
    if !m.cards.is_empty() {
        b.push(buttons(&m.cards));
    }
    let on_input = m.tool == crate::Tool::Units || m.card == Card::Input;
    if on_input {
        b.push(Block::Field(FieldModel {
            keys: faraday_organisms::KeyFn::root(),
            edit: Some(m.field.edit),
            label: Some(Shown::plain(m.field.label)),
            text: Shown::secret(m.field.text),
            focused: true,
            error: None,
            offered: Offered::Yes(Press::Field(faraday_text_field::Press::Field)),
        }));
        let mut ways = vec![button(m.words.clear, Style::Outlined, Press::Clear)];
        if m.scan {
            ways.push(button(m.words.scan, Style::Outlined, Press::Scan));
        }
        b.push(Block::Buttons(ways));
        if units {
            pairs(&mut b, &m.modes);
        }
        if !m.files.is_empty() {
            b.push(Block::Rows(
                m.files
                    .iter()
                    .map(|(id, name)| row(name, Press::File(*id)))
                    .collect(),
            ));
        }
        if !m.file_keys.is_empty() {
            b.push(Block::Rows(
                m.file_keys
                    .iter()
                    .map(|(n, key)| row(key, Press::FileKey(*n)))
                    .collect(),
            ));
        }
    }
    if m.tool == crate::Tool::Units || m.card == Card::Result {
        if let Some(note) = &m.note {
            b.push(Block::Caution(CautionModel {
                text: Shown::plain(note),
                size: CautionSize::Label,
            }));
        }
        for l in &m.lines {
            b.push(Block::Fact {
                label: Shown::plain(&l.label),
                value: Shown::plain(&l.value),
                mono: l.mono,
            });
        }
        if let Some(take) = &m.take {
            b.push(Block::Buttons(vec![button(
                m.words.take,
                Style::Filled,
                take.clone(),
            )]));
        }
    }
    // The way to another calculator goes under the one open, two to a row: the open calculator's
    // field and what it worked out are drawn first, as a small panel has room for little else.
    pairs(&mut b, &m.tools);
    Content(b)
}

impl faraday_present::Page for Calculators {
    type Press = Press;

    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        let (cw, _) = page_room(ui);
        let (x, w) = page_span(ui.compact, 0.0, cw);
        content::draw(&content(model), ui, (x, 0.0, w));
    }
}
