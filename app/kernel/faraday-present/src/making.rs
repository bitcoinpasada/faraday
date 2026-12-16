//! The key-making part's drawing (04 §12.6, K22): the ways list, the entry pad of the way chosen
//! with its count, note and Undo and Clear. New key and Make a new wallet's Keys card both draw a
//! key's making through these, so neither builds a pad of its own.

use faraday_kernel::View;
use faraday_key_making::Source;
use faraday_key_making::{
    CARD_COUNTS, Caution, Counts, Note, Press, State, WAYS, Way, WordWork, Working,
};
use faraday_organisms::content::{Block, Content, Organism};
use faraday_organisms::dice_work::{
    DiceBit, DiceCell, DiceCountModel, DiceRow, DiceRowsModel, DiceStripModel, DiceWord,
};
use faraday_organisms::word_list::WordListModel;
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, ChoiceModel, FieldModel, KeyFn, Offered, OptionRow,
    SegmentedRowModel, Segments, Shown, Style,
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
    ways_where(making, s, true, to)
}

/// [`ways`], taking no press where `taken` is false: the mode makes no key this way (Practice, for
/// SLIP-39 shares) and the step's Continue says why. A key made as shares lists only the ways it
/// takes.
pub fn ways_where<'s, A>(
    making: &State,
    s: &'static Strings,
    taken: bool,
    to: impl Fn(Press) -> A,
) -> Vec<Block<'s, A>> {
    let rows = WAYS
        .iter()
        .filter(|way| way.offered(making.shares()))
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
        enabled: taken && !making.locked(),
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
            enabled: taken && !making.locked() && !making.mix_begun(),
        }));
        if let Some(note) = making.mix_refusal() {
            blocks.push(Block::Refused(Shown::made(note_line(s, note))));
        }
    }
    blocks
}

/// Where the making's pad stands and what its host lends it.
pub struct PadAt<'v, A> {
    /// The display is the Pi's panel: the dice pad stands before Typed and Buttons there, and Words
    /// so far behind a button.
    pub small: bool,
    /// The window is compact, one column, where the on-screen keyboard would cover the rolls: dice
    /// and flips start on Buttons there, on Typed elsewhere.
    pub compact: bool,
    /// The route of the keys typed into the rolls' or flips' box (04 §12.6.7).
    pub keys: KeyFn<A>,
    /// A hide of real risk stands (`Facts::hiding`): the entries, the strip and Words so far are
    /// not drawn. Set by `on` from the view, so no host can leave it out.
    pub hidden: bool,
    /// No stick is in (`Facts::no_stick`). With one in the pad takes nothing and shows nothing of
    /// the key: the making lends no working, so neither the strip nor Words so far is drawn. Set
    /// by `on` from the view, so no host can leave it out.
    pub free: Option<faraday_kernel::NoStick<'v>>,
    /// The randomness check stands on the pad (New key's Entries card): the cautions as the entries
    /// come in and, for words, the counts once the last is in.
    pub check: bool,
    /// The product is online: the caution against a real seed stands under the typed box and the
    /// hexadecimal pad. Set by `on` from the view, so no host can leave it out.
    pub online: bool,
}

impl<'v, A> PadAt<'v, A> {
    /// The pad as `view`'s display has it, with the typed box's keys sent as `keys` says.
    #[must_use]
    pub fn on(view: &View<'v>, keys: KeyFn<A>) -> Self {
        PadAt {
            small: crate::help::small_panel(view),
            compact: crate::help::compact_window(view),
            keys,
            hidden: view.facts.hiding,
            free: view.facts.no_stick(),
            check: false,
            online: view.mode.online,
        }
    }

    /// The pad with the randomness check on it.
    #[must_use]
    pub fn checked(self) -> Self {
        PadAt {
            check: true,
            ..self
        }
    }
}

/// The press an offer carries, where it takes one.
fn taken<A>(o: Offered<A>) -> Option<A> {
    match o {
        Offered::Yes(a) => Some(a),
        Offered::Refused(..) | Offered::No => None,
    }
}

/// The places of a key's words, as Words so far numbers them, by place from 0.
fn place(n: usize) -> Shown<'static> {
    Shown::plain(PLACES.get(n).copied().unwrap_or(""))
}

