//! The key-making part's drawing (04 §12.6, K22): the ways list, the entry pad of the way chosen
//! with its count, note and Undo and Clear. New key and Make a new wallet's Keys card both draw a
//! key's making through these, so neither builds a pad of its own.

use faraday_key_making::{Note, Press, State, WAYS, Way};
use faraday_organisms::content::Block;
use faraday_organisms::{ButtonModel, ChoiceModel, Offered, OptionRow, Shown, Style};
use faraday_strings::Strings;
use faraday_text::Text;

/// A way's name, as the ways list and a chip say it.
#[must_use]
pub fn way_name(s: &'static Strings, way: Way) -> Text {
    match way {
        Way::DiceWords => Text::of(s.keygen_words_chosen),
        Way::DiceFlips => Text::fill(s.keygen_flip_mode, &[s.create_source_dice]),
        Way::Coins => Text::of(s.create_source_coins),
        Way::DiceHashed => Text::of(s.dice_procedure_hashed),
        Way::DiceSixAsZero => Text::of(s.dice_procedure_six_as_zero),
        Way::Hex => Text::of(s.create_source_hex),
        Way::Cards => Text::of(s.create_source_cards),
        Way::Device => Text::of(s.create_source_device),
    }
}

/// The line a note of the making says under the pad.
#[must_use]
pub fn note_line(s: &'static Strings, note: Note) -> Text {
    match note {
        Note::DieHasSix => Text::of(s.keygen_a_die_has_six),
        Note::NoMoreNeeded => Text::of(s.keygen_no_more_are),
        Note::CardAlreadyDrawn => Text::of(s.keygen_card_already_drawn),
        Note::EntryCount { have, need } => Text::fill(
            s.keygen_entry_count,
            &[&Text::num(have as u64), &Text::num(need as u64)],
        ),
        Note::NoRandomness => Text::of(s.keygen_not_yet),
    }
}

/// Every way of the making as a list of rows, the one chosen ticked; a press sends `to(way)`.
/// The list takes no press once the key is added.
pub fn ways<'s, A>(making: &State, s: &'static Strings, to: impl Fn(Press) -> A) -> Block<'s, A> {
    let rows = WAYS
        .iter()
        .map(|&way| OptionRow {
            name: Shown::made(way_name(s, way)),
            line: Shown::plain(""),
            on: way == making.way(),
            press: to(Press::Way(way.index())),
            tip: None,
        })
        .collect();
    Block::Choose(ChoiceModel {
        rows,
        more: None,
        enabled: !making.locked(),
    })
}

/// The entry pad of the way chosen: the count of entries, the pad's keys (a die's six faces, a
/// coin's two sides, a card's ranks and suits, the sixteen hex digits, or this device's
/// generator), the making's note and Undo and Clear. `offered` gates each press as the screen's
/// own gate does.
pub fn pad<'s, A>(
    making: &State,
    s: &'static Strings,
    offered: &dyn Fn(Press) -> Offered<A>,
) -> Vec<Block<'s, A>> {
    let (have, need) = making.progress();
    let mut blocks = vec![Block::Fact {
        label: Shown::plain(s.keygen_entries),
        value: Shown::made(Text::fill(
            s.keygen_entry_count,
            &[&Text::num(have as u64), &Text::num(need as u64)],
        )),
        mono: true,
    }];
    let button = |label: &'static str, style: Style, press: Press| ButtonModel {
        label: Shown::plain(label),
        style,
        offered: offered(press),
        chosen: false,
        icon: None,
    };
    let keys = |list: Vec<(&'static str, Press)>| {
        Block::Buttons(
            list.into_iter()
                .map(|(label, press)| button(label, Style::Tonal, press))
                .collect(),
        )
    };
    const FACES: [&str; 6] = ["1", "2", "3", "4", "5", "6"];
    match making.way() {
        Way::DiceFlips => blocks.push(keys(
            FACES
                .iter()
                .zip(1u8..)
                .map(|(l, n)| (*l, Press::DieFlip(n)))
                .collect(),
        )),
        Way::DiceWords | Way::DiceHashed | Way::DiceSixAsZero => blocks.push(keys(
            FACES
                .iter()
                .zip(1u8..)
                .map(|(l, n)| (*l, Press::Roll(n)))
                .collect(),
        )),
        Way::Coins => blocks.push(keys(vec![
            ("1", Press::Flip(true)),
            ("0", Press::Flip(false)),
        ])),
        Way::Hex => {
            const DIGITS: [&str; 16] = [
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "a", "b", "c", "d", "e", "f",
            ];
            blocks.push(keys(
                DIGITS
                    .iter()
                    .map(|d| (*d, Press::Hex(d.chars().next().unwrap_or('0'))))
                    .collect(),
            ));
        }
        Way::Cards => {
            const RANKS: [&str; 13] = [
                "A", "2", "3", "4", "5", "6", "7", "8", "9", "T", "J", "Q", "K",
            ];
            const SUITS: [&str; 4] = ["S", "H", "D", "C"];
            blocks.push(keys(
                RANKS
                    .iter()
                    .zip(0u8..)
                    .map(|(l, n)| (*l, Press::Rank(n)))
                    .collect(),
            ));
            blocks.push(keys(
                SUITS
                    .iter()
                    .zip(0u8..)
                    .map(|(l, n)| (*l, Press::Suit(n)))
                    .collect(),
            ));
        }
        Way::Device => blocks.push(Block::Buttons(vec![button(
            s.keygen_generator,
            Style::Filled,
            Press::Draw,
        )])),
    }
    if let Some(note) = making.note() {
        blocks.push(Block::Refused(Shown::made(note_line(s, note))));
    }
    blocks.push(Block::Buttons(vec![
        button(s.keygen_undo, Style::Text, Press::Undo),
        button(s.keygen_clear, Style::Text, Press::Clear),
    ]));
    blocks
}
