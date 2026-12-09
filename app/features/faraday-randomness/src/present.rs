use faraday_entropy::{RANKS, SUITS, card_index};
use faraday_kernel::session::{OwnCounts, OwnSource};
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{
    BODY_M, ButtonModel, CautionModel, CautionSize, Face, FieldModel, FlowText, Look, Offered,
    PadModel, Shown, Style,
};
use faraday_port::bytes::EntropySource;
use faraday_present::{Present, offer};
use faraday_strings::{EN, fill};
use faraday_text::Text;

use crate::own::{Note, Own};
use crate::{Msg, Press, Randomness, Refusal, State};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        Line::Fixed(match self {
            Refusal::NoCamera => EN.own_no_camera,
            Refusal::NoPointerKeys => EN.own_no_pointer_keys,
            Refusal::NoRoller => EN.own_no_roller,
        })
    }
}

impl Refused for Refusal {}

/// A plain line of body text.
pub(crate) fn para<'s, A>(text: Shown<'s>) -> Block<'s, A> {
    Block::Para(FlowText {
        runs: vec![(text, false)],
        role: BODY_M,
    })
}

/// A button, not gated.
pub(crate) fn plain_button<'s, A>(
    label: &'static str,
    style: Style,
    chosen: bool,
    press: A,
) -> ButtonModel<'s, A> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: Offered::Yes(press),
        chosen,
        icon: None,
    }
}

fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, Randomness>(state, &Msg::from(press.clone()), press, view)
}

fn button<'s>(
    state: &State,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    chosen: bool,
    press: Press,
) -> ButtonModel<'s, Press> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: gate(state, view, press),
        chosen,
        icon: None,
    }
}

/// The nouns of a source's count: one, many.
fn nouns(source: OwnSource) -> (&'static str, &'static str) {
    match source {
        OwnSource::Camera => (EN.own_camera_frame, EN.own_camera_frames),
        OwnSource::Dice => (EN.own_dice_roll, EN.own_dice_rolls),
        OwnSource::Coins => (EN.own_coin_flip, EN.own_coin_flips),
        OwnSource::Cards => (EN.own_card, EN.own_cards),
        OwnSource::PointerKeys => (EN.own_pointer_key, EN.own_pointer_keys),
    }
}

fn count(n: u32, one: &str, many: &str) -> String {
    fill(
        EN.own_count,
        &[&n.to_string(), if n == 1 { one } else { many }],
    )
}

/// "System: getrandom(2) · your own: 6 dice rolls, 3 cards".
fn status(source: Option<EntropySource>, c: &OwnCounts) -> Text {
    let name = match source {
        Some(EntropySource::DevRandom) => EN.own_source_dev_random,
        Some(EntropySource::Os) => EN.own_source_getrandom,
        None => EN.create_device_os,
    };
    let system = fill(EN.own_system, &[name]);
    let mut yours = String::new();
    for (n, source) in [
        (c.camera_frames, OwnSource::Camera),
        (c.dice_rolls, OwnSource::Dice),
        (c.coin_flips, OwnSource::Coins),
        (c.cards, OwnSource::Cards),
        (c.pointer_keys, OwnSource::PointerKeys),
    ] {
        if n == 0 {
            continue;
        }
        if !yours.is_empty() {
            yours.push_str(", ");
        }
        let (one, many) = nouns(source);
        yours.push_str(&count(n, one, many));
    }
    if yours.is_empty() {
        yours.push_str(EN.own_none);
    }
    Text::of(&fill(EN.own_status, &[&system, &yours]))
}

/// "Added to the pool 3 times · last: 6 dice rolls", once anything was added.
fn added(c: &OwnCounts) -> Option<Text> {
    let (source, n) = c.last?;
    let (one, many) = nouns(source);
    let last = count(n, one, many);
    Some(Text::of(&if c.times == 1 {
        fill(EN.own_added_once, &[&last])
    } else {
        fill(EN.own_added_times, &[&c.times.to_string(), &last])
    }))
}