/// The count of entries: "25 of 70 rolls", the entry just made and the bar. The entry just made
/// is the key's own: drawn only with `shown`, the proof that no stick is in where no hide of real
/// risk stands.
fn count<'s, A>(
    making: &'s State,
    s: &'static Strings,
    shown: Option<faraday_kernel::NoStick<'_>>,
) -> Block<'s, A> {
    let (have, need) = making.progress();
    let unit = match making.pad_way() {
        Way::DiceFlips | Way::Coins => s.keygen_flips_inline,
        Way::Cards => s.keygen_cards_inline,
        Way::Hex => s.keygen_digits_inline,
        _ => s.keygen_rolls_inline,
    };
    let line = Text::fill(
        s.keygen_entry_count_unit,
        &[
            &Text::num(have as u64),
            &Text::num(need as u64),
            &Text::of(unit),
        ],
    );
    // The entry just made, a secret: a die's face as it is, a coin's side by its name.
    // A card by its rank and suit, a hex digit as typed.
    let chars = |cs: &[char]| {
        let mut buf = [0u8; 8];
        let mut n = 0;
        for c in cs {
            n += c.encode_utf8(&mut buf[n..]).len();
        }
        Text::of(core::str::from_utf8(&buf[..n]).unwrap_or(""))
    };
    let last = match making.pad_way() {
        Way::Cards => making.last_card().map(|(r, su)| chars(&[r, su])),
        Way::Hex => making.last_hex().map(|c| chars(&[c])),
        way => shown
            .and_then(|free| making.last_entry(free))
            .map(|e| match (way, e) {
                (Way::Coins | Way::DiceFlips, "H") => Text::of(s.create_heads),
                (Way::Coins | Way::DiceFlips, "T") => Text::of(s.create_tails),
                (_, face) => Text::of(face),
            }),
    }
    .filter(|_| shown.is_some())
    .map(|e| Shown::made(Text::fill(s.keygen_last, &[&e])));
    let done = if need == 0 {
        0.0
    } else {
        have as f32 / need as f32
    };
    Block::Part(Organism::DiceCount(DiceCountModel {
        line: Shown::made(line),
        last,
        done,
    }))
}

/// A word's cells, as their faces and bits: the rolls are on the screen, so they hide nothing.
fn cells<'s>(w: &WordWork<'s>) -> Vec<DiceCell<'s>> {
    w.cells
        .iter()
        .map(|c| DiceCell {
            face: Shown::secret(c.face),
            bits: Shown::secret(c.bits),
            dropped: Shown::secret(c.dropped),
        })
        .collect()
}

/// A word that is one, with its number and its place in the list and the press that opens it
/// there.
fn word<'s, A>(
    w: &WordWork<'_>,
    line: impl Fn(u16) -> Text,
    offered: &dyn Fn(Press) -> Offered<A>,
) -> Option<DiceWord<'s, A>> {
    let i = w.index?;
    let word = w.word()?;
    Some(DiceWord {
        word: Shown::secret(word),
        line: Shown::made(line(i)),
        press: taken(offered(Press::List(Some(i)))),
    })
}

/// The strip of the word being made: its entries' faces over their bits, a 5 or 6 rolled again,
/// the eleven bits (the last word's checksum's once the words are made), the number and the word.
fn strip<'s, A>(
    working: &Working<'s>,
    s: &'static Strings,
    offered: &dyn Fn(Press) -> Offered<A>,
) -> Option<Block<'s, A>> {
    let w = working.words.iter().find(|w| w.place == working.at)?;
    let mut bits = Vec::with_capacity(11);
    for (k, c) in w.cells.iter().enumerate() {
        for b in 0..c.bits.len() {
            let bit = c.bits.get(b..=b).unwrap_or("");
            bits.push(DiceBit::Given(Shown::secret(bit), k));
        }
    }
    if let Some((n, sum)) = w.checksum {
        let kept = 11 - n;
        while bits.len() < kept {
            bits.push(DiceBit::Empty);
        }
        const SUMS: [&str; 2] = ["0", "1"];
        for b in (0..n).rev() {
            let shown = match sum {
                Some(v) => Shown::secret(SUMS[usize::from((v >> b) & 1)]),
                None => Shown::plain("\u{00b7}"),
            };
            bits.push(DiceBit::Checksum(shown));
        }
    }
    while bits.len() < 11 {
        bits.push(DiceBit::Empty);
    }
    let whole = w.index.is_some();
    const FACES: [&str; 7] = ["", "1", "2", "3", "4", "5", "6"];
    Some(Block::Part(Organism::DiceStrip(DiceStripModel {
        head: Shown::plain(s.keygen_word_being_made),
        place: Shown::made(Text::fill(
            s.keygen_word_n,
            &[&Text::num(w.place as u64 + 1)],
        )),
        cells: cells(w),
        per: w.per,
        struck: working.rerolled.map(|f| {
            (
                Shown::secret(FACES[usize::from(f.min(6))]),
                Shown::plain(s.keygen_rolled_again),
            )
        }),
        bits,
        number: whole.then(|| {
            Shown::made(Text::fill(
                s.keygen_equals_number,
                &[&Text::num(u64::from(w.index.unwrap_or(0)))],
            ))
        }),
        word: word(
            w,
            |i| Text::fill(s.keygen_word_of_list, &[&Text::num(u64::from(i) + 1)]),
            offered,
        ),
        guide: taken(offered(Press::Guide)).map(|p| (p, Shown::plain(s.tip_guide))),
    })))
}

