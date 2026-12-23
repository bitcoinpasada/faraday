//! What **Check a string** shows (`docs/CODEX32.md` §8.3; `main`'s `codex32_found` and
//! `check_sheet`), from the [`Checking`] a form holds: whether the checksum holds, what the string
//! is, whether it is of the set typed in, and its worksheet's final row or the whole sheet. Generic
//! over what a press sends, as [`crate::correction`] is. A screen works nothing out (A30).

use faraday_keys::{Reveal, StringCheck};
use faraday_organisms::content::{Block, Organism};
use faraday_organisms::worksheet::{Paper, WorksheetModel};
use faraday_organisms::{ButtonModel, CautionModel, CautionSize, Offered, Pressed, Shown, Style};
use faraday_port::values::Anchor;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_ways_in::check::{Checking, Found, Is, Press};
use faraday_ways_in::share_letter;

use crate::worksheet::char_of;

/// **Check a string**, or the way back to adding strings.
pub fn button<'s, A>(c: &Checking, offered: Offered<A>) -> ButtonModel<'s, A> {
    let label = if c.on() {
        EN.codex32_form_back_to_adding
    } else {
        EN.codex32_form_check_a_string
    };
    ButtonModel::new(Shown::plain(label), Style::Text, offered)
}

/// What the last string checked is, with its worksheet panned in the view `region`; nothing before
/// one is checked.
pub fn found<'s, A: Pressed>(
    c: &'s Checking,
    region: Anchor,
    to: impl Fn(Press) -> A,
) -> Vec<Block<'s, A>> {
    let Some(found) = c.found() else {
        return Vec::new();
    };
    let mut out = head(found);
    if let Some((check, whole)) = c.sheet() {
        sheet(check, whole, region, &mut out);
        let label = if whole {
            EN.c32r_final_row_only
        } else {
            EN.c32r_show_worksheet
        };
        out.push(Block::Buttons(vec![ButtonModel::new(
            Shown::plain(label),
            Style::Text,
            Offered::Yes(to(Press::Sheet)),
        )]));
    }
    out
}

fn line<'s>(text: &'static str) -> CautionModel<'s> {
    CautionModel {
        text: Shown::plain(text),
        size: CautionSize::Body,
    }
}

/// The checksum, what the string is, and what goes with it.
fn head<'s, A>(found: &Found) -> Vec<Block<'s, A>> {
    let what = |t| Block::Heading(Shown::made(t));
    let (index, identifier, threshold) = match found.is {
        Is::Fails { index } => {
            let name = match index {
                Some(b's') | None => Text::of(EN.codex32_form_secret_fails),
                Some(i) => Text::fill(EN.codex32_form_share_fails, &[&letter(i)]),
            };
            return vec![Block::Lost(line(EN.codex32_form_fails)), what(name)];
        }
        Is::Holds {
            index,
            identifier,
            threshold,
        } => (index, Text::from_utf8_lossy(&identifier), threshold),
    };
    let mut out = vec![
        Block::Good(line(EN.codex32_form_holds)),
        what(if index == b's' {
            Text::fill(EN.codex32_form_checked_secret, &[&identifier])
        } else {
            Text::fill(
                EN.codex32_form_checked_share,
                &[
                    &letter(index),
                    &identifier,
                    &Text::num(u64::from(threshold)),
                ],
            )
        }),
    ];
    match found.of_the_set {
        Some(true) => out.push(Block::Good(line(EN.codex32_form_of_the_set))),
        Some(false) => out.push(Block::Lost(line(EN.codex32_form_not_of_the_set))),
        None => {}
    }
    if found.in_vaults > 0 {
        let n = Text::num(found.in_vaults as u64);
        out.push(what(Text::fill(EN.c32r_in_vaults, &[&n])));
    }
    out.extend(found.mark.and_then(crate::correction::string_mark));
    out
}

fn letter(index: u8) -> Text {
    Text::formatted(format_args!("{}", share_letter(index)))
}

/// The final row, or with `whole` every row, and the first box where the final row differs. Its
/// cells open nothing.
fn sheet<'s, A>(check: &'s StringCheck, whole: bool, region: Anchor, out: &mut Vec<Block<'s, A>>) {
    let Some(sh) = check.worksheet(Reveal::PaperForm) else {
        return;
    };
    out.push(Block::Part(Organism::Worksheet(WorksheetModel {
        paper: Paper {
            chars: sh.chars(),
            len: sh.checksum_len(),
            steps: sh.steps(),
            last_data: sh.last_data_box(),
            hrp: sh.hrp_row(),
            target: sh.target(),
            sum_box: Box::new(move |j| sh.sum_box(j)),
            width: Box::new(move |j| sh.step_width(j)),
            symbol: Box::new(move |b| sh.symbol(b)),
            sum: Box::new(move |j, i| sh.sum_cell(j, i)),
            lookup: Box::new(move |j, i| sh.lookup_cell(j, i)),
        },
        region,
        char_of,
        fit: None,
        cap: None,
        whole: true,
        follow: false,
        front: None,
        hide: false,
        only_final: !whole,
        sheet: 0,
        press: None,
    })));
    if let Some(i) = sh.first_difference() {
        let at = Text::num((sh.sum_box(sh.steps()) + i) as u64);
        out.push(Block::Lost(CautionModel {
            text: Shown::made(Text::fill(EN.c32r_final_differs, &[&at])),
            size: CautionSize::Body,
        }));
    }
}
