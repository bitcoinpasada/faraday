//! What codex32 error correction shows (`main`'s `codex32_correct/screen.rs`), from the
//! [`Correction`] a form holds: the tick, and the blocks that stand in place of the form's field
//! while a proposal or a refusal is up. Generic over what a press sends, so the form that holds
//! the correction names its own press for a [`Press`] (`to`). A screen reads the state and works
//! nothing out (A30).

use faraday_organisms::content::Block;
use faraday_organisms::{ButtonModel, CautionModel, CautionSize, Offered, Pressed, Shown, Style};
use faraday_strings::EN;
use faraday_text::Text;

use crate::correct::{BoxShown, Correction, Press, Step};

fn button<'s, A: Pressed>(
    label: &'static str,
    style: Style,
    on: bool,
    press: A,
) -> ButtonModel<'s, A> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: if on { Offered::Yes(press) } else { Offered::No },
        chosen: false,
        icon: None,
    }
}

fn warning<'s, A>(text: &'static str) -> Block<'s, A> {
    Block::Caution(CautionModel {
        text: Shown::plain(text),
        size: CautionSize::Body,
    })
}

/// The tick's row: **Suggest corrections**, ticked or not.
pub fn tick<'s, A: Pressed>(c: &Correction, to: impl Fn(Press) -> A) -> Block<'s, A> {
    Block::Buttons(vec![ButtonModel {
        label: Shown::plain(EN.codex32_correct_suggest),
        style: Style::Outlined,
        offered: Offered::Yes(to(Press::Tick)),
        chosen: c.on(),
        icon: None,
    }])
}

/// The line beside a key's fingerprint, worded by the caller: "Share entry corrected", or
/// "Share repairs unchecked".
pub fn mark_line<'s, A>(line: Shown<'s>) -> Block<'s, A> {
    Block::Caution(CautionModel {
        text: line,
        size: CautionSize::Body,
    })
}

/// The blocks in place of the form's field while the correction's screen is up; none while it is
/// not. `refusal` is the refusal's words, from [`crate::correction_words`].
pub fn blocks<'s, A: Pressed>(
    c: &Correction,
    refusal: Option<Shown<'s>>,
    to: impl Fn(Press) -> A,
) -> Vec<Block<'s, A>> {
    let check = |style| {
        button(
            EN.codex32_correct_check_boxes,
            style,
            true,
            to(Press::CheckBoxes),
        )
    };
    let mut out = Vec::new();
    if let Some(text) = refusal {
        out.push(Block::Lost(CautionModel {
            text,
            size: CautionSize::Body,
        }));
        out.push(Block::Buttons(vec![check(Style::Tonal)]));
        return out;
    }
    match c.step() {
        None => {}
        Some(Step::Caution) => {
            out.push(warning(EN.codex32_correct_assumes));
            out.push(Block::Buttons(vec![
                button(
                    EN.codex32_correct_continue,
                    Style::Filled,
                    true,
                    to(Press::Continue),
                ),
                check(Style::Text),
            ]));
        }
        Some(Step::FromChecksum) => {
            out.push(warning(EN.codex32_correct_from_checksum));
            out.push(Block::Buttons(vec![
                button(
                    EN.codex32_correct_take,
                    Style::Filled,
                    true,
                    to(Press::Take),
                ),
                check(Style::Text),
            ]));
        }
        Some(step @ (Step::Pairs | Step::Repairs)) => {
            proposal(&mut out, c, step == Step::Pairs, &to)
        }
        Some(Step::Retype) => retype(&mut out, c, &to),
    }
    out
}