/// Words so far: a row a word begun and the last word's, each its entries' faces over their
/// bits, the last word's checksum bits, and the word with its number, or what is still to come.
fn rows<'s, A>(
    working: &Working<'s>,
    s: &'static Strings,
    offered: &dyn Fn(Press) -> Offered<A>,
) -> Block<'s, A> {
    let rows = working
        .words
        .iter()
        .map(|w| {
            let note = if w.last() {
                Shown::plain(s.keygen_the_checksum)
            } else if working.one_bit {
                Shown::made(Text::fill(
                    s.keygen_of_11_bits,
                    &[&Text::num(w.cells.len() as u64)],
                ))
            } else {
                Shown::made(Text::fill(
                    s.keygen_of_rolls,
                    &[&Text::num(w.cells.len() as u64), &Text::num(w.per as u64)],
                ))
            };
            const SUMS: [&str; 2] = ["0", "1"];
            let checksum = w.checksum.map(|(n, sum)| {
                let bits = match sum {
                    // Each bit borrowed from the table: no owned secret text.
                    Some(v) => (0..n)
                        .rev()
                        .map(|b| Shown::secret(SUMS[usize::from((v >> b) & 1)]))
                        .collect::<Vec<_>>(),
                    None => (0..n).map(|_| Shown::plain("\u{00b7}")).collect(),
                };
                (Shown::plain(s.keygen_checksum), bits)
            });
            DiceRow {
                place: place(w.place),
                cells: cells(w),
                per: w.per,
                checksum,
                word: word(
                    w,
                    |i| {
                        Text::fill(
                            s.keygen_word_number,
                            &[&Text::num(u64::from(i)), &Text::num(u64::from(i) + 1)],
                        )
                    },
                    offered,
                ),
                note,
            }
        })
        .collect();
    Block::Part(Organism::DiceRows(DiceRowsModel {
        head: Shown::plain(s.keygen_words_so_far),
        hint: Shown::plain(s.wordlist_press_a_word),
        rows,
    }))
}