impl Present for Randomness {
    type Model<'s> = crate::Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, _show: &Show<'s>) -> crate::Model<'s> {
        let counts = view.session.own_counts();
        let mut blocks = vec![para(Shown::made(status(
            view.facts.entropy_source,
            &counts,
        )))];
        if state.done {
            if let Some(line) = added(&counts) {
                blocks.push(para(Shown::made(line)));
            }
            blocks.push(Block::Buttons(vec![
                button(
                    state,
                    view,
                    EN.silent_another,
                    Style::Text,
                    false,
                    Press::Another,
                ),
                button(state, view, EN.app_done, Style::Filled, false, Press::Back),
            ]));
            return crate::Model(Content(blocks));
        }
        blocks.push(Block::Headline(Shown::plain(EN.own_add_to_pool)));
        let page = &state.page;
        let sources = [
            (OwnSource::Camera, EN.own_source_camera),
            (OwnSource::Dice, EN.own_source_dice),
            (OwnSource::Coins, EN.own_source_coins),
            (OwnSource::Cards, EN.own_source_cards),
            (OwnSource::PointerKeys, EN.own_source_pointer_keys),
        ];
        blocks.push(Block::Buttons(
            sources
                .into_iter()
                .filter(|(s, _)| match s {
                    OwnSource::Camera => {
                        !state.offers.no_camera
                            && (!view.facts.cameras.is_empty() || page.wants_camera())
                    }
                    OwnSource::PointerKeys => state.offers.pointer_keys,
                    _ => true,
                })
                .map(|(s, label)| {
                    let chosen = page.chosen() && page.source() == s;
                    button(
                        state,
                        view,
                        label,
                        Style::Outlined,
                        chosen,
                        Press::Source(s),
                    )
                })
                .collect(),
        ));
        if page.chosen() {
            pad(state, view, page, &mut blocks);
            batch(state, view, page, &mut blocks);
        }
        if let Some(line) = added(&counts) {
            blocks.push(para(Shown::made(line)));
        }
        crate::Model(Content(blocks))
    }
}

const FACES: [&str; 6] = ["1", "2", "3", "4", "5", "6"];

/// A die's six faces as pad keys, each sending `press(face)`.
pub(crate) fn dice_faces<A>(press: impl Fn(u8) -> A) -> Vec<Face<A>> {
    (1..=6u8)
        .map(|f| Face {
            label: Shown::plain(FACES[usize::from(f) - 1]),
            look: Look::Secondary,
            press: press(f),
        })
        .collect()
}

