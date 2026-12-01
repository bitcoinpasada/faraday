//! The dice of Make codex32 shares as they are drawn (`main`'s `codex32/dice_screen.rs`, `docs/CODEX32.md`
//! §5.1, §6.4.2): the dice chooser on the Entropy card (how many faces, each die's colour), the
//! five dice as rows of words with the struck pairs, and the dice de-biasing sheet. A card draws
//! what the model holds and works nothing out (A30).

use faraday_entropy::booklet::{BOOKLET_DICE, TREE};
use faraday_organisms::content::{Block, Organism};
use faraday_organisms::dice_sheet::{DiceSheetModel, DiceWords, DieTrack};
use faraday_organisms::{ButtonModel, CautionModel, CautionSize, Offered, Shown, Style};
use faraday_strings::EN;
use faraday_text::Text;

use crate::Press;
use crate::make::Make;
use crate::types::{DIE_SIZES, DieColour};

/// What a hidden roll shows.
const MASK: &str = "\u{2022}";

/// A die's body and the ink of its numbers: the same in every theme, as dice are things on the
/// table, not the screen's colours.
fn paint(c: DieColour) -> ((u8, u8, u8), (u8, u8, u8)) {
    let light = (0xff, 0xff, 0xff);
    let dark = (0x14, 0x14, 0x14);
    match c {
        DieColour::Red => ((0xc6, 0x28, 0x28), light),
        DieColour::Orange => ((0xef, 0x6c, 0x00), dark),
        DieColour::Yellow => ((0xfb, 0xc0, 0x2d), dark),
        DieColour::Green => ((0x2e, 0x7d, 0x32), light),
        DieColour::Blue => ((0x15, 0x65, 0xc0), light),
        DieColour::Purple => ((0x6a, 0x1b, 0x9a), light),
        DieColour::White => ((0xf7, 0xf7, 0xf7), dark),
        DieColour::Black => ((0x21, 0x21, 0x21), light),
    }
}

/// A colour's name.
fn colour_name(c: DieColour) -> &'static str {
    match c {
        DieColour::Red => EN.codex32_colour_red,
        DieColour::Orange => EN.codex32_colour_orange,
        DieColour::Yellow => EN.codex32_colour_yellow,
        DieColour::Green => EN.codex32_colour_green,
        DieColour::Blue => EN.codex32_colour_blue,
        DieColour::Purple => EN.codex32_colour_purple,
        DieColour::White => EN.codex32_colour_white,
        DieColour::Black => EN.codex32_colour_black,
    }
}

fn label<'s>(text: &'static str) -> Block<'s, Press> {
    Block::Heading(Shown::plain(text))
}

/// The dice the person rolls, under Roll dice: their faces, d4 to d20, and a button per die
/// naming its colour, which a press steps to the next. Refused once a character is in progress.
pub(crate) fn chooser<'s>(m: &Make, out: &mut Vec<Block<'s, Press>>) {
    let on = m.dice_changeable();
    let choice = m.dice_choice();
    out.push(label(EN.codex32_dice));
    out.push(Block::Buttons(
        DIE_SIZES
            .iter()
            .enumerate()
            .map(|(i, &n)| ButtonModel {
                label: Shown::made(Text::formatted(format_args!("d{n}"))),
                style: Style::Outlined,
                offered: if on {
                    Offered::Yes(Press::Faces(u8::try_from(i).unwrap_or(0)))
                } else {
                    Offered::No
                },
                chosen: choice.faces == n,
                icon: None,
            })
            .collect(),
    ));
    out.push(label(EN.codex32_die_colours));
    out.push(Block::Buttons(
        choice
            .colours
            .iter()
            .enumerate()
            .map(|(d, &c)| ButtonModel {
                label: Shown::made(Text::fill(
                    EN.codex32_die_colour,
                    &[
                        &Text::formatted(format_args!("{}", d + 1)),
                        &Text::of(colour_name(c)),
                    ],
                )),
                style: Style::Outlined,
                offered: if on {
                    Offered::Yes(Press::Colour(u8::try_from(d).unwrap_or(0)))
                } else {
                    Offered::No
                },
                chosen: false,
                icon: None,
            })
            .collect(),
    ));
}

