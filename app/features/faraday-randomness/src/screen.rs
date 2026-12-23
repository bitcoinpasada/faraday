//! The dice entry as blocks (`main`'s `dice_entry/screen.rs`): Generate with dice on Create a
//! vault. A host puts them in its own page, wrapping the entry's presses as its own.

use faraday_bip::diceware::List;
use faraday_organisms::content::Block;
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, Face, FieldModel, KeyFn, KeyKind, Look, Offered,
    PadModel, Pill, Pressed, Shown, Style, Typing, WordGridModel,
};
use faraday_strings::{EN, fill};
use faraday_text::Text;

use crate::dice::{DiceEntry, Part, dice_aim, dice_word_indices, dice_words};
use crate::present::{dice_faces, para, plain_button};
use faraday_dice::{Act, Pad, PerClick, STRONG_BITS};

/// What the host gives the drawing: how a press of the entry is wrapped as its own, the press
/// that puts the keys on the rolls, whether the computer's roller is offered, and the
/// passphrase's cost in bits for the strength line.
pub struct Ask<A> {
    /// Wraps a press of the dice entry as the host's own press.
    pub wrap: fn(Pad) -> A,
    /// The press that puts the keys on the rolls.
    pub on_rolls: A,
    /// The press a key typed in the entry's boxes makes: the host's of `Pad::Key`.
    pub keys: fn(faraday_port::event::Typed) -> A,
    /// Whether the computer's roller is offered.
    pub roller: bool,
    /// The passphrase's cost in bits, for the strength line.
    pub cost_bits: f32,
}

/// The route of the rolls' box: the rolls are a secret, and their keyboard comes up by a press on
/// the box.
fn rolls_keys<A: 'static>(press: fn(faraday_port::event::Typed) -> A) -> KeyFn<A> {
    KeyFn::new(Typing::Private, press).of(KeyKind::TextOnPress)
}

/// The strength line for `rolls` read in `list`, and whether it counts as strong.
fn strength(cost_bits: f32, rolls: &str, list: List) -> (String, bool) {
    let words = dice_words(rolls, list).len();
    let per = list.dice_per_word();
    let left = rolls.len() % per;
    let own = words as f32 * list.bits_per_word();
    let next = if left > 0 {
        format!(
            " {}",
            fill(
                EN.vault_dice_for_the_next_word,
                &[&left.to_string(), &per.to_string()]
            )
        )
    } else {
        String::new()
    };
    let line = fill(
        EN.vault_dice_strength,
        &[
            &words.to_string(),
            if words == 1 {
                EN.vault_word
            } else {
                EN.vault_words_inline
            },
            &format!("{own:.1}"),
            &format!("{:.1}", own + cost_bits),
            &next,
        ],
    );
    (line, list.bits(words) >= STRONG_BITS)
}

