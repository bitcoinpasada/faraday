use faraday_bip::keys::Fingerprint;
use faraday_forms::Form;
use faraday_kernel::{KruxFrom, Line, Public, Refused, Show, View, Worded};
use faraday_keys::xprv::XprvFacts;
use faraday_organisms::content::{Block, Content, Organism};
use faraday_organisms::{ButtonModel, Offered, Shown, Style};
use faraday_present::{Present, offer, pass_model_keyed};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::model::Fills;
use crate::state::{Back, More, Problem, XprvRead};
use crate::{AddKey, Model, Msg, Press, Refusal, State};

/// What a key added says.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Said {
    /// The key of this fingerprint was added.
    Added(Fingerprint),
    /// A spend's missing key was added: its fingerprint, its place in the wallet from 0, and how
    /// many more the wallet needs to spend.
    WalletKey(Fingerprint, usize, usize),
}

impl Worded for Said {
    fn names_key(&self) -> Option<Fingerprint> {
        match self {
            Said::Added(fp) | Said::WalletKey(fp, ..) => Some(*fp),
        }
    }

    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Said::Added(fp) => Line::Filled(Text::fill(
                show.strings().entry_add_key_added,
                &[&Text::formatted(format_args!("{fp}"))],
            )),
            Said::WalletKey(_, n, short) => {
                Line::Filled(faraday_present::wallet_key_added(*n, *short))
            }
        }
    }
}

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::SelfTest => Line::Fixed(s.vault_load_after_selftest),
            Refusal::Stick(medium) => Line::Filled(Text::fill(
                s.stick_keys_keys_load,
                &[show.medium(*medium).noun()],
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
fn problem_text(p: &Problem, begun: &crate::Begin, s: &'static Strings) -> Text {
    match p {
        Problem::Slot(why) => Text::of(match why {
            faraday_ways_in::SlotRefusal::NotAKey => s.app_not_wallet_key,
            faraday_ways_in::SlotRefusal::EverySlot => s.restore_refusal_every,
        }),
        Problem::NotOfWallet { got, wallet } => Text::fill(
            s.wallet_these_words,
            &[&Text::formatted(format_args!("{got}")), wallet],
        ),
        Problem::WrongKey { wanted, got } => Text::fill(
            s.signer_wrong_seed,
            &[
                &Text::formatted(format_args!("{got}")),
                &Text::formatted(format_args!("{wanted}")),
            ],
        ),
        Problem::NotInList { at, language } => {
            faraday_present::word_fault(faraday_word_grid::Fault::NotInList {
                at: *at,
                language: *language,
            })
        }
        Problem::EmptyBox(at) => {
            faraday_present::word_fault(faraday_word_grid::Fault::Empty { at: *at })
        }
        Problem::Mnemonic(e) => faraday_strings::bip::bip39_error(e),
        Problem::Part(why) => faraday_present::part_problem(why, s),
        Problem::Hex(r) => match r {
            faraday_keys::xprv::HexSeedRefusal::NotHex => Text::of(s.forms_hex_not_hex),
            faraday_keys::xprv::HexSeedRefusal::OddDigits(n) => {
                Text::fill(s.forms_hex_odd, &[&Text::num(*n as u64)])
            }
            faraday_keys::xprv::HexSeedRefusal::Length(n) => {
                Text::fill(s.forms_hex_length, &[&Text::num(*n as u64)])
            }
        },
        Problem::Unwanted(why) => begun
            .string
            .as_ref()
            .map_or_else(Text::new, |w| crate::wanted::words(why, w, s)),
        Problem::Keys(r) => faraday_present::refused::refusal_words(s, r),
        Problem::PastedCount(n) => Text::fill(
            s.paste_words_count,
            &[&Text::formatted(format_args!("{n}"))],
        ),
        Problem::Electrum(why) => Text::of(match why {
            faraday_bip::electrum::Error::Old => s.forms_electrum_old,
            faraday_bip::electrum::Error::TwoFactor => s.forms_electrum_two_factor,
            faraday_bip::electrum::Error::NotElectrum => s.forms_electrum_not_a_seed,
        }),
        Problem::Pass(why) => Text::of(match why {
            faraday_pass_field::Refused::Ascii => s.passphrase_ascii_only,
            faraday_pass_field::Refused::TooLong => s.passphrase_too_long,
            faraday_pass_field::Refused::Stick => {
                return Text::fill(s.stick_keys_keys_load, &[s.medium_stick_inline]);
            }
        }),
    }
}

/// What a typed extended private key says of itself before it loads (`docs/KEY-FORMS.md` §6.1):
/// its depth, parent fingerprint and child number, and the fingerprint of a master key, or the
/// line that it is not one.
fn xprv_facts<'s>(f: &XprvFacts, s: &'static Strings) -> Vec<Block<'s, Press>> {
    let fact = |label: &'static str, value: Text| Block::Fact {
        label: Shown::plain(label),
        value: Shown::made(value),
        mono: true,
    };
    let child = if f.hardened {
        Text::formatted(format_args!("{}'", f.index))
    } else {
        Text::formatted(format_args!("{}", f.index))
    };
    let mut blocks = vec![
        fact(
            s.forms_xprv_depth,
            Text::formatted(format_args!("{}", f.depth)),
        ),
        fact(
            s.forms_xprv_parent,
            Text::formatted(format_args!("{}", f.parent)),
        ),
        fact(s.forms_xprv_child, child),
    ];
    blocks.push(match f.fingerprint {
        Some(fp) => fact(
            s.forms_xprv_fingerprint,
            Text::formatted(format_args!("{fp}")),
        ),
        None => Block::Refused(Shown::plain(s.forms_xprv_below_master)),
    });
    blocks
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

