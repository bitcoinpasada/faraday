//! The flow's cards as blocks (`main`'s `codex32/screen.rs`): each card's title and summary, and
//! the controls of the card that is open. A card draws what the model holds and works nothing
//! out (A30). The worksheet boxes, the dice pad and the panels are other files.

use faraday_organisms::content::Block;
use faraday_organisms::{
    BODY_M, ButtonModel, CautionModel, CautionSize, FieldModel, FlowText, Offered, Shown,
    StepperModel, Style,
};
use faraday_strings::EN;
use faraday_text::Text;

use crate::make::Make;
use crate::{CARDS, Card, Given, Press, Split, WAYS, Way};

/// A line of body text.
fn para<'s>(text: Shown<'s>) -> Block<'s, Press> {
    Block::Para(FlowText {
        runs: vec![(text, false)],
        role: BODY_M,
    })
}

fn button<'s>(
    label: &'static str,
    style: Style,
    chosen: bool,
    press: Press,
) -> ButtonModel<'s, Press> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: Offered::Yes(press),
        chosen,
        icon: None,
    }
}

/// A button that takes no press while `on` is false.
fn button_when<'s>(
    label: &'static str,
    style: Style,
    on: bool,
    press: Press,
) -> ButtonModel<'s, Press> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: if on { Offered::Yes(press) } else { Offered::No },
        chosen: false,
        icon: None,
    }
}

/// A count as text.
fn count(n: usize) -> Text {
    Text::formatted(format_args!("{n}"))
}

fn upper(i: u8) -> Text {
    Text::from_char_uppercase(char::from(i))
}

/// A card's title.
pub(crate) fn title(m: &Make, card: Card) -> Text {
    match card {
        Card::Scheme if m.given_kind() == Some(Given::Add) => Text::of(EN.c32r_index),
        Card::Scheme => Text::of(EN.codex32_scheme),
        Card::Identifier => Text::of(EN.codex32_identifier),
        Card::Entropy => Text::of(EN.codex32_entropy),
        Card::Enter => Text::of(EN.codex32_enter),
        Card::Sheets => Text::of(EN.codex32_worksheets),
        Card::Strings => strings_title(m),
        Card::Made => Text::of(EN.codex32_strings_made),
    }
}

/// "Share 2 of 5", or "Codex32" for the secret alone.
fn strings_title(m: &Make) -> Text {
    let (k, n) = m.k_n();
    if k == 0 {
        return Text::of(EN.codex32_codex32);
    }
    // A string made from strings typed in is named by its index: the others of the set are on
    // paper already.
    if m.open() == Some(Card::Strings) && m.given_kind().is_some() {
        let index = m
            .strings()
            .and_then(|s| s.get(m.at()))
            .and_then(|s| s.as_bytes().get(8).copied())
            .unwrap_or(b'?');
        return Text::fill(EN.codex32_share_x, &[&upper(index)]);
    }
    if m.open() == Some(Card::Strings) {
        Text::fill(
            EN.codex32_share_n_of,
            &[&Text::num((m.at() + 1) as u64), &Text::num(u64::from(n))],
        )
    } else {
        Text::of(EN.codex32_strings)
    }
}

/// The split's words: "2 of 3", or "None, the secret alone".
pub(crate) fn split_text(m: &Make) -> Text {
    match m.k_n() {
        (0, _) => Text::of(EN.codex32_split_alone),
        // Add a share does not know how many strings the set has.
        (k, _) if m.given_kind() == Some(Given::Add) => {
            Text::fill(EN.c32r_k_needed, &[&Text::num(u64::from(k))])
        }
        (k, n) => Text::fill(
            EN.codex32_k_of_n,
            &[&Text::num(u64::from(k)), &Text::num(u64::from(n))],
        ),
    }
}

fn way_name(w: Way) -> &'static str {
    match w {
        Way::Dice => EN.codex32_roll_dice,
        Way::Typed => EN.codex32_type_the_characters,
        Way::Shares => EN.c32r_type_shares_by_hand,
    }
}

fn split_name(s: Split) -> &'static str {
    match s {
        Split::TwoOfThree => EN.codex32_two_of_three,
        Split::ThreeOfFive => EN.codex32_three_of_five,
        Split::Other => EN.codex32_other,
        Split::Alone => EN.codex32_split_alone,
    }
}