/// The line a die's row reads: "4 then 2 · lower · 0", the first value alone, or nothing.
fn die_line(m: &Make, die: usize) -> Text {
    let d = m.dice();
    match (d.first(die), d.second(die)) {
        (Some(_), Some(_)) if m.masked() => Text::of(EN.codex32_die_masked),
        (Some(_), None) if m.masked() => Text::of(MASK),
        (Some(f), Some(s)) => {
            let bit = faraday_entropy::booklet::bit(f, s);
            Text::fill(
                EN.codex32_die_then,
                &[
                    &Text::formatted(format_args!("{f}")),
                    &Text::formatted(format_args!("{s}")),
                    &Text::of(if bit == Some(0) {
                        EN.codex32_lower
                    } else {
                        EN.codex32_higher
                    }),
                    &Text::formatted(format_args!("{}", bit.unwrap_or(0))),
                ],
            )
        }
        (Some(f), None) => Text::formatted(format_args!("{f}")),
        _ => Text::of(""),
    }
}

/// The five dice as rows ("Die 3", then what it rolled) and the struck pairs under them.
pub(crate) fn rows<'s>(m: &Make, out: &mut Vec<Block<'s, Press>>) {
    for die in 0..BOOKLET_DICE {
        out.push(Block::Fact {
            label: Shown::made(Text::fill(
                EN.codex32_die_n,
                &[&Text::formatted(format_args!("{}", die + 1))],
            )),
            value: Shown::made(die_line(m, die)),
            mono: true,
        });
    }
    for row in m.rows().iter().filter(|r| r.bit().is_none()) {
        let (f, s) = if m.masked() {
            (Text::of(MASK), Text::of(MASK))
        } else {
            (
                Text::formatted(format_args!("{}", row.first)),
                Text::formatted(format_args!("{}", row.second)),
            )
        };
        out.push(Block::Lost(CautionModel {
            text: Shown::made(Text::fill(
                EN.codex32_die_equal,
                &[
                    &Text::formatted(format_args!("{}", usize::from(row.die) + 1)),
                    &f,
                    &s,
                ],
            )),
            size: CautionSize::Body,
        }));
    }
}

/// The dice de-biasing sheet under its head row: the tree with the path of the bits known, and
/// the five tracks.
pub(crate) fn sheet<'s>(m: &'s Make, unit: Option<f32>, out: &mut Vec<Block<'s, Press>>) {
    let choice = m.dice_choice();
    let d = m.dice();
    let dice: Vec<DieTrack> = (0..BOOKLET_DICE)
        .map(|die| {
            let (body, ink) = paint(choice.colours[die]);
            DieTrack {
                name: Text::fill(
                    EN.codex32_die_n,
                    &[&Text::formatted(format_args!("{}", die + 1))],
                ),
                body,
                ink,
                first: d.first(die),
                second: d.second(die),
                bit: d.die_bit(die).flatten(),
            }
        })
        .collect();
    let bits: Vec<Option<u8>> = dice.iter().map(|t| t.bit).collect();
    let path_line = (!m.masked() && bits.iter().all(Option::is_some)).then(|| {
        let b: String = bits
            .iter()
            .map(|b| char::from(b'0' + b.unwrap_or(0)))
            .collect();
        let at = bits
            .iter()
            .fold(0usize, |a, b| a * 2 + usize::from(b.unwrap_or(0)));
        Text::fill(
            EN.codex32_path_leaf,
            &[
                &Text::of(&b),
                &Text::formatted(format_args!("{at}")),
                &Text::of(&char::from(TREE[at]).to_string()),
            ],
        )
    });
    out.push(Block::Part(Organism::DiceSheet(DiceSheetModel {
        words: DiceWords {
            head: EN.codex32_dice_sheet,
            tracks: EN.codex32_die_tracks,
            free: EN.codex32_free_space,
            pads: EN.codex32_die_pads,
            pads_large: EN.codex32_die_pads_large,
            mask: MASK,
        },
        open: m.dice_sheet_open(),
        toggle: Press::DiceSheet,
        faces: choice.faces,
        dice,
        leaves: &TREE,
        masked: m.masked(),
        path_line,
        unit,
    })));
}
