//! The Randomness row (DESIGN §4.1; `docs/OWN-RANDOMNESS.md` §8.2): what the session's randomness
//! is made of and **Add randomness**, above a press that draws the system's randomness. A screen
//! declares the press; this words and places the row, and says the same status line Add
//! randomness itself does, from the same counts.

use faraday_kernel::View;
use faraday_kernel::session::{OwnCounts, OwnSource};
use faraday_organisms::content::Block;
use faraday_organisms::{ActionRowModel, ButtonModel, Offered, Shown, Style};
use faraday_port::bytes::EntropySource;
use faraday_strings::{EN, fill};
use faraday_text::Text;

/// The Randomness row, its press `offered`: what opens Add randomness.
pub fn randomness_row<'s, A>(view: &View<'_>, offered: Offered<A>) -> Block<'s, A> {
    Block::Action(ActionRowModel {
        headline: Shown::plain(EN.own_randomness),
        supporting: Shown::made(own_status(
            view.facts.entropy_source,
            &view.session.own_counts(),
        )),
        action: ButtonModel::new(Shown::plain(EN.own_add_randomness), Style::Text, offered),
    })
}

/// The nouns of a source's count: one, many.
#[must_use]
pub fn own_nouns(source: OwnSource) -> (&'static str, &'static str) {
    match source {
        OwnSource::Camera => (EN.own_camera_frame, EN.own_camera_frames),
        OwnSource::Dice => (EN.own_dice_roll, EN.own_dice_rolls),
        OwnSource::Coins => (EN.own_coin_flip, EN.own_coin_flips),
        OwnSource::Cards => (EN.own_card, EN.own_cards),
        OwnSource::PointerKeys => (EN.own_pointer_key, EN.own_pointer_keys),
    }
}

/// A count with its noun: "6 dice rolls".
#[must_use]
pub fn own_count(n: u32, one: &str, many: &str) -> String {
    fill(
        EN.own_count,
        &[&n.to_string(), if n == 1 { one } else { many }],
    )
}

/// "System: getrandom(2) · your own: 6 dice rolls, 3 cards".
#[must_use]
pub fn own_status(source: Option<EntropySource>, c: &OwnCounts) -> Text {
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
        let (one, many) = own_nouns(source);
        yours.push_str(&own_count(n, one, many));
    }
    if yours.is_empty() {
        yours.push_str(EN.own_none);
    }
    Text::of(&fill(EN.own_status, &[&system, &yours]))
}
