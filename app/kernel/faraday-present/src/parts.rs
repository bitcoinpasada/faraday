//! What a key's parts say as they are typed (`main`'s `entry_form`): how many are in, the question
//! over two codex32 strings at one index, and why a line is no part. Add a key and Check a seed's
//! Seed card draw them from here.

use faraday_bip::codex32::Codex32;
use faraday_forms::Form;
use faraday_kernel::session::Mark;
use faraday_organisms::content::Block;
use faraday_organisms::{ButtonModel, CautionModel, CautionSize, Offered, Shown, Style};
use faraday_strings::{EN, Strings};
use faraday_text::Text;
use faraday_ways_in::{Clash, PartProblem, Parts, bad_checksum, share_letter};

/// What is in of `form` (`main`'s `lines`): how many, then a line for each, its place in the set and
/// never its words, and how many more of a codex32 set the open vaults keep.
pub fn parts_in<'s, A>(parts: &Parts, form: Form) -> Vec<Block<'s, A>> {
    parts_in_marked(parts, form, |_| None)
}

/// As [`parts_in`], and under each codex32 string that went in by a correction what it carries
/// (`docs/CODEX32.md` §8.4), as `mark` says.
pub fn parts_in_marked<'s, A>(
    parts: &Parts,
    form: Form,
    mark: impl Fn(&Codex32) -> Option<Mark>,
) -> Vec<Block<'s, A>> {
    let lines = lines(parts, form);
    let head = match lines.len() {
        0 => Text::of(EN.entry_form_nothing),
        1 => Text::of(EN.entry_form_count_one),
        n => Text::fill(EN.entry_form_count_many, &[&Text::num(n as u64)]),
    };
    let mut blocks = vec![Block::Heading(Shown::made(head))];
    let strings: &[Codex32] = match form {
        Form::Codex32 => parts.codex32(),
        _ => &[],
    };
    for (n, line) in lines.into_iter().enumerate() {
        blocks.push(Block::Good(CautionModel {
            text: Shown::made(line),
            size: CautionSize::Body,
        }));
        let mark = strings.get(n).and_then(&mark);
        blocks.extend(mark.and_then(crate::correction::string_mark));
    }
    blocks
}

fn lines(parts: &Parts, form: Form) -> Vec<Text> {
    let n = |n: u8| Text::num(u64::from(n));
    match form {
        Form::Slip39 => parts
            .slip39()
            .iter()
            .map(|s| {
                Text::fill(
                    EN.forms_group_of_member,
                    &[
                        &Text::num(u64::from(s.group_index()) + 1),
                        &n(s.group_count()),
                        &Text::num(u64::from(s.member_index()) + 1),
                        &n(s.member_threshold()),
                        &Text::formatted(format_args!("{:04x}", s.identifier())),
                    ],
                )
            })
            .collect(),
        Form::Codex32 => {
            let more = parts.codex32_in_vaults();
            parts
                .codex32()
                .iter()
                .map(|c| {
                    let id = Text::from_utf8_lossy(&c.identifier());
                    if c.is_secret() {
                        Text::fill(EN.forms_the_secret_id, &[&id])
                    } else {
                        let index = share_letter(c.share_index());
                        Text::fill(
                            EN.forms_share_id_needed,
                            &[
                                &Text::formatted(format_args!("{index}")),
                                &id,
                                &n(c.threshold()),
                            ],
                        )
                    }
                })
                .chain(
                    (more > 0).then(|| Text::fill(EN.c32r_in_vaults, &[&Text::num(more as u64)])),
                )
                .collect()
        }
        Form::Xor => (1..=parts.count(Form::Xor))
            .map(|i| {
                Text::fill(
                    EN.forms_part_words,
                    &[
                        &Text::num(i as u64),
                        &Text::num(parts.xor_part_words() as u64),
                    ],
                )
            })
            .collect(),
        Form::Words | Form::Krux | Form::Xprv | Form::HexSeed | Form::Electrum => Vec::new(),
    }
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