fn pad<'s>(state: &State, view: &View<'_>, page: &Own, blocks: &mut Vec<Block<'s, Press>>) {
    match page.source() {
        OwnSource::Camera => {
            let live = page.frame_live();
            let shutter = ButtonModel {
                label: Shown::plain(EN.create_camera_shutter),
                style: Style::Tonal,
                offered: if live {
                    gate(state, view, Press::Frame)
                } else {
                    Offered::No
                },
                chosen: false,
                icon: None,
            };
            blocks.push(Block::Buttons(vec![shutter]));
            let line = match page.last_frame() {
                Some(st) => fill(EN.keygen_luma_values, &[&st.distinct.to_string()]),
                None if live => EN.keygen_camera_active.to_string(),
                None => EN.keygen_waiting_camera.to_string(),
            };
            blocks.push(para(Shown::made(Text::of(&line))));
        }
        OwnSource::Dice => {
            blocks.push(Block::Buttons(
                [(EN.keygen_typed, true), (EN.keygen_buttons, false)]
                    .into_iter()
                    .map(|(label, on)| {
                        button(
                            state,
                            view,
                            label,
                            Style::Outlined,
                            page.typing() == on,
                            Press::Typing(on),
                        )
                    })
                    .collect(),
            ));
            if page.typing() {
                blocks.push(Block::Field(FieldModel {
                    keys: faraday_organisms::KeyFn::root(faraday_organisms::Typing::Private),
                    edit: None,
                    label: Some(Shown::plain(EN.keygen_dice_faces_caption)),
                    text: Shown::made(page.rolls_text()),
                    focused: true,
                    error: None,
                    offered: gate(state, view, Press::Typing(true)),
                }));
            } else {
                blocks.push(Block::Pad(PadModel::Dice {
                    faces: dice_faces(Press::Roll),
                    touch: None,
                }));
            }
        }
        OwnSource::Coins => {
            let face = |label: &'static str, heads| Face {
                label: Shown::plain(label),
                look: Look::Secondary,
                press: Press::Flip(heads),
            };
            blocks.push(Block::Pad(PadModel::Coin {
                heads: face(EN.create_heads, true),
                tails: face(EN.create_tails, false),
            }));
        }
        OwnSource::Cards => {
            let rank = page.rank();
            let cards = page.cards();
            let ranks = RANKS
                .iter()
                .enumerate()
                .map(|(r, c)| Face {
                    label: Shown::made(Text::from_char(*c)),
                    look: if rank == Some(r as u8) {
                        Look::Selected
                    } else {
                        Look::Secondary
                    },
                    press: Press::Rank(r as u8),
                })
                .collect();
            let suits = SUITS
                .iter()
                .enumerate()
                .map(|(s, c)| {
                    let taken = rank
                        .and_then(|r| card_index(r, s as u8))
                        .is_some_and(|i| cards.drawn(i));
                    Face {
                        label: Shown::made(Text::from_char(*c)),
                        look: if rank.is_none() || taken {
                            Look::Disabled
                        } else {
                            Look::Secondary
                        },
                        press: Press::Suit(s as u8),
                    }
                })
                .collect();
            let deck = fill(
                EN.keygen_deck_status,
                &[&cards.deck().to_string(), &cards.in_deck().to_string()],
            );
            blocks.push(Block::Pad(PadModel::Cards {
                ranks,
                suits,
                deck: Shown::made(Text::of(&deck)),
            }));
        }
        OwnSource::PointerKeys => {
            blocks.push(para(Shown::plain(EN.own_pointer_keys_area)));
            let (moves, keys) = page.pointer_keys();
            let taken = fill(
                EN.own_pointer_keys_taken,
                &[
                    &count(moves, EN.own_pointer_move, EN.own_pointer_moves),
                    &count(keys, EN.own_key, EN.own_keys),
                ],
            );
            blocks.push(para(Shown::made(Text::of(&taken))));
        }
    }
}

/// What the batch holds, what the last press could not do, and Undo, Clear and Add.
fn batch<'s>(state: &State, view: &View<'_>, page: &Own, blocks: &mut Vec<Block<'s, Press>>) {
    let source = page.source();
    let counted = matches!(
        source,
        OwnSource::Dice | OwnSource::Coins | OwnSource::Cards
    );
    if counted {
        let n = page.batch_len();
        let (one, many) = nouns(source);
        let noun = if n == 1 { one } else { many };
        let line = if source == OwnSource::Dice {
            let bits = format!("{:.1}", page.dice_bits());
            fill(EN.own_batch_bits, &[&n.to_string(), noun, &bits])
        } else {
            fill(EN.own_batch, &[&n.to_string(), noun])
        };
        blocks.push(para(Shown::made(Text::of(&line))));
        if source == OwnSource::Dice && page.dice_enough() {
            blocks.push(para(Shown::plain(EN.own_enough_256)));
        }
    }
    if let Some(note) = page.note() {
        blocks.push(Block::Lost(CautionModel {
            text: Shown::plain(Note::words(note)),
            size: CautionSize::Body,
        }));
    }
    if counted {
        let mut items = vec![
            button(state, view, EN.keygen_undo, Style::Text, false, Press::Undo),
            button(
                state,
                view,
                EN.keygen_clear,
                Style::Text,
                false,
                Press::Clear,
            ),
        ];
        if page.can_add() {
            items.push(button(
                state,
                view,
                EN.own_add,
                Style::Filled,
                false,
                Press::Add,
            ));
        }
        blocks.push(Block::Buttons(items));
    }
    let hint = match source {
        OwnSource::Dice => Some(EN.own_dice_keys),
        OwnSource::Coins => Some(EN.own_coin_keys),
        OwnSource::Cards => Some(EN.keygen_type_the_rank),
        OwnSource::Camera => Some(EN.own_camera_keys),
        OwnSource::PointerKeys => None,
    };
    if let Some(hint) = hint {
        blocks.push(para(Shown::plain(hint)));
    }
}