/// What a card says it holds once done.
fn summary(m: &Make, card: Card) -> Text {
    if !m.is_done(card) {
        return Text::of(EN.keygen_not_yet);
    }
    match card {
        Card::Scheme if m.given_kind() == Some(Given::Add) => {
            Text::fill(EN.c32r_index_value, &[&upper(m.add_at())])
        }
        Card::Scheme => Text::fill(
            EN.codex32_scheme_summary,
            &[&count(m.length().chars()), &split_text(m)],
        ),
        Card::Identifier => m.identifier(),
        Card::Entropy => Text::of(way_name(m.way())),
        Card::Enter | Card::Sheets => Text::of(EN.codex32_done),
        Card::Strings => Text::fill(
            EN.codex32_strings_n,
            &[&Text::num(m.strings().map_or(0, <[_]>::len) as u64)],
        ),
        Card::Made => m
            .fingerprint()
            .map(|f| Text::formatted(format_args!("{}", faraday_bip::keys::Fingerprint(f))))
            .unwrap_or_default(),
    }
}

/// The cards of the flow in order: a set typed in has its first card and then the review on
/// (identifier, entropy and entry are in the strings).
pub(crate) fn cards(m: &Make) -> impl Iterator<Item = Card> + '_ {
    CARDS.into_iter().filter(|card| {
        m.given_kind().is_none() || !matches!(card, Card::Identifier | Card::Entropy | Card::Enter)
    })
}

/// Continue at a card's foot, where the card is ready to go on.
fn foot<'s>(m: &Make, out: &mut Vec<Block<'s, Press>>, note: Option<Shown<'s>>) {
    if let Some(note) = note {
        out.push(Block::Lost(CautionModel {
            text: note,
            size: CautionSize::Body,
        }));
    }
    out.push(Block::Buttons(vec![button_when(
        EN.keygen_continue,
        Style::Filled,
        m.next_ready(),
        Press::Next,
    )]));
}

/// A count between − and + (`docs/DESIGN.md` §4.2): `label`, the two presses, none while `on`
/// is false.
fn stepper<'s>(
    out: &mut Vec<Block<'s, Press>>,
    label: &'static str,
    value: u8,
    on: bool,
    (less, more): (Press, Press),
) {
    let offer = |press| if on { Offered::Yes(press) } else { Offered::No };
    out.push(Block::Stepper(StepperModel {
        label: Shown::plain(label),
        value: usize::from(value),
        minus: offer(less),
        plus: offer(more),
        tips: (EN.tip_decrease, EN.tip_increase),
    }));
}

/// The Scheme card: length and split, Other's steppers, the line for a threshold of 4 or more.
fn scheme<'s>(m: &Make, out: &mut Vec<Block<'s, Press>>, note: Option<Shown<'s>>) {
    if m.given_kind().is_some() {
        return given_first(m, out, note);
    }
    let fixed = m.fixed() || m.work().is_some();
    out.push(Block::Heading(Shown::plain(EN.codex32_length)));
    let len = m.length().chars();
    out.push(Block::Buttons(vec![
        button(
            EN.codex32_chars_48,
            Style::Outlined,
            len == 48,
            Press::Length(0),
        ),
        button(
            EN.codex32_chars_74,
            Style::Outlined,
            len == 74,
            Press::Length(1),
        ),
    ]));
    out.push(Block::Heading(Shown::plain(EN.codex32_split)));
    out.push(Block::Buttons(
        m.splits()
            .into_iter()
            .map(|(i, s)| {
                button(
                    split_name(s),
                    Style::Outlined,
                    m.split() == s,
                    Press::Split(i),
                )
            })
            .collect(),
    ));
    let (k, n) = m.k_n();
    if m.split() == Split::Other {
        stepper(
            out,
            EN.codex32_threshold,
            k,
            !fixed,
            (Press::K(-1), Press::K(1)),
        );
        stepper(
            out,
            EN.codex32_strings,
            n,
            !fixed,
            (Press::N(-1), Press::N(1)),
        );
    }
    if k >= 4 {
        out.push(para(Shown::made(Text::fill(
            EN.codex32_no_translation_sheet,
            &[&Text::num(u64::from(k))],
        ))));
    }
    foot(m, out, note);
}

/// The first card of a set typed in: the strings it is made from, then how many strings in all
/// (Make the rest) or the index (Add a share).
fn given_first<'s>(m: &Make, out: &mut Vec<Block<'s, Press>>, note: Option<Shown<'s>>) {
    let from: Vec<Text> = m
        .input_indices()
        .iter()
        .map(|&i| {
            if i == b's' {
                Text::of(EN.codex32_the_secret)
            } else {
                upper(i)
            }
        })
        .collect();
    out.push(Block::Fact {
        label: Shown::plain(EN.c32r_from),
        value: Shown::made(Text::joined(&from, ", ")),
        mono: false,
    });
    out.push(Block::Fact {
        label: Shown::plain(EN.codex32_length),
        value: Shown::made(count(m.length().chars())),
        mono: false,
    });
    let open = m.work().is_none();
    if m.given_kind() == Some(Given::Add) {
        out.push(Block::Fact {
            label: Shown::plain(EN.c32r_index),
            value: Shown::made(upper(m.add_at())),
            mono: true,
        });
        out.push(if m.add_at_taken() {
            Block::Lost(CautionModel {
                text: Shown::plain(EN.c32r_index_taken),
                size: CautionSize::Body,
            })
        } else {
            para(Shown::plain(EN.c32r_give_index))
        });
    } else {
        let (k, n) = m.k_n();
        out.push(Block::Fact {
            label: Shown::plain(EN.codex32_threshold),
            value: Shown::made(count(usize::from(k))),
            mono: false,
        });
        stepper(
            out,
            EN.codex32_strings,
            n,
            open,
            (Press::N(-1), Press::N(1)),
        );
    }
    foot(m, out, note);
}

