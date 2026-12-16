use faraday_bip::keys::Fingerprint;
use faraday_forms::Form;
use faraday_kernel::{Line, Public, Refused, Show, View, Worded};
use faraday_keys::xprv::XprvFacts;
use faraday_organisms::content::{Block, Content, Organism};
use faraday_organisms::{ButtonModel, Offered, Shown, Style};
use faraday_present::{Present, offer, pass_model};
use faraday_strings::Strings;
use faraday_text::Text;
use faraday_ways_in::Way;

use crate::model::Fills;
use crate::state::{Back, Problem, XprvRead};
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
            .tab(crate::add::tab_ready(state)),
    )
}

impl Present for AddKey {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let s = show.strings();
        let mut blocks = Vec::new();
        let mut pass = None;
        // Check a signer's seed step names the key it asks for (`docs/SIGNER-CHECK.md` §12).
        blocks.push(Block::Heading(
            match state
                .begun
                .wanted
                .filter(|_| state.begun.back == Back::SignerCheck)
            {
                Some(fp) => Shown::made(Text::fill(
                    s.signer_seed_of,
                    &[&Text::formatted(format_args!("{fp}"))],
                )),
                None => Shown::plain(s.entry_add_a_key),
            },
        ));
        // The ways in: the forms the opener shows first, then Other forms. The Krux code form and
        // the scan of a SeedQR are not built: no way is drawn that cannot be finished.
        blocks.push(Block::Part(Organism::WaysIn(faraday_present::ways_model(
            &faraday_present::Ways::of(
                &faraday_ways_in::Read::of(&state.ways),
                state.begun.opening,
                Press::Ways,
                |w| !matches!(w, Way::Scan | Way::Form(Form::Krux)),
            ),
        ))));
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
        if form == Form::Xprv
            && let Some(XprvRead(f)) = &state.xprv
        {
            blocks.extend(xprv_facts(f, s));
        }
        if let Some(p) = &state.problem {
            blocks.push(Block::Refused(Shown::made(problem_text(p, s))));
        }
        if state.ways.types_in_field() {
            blocks.push(Block::Field(line_field(state, view)));
            blocks.extend(faraday_present::never_real_seed(view.mode.online));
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
            let mut first = pass_model(read, Press::Pass);
            first.focused &= !grid_has_keys;
            blocks.push(Block::Pass(first));
            if state.pair() {
                let mut again = pass_model(
                    state
                        .pass
                        .read(faraday_pass_field::Which::Again, true, view)
                        .cautioned(),
                    Press::Pass,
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
