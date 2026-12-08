//! The key-making part's drawing (04 §12.6, K22): the ways list, the entry pad of the way chosen
//! with its count, note and Undo and Clear. New key and Make a new wallet's Keys card both draw a
//! key's making through these, so neither builds a pad of its own.

use faraday_kernel::reveal::Reveal;
use faraday_key_making::Source;
use faraday_key_making::{CARD_COUNTS, Note, Press, State, WAYS, Way};
use faraday_organisms::content::Block;
use faraday_organisms::{
    ButtonModel, ChoiceModel, Offered, OptionRow, RevealForm, SegmentedRowModel, Segments, Shown,
    Style,
};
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
        Way::Mix => Text::of(s.create_source_mix),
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
        Note::MixNeedsTwo => Text::of(s.keygen_choose_two_sources),
        Note::MixNeedsDiceOrDevice => Text::of(s.keygen_mix_needs_dice_or_device),
    }
}

/// The places of a key's words, as Words so far numbers them (24 words at most).
const PLACES: [&str; 24] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17",
    "18", "19", "20", "21", "22", "23", "24",
];

/// A source a mix may take, as the members list names it.
fn member_name(s: &'static Strings, source: Source) -> Text {
    Text::of(match source {
        Source::Dice => s.create_source_dice,
        Source::Coins => s.create_source_coins,
        Source::Cards => s.create_source_cards,
        Source::Camera => s.create_source_camera,
        Source::Device => s.create_source_device,
        Source::Hex => s.create_source_hex,
        Source::Mix | Source::SeedXor => s.create_source_mix,
    })
}

/// The word count a slot's card offers, 12 words · 24 words (F282), as one segmented row; a
/// press sends `to(Press::Words(n))`. Neither is chosen until the host says a count was pressed
/// (`chosen`); the row takes no press once the words are made or the key is added.
pub fn length<'s, A>(
    making: &State,
    s: &'static Strings,
    chosen: bool,
    to: impl Fn(Press) -> A,
) -> Block<'s, A> {
    let items = CARD_COUNTS
        .iter()
        .map(|&n| {
            (
                Shown::made(Text::fill(s.keygen_words_n, &[&Text::num(u64::from(n))])),
                to(Press::Words(n)),
            )
        })
        .collect();
    let at = CARD_COUNTS
        .iter()
        .position(|&n| usize::from(n) == making.words());
    Block::Segmented(SegmentedRowModel {
        label: None,
        segments: Segments {
            items,
            chosen: if chosen { at } else { None },
        },
        label_beside: false,
        dim: making.locked() || making.made(),
    })
}

/// Every way of the making as a list of rows, the one chosen ticked; a press sends `to(way)`.
/// The list takes no press once the key is added. With the mix chosen, the sources it may take
/// follow as a list of their own, each ticked when the mix takes it (its members cannot change
/// once one is entered), and the line that says what the mix still needs.
pub fn ways<'s, A>(
    making: &State,
    s: &'static Strings,
    to: impl Fn(Press) -> A,
) -> Vec<Block<'s, A>> {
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
    let mut blocks = vec![Block::Choose(ChoiceModel {
        rows,
        more: None,
        enabled: !making.locked(),
    })];
    if making.way() == Way::Mix {
        let rows = making
            .members()
            .zip(0u8..)
            .map(|((source, on), place)| OptionRow {
                name: Shown::made(member_name(s, source)),
                line: Shown::plain(""),
                on,
                press: to(Press::Member(place)),
                tip: None,
            })
            .collect();
        blocks.push(Block::Choose(ChoiceModel {
            rows,
            more: None,
            enabled: !making.locked() && !making.mix_begun(),
        }));
        if let Some(note) = making.mix_refusal() {
            blocks.push(Block::Refused(Shown::made(note_line(s, note))));
        }
    }
    blocks
}

/// The entry pad of the way chosen: the count of entries, the pad's keys (a die's six faces, a
/// coin's two sides, a card's ranks and suits, the sixteen hex digits, or this device's
/// generator), the making's note and Undo and Clear. `offered` gates each press as the screen's
/// own gate does. Words so far, a secret, are drawn only by [`pad_with`], under a reveal.
pub fn pad<'s, A>(
    making: &State,
    s: &'static Strings,
    offered: &dyn Fn(Press) -> Offered<A>,
) -> Vec<Block<'s, A>> {
    pad_with::<(), A>(making, s, offered, None)
}

/// [`pad`], with Words so far below it where the host lends the reveal part (`so_far`, the part
/// and its key) whose eye, the making's Show, opens them.
pub fn pad_with<'s, K: Copy + Eq, A>(
    making: &State,
    s: &'static Strings,
    offered: &dyn Fn(Press) -> Offered<A>,
    so_far: Option<(&Reveal<K>, K)>,
) -> Vec<Block<'s, A>> {
    let (have, need) = making.progress();
    let mut blocks = Vec::new();
    if let Some((place, of)) = making.mix_place() {
        blocks.push(Block::Heading(Shown::made(Text::fill(
            s.keygen_source_count,
            &[
                &member_name(s, making.source()),
                &Text::num(place as u64),
                &Text::num(of as u64),
            ],
        ))));
    }
    blocks.push(Block::Fact {
        label: Shown::plain(s.keygen_entries),
        value: Shown::made(Text::fill(
            s.keygen_entry_count,
            &[&Text::num(have as u64), &Text::num(need as u64)],
        )),
        mono: true,
    });
    let button = |label: &'static str, style: Style, press: Press| ButtonModel {
        label: Shown::plain(label),
        style,
        offered: offered(press),
        chosen: false,
        icon: None,
    };
    // Once the last entry is in the pad is greyed: it takes nothing more (Undo and Clear stay).
    let full = have >= need;
    let keys = |list: Vec<(&'static str, Press)>| {
        Block::Buttons(
            list.into_iter()
                .map(|(label, press)| {
                    let mut key = button(label, Style::Tonal, press);
                    if full {
                        key.offered = Offered::No;
                    }
                    key
                })
                .collect(),
        )
    };
    const FACES: [&str; 6] = ["1", "2", "3", "4", "5", "6"];
    match making.pad_way() {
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
        // The generator's one button waits, dimmed, for its answer.
        Way::Device if making.device_asked() => blocks.push(Block::Buttons(vec![ButtonModel {
            label: Shown::plain(s.waiting_for_randomness),
            style: Style::Filled,
            offered: Offered::No,
            chosen: false,
            icon: None,
        }])),
        Way::Device => blocks.push(Block::Buttons(vec![button(
            s.keygen_generator,
            Style::Filled,
            Press::Draw,
        )])),
        Way::Mix => {}
    }
    // Words so far are the key's own words: masked behind the reveal part's eye, which the
    // device check opens and every step change, sheet and lock closes. A host with no reveal to
    // lend draws none.
    if let Some((part, k)) = so_far {
        let words = making.words_so_far();
        if !words.is_empty() {
            blocks.push(Block::Heading(Shown::plain(s.keygen_words_so_far)));
            let rows = words
                .into_iter()
                .zip(PLACES)
                .map(|(word, place)| (Shown::plain(place), Some(word)))
                .collect();
            blocks.push(crate::reveal::block(
                part,
                k,
                rows,
                true,
                RevealForm::Masked {
                    offered: offered(Press::Show),
                    show: Shown::plain(s.keygen_show_words),
                    hide: Shown::plain(s.keygen_hide_words),
                },
            ));
        }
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