/// The Identifier card: the four characters typed, and Suggest where it is offered.
fn identifier<'s>(m: &Make, out: &mut Vec<Block<'s, Press>>, note: Option<Shown<'s>>) {
    out.push(Block::Field(FieldModel {
        keys: faraday_organisms::KeyFn::root(faraday_organisms::Typing::Private),
        edit: None,
        label: Some(Shown::plain(EN.codex32_identifier)),
        text: Shown::made(m.identifier()),
        focused: m.work().is_none(),
        error: None,
        offered: Offered::No,
    }));
    if m.work().is_none() && m.suggest_draws() {
        out.push(Block::Buttons(vec![button(
            EN.codex32_suggest,
            Style::Tonal,
            false,
            Press::Suggest,
        )]));
    }
    foot(m, out, note);
}

/// The Entropy card: the ways to make the characters, and the five-dice roller's buttons where
/// it is offered.
fn entropy<'s>(m: &Make, out: &mut Vec<Block<'s, Press>>, note: Option<Shown<'s>>) {
    let ways = WAYS
        .iter()
        .enumerate()
        .map(|(i, &way)| {
            button(
                way_name(way),
                Style::Outlined,
                m.way() == way,
                Press::Way(u8::try_from(i).unwrap_or(0)),
            )
        })
        .collect();
    out.push(Block::Buttons(ways));
    if m.way() == Way::Dice {
        crate::dice_view::chooser(m, out);
    }
    foot(m, out, note);
}

/// The roller's Roll or Stop, and where it reaches, under the dice entry.
pub(crate) fn roller<'s>(m: &Make, out: &mut Vec<Block<'s, Press>>) {
    if !m.five_offered() {
        return;
    }
    let r = m.five();
    let mut items = vec![if r.rolling() {
        button(EN.roller_stop, Style::Tonal, false, Press::StopRoll)
    } else {
        button(EN.roller_roll, Style::Tonal, false, Press::Roll)
    }];
    for (i, reach) in faraday_dice::REACHES.iter().enumerate() {
        items.push(button(
            reach_name(*reach),
            Style::Outlined,
            r.reach() == *reach,
            Press::Reach(u8::try_from(i).unwrap_or(0)),
        ));
    }
    out.push(Block::Buttons(items));
}

/// The words of a reach (how far one click of Roll goes).
fn reach_name(r: faraday_dice::Reach) -> &'static str {
    match r {
        faraday_dice::Reach::Pass => EN.roller_reach_pass,
        faraday_dice::Reach::Character => EN.roller_reach_character,
        faraday_dice::Reach::Share => EN.roller_reach_share,
        faraday_dice::Reach::End => EN.roller_to_the_end,
    }
}

/// The flow as blocks: every card's title and summary, and under the open one its controls.
pub(crate) fn blocks<'s>(m: &'s Make, note: Option<Shown<'s>>) -> Vec<Block<'s, Press>> {
    let mut out = Vec::new();
    let mut note = note;
    for card in cards(m) {
        out.push(Block::Fact {
            label: Shown::made(title(m, card)),
            value: Shown::made(summary(m, card)),
            mono: matches!(card, Card::Identifier | Card::Made) && m.is_done(card),
        });
        out.push(Block::Buttons(vec![button(
            EN.codex32_done_button,
            Style::Text,
            m.open() == Some(card),
            Press::Card(card.index()),
        )]));
        if m.open() != Some(card) {
            continue;
        }
        let note = note.take();
        match card {
            Card::Scheme => scheme(m, &mut out, note),
            Card::Identifier => identifier(m, &mut out, note),
            Card::Entropy => entropy(m, &mut out, note),
            Card::Enter => {
                roller(m, &mut out);
                crate::body::enter(m, note, &mut out);
            }
            Card::Sheets => crate::body::sheets(m, note, &mut out),
            Card::Strings => crate::body::strings(m, note, &mut out),
            Card::Made => crate::body::made(m, note, &mut out),
        }
    }
    if !m.locked() {
        out.push(Block::Buttons(vec![button(
            EN.flow_cancel,
            Style::Outlined,
            true,
            Press::Cancel,
        )]));
    }
    out
}