/// "Possible correction" or the repairs to write on the paper: the page of pairs, and the ways
/// on, dimmed until every page was seen.
fn proposal<'s, A: Pressed>(
    out: &mut Vec<Block<'s, A>>,
    c: &Correction,
    pairs_step: bool,
    to: &impl Fn(Press) -> A,
) {
    out.push(Block::Heading(Shown::plain(if pairs_step {
        EN.codex32_correct_possible
    } else {
        EN.codex32_correct_repairs
    })));
    if c.assumes_the_rest() && pairs_step {
        out.push(warning(EN.codex32_correct_assumes));
    }
    for e in c.page_edits() {
        let (mut was, mut now) = ([0u8; 4], [0u8; 4]);
        out.push(Block::Fact {
            label: Shown::plain(EN.codex32_correct_possible),
            value: Shown::made(Text::fill(
                EN.codex32_correct_pair,
                &[
                    &Text::num(e.position() as u64),
                    char::from(e.was()).encode_utf8(&mut was),
                    char::from(e.now()).encode_utf8(&mut now),
                ],
            )),
            mono: true,
        });
    }
    if let Some((page, pages)) = c.page().filter(|&(_, pages)| pages > 1) {
        out.push(Block::Heading(Shown::made(Text::fill(
            EN.codex32_correct_page,
            &[&Text::num(page as u64 + 1), &Text::num(pages as u64)],
        ))));
        out.push(Block::Buttons(vec![
            button(
                EN.codex32_correct_previous,
                Style::Tonal,
                page > 0,
                to(Press::Previous),
            ),
            button(
                EN.codex32_correct_next,
                Style::Filled,
                page + 1 < pages,
                to(Press::Next),
            ),
        ]));
    }
    let seen = c.all_seen();
    let mut ways = Vec::new();
    if pairs_step {
        ways.push(button(
            EN.codex32_correct_mistyped,
            Style::Filled,
            seen,
            to(Press::Mistyped),
        ));
        ways.push(button(
            EN.codex32_correct_damaged,
            Style::Tonal,
            seen,
            to(Press::Damaged),
        ));
        if c.offers_unreadable() {
            ways.push(button(
                EN.codex32_correct_unreadable,
                Style::Tonal,
                seen,
                to(Press::Unreadable),
            ));
        }
    } else {
        ways.push(button(
            EN.codex32_correct_continue,
            Style::Filled,
            seen,
            to(Press::Continue),
        ));
    }
    ways.push(button(
        EN.codex32_correct_check_boxes,
        Style::Text,
        true,
        to(Press::CheckBoxes),
    ));
    out.push(Block::Buttons(ways));
}

/// The string's boxes as the re-entry shows them, one button a group of four: a character where a
/// box is locked or typed again, a dot where it waits. The group holding the caret is chosen; a
/// group with no box typed again is dimmed, since a press on it moves nothing.
fn groups<'s, A: Pressed>(c: &Correction, to: &impl Fn(Press) -> A) -> Vec<ButtonModel<'s, A>> {
    let mut out = Vec::new();
    let mut group = 0u8;
    let mut n = 1;
    while n <= c.len() {
        let mut label = String::new();
        let (mut open, mut caret) = (false, false);
        for k in n..(n + 4).min(c.len() + 1) {
            let shown = c.box_at(k);
            label.push(match shown {
                Some(BoxShown::Locked(ch) | BoxShown::Typed { ch, .. }) => char::from(ch),
                _ => '\u{b7}',
            });
            match shown {
                Some(BoxShown::Open { next }) => (open, caret) = (true, caret || next),
                Some(BoxShown::Typed { next, .. }) => (open, caret) = (true, caret || next),
                _ => {}
            }
        }
        out.push(ButtonModel {
            label: Shown::made(Text::of(&label)),
            style: Style::Outlined,
            offered: if open {
                Offered::Yes(to(Press::Group(group)))
            } else {
                Offered::No
            },
            chosen: caret,
            icon: None,
        });
        group += 1;
        n += 4;
    }
    out
}

/// The re-entry: the boxes, the count typed, the line where the last re-entry differed, and
/// **Check the boxes**.
fn retype<'s, A: Pressed>(out: &mut Vec<Block<'s, A>>, c: &Correction, to: &impl Fn(Press) -> A) {
    out.push(Block::Heading(Shown::plain(EN.codex32_correct_type_again)));
    out.push(Block::Buttons(groups(c, to)));
    let (typed, total) = c.retyped();
    out.push(Block::Heading(Shown::made(Text::fill(
        EN.codex32_correct_typed_of,
        &[&Text::num(typed as u64), &Text::num(total as u64)],
    ))));
    if c.differs() {
        out.push(Block::Lost(CautionModel {
            text: Shown::plain(EN.codex32_correct_differs),
            size: CautionSize::Body,
        }));
    }
    out.push(Block::Buttons(vec![button(
        EN.codex32_correct_check_boxes,
        Style::Tonal,
        true,
        to(Press::CheckBoxes),
    )]));
}