/// The entry pad of the way chosen: the count of entries with the entry just made and its bar,
/// for Dice words, Dice flips and Coins the strip of the word being made (once an entry is in),
/// for dice and flips Typed or Buttons (the box, or the pad's keys), the pad's keys (a die's
/// six faces, a coin's two sides, a card's ranks and suits, the sixteen hex digits, or this
/// device's generator), Words so far (each word's working), the making's note and Undo and
/// Clear. The entries are on the screen, so the working hides nothing behind an eye. `offered` gates each press as the screen's own gate does.
pub fn pad_with<'s, A: 'static>(
    making: &'s State,
    s: &'static Strings,
    offered: &dyn Fn(Press) -> Offered<A>,
    at: PadAt<'_, A>,
) -> Vec<Block<'s, A>> {
    // With a stick in every press of the pad is drawn dimmed and takes nothing; the making's own
    // `update` refuses them too.
    let refused = |_: Press| Offered::No;
    let offered: &dyn Fn(Press) -> Offered<A> = if at.free.is_none() { &refused } else { offered };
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
    let way = making.pad_way();
    if way != Way::Device && way != Way::Mix {
        blocks.push(count(making, s, at.free.filter(|_| !at.hidden)));
    }
    // The working shows once an entry is in, and neither with a stick in (the making lends none)
    // nor while a hide stands.
    let working = at
        .free
        .and_then(|free| making.working(free))
        .filter(|_| making.any_entered() && !at.hidden);
    if let Some(w) = working.as_ref()
        && let Some(b) = strip(w, s, offered)
    {
        blocks.push(b);
    }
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
    // Dice and flips are typed into a box or pressed as buttons: Typed on a window of more than
    // one column, Buttons on a compact one, until the person chooses.
    let rolled = matches!(
        way,
        Way::DiceWords | Way::DiceHashed | Way::DiceSixAsZero | Way::DiceFlips | Way::Coins
    );
    let typing = rolled && making.typing_or(!at.compact);
    let choice = rolled.then(|| {
        Block::Buttons(
            [(s.keygen_typed, true), (s.keygen_buttons, false)]
                .into_iter()
                .map(|(label, on)| ButtonModel {
                    chosen: typing == on,
                    ..button(label, Style::Outlined, Press::Typing(on))
                })
                .collect(),
        )
    });
    // On the Pi's panel the faces stand before the choice, so that they show without a scroll.
    let pad_first = at.small && !typing;
    let (before, after) = if pad_first {
        (None, choice)
    } else {
        (choice, None)
    };
    blocks.extend(before);
    const FACES: [&str; 6] = ["1", "2", "3", "4", "5", "6"];
    if typing {
        let caption = if way == Way::Coins {
            s.keygen_h_or_1_for_heads
        } else {
            s.keygen_dice_faces_caption
        };
        blocks.push(Block::Field(FieldModel {
            keys: at.keys,
            edit: None,
            label: Some(Shown::plain(caption)),
            text: Shown::secret(match at.free.filter(|_| !at.hidden) {
                Some(free) => making.entered(free),
                None => "",
            }),
            focused: at.free.is_some(),
            error: None,
            offered: offered(Press::Typing(true)),
        }));
        blocks.extend(crate::help::never_real_seed(at.online));
    } else {
        match way {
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
                (s.create_heads, Press::Flip(true)),
                (s.create_tails, Press::Flip(false)),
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
                blocks.extend(crate::help::never_real_seed(at.online));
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
            Way::Device if making.device_asked() => {
                blocks.push(Block::Buttons(vec![ButtonModel {
                    label: Shown::plain(s.waiting_for_randomness),
                    style: Style::Filled,
                    offered: Offered::No,
                    chosen: false,
                    icon: None,
                }]));
            }
            Way::Device => blocks.push(Block::Buttons(vec![button(
                s.keygen_generator,
                Style::Filled,
                Press::Draw,
            )])),
            Way::Mix => {}
        }
    }
    blocks.extend(after);
    // Words so far: under the pad, or on the Pi's panel behind its button, which opens them as
    // a page of their own (`words_page`).
    if let Some(w) = working.as_ref() {
        if at.small {
            let made = w.words.iter().filter(|w| w.index.is_some()).count();
            blocks.push(Block::Buttons(vec![ButtonModel {
                label: Shown::made(Text::fill(
                    s.keygen_words_so_far_n,
                    &[&Text::num(made as u64)],
                )),
                ..button("", Style::Tonal, Press::WordsPage(true))
            }]));
        } else {
            blocks.push(rows(w, s, offered));
        }
    }
    let mut edits = vec![
        button(s.keygen_undo, Style::Text, Press::Undo),
        button(s.keygen_clear, Style::Text, Press::Clear),
    ];
    if let Some(free) = at.free.filter(|_| at.check && !at.hidden) {
        let cautions = making.cautions();
        if making.checks() {
            blocks.push(Block::Heading(Shown::plain(s.keygen_randomness_check)));
            blocks.extend(counts(making, s, free));
            if cautions.is_empty() {
                blocks.push(Block::Good(CautionModel {
                    text: Shown::plain(s.keygen_fair_no_cautions),
                    size: CautionSize::Body,
                }));
            } else {
                // A caution refuses nothing: starting over stands beside Undo and Clear.
                edits.push(button(again_label(s, making), Style::Text, Press::Again));
            }
        }
        blocks.extend(caution_lines(s, &cautions));
    }
    if let Some(note) = making.note() {
        blocks.push(Block::Refused(Shown::made(note_line(s, note))));
    }
    blocks.push(Block::Buttons(edits));
    blocks
}

