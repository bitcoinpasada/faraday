//! The key-making part's drawing (04 §12.6, K22): the ways list, the entry pad of the way chosen
//! with its count, note and Undo and Clear. New key and Make a new wallet's Keys card both draw a
//! key's making through these, so neither builds a pad of its own.

use faraday_kernel::View;
use faraday_kernel::reveal::Reveal;
use faraday_key_making::Source;
use faraday_key_making::{CARD_COUNTS, Note, Press, State, WAYS, Way, WordWork, Working};
use faraday_organisms::content::{Block, Content, Organism};
use faraday_organisms::dice_work::{
    DiceBit, DiceCell, DiceCountModel, DiceRow, DiceRowsModel, DiceStripModel, DiceWord,
};
use faraday_organisms::word_list::WordListModel;
use faraday_organisms::{
    ButtonModel, ChoiceModel, FieldModel, KeyFn, Offered, OptionRow, RevealForm, RevealModel,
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

/// Where the making's pad stands and what its host lends it.
pub struct PadAt<'r, K, A> {
    /// The reveal part and its key whose eye opens the working (Words so far and the strip);
    /// a host with no reveal to lend draws neither.
    pub so_far: Option<(&'r Reveal<K>, K)>,
    /// The strip of the word being made stands above the pad (New key's own step).
    pub strip: bool,
    /// The display is the Pi's panel: dice and flips start on Buttons there, on Typed elsewhere.
    pub small: bool,
    /// The route of the keys typed into the rolls' or flips' box (04 §12.6.7).
    pub keys: KeyFn<A>,
    /// No stick is in (`Facts::no_stick`). With one in the pad takes nothing and shows nothing of
    /// the key: the making lends no working, so neither the strip nor Words so far is drawn. Set
    /// by `on` from the view, so no host can leave it out.
    pub free: Option<faraday_kernel::NoStick>,
}

impl<'r, K, A> PadAt<'r, K, A> {
    /// The pad as `view`'s display has it, with the working behind `so_far` and the typed box's
    /// keys sent as `keys` says.
    #[must_use]
    pub fn on(
        view: &View<'_>,
        so_far: Option<(&'r Reveal<K>, K)>,
        strip: bool,
        keys: KeyFn<A>,
    ) -> Self {
        PadAt {
            so_far,
            strip,
            small: crate::help::small_panel(view),
            keys,
            free: view.facts.no_stick(),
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
/// is the key's own: not drawn with a stick in (no `NoStick`).
fn count<'s, A>(
    making: &'s State,
    s: &'static Strings,
    free: Option<faraday_kernel::NoStick>,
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
        way => making.last_entry().map(|e| match (way, e) {
            (Way::Coins | Way::DiceFlips, "H") => Text::of(s.create_heads),
            (Way::Coins | Way::DiceFlips, "T") => Text::of(s.create_tails),
            (_, face) => Text::of(face),
        }),
    }
    .filter(|_| free.is_some())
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

/// A word's cells, as their faces and bits, or empty where `open` is false.
fn cells<'s>(w: &WordWork<'s>, open: bool) -> Vec<DiceCell<'s>> {
    w.cells
        .iter()
        .map(|c| {
            if open {
                DiceCell {
                    face: Shown::secret(c.face),
                    bits: Shown::secret(c.bits),
                    dropped: Shown::secret(c.dropped),
                }
            } else {
                DiceCell {
                    face: Shown::plain(""),
                    bits: Shown::plain(""),
                    dropped: Shown::plain(""),
                }
            }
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
    open: bool,
    offered: &dyn Fn(Press) -> Offered<A>,
) -> Option<Block<'s, A>> {
    let w = working.words.iter().find(|w| w.place == working.at)?;
    let mut bits = Vec::with_capacity(11);
    for (k, c) in w.cells.iter().enumerate() {
        for b in 0..c.bits.len() {
            let bit = c.bits.get(b..=b).unwrap_or("");
            bits.push(DiceBit::Given(
                if open {
                    Shown::secret(bit)
                } else {
                    Shown::plain("")
                },
                k,
            ));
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
                Some(v) if open => Shown::secret(SUMS[usize::from((v >> b) & 1)]),
                _ => Shown::plain("\u{00b7}"),
            };
            bits.push(DiceBit::Checksum(shown));
        }
    }
    while bits.len() < 11 {
        bits.push(DiceBit::Empty);
    }
    let whole = w.index.is_some() && open;
    const FACES: [&str; 7] = ["", "1", "2", "3", "4", "5", "6"];
    Some(Block::Part(Organism::DiceStrip(DiceStripModel {
        head: Shown::plain(s.keygen_word_being_made),
        place: Shown::made(Text::fill(
            s.keygen_word_n,
            &[&Text::num(w.place as u64 + 1)],
        )),
        cells: cells(w, open),
        per: w.per,
        struck: working.rerolled.map(|f| {
            (
                if open {
                    Shown::secret(FACES[usize::from(f.min(6))])
                } else {
                    Shown::plain("")
                },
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
        word: if open {
            word(
                w,
                |i| Text::fill(s.keygen_word_of_list, &[&Text::num(u64::from(i) + 1)]),
                offered,
            )
        } else {
            None
        },
        masked: !open,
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
                place: place(w.place + 1),
                cells: cells(w, true),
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
/// for Dice words, Dice flips and Coins the strip of the word being made (where the host asks for
/// it), for dice and flips Typed or Buttons (the box, or the pad's keys), the pad's keys (a die's
/// six faces, a coin's two sides, a card's ranks and suits, the sixteen hex digits, or this
/// device's generator), Words so far (each word's working, behind the host's reveal), the
/// making's note and Undo and Clear. `offered` gates each press as the screen's own gate does.
pub fn pad_with<'s, K: Copy + Eq, A: 'static>(
    making: &'s State,
    s: &'static Strings,
    offered: &dyn Fn(Press) -> Offered<A>,
    at: PadAt<'_, K, A>,
) -> Vec<Block<'s, A>> {
    // With a stick in every press of the pad is drawn dimmed and takes nothing; the making's own
    // `update` refuses them too.
    let refused = |_: Press| Offered::No;
    let offered: &dyn Fn(Press) -> Offered<A> = if at.free.is_none() {
        &refused
    } else {
        offered
    };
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
        blocks.push(count(making, s, at.free));
    }
    // The working shows only where the host lends a reveal, and only once an entry is in.
    let working = at
        .so_far
        .zip(at.free.and_then(|free| making.working(free)))
        .filter(|_| !making.entered().is_empty());
    let open = working
        .as_ref()
        .is_some_and(|((part, k), _)| part.is_open(*k));
    if at.strip
        && let Some((_, w)) = working.as_ref()
        && let Some(b) = strip(w, s, open, offered)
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
    // Dice and flips are typed into a box or pressed as buttons: Typed on a large window,
    // Buttons on the Pi's panel, until the person chooses.
    let rolled = matches!(
        way,
        Way::DiceWords | Way::DiceHashed | Way::DiceSixAsZero | Way::DiceFlips | Way::Coins
    );
    let typing = rolled && making.typing_or(!at.small);
    if rolled {
        blocks.push(Block::Buttons(
            [(s.keygen_typed, true), (s.keygen_buttons, false)]
                .into_iter()
                .map(|(label, on)| ButtonModel {
                    chosen: typing == on,
                    ..button(label, Style::Outlined, Press::Typing(on))
                })
                .collect(),
        ));
    }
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
            text: Shown::secret(if at.free.is_some() {
                making.entered()
            } else {
                ""
            }),
            focused: at.free.is_some(),
            error: None,
            offered: offered(Press::Typing(true)),
        }));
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
    // Words so far: under the pad, or on the Pi's panel behind its button, which opens them as
    // a page of their own (`words_page`).
    if let Some((_, w)) = working.as_ref() {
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
            blocks.extend(so_far(w, s, open, offered));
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

/// Words so far are the key's own: each word's working, masked behind the reveal part's eye,
/// which the device check opens and every step change, sheet and lock closes.
fn so_far<'s, A>(
    w: &Working<'s>,
    s: &'static Strings,
    open: bool,
    offered: &dyn Fn(Press) -> Offered<A>,
) -> Vec<Block<'s, A>> {
    let form = RevealForm::Masked {
        offered: offered(Press::Show),
        show: Shown::plain(s.keygen_show_words),
        hide: Shown::plain(s.keygen_hide_words),
    };
    if open {
        vec![
            rows(w, s, offered),
            Block::Reveal(RevealModel::new(Vec::new(), true, true, form)),
        ]
    } else {
        let shut = w
            .words
            .iter()
            .map(|w| (place(w.place + 1), Shown::plain("")))
            .collect();
        vec![
            Block::Heading(Shown::plain(s.keygen_words_so_far)),
            Block::Reveal(RevealModel::new(shut, false, true, form)),
        ]
    }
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

/// The sheet over the pad, where one is open: the BIP-39 list at a word of the key while Words
/// so far shows it (`so` open), else on the Pi's panel (`small`) Words so far as a page of its
/// own, which the card holds under the pad on a larger display. Closing the list leaves the page.
/// None with a stick in (`view`'s `Facts::no_stick`): the making lends nothing of the key then.
#[must_use]
pub fn sheet<'s, K: Copy + Eq, A: 'static>(
    making: &'s State,
    s: &'static Strings,
    offered: &dyn Fn(Press) -> Offered<A>,
    so: (&Reveal<K>, K),
    small: bool,
    view: &View<'_>,
) -> Option<MakingSheet<'s, A>> {
    let free = view.facts.no_stick()?;
    let open = so.0.is_open(so.1);
    if let Some(body) = word_list(making, open, free) {
        return Some(MakingSheet {
            head: s.wordlist_bip_39_english,
            body,
            close: Press::List(None),
            opening: 0,
        });
    }
    if !small || !making.words_page() || making.entered().is_empty() {
        return None;
    }
    let w = making.working(free)?;
    Some(MakingSheet {
        head: s.keygen_words_so_far,
        body: Content(so_far(&w, s, open, offered)),
        close: Press::WordsPage(false),
        opening: making.page_opened(),
    })
}

/// The BIP-39 list open at the word of the key the person pressed, as a sheet's body: every word
/// with its place and bits, that word marked and brought into view. None while no word is open or
/// the working that showed it is shut.
#[must_use]
pub fn word_list<'s, A>(
    making: &State,
    open: bool,
    free: faraday_kernel::NoStick,
) -> Option<Content<'s, A>> {
    let i = making.listed(free).filter(|_| open)?;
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
