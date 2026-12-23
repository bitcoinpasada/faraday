//! The dice of Make codex32 shares as they are drawn (`main`'s `codex32/dice_screen.rs`, `docs/CODEX32.md`
//! §5.1, §6.4.2): the dice chooser on the Entropy card (how many faces, each die's colour), the
//! five dice as rows of words with the struck pairs, and the dice de-biasing sheet. A card draws
//! what the model holds and works nothing out (A30).

use faraday_entropy::booklet::{BOOKLET_DICE, BookletChar, TREE};
use faraday_organisms::content::{Block, Organism};
use faraday_organisms::dice_sheet::{DiceSheetModel, DiceWords, DieTrack};
use faraday_organisms::{ButtonModel, CautionModel, CautionSize, Offered, Shown, Style};
use faraday_present::reveal::or_masked;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::Press;
use crate::make::Make;
use crate::types::{DIE_SIZES, DieColour, DieRow};

/// What a hidden roll shows.
const DOT: &str = "\u{2022}";

/// A die's body and the ink of its numbers: the same in every theme, as dice are things on the
/// table, not the screen's colours.
fn paint(c: DieColour) -> ((u8, u8, u8), (u8, u8, u8)) {
    faraday_organisms::dice_sheet::die_paint(match c {
        DieColour::Red => 0,
        DieColour::Orange => 1,
        DieColour::Yellow => 2,
        DieColour::Green => 3,
        DieColour::Blue => 4,
        DieColour::Purple => 5,
        DieColour::White => 6,
        DieColour::Black => 7,
    })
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
fn die_line(d: &BookletChar, die: usize) -> Text {
    match (d.first(die), d.second(die)) {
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

/// What the rows of the dice say of the character in progress: the rolls and the bits, which make
/// a share's character and so are as secret as it. Worked out as a face goes in, and held with it.
#[derive(Default)]
pub(crate) struct DiceLines {
    /// Each die's line, empty where it has rolled nothing.
    dice: [SecretText; BOOKLET_DICE],
    /// Each struck pair's, in the order they were struck.
    struck: Vec<SecretText>,
}

impl DiceLines {
    /// The lines of the rolls `d` holds and of the struck pairs among `rows`. Cheap.
    pub(crate) fn of(d: &BookletChar, rows: &[DieRow]) -> DiceLines {
        DiceLines {
            dice: core::array::from_fn(|die| SecretText::of(&die_line(d, die))),
            struck: rows
                .iter()
                .filter(|r| r.bit().is_none())
                .map(|r| {
                    let n = |v: u8| Text::formatted(format_args!("{v}"));
                    SecretText::of(&struck_line(r, &n(r.first), &n(r.second)))
                })
                .collect(),
        }
    }
}

/// A struck pair's line, its two values as `first` and `second` give them.
fn struck_line(row: &DieRow, first: &Text, second: &Text) -> Text {
    Text::fill(
        EN.codex32_die_equal,
        &[
            &Text::formatted(format_args!("{}", usize::from(row.die) + 1)),
            first,
            second,
        ],
    )
}

/// The five dice as rows ("Die 3", then what it rolled) and the struck pairs under them; masked,
/// each value is a bullet.
pub(crate) fn rows<'s>(m: &'s Make, out: &mut Vec<Block<'s, Press>>) {
    let lines = m.dice_lines();
    for (die, line) in lines.dice.iter().enumerate() {
        let d = m.dice();
        let hidden = match (d.first(die), d.second(die)) {
            (None, _) => Some(Shown::plain("")),
            (Some(_), Some(_)) => m.masked().then(|| Shown::plain(EN.codex32_die_masked)),
            (Some(_), None) => m.masked().then(|| Shown::plain(DOT)),
        };
        let value = or_masked(hidden, line);
        out.push(Block::Fact {
            label: Shown::made(Text::fill(
                EN.codex32_die_n,
                &[&Text::formatted(format_args!("{}", die + 1))],
            )),
            value,
            mono: true,
        });
    }
    let struck = m.rows().iter().filter(|r| r.bit().is_none());
    for (row, line) in struck.zip(&lines.struck) {
        let hidden = m.masked().then(|| {
            let dot = Text::of(DOT);
            Shown::made(struck_line(row, &dot, &dot))
        });
        out.push(Block::Lost(CautionModel {
            text: or_masked(hidden, line),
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
        let b: Text = bits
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
                &Text::from_char(char::from(TREE[at])),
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
            mask: DOT,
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