/// The line of a form typed as text, drawn from the ways-in part's text field: private, with the
/// field's own caret, selection and keys. Tab is the line's own where the word typed can become
/// one word only.
fn line_field<'s>(state: &'s State, view: &View<'s>) -> faraday_organisms::FieldModel<'s, Press> {
    let read = faraday_ways_in::Read::of(&state.ways);
    faraday_present::text_field_model(
        &read.field(),
        Some(Shown::plain(state.form().name())),
        !state.on_passphrase,
        gate(
            state,
            view,
            Press::Ways(faraday_ways_in::Press::Field(
                faraday_text_field::Press::Field,
            )),
        ),
        |p| Press::Ways(faraday_ways_in::Press::Field(p)),
        faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, Press::Line)
            .of(faraday_present::correction::line_kind(
                &state.correction,
                state.form(),
            ))
            .tab(faraday_ways_in::tab_ready(&state.ways)),
    )
}

impl Present for AddKey {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let s = show.strings();
        let mut blocks = Vec::new();
        let mut pass = None;
        // Check a signer's seed step names the key it asks for (`docs/SIGNER-CHECK.md` §12), and so
        // does a wallet's one empty slot.
        let asked = match state.begun.back {
            Back::SignerCheck => Some(s.signer_seed_of),
            Back::EmptySlot => Some(s.entry_add_key),
            _ => None,
        };
        let string = state.wanted_string();
        let string = string.map(|w| Text::fill(s.c32_round_heading, &[&w.letter(), &w.identifier]));
        blocks.push(Block::Heading(match asked.zip(state.begun.wanted) {
            _ if string.is_some() => Shown::made(string.unwrap_or_default()),
            Some((line, fp)) => {
                Shown::made(Text::fill(line, &[&Text::formatted(format_args!("{fp}"))]))
            }
            // A spend's missing key names its wallet (`docs/WALLETS.md` §4).
            None => match state.begun.wallet.and_then(|w| view.session.wallet(w)) {
                Some(w) => Shown::made(Text::fill(s.entry_add_key_title, &[&w.name])),
                None => Shown::plain(s.entry_add_a_key),
            },
        }));
        // The ways in: the scan and the forms the opener shows first, then Other forms.
        blocks.push(Block::Part(Organism::WaysIn(faraday_present::ways_model(
            &faraday_present::Ways::of(
                &faraday_ways_in::Read::of(&state.ways),
                state.begun.opening,
                Press::Ways,
                |_| true,
            ),
        ))));
        // Check a signer's seed: the vaults' ways to it, after the ways in (`main`'s Open a vault).
        let vault_button =
            |label, style, press| ButtonModel::new(label, style, gate(state, view, press));
        blocks.extend(crate::vault::ways(state, view, s, vault_button));
        let form = state.form();
        // A Krux code is read, never typed: its form is the two ways to a code and nothing else
        // (`docs/KEF.md` §15.2).
        if form == Form::Krux {
            blocks.push(faraday_present::krux_way::ways(
                view,
                show,
                |from| match from {
                    KruxFrom::Scan => gate(state, view, Press::KruxScan),
                    KruxFrom::File(id) => gate(state, view, Press::KruxFile(id)),
                    KruxFrom::Code(_) => Offered::No,
                },
            ));
            return Model(Content(blocks), None, Fills::default());
        }
        if matches!(form, Form::Slip39 | Form::Codex32 | Form::Xor) {
            blocks.extend(faraday_present::parts_in_marked(&state.parts, form, |s| {
                state.correction.mark_of(s)
            }));
        }
        if state.corrects() {
            blocks.push(faraday_present::correction::tick(
                &state.correction,
                Press::Correct,
            ));
        }
        if state.typed() {
            let words = if matches!(form, Form::Words | Form::Electrum) {
                state.ways.grid().filled()
            } else {
                state.line().split_whitespace().count()
            };
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.entry_status_words,
                &[&Text::num(words as u64)],
            ))));
        }
        if let Some(clash) = &state.clash {
            blocks.extend(faraday_present::part_clash(
                clash,
                gate(state, view, Press::Keep),
                gate(state, view, Press::Replace),
            ));
        }
        if form == Form::Xprv
            && let Some(XprvRead(f)) = &state.xprv
        {
            blocks.extend(xprv_facts(f, s));
        }
        if let Some(p) = &state.problem {
            blocks.push(Block::Refused(Shown::made(problem_text(
                p,
                &state.begun,
                s,
            ))));
        }
        if state.already {
            blocks.push(Block::Heading(Shown::plain(s.codex32_form_already_in)));
        }
        // What the correction shows stands in place of the line.
        let correcting = state.correction.is_open();
        if correcting {
            let keys =
                faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, Press::Line);
            blocks.extend(faraday_present::correction::blocks(
                &state.correction,
                Press::Correct,
                (keys, gate(state, view, Press::Retype)),
            ));
        }
        if state.ways.types_in_field() && !correcting {
            blocks.push(Block::Field(line_field(state, view)));
            blocks.extend(faraday_present::never_real_seed(view.mode.online));
        }
        if state.corrects() {
            blocks.extend(faraday_present::check_string::found(
                &state.checking,
                crate::CHECKED,
                Press::Check,
            ));
            let more = [
                (More::Rest, s.c32r_make_the_rest),
                (More::Share, s.c32r_add_a_share),
            ];
            let mut ways: Vec<_> = more
                .into_iter()
                .filter(|_| state.offers_more())
                .map(|(kind, label)| {
                    let chosen = state.making == Some(kind);
                    button(
                        state,
                        view,
                        label,
                        Style::Outlined,
                        Press::More(kind),
                        chosen,
                    )
                })
                .collect();
            ways.push(faraday_present::check_string::button(
                &state.checking,
                gate(
                    state,
                    view,
                    Press::Check(faraday_ways_in::check::Press::Toggle),
                ),
            ));
            blocks.push(Block::Buttons(ways));
        }
        if matches!(form, Form::Words | Form::Electrum) {
            let count = |n: u8| {
                gate(
                    state,
                    view,
                    Press::Ways(faraday_ways_in::Press::Grid(
                        faraday_word_grid::Press::Count(n),
                    )),
                )
            };
            blocks.extend(faraday_present::word_grid(
                &faraday_word_grid::Read::of(state.ways.grid()),
                &faraday_present::Grid {
                    count_label: s.entry_words_n,
                    heading: None,
                    count: &count,
                    key: Press::Words,
                    pick: Press::Candidate,
                    place: Press::WordsAt,
                    field: gate(state, view, Press::Field),
                    focused: state.grid_has_caret() && !state.on_passphrase,
                    online: view.mode.online,
                },
            ));
        }
        if matches!(
            form,
            Form::Words | Form::Slip39 | Form::Xor | Form::Electrum
        ) {
            let which = faraday_pass_field::Which::First;
            // The words form's grid and a form's line have the keys until the passphrase is
            // pressed: the passphrase is pressable all the while but drawn focused only where it
            // has them.
            let grid_has_keys = !state.on_passphrase;
            pass = Some(state.pass.read(which, true, view));
            // The part holds a pair all the while; the repeat is drawn only over some forms.
            let mut read = state.pass.read(which, true, view).cautioned();
            if !state.pair() {
                read = read.alone();
            }
            // The words or the line stand over the boxes: a press on one brings the panel's
            // keyboard up.
            let keys = || {
                faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, Press::PassKey)
                    .of(faraday_organisms::KeyKind::TextOnPress)
            };
            let mut first = pass_model_keyed(read, Press::Pass, keys());
            first.focused &= !grid_has_keys;
            blocks.push(Block::Pass(first));
            if state.pair() {
                let mut again = pass_model_keyed(
                    state
                        .pass
                        .read(faraday_pass_field::Which::Again, true, view)
                        .cautioned(),
                    Press::Pass,
                    keys(),
                );
                again.focused &= !grid_has_keys;
                blocks.push(Block::Pass(again));
            }
        }
        let (primary, press) = if matches!(form, Form::Words | Form::Electrum) {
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
            let mut part = button(
                state,
                view,
                if state.checking.on() {
                    s.codex32_form_check_it
                } else {
                    s.entry_form_add_share
                },
                Style::Tonal,
                Press::Part,
                false,
            );
            if correcting {
                part.offered = Offered::No;
            }
            row.insert(0, part);
        }
        blocks.push(Block::Buttons(row));
        blocks.push(faraday_present::stick_way::key_file(
            view,
            show,
            Press::Stick,
        ));
        Model(
            Content(blocks),
            pass,
            Fills {
                sample: crate::sample::offered(state, view),
                paste: crate::sample::paste_offered(state, view),
            },
        )
    }

    /// Practice's **Use faraday** while the passphrase field offers it (empty and untouched this
    /// visit, MODES §6.1): handed to the host strip, never drawn in the field. A pair hands one,
    /// which fills both.
    fn aids<'s>(
        model: &Model<'s>,
        view: &View<'s>,
        show: &Show<'s>,
    ) -> faraday_present::aids::Aids<'s, Press> {
        let mut aids = faraday_present::aids::Aids::new(view);
        let s = show.strings();
        if model.2.sample {
            aids.offer(
                Shown::plain(s.use_a_sample),
                Shown::plain(s.samples_aid_short),
                Offered::Yes(Press::Sample),
            );
        }
        if model.2.paste {
            aids.offer(
                Shown::plain(s.paste_words),
                Shown::plain(s.paste_words),
                Offered::Yes(Press::Paste),
            );
        }
        if let Some(field) = &model.1 {
            aids.pass_chip(field, Offered::Yes(Press::UseFaraday), show);
        }
        aids
    }
}
