//! What a key's parts say as they are typed (`main`'s `entry_form`): how many are in, the question
//! over two codex32 strings at one index, and why a line is no part. Add a key and Check a seed's
//! Seed card draw them from here.

use faraday_forms::Form;
use faraday_organisms::content::Block;
use faraday_organisms::{ButtonModel, Offered, Shown, Style};
use faraday_strings::{EN, Strings};
use faraday_text::Text;
use faraday_ways_in::{Clash, PartProblem, Parts, bad_checksum, share_letter};

/// How many parts of `form` are in; nothing before the first.
pub fn parts_count<'s, A>(parts: &Parts, form: Form) -> Option<Block<'s, A>> {
    let count = parts.count(form);
    (count > 0).then(|| {
        Block::Heading(Shown::made(if count == 1 {
            Text::of(EN.entry_form_count_one)
        } else {
            Text::fill(EN.entry_form_count_many, &[&Text::num(count as u64)])
        }))
    })
}

/// Another string is in at the index of the one typed (`docs/CODEX32.md` §8.5): which index, and
/// the two answers.
pub fn part_clash<'s, A>(
    clash: &Clash,
    keep: Offered<A>,
    replace: Offered<A>,
) -> [Block<'s, A>; 2] {
    [
        Block::Heading(Shown::made(Text::fill(
            EN.codex32_form_clash,
            &[&Text::formatted(format_args!("{}", clash.letter()))],
        ))),
        Block::Buttons(vec![
            ButtonModel::new(Shown::plain(EN.codex32_form_keep), Style::Filled, keep),
            ButtonModel::new(Shown::plain(EN.codex32_form_replace), Style::Tonal, replace),
        ]),
    ]
}

/// Why what was typed is no part of the key.
#[must_use]
pub fn part_problem(p: &PartProblem, s: &Strings) -> Text {
    match p {
        PartProblem::NotSlip39(e) => Text::fill(
            s.forms_not_slip39_share,
            &[&faraday_strings::bip::slip39_error(e)],
        ),
        PartProblem::ShareDuplicate => Text::of(s.forms_share_duplicate),
        PartProblem::SharesFull => Text::of(s.forms_shares_full),
        PartProblem::NotCodex32 { error, index } => match index {
            Some(b's') if bad_checksum(error) => Text::of(s.codex32_form_secret_fails),
            Some(i) if bad_checksum(error) => Text::fill(
                s.codex32_form_share_fails,
                &[&Text::formatted(format_args!("{}", share_letter(*i)))],
            ),
            _ => Text::fill(
                s.forms_not_a_codex32,
                &[&faraday_strings::bip::codex32_error(error)],
            ),
        },
        PartProblem::OtherSeedString => Text::of(s.forms_other_seed_string),
        PartProblem::NotWords(e) => Text::fill(
            s.forms_not_bip_39_words,
            &[&faraday_strings::bip::bip39_error(e)],
        ),
        PartProblem::EveryPartHas => Text::of(s.forms_every_part_has),
        PartProblem::XorNeeds => Text::of(s.forms_seed_xor_needs),
    }
}