/// SLIP-39's Check card: the counts of the entries, their cautions and the source's word for
/// starting over. With a stick in, and while a hide of real risk stands, the counts are not drawn:
/// they are the key's own entries, counted.
pub fn check_card<'s, A>(
    making: &State,
    s: &'static Strings,
    offered: &dyn Fn(Press) -> Offered<A>,
    view: &View<'_>,
) -> Vec<Block<'s, A>> {
    let Some(free) = lent(view) else {
        return Vec::new();
    };
    let mut blocks = counts(making, s, free);
    blocks.extend(caution_lines(s, &making.cautions()));
    blocks.push(Block::Buttons(vec![ButtonModel::new(
        Shown::plain(again_label(s, making)),
        Style::Text,
        offered(Press::Again),
    )]));
    blocks
}

/// The proof that the entries may be drawn: no stick is in and no hide of real risk stands.
fn lent<'v>(view: &View<'v>) -> Option<faraday_kernel::NoStick<'v>> {
    view.facts.no_stick().filter(|_| !view.facts.hiding)
}

/// The source's word for starting the entries over.
fn again_label(s: &'static Strings, making: &State) -> &'static str {
    match making.source() {
        Source::Cards => s.create_sanity_again_draw,
        Source::Camera => s.create_sanity_again_take,
        Source::Device => s.keygen_start_again,
        _ => s.create_sanity_again,
    }
}

/// Each caution as a line.
fn caution_lines<'s, A>(s: &'static Strings, cautions: &[Caution]) -> Vec<Block<'s, A>> {
    cautions
        .iter()
        .map(|c| {
            Block::Caution(CautionModel {
                text: Shown::plain(match c {
                    Caution::LongRun => s.keygen_caution_long_run,
                    Caution::Skewed => s.keygen_far_from_even,
                    Caution::Sequential => s.keygen_a_long_run_counting,
                    Caution::InOrder => s.keygen_cards_in_deck_order,
                }),
                size: CautionSize::Body,
            })
        })
        .collect()
}

/// The counts of the entries, a row each (`main`'s `check_rows`).
fn counts<'s, A>(
    making: &State,
    s: &'static Strings,
    free: faraday_kernel::NoStick<'_>,
) -> Vec<Block<'s, A>> {
    let row = |label: &'static str, value: Text| Block::Fact {
        label: Shown::plain(label),
        value: Shown::made(value),
        mono: true,
    };
    let num = |n: u64| Text::of(&Text::num(n));
    match making.counted(free) {
        Counts::Rolls {
            rolls,
            faces,
            chi_square,
            run: (longest, face),
        } => {
            let each: Vec<Text> = (1u64..)
                .zip(faces)
                .map(|(face, n)| Text::joined(&[num(face), num(u64::from(n))], ":"))
                .collect();
            let mut rows = vec![
                row(s.keygen_rolls, num(rolls as u64)),
                row(s.keygen_faces, Text::joined(&each, "  ")),
            ];
            if let Some((chi, high)) = chi_square {
                let judged = if high {
                    s.create_stat_high
                } else {
                    s.create_stat_normal
                };
                let value = Text::joined(
                    &[
                        Text::formatted(format_args!("{chi:.1}")),
                        Text::fill(judged, &[&Text::num(rolls as u64)]),
                    ],
                    " \u{00b7} ",
                );
                rows.push(if high {
                    Block::Warned {
                        label: Shown::plain(s.create_chi_square),
                        value: Shown::made(value),
                    }
                } else {
                    row(s.create_chi_square, value)
                });
            }
            let named = match face {
                1 => s.create_face_1,
                2 => s.create_face_2,
                3 => s.create_face_3,
                4 => s.create_face_4,
                5 => s.create_face_5,
                _ => s.create_face_6,
            };
            rows.push(row(
                s.create_longest_run,
                Text::fill(
                    s.create_run_face,
                    &[&num(u64::from(longest)), &Text::of(named)],
                ),
            ));
            rows
        }
        Counts::Flips {
            heads,
            tails,
            run: (longest, of_heads),
        } => {
            let side = if of_heads {
                s.create_heads
            } else {
                s.create_tails
            };
            vec![
                row(s.create_heads, num(u64::from(heads))),
                row(s.create_tails, num(u64::from(tails))),
                row(
                    s.create_longest_run,
                    Text::fill(
                        s.create_run_face,
                        &[&num(u64::from(longest)), &Text::lowercase(side)],
                    ),
                ),
            ]
        }
        Counts::Cards { cards, suits } => {
            let each: Vec<Text> = suits
                .iter()
                .map(|(suit, n)| Text::formatted(format_args!("{suit} {n}")))
                .collect();
            vec![
                row(s.create_cards_row, num(cards as u64)),
                row(s.keygen_suits, Text::joined(&each, "   ")),
            ]
        }
        Counts::Digits(n) => vec![row(s.keygen_digits, num(n as u64))],
        Counts::Mixed(sources) => (1u64..)
            .zip(sources)
            .map(|(n, (source, start))| Block::Fact {
                label: Shown::made(Text::joined(&[num(n), member_name(s, source)], ". ")),
                value: Shown::made(Text::fill(
                    s.keygen_sha_256,
                    &[&Text::formatted(format_args!(
                        "{:016x}",
                        u64::from_be_bytes(start)
                    ))],
                )),
                mono: true,
            })
            .collect(),
        Counts::Device => vec![
            row(s.create_device_row, Text::of(s.create_device_os)),
            Block::Warned {
                label: Shown::plain(s.create_trust_row),
                value: Shown::plain(s.create_trust_device),
            },
            Block::Warned {
                label: Shown::plain(s.keygen_result),
                value: Shown::plain(s.create_device_result),
            },
        ],
    }
}