/// The blocks of the open entry: the lists, the rolls and the pad, the words the rolls make,
/// their strength, the roller where it is offered, and Use and Cancel. None while it is shut.
pub fn blocks<'s, A: Pressed>(
    entry: &'s DiceEntry,
    focus: Option<Part>,
    ask: &Ask<A>,
) -> Vec<Block<'s, A>> {
    let (Some(list), rolls) = (entry.list(), entry.rolls()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    out.push(Block::Heading(Shown::plain(EN.dice_list_title)));
    let lists = [
        (List::Large, EN.dice_list_large),
        (List::Short1, EN.dice_list_short1),
        (List::Short2, EN.dice_list_short2),
    ];
    out.push(Block::Buttons(
        lists
            .iter()
            .enumerate()
            .map(|(k, (l, name))| {
                plain_button(
                    name,
                    Style::Outlined,
                    *l == list,
                    (ask.wrap)(Pad::List(k as u8)),
                )
            })
            .collect(),
    ));
    let per = fill(EN.vault_dice_per_word, &[&list.dice_per_word().to_string()]);
    out.push(para(Shown::made(Text::of(&per))));
    out.push(Block::Field(FieldModel {
        keys: rolls_keys(ask.keys),
        edit: None,
        label: Some(Shown::plain(EN.keygen_dice_faces_caption)),
        text: Shown::secret(rolls),
        focused: focus == Some(Part::Dice),
        error: None,
        offered: Offered::Yes(ask.on_rolls.clone()),
    }));
    let mut faces = dice_faces(|f| (ask.wrap)(Pad::Face(f)));
    faces.push(Face {
        label: Shown::plain("\u{232b}"),
        look: Look::Secondary,
        press: (ask.wrap)(Pad::Face(0)),
    });
    out.push(Block::Pad(PadModel::Dice { faces, touch: None }));
    let words = dice_words(rolls, list);
    // Each word a pill that opens it in its list, as New key shows its words.
    let place = List::ALL.iter().position(|l| *l == list).unwrap_or(0) as u8;
    out.push(Block::Words(WordGridModel::Pills {
        line: Shown::plain(EN.vault_no_word_yet),
        hint: Shown::plain(EN.wordlist_press_a_word),
        words: words
            .iter()
            .zip(dice_word_indices(rolls, list))
            .map(|(w, i)| Pill {
                // A passphrase's word: as secret as the rolls that spell it.
                word: faraday_present::reveal::or_masked(None, w),
                press: (ask.wrap)(Pad::Word(place, i)),
            })
            .collect(),
    }));
    let (line, strong) = strength(ask.cost_bits, rolls, list);
    let line = Shown::made(Text::of(&line));
    out.push(if strong {
        Block::Good(CautionModel {
            text: line,
            size: CautionSize::Body,
        })
    } else {
        para(line)
    });
    out.push(para(Shown::made(dice_aim(list))));
    if ask.roller {
        let roller = entry.roller();
        if roller.per() == PerClick::Typed {
            // Over the buttons: where Number was pressed is in view, and what is under it may not be.
            out.push(Block::Field(faraday_present::number_field_model(
                roller.typed(),
                Shown::plain(EN.roller_number),
                focus == Some(Part::Rolls),
                Offered::Yes((ask.wrap)(Pad::Roller(Act::Count))),
                ask.keys,
            )));
        }
        out.push(Block::Buttons(roller_buttons(entry, &ask.wrap)));
    }
    let use_words = ButtonModel {
        label: Shown::plain(EN.vault_use_these_words),
        style: Style::Filled,
        offered: if words.is_empty() {
            Offered::No
        } else {
            Offered::Yes((ask.wrap)(Pad::Use))
        },
        chosen: false,
        icon: None,
    };
    out.push(Block::Buttons(vec![
        use_words,
        plain_button(
            EN.vault_cancel,
            Style::Outlined,
            false,
            (ask.wrap)(Pad::Close),
        ),
    ]));
    out
}

/// The roller's Roll or Stop and Rolls per click.
fn roller_buttons<'s, A>(entry: &DiceEntry, wrap: &fn(Pad) -> A) -> Vec<ButtonModel<'s, A>> {
    let r = entry.roller();
    let mut items = vec![if r.rolling() {
        plain_button(
            EN.roller_stop,
            Style::Tonal,
            false,
            wrap(Pad::Roller(Act::Stop)),
        )
    } else {
        plain_button(
            EN.roller_roll,
            Style::Tonal,
            false,
            wrap(Pad::Roller(Act::Roll)),
        )
    }];
    for (label, per) in [
        (EN.roller_one, PerClick::One),
        (EN.roller_five, PerClick::Five),
        (EN.roller_ten, PerClick::Ten),
        (EN.roller_to_the_end, PerClick::ToEnd),
    ] {
        items.push(plain_button(
            label,
            Style::Outlined,
            r.per() == per,
            wrap(Pad::Roller(Act::Per(per))),
        ));
    }
    items.push(plain_button(
        EN.roller_number,
        Style::Outlined,
        r.per() == PerClick::Typed,
        wrap(Pad::Roller(Act::Count)),
    ));
    items
}
