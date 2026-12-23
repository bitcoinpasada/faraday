//! What codex32 error correction shows (`main`'s `codex32_correct/screen.rs`), from the
//! [`Correction`] a form holds: the tick, the blocks that stand in place of the form's field while
//! a proposal or a refusal is up, and the words of a refusal and of the mark a corrected string
//! leaves. Every character of the string is drawn as a secret. Generic over what a press sends, so the form that holds
//! the correction names its own press for a [`Press`] (`to`). A screen reads the state and works
//! nothing out (A30).

use faraday_bip::codex32::{CORRECTION_BOUND, Refusal as Decoded};
use faraday_forms::Form;
use faraday_kernel::session::Mark;
use faraday_organisms::chart::LineModel;
use faraday_organisms::content::Block;
use faraday_organisms::keyboard::{KeyboardKind, key_bit};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, FieldModel, KeyFn, KeyKind, Offered, Pressed, Role,
    Shown, Style,
};
use faraday_strings::EN;
use faraday_text::Text;
use faraday_ways_in::correct::{BoxShown, Correction, Press, Step};

use crate::reveal::or_masked;

fn button<'s, A: Pressed>(
    label: &'static str,
    style: Style,
    on: bool,
    press: A,
) -> ButtonModel<'s, A> {
    let offered = if on { Offered::Yes(press) } else { Offered::No };
    ButtonModel::new(Shown::plain(label), style, offered)
}

fn warning<'s, A>(text: &'static str) -> Block<'s, A> {
    Block::Caution(CautionModel {
        text: Shown::plain(text),
        size: CautionSize::Body,
    })
}

/// The keyboard of a form's line: the codex32 form's own, with `?` while corrections are
/// suggested, else the one for any text.
#[must_use]
pub fn line_kind(c: &Correction, form: Form) -> KeyKind {
    match form {
        Form::Codex32 if c.takes_unreadable() => KeyKind::Codex32Unreadable,
        Form::Codex32 => KeyKind::Codex32,
        _ => KeyKind::Text,
    }
}

/// The tick's row: **Suggest corrections**, ticked or not.
pub fn tick<'s, A: Pressed>(c: &Correction, to: impl Fn(Press) -> A) -> Block<'s, A> {
    let tick = button(
        EN.codex32_correct_suggest,
        Style::Outlined,
        true,
        to(Press::Tick),
    );
    Block::Buttons(vec![tick.chosen(c.on())])
}

/// What a key's line says of a string of it that was corrected.
#[must_use]
pub fn mark_words(mark: Mark) -> &'static str {
    match mark {
        Mark::Corrected => EN.codex32_correct_entry_corrected,
        Mark::Repaired => EN.codex32_correct_repairs_unchecked,
    }
}

/// The line under a string that went in by a correction which left it unchecked: none for one
/// typed again from the paper.
#[must_use]
pub fn string_mark<'s, A>(mark: Mark) -> Option<Block<'s, A>> {
    (mark == Mark::Repaired).then(|| warning(EN.codex32_correct_repaired_not_checked))
}

/// Why no correction is proposed, and for too many unreadable boxes the bounds.
fn refusal_words(r: &Decoded, len: usize) -> Shown<'static> {
    match r {
        Decoded::Malformed(e) => Shown::made(Text::fill(
            EN.codex32_correct_malformed,
            &[&faraday_strings::bip::codex32_error(e)],
        )),
        Decoded::HeaderFixed => Shown::plain(EN.codex32_correct_header_fixed),
        Decoded::TooManyUnreadable => Shown::made(Text::fill(
            EN.codex32_correct_too_many_unreadable,
            &[
                &Text::num(CORRECTION_BOUND as u64),
                &Text::num(Correction::run_bound(len) as u64),
            ],
        )),
        Decoded::NotFound => Shown::plain(EN.codex32_correct_not_found),
        Decoded::NotAString(e) => Shown::made(Text::fill(
            EN.codex32_correct_not_a_string,
            &[&faraday_strings::bip::codex32_error(e)],
        )),
    }
}

/// The line of a wallet's key held here: [`mark_words`], in the caution tone where nothing read
/// the boxes.
#[must_use]
pub fn mark_label<A>(mark: Mark) -> LineModel<'static, A> {
    let tone = match mark {
        Mark::Corrected => Role::OnSurfaceVariant,
        Mark::Repaired => Role::Warning,
    };
    LineModel::label(Shown::plain(mark_words(mark)), tone)
}

/// The line beside a key's fingerprint: [`mark_words`].
#[must_use]
pub fn mark_line<'s, A>(mark: Mark) -> Block<'s, A> {
    warning(mark_words(mark))
}

/// The blocks in place of the form's field while the correction's screen is up; none while it is
/// not. The re-entry's keys come by `keys`, the form's own private route, and `field` is the press
/// that gives them back to it.
pub fn blocks<'s, A: Pressed>(
    c: &'s Correction,
    to: impl Fn(Press) -> A,
    (keys, field): (KeyFn<A>, Offered<A>),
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
    if let Some((why, len)) = c.refusal() {
        out.push(Block::Lost(CautionModel {
            text: refusal_words(&why, len),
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
        Some(Step::Retype) => retype(&mut out, c, &to, (keys, field)),
    }
    out
}

/// "Possible correction" or the repairs to write on the paper: the page of pairs, and the ways
/// on, dimmed until every page was seen.
fn proposal<'s, A: Pressed>(
    out: &mut Vec<Block<'s, A>>,
    c: &'s Correction,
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
    for (e, line) in c.page_edits().iter().zip(c.page_lines()) {
        out.push(Block::Fact {
            label: Shown::made(Text::fill(
                EN.codex32_box,
                &[&Text::num(e.position() as u64)],
            )),
            value: or_masked(None, line.as_str()),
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
fn groups<'s, A: Pressed>(c: &'s Correction, to: &impl Fn(Press) -> A) -> Vec<ButtonModel<'s, A>> {
    let group = |(g, line): (u8, &'s faraday_text::secret::SecretText)| {
        let from = usize::from(g) * 4 + 1;
        let (mut open, mut caret) = (false, false);
        for n in from..from + 4 {
            if let Some(BoxShown::Open { next } | BoxShown::Typed { next, .. }) = c.box_at(n) {
                (open, caret) = (true, caret || next);
            }
        }
        let offered = if open {
            Offered::Yes(to(Press::Group(g)))
        } else {
            Offered::No
        };
        ButtonModel::new(or_masked(None, line.as_str()), Style::Outlined, offered).chosen(caret)
    };
    (0u8..).zip(c.group_lines()).map(group).collect()
}

/// The re-entry: the string's boxes, the field its keys go to with the boxes typed again, the
/// count typed, the line where the last re-entry differed, and **Check the boxes**.
fn retype<'s, A: Pressed>(
    out: &mut Vec<Block<'s, A>>,
    c: &'s Correction,
    to: &impl Fn(Press) -> A,
    (keys, field): (KeyFn<A>, Offered<A>),
) {
    out.push(Block::Buttons(groups(c, to)));
    out.push(Block::Field(FieldModel {
        // Every box but those of `ms1`, which is never changed.
        keys: keys
            .of(KeyKind::Codex32)
            .live(!key_bit(KeyboardKind::Codex32, '1')),
        edit: None,
        label: Some(Shown::plain(EN.codex32_correct_type_again)),
        text: or_masked(None, c.typed_line().unwrap_or_default()),
        focused: true,
        error: None,
        offered: field,
    }));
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