/// The words of a key made from entries on the screen, with no eye: each word's place over the
/// word, drawn as the secret it is. A word `None` is not lent and draws empty. While a hide of
/// real risk stands (`Facts::hiding`) none are drawn, and they come back with it gone.
#[must_use]
pub fn words_made<'s, A>(
    view: &View<'_>,
    rows: Vec<(Shown<'s>, Option<&'s str>)>,
) -> Vec<Block<'s, A>> {
    if view.facts.hiding {
        return Vec::new();
    }
    rows.into_iter()
        .map(|(label, word)| Block::Fact {
            label,
            value: word.map_or(Shown::plain(""), Shown::secret),
            mono: true,
        })
        .collect()
}

/// A sheet the making holds open over its step: its head, what it holds and the press that
/// closes it.
pub struct MakingSheet<'s, A> {
    /// The sheet's head.
    pub head: &'static str,
    /// What it holds.
    pub body: Content<'s, A>,
    /// Its way out.
    pub close: Press,
    /// Which opening this is: each starts at the top of what scrolls (the list at its word).
    pub opening: u32,
}

/// The sheet over the pad, where one is open: the BIP-39 list at a word of the key, else on the
/// Pi's panel Words so far as a page of its own, which the card holds under the pad on a larger
/// display. Closing the list leaves what was under it as it was. None with a stick in (`view`'s
/// `Facts::no_stick`: the making lends nothing of the key then) and while a hide of real risk
/// stands (`Facts::hiding`): the list shows a word of the key.
#[must_use]
pub fn sheet<'s, A: 'static>(
    making: &'s State,
    s: &'static Strings,
    offered: &dyn Fn(Press) -> Offered<A>,
    view: &View<'_>,
) -> Option<MakingSheet<'s, A>> {
    let free = lent(view)?;
    let small = crate::help::small_panel(view);
    if let Some(body) = word_list(making, free) {
        return Some(MakingSheet {
            head: s.wordlist_bip_39_english,
            body,
            close: Press::List(None),
            opening: 0,
        });
    }
    if !small || !making.words_page() || !making.any_entered() {
        return None;
    }
    let w = making.working(free)?;
    Some(MakingSheet {
        head: s.keygen_words_so_far,
        body: Content(vec![rows(&w, s, offered)]),
        close: Press::WordsPage(false),
        opening: making.page_opened(),
    })
}

/// The BIP-39 list open at the word of the key the person pressed, as a sheet's body: every word
/// with its place and bits, that word marked and brought into view. None while no word is open.
#[must_use]
pub fn word_list<'s, A>(
    making: &State,
    free: faraday_kernel::NoStick<'_>,
) -> Option<Content<'s, A>> {
    let i = making.listed(free)?;
    let word = faraday_bip::bip39::Language::English.word(i);
    Some(Content(vec![Block::Part(Organism::WordList(
        WordListModel {
            count: 2048,
            word: |n| faraday_bip::bip39::Language::English.word(n),
            mark: Some((i, Shown::secret(word))),
            serial: u32::from(i) + 1,
        },
    ))]))
}
