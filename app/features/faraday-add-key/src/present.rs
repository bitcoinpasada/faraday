use faraday_bip::keys::Fingerprint;
use faraday_forms::Form;
use faraday_kernel::{Line, Public, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{ButtonModel, Offered, Shown, Style};
use faraday_present::{Present, offer, pass_model};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::state::Problem;
use crate::{AddKey, Model, Msg, Press, Refusal, State};

/// What a key added says.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Said {
    /// The key of this fingerprint was added.
    Added(Fingerprint),
}

impl Worded for Said {
    fn names_key(&self) -> Option<Fingerprint> {
        match self {
            Said::Added(fp) => Some(*fp),
        }
    }

    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Said::Added(fp) => Line::Filled(Text::fill(
                show.strings().entry_add_key_added,
                &[&Text::formatted(format_args!("{fp}"))],
            )),
        }
    }
}

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::SelfTest => Line::Fixed(s.vault_load_after_selftest),
            Refusal::Stick(card) => Line::Filled(Text::fill(
                s.stick_keys_keys_load,
                &[if *card {
                    s.medium_card_or_stick_inline
                } else {
                    s.medium_stick_inline
                }],
            )),
            Refusal::Differ => Line::Fixed(s.pass_pair_differ),
            Refusal::Eye => Line::Fixed(s.vault_show_passphrases),
            Refusal::NotReady => Line::Fixed(s.entry_form_nothing),
            Refusal::Unchecked => Line::Fixed(s.entry_form_no_check),
        }
    }
}

impl Refused for Refusal {}

/// What the last refusal says.
fn problem_text(p: &Problem, s: &'static Strings) -> Text {
    match p {
        Problem::Slot(why) => Text::of(match why {
            faraday_ways_in::SlotRefusal::NotAKey => s.app_not_wallet_key,
            faraday_ways_in::SlotRefusal::EverySlot => s.restore_refusal_every,
        }),
        Problem::WrongKey { wanted, got } => Text::fill(
            s.signer_wrong_seed,
            &[
                &Text::formatted(format_args!("{got}")),
                &Text::formatted(format_args!("{wanted}")),
            ],
        ),
        Problem::NotInList { at, language } => Text::fill(
            s.forms_word_not_in_list,
            &[
                &Text::num(u64::from(*at)),
                &Text::of(
                    faraday_word_grid::LANGUAGES
                        .get(usize::from(*language))
                        .map_or("", |l| l.name()),
                ),
            ],
        ),
        Problem::Mnemonic(e) => faraday_strings::bip::bip39_error(e),
        Problem::NotSlip39(e) => Text::fill(
            s.forms_not_slip39_share,
            &[&faraday_strings::bip::slip39_error(e)],
        ),
        Problem::ShareDuplicate => Text::of(s.forms_share_duplicate),
        Problem::SharesFull => Text::of(s.forms_shares_full),
        Problem::NotCodex32 { error, index } => {
            if crate::parts::bad_checksum(error)
                && let Some(i) = index
            {
                if *i == b's' {
                    return Text::of(s.codex32_form_secret_fails);
                }
                return Text::fill(
                    s.codex32_form_share_fails,
                    &[&Text::formatted(format_args!(
                        "{}",
                        crate::parts::share_letter(*i)
                    ))],
                );
            }
            Text::fill(
                s.forms_not_a_codex32,
                &[&faraday_strings::bip::codex32_error(error)],
            )
        }
        Problem::OtherSeedString => Text::of(s.forms_other_seed_string),
        Problem::NotWords(e) => Text::fill(
            s.forms_not_bip_39_words,
            &[&faraday_strings::bip::bip39_error(e)],
        ),
        Problem::EveryPartHas => Text::of(s.forms_every_part_has),
        Problem::XorNeeds => Text::of(s.forms_seed_xor_needs),
        Problem::Hex(r) => match r {
            faraday_keys::xprv::HexSeedRefusal::NotHex => Text::of(s.forms_hex_not_hex),
            faraday_keys::xprv::HexSeedRefusal::OddDigits(n) => {
                Text::fill(s.forms_hex_odd, &[&Text::num(*n as u64)])
            }
            faraday_keys::xprv::HexSeedRefusal::Length(n) => {
                Text::fill(s.forms_hex_length, &[&Text::num(*n as u64)])
            }
        },
        Problem::Keys(r) => match r {
            faraday_keys::Refusal::Duplicate(fp) => Text::fill(
                s.wallet_is_already_loaded,
                &[&Text::formatted(format_args!("{fp}"))],
            ),
            faraday_keys::Refusal::Words(t) => Text::fill(s.wallet_not_a_valid, &[t]),
            faraday_keys::Refusal::StickAttached(noun) => {
                Text::fill(s.stick_keys_keys_load, &[*noun])
            }
            _ => Text::of(s.wallet_not_a_valid),
        },
        Problem::Pass(why) => Text::of(match why {
            faraday_pass_field::Refused::Ascii => s.passphrase_ascii_only,
            faraday_pass_field::Refused::TooLong => s.passphrase_too_long,
            faraday_pass_field::Refused::Stick => {
                return Text::fill(s.stick_keys_keys_load, &[s.medium_stick_inline]);
            }
        }),
    }
}

fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, AddKey>(state, &Msg::Press(press.clone()), press, view)
}

fn button<'s>(
    state: &State,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    press: Press,
    chosen: bool,
) -> ButtonModel<'s, Press> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: gate(state, view, press),
        chosen,
        icon: None,
    }
}

impl Present for AddKey {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let s = show.strings();
        let mut blocks = Vec::new();
        blocks.push(Block::Heading(Shown::plain(s.entry_add_a_key)));
        // The ways in: the forms the opener shows first, then Other forms.
        let opening = state.begun.opening;
        let ways: Vec<ButtonModel<'s, Press>> = opening
            .opener()
            .up_front_forms()
            .chain(
                opening
                    .opener()
                    .other_forms()
                    .into_iter()
                    .filter(|_| state.ways.other_forms()),
            )
            // The Krux code form is not built: no way is drawn that cannot be finished.
            .filter(|f| *f != Form::Krux)
            .map(|f| {
                button(
                    state,
                    view,
                    f.name(),
                    Style::Tonal,
                    Press::Ways(faraday_ways_in::Press::Form(f.code())),
                    f == state.form(),
                )
            })
            .collect();
        blocks.push(Block::Buttons(ways));
        if !state.ways.other_forms() {
            blocks.push(Block::Buttons(vec![button(
                state,
                view,
                s.entry_other_forms,
                Style::Text,
                Press::Ways(faraday_ways_in::Press::OtherForms),
                false,
            )]));
        }
        let form = state.form();
        let count = state.parts.count(form);
        if count > 0 {
            blocks.push(Block::Heading(Shown::made(if count == 1 {
                Text::of(s.entry_form_count_one)
            } else {
                Text::fill(s.entry_form_count_many, &[&Text::num(count as u64)])
            })));
        }
        if state.typed() {
            let words = if form == Form::Words {
                state.ways.grid().filled()
            } else {
                state.line.split_whitespace().count()
            };
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.entry_status_words,
                &[&Text::num(words as u64)],
            ))));
        }
        if let Some(clash) = &state.clash {
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.codex32_form_clash,
                &[&Text::formatted(format_args!(
                    "{}",
                    crate::parts::share_letter(clash.string.share_index())
                ))],
            ))));
            blocks.push(Block::Buttons(vec![
                button(
                    state,
                    view,
                    s.codex32_form_keep,
                    Style::Filled,
                    Press::Keep,
                    false,
                ),
                button(
                    state,
                    view,
                    s.codex32_form_replace,
                    Style::Tonal,
                    Press::Replace,
                    false,
                ),
            ]));
        }
        if let Some(p) = &state.problem {
            blocks.push(Block::Heading(Shown::made(problem_text(p, s))));
        }
        if matches!(form, Form::Words | Form::Slip39 | Form::Xor) {
            let which = faraday_pass_field::Which::First;
            let typing = view.facts.may_load_keys();
            blocks.push(Block::Pass(pass_model(
                state.pass.read(which, typing, view.mode.practice),
                Press::Pass,
            )));
            if state.pair() {
                blocks.push(Block::Pass(pass_model(
                    state
                        .pass
                        .read(faraday_pass_field::Which::Again, typing, view.mode.practice),
                    Press::Pass,
                )));
            }
        }
        let (primary, press) = if form == Form::Words {
            (s.entry_finish_add_key, Press::Add)
        } else {
            (s.entry_finish_add_key, Press::Recover)
        };
        let mut row = vec![
            button(state, view, primary, Style::Filled, press, false),
            button(
                state,
                view,
                s.entry_finish_clear,
                Style::Text,
                Press::Clear,
                false,
            ),
        ];
        // A share is added on the share forms only; a key's line has Add key alone.
        if matches!(form, Form::Slip39 | Form::Codex32 | Form::Xor) {
            row.insert(
                0,
                button(
                    state,
                    view,
                    s.entry_form_add_share,
                    Style::Tonal,
                    Press::Part,
                    false,
                ),
            );
        }
        // Scan a SeedQR is not built: its answer has no message yet.
        blocks.push(Block::Buttons(row));
        Model(Content(blocks))
    }
}
