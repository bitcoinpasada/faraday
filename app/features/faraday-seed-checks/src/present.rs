use faraday_bip::keys::ScriptType;
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{
    ButtonModel, FieldModel, Listed, Offered, QrModel, RowModel, Shown, Style, WordGridModel,
};
use faraday_pass_field as pass;
use faraday_present::{Present, offer, pass_model};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::account::{ACCOUNTS, coin};
use crate::flow::{Flow, Problem, step};
use crate::{ANCHORS, Model, Msg, Press, Refusal, SeedChecks, State};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match self {
            Refusal::Stick(card) => {
                let s = _show.strings();
                let noun = if *card {
                    s.medium_card_or_stick_inline
                } else {
                    s.medium_stick_inline
                };
                Line::Filled(faraday_text::Text::fill(s.stick_keys_keys_load, &[noun]))
            }
        }
    }
}

impl Refused for Refusal {}

/// What the last refusal says.
fn problem_text(p: &Problem, s: &'static Strings) -> Text {
    match p {
        Problem::NotSeed => Text::of(s.seed_check_not_seed),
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
        Problem::Path(e) => Text::of(e.words()),
    }
}

fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, SeedChecks>(state, &Msg::Press(press.clone()), press, view)
}

fn button<'s>(
    state: &State,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    press: Press,
) -> ButtonModel<'s, Press> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: gate(state, view, press),
        chosen: false,
        icon: None,
    }
}

/// A button that stands for a choice: it reads as chosen where it is.
fn choice<'s>(
    state: &State,
    view: &View<'_>,
    label: &'static str,
    press: Press,
    chosen: bool,
) -> ButtonModel<'s, Press> {
    ButtonModel {
        chosen,
        ..button(state, view, label, Style::Tonal, press)
    }
}

fn script_name(t: ScriptType) -> &'static str {
    let s = &faraday_strings::EN;
    match t {
        ScriptType::NativeSegwit => s.explore_native_segwit,
        ScriptType::Taproot => s.explore_taproot,
        ScriptType::NestedSegwit => s.explore_nested_segwit,
        ScriptType::Legacy => s.explore_legacy,
    }
}

fn card_title(k: u8, s: &'static Strings) -> &'static str {
    match k {
        step::SEED => s.seed_check_card_seed,
        step::PASSPHRASE => s.seed_check_card_passphrase,
        step::ACCOUNT => s.seed_check_card_account,
        _ => s.seed_check_card_result,
    }
}

/// What a card that is answered says of its answer.
fn summary(f: &Flow, k: u8, s: &'static Strings) -> Text {
    match k {
        step::SEED => match f.facts.and_then(|x| x.words) {
            Some(n) => Text::fill(s.seed_check_words_n, &[&Text::num(n as u64)]),
            None if f.typed => Text::fill(
                s.seed_check_words_n,
                &[&Text::num(f.words.split_whitespace().count() as u64)],
            ),
            None => Text::default(),
        },
        step::PASSPHRASE => f.facts.map_or_else(Text::default, |x| {
            Text::fill(
                if x.with_pass {
                    s.seed_check_fingerprint_is_with
                } else {
                    s.seed_check_fingerprint_is
                },
                &[&Text::formatted(format_args!("{}", x.fingerprint))],
            )
        }),
        step::ACCOUNT => f
            .picked
            .as_ref()
            .map_or_else(Text::default, |(name, path)| {
                Text::formatted(format_args!("{} · {}", name.as_str(), path.as_str()))
            }),
        _ => f
            .made
            .as_ref()
            .map_or_else(Text::default, |m| m.path.clone()),
    }
}

fn seed_card<'s>(
    state: &State,
    f: &'s Flow,
    view: &View<'_>,
    s: &'static Strings,
) -> Vec<Block<'s, Press>> {
    if f.typing {
        return typing_blocks(state, f, view, s);
    }
    vec![Block::Buttons(vec![
        button(state, view, s.forms_bip_39_words, Style::Tonal, Press::Type),
        button(state, view, s.seed_check_scan, Style::Tonal, Press::Scan),
    ])]
}

/// The word grid as the Seed card draws it: the count chips, the words taken in their places, the
/// word being typed, and what it can still become (a pill each on the word keyboard, a line on
/// the computer's keys).
fn typing_blocks<'s>(
    state: &State,
    f: &'s Flow,
    view: &View<'_>,
    s: &'static Strings,
) -> Vec<Block<'s, Press>> {
    let read = faraday_word_grid::Read::of(f.ways.grid());
    let language = read.language();
    let mut blocks = Vec::new();
    let counts = faraday_word_grid::COUNTS
        .iter()
        .map(|&n| ButtonModel {
            label: Shown::made(Text::fill(
                s.seed_check_words_n,
                &[&Text::num(u64::from(n))],
            )),
            chosen: read.chosen() == usize::from(n),
            ..button(
                state,
                view,
                "",
                Style::Tonal,
                Press::Ways(faraday_ways_in::Press::Grid(
                    faraday_word_grid::Press::Count(n),
                )),
            )
        })
        .collect();
    blocks.push(Block::Buttons(counts));
    let mut taken: Vec<Listed<'s>> = Vec::new();
    let mut typing: &'s str = "";
    let mut candidates: Vec<u16> = Vec::new();
    if let Some(keys) = read.keys() {
        taken.extend(keys.committed_indices().enumerate().map(|(i, w)| Listed {
            word: Shown::plain(language.word(w)),
            number: Shown::made(Text::formatted(format_args!("{}", i + 1))),
        }));
        candidates.extend(keys.candidates());
    } else {
        let text = read.typed();
        let mut parts = text.split(' ');
        let last = parts.next_back().unwrap_or("");
        taken.extend(parts.enumerate().map(|(i, w)| Listed {
            word: Shown::secret(w),
            number: Shown::made(Text::formatted(format_args!("{}", i + 1))),
        }));
        typing = last;
        candidates.extend(
            faraday_word_grid::typed_candidates(language, last)
                .into_iter()
                .take(faraday_word_grid::MAX_CANDIDATES),
        );
    }
    blocks.push(Block::Heading(Shown::made(Text::fill(
        s.seed_check_words_n,
        &[&Text::num(read.filled() as u64)],
    ))));
    if !taken.is_empty() {
        blocks.push(Block::Words(WordGridModel::Listed(taken)));
    }
    if !typing.is_empty() {
        blocks.push(Block::Heading(Shown::secret(typing)));
    }
    if read.keys().is_some() {
        let pills = candidates
            .iter()
            .enumerate()
            .map(|(n, &w)| {
                let label: &'static str = language.word(w);
                button(
                    state,
                    view,
                    label,
                    Style::Tonal,
                    Press::Candidate(n.min(usize::from(u8::MAX)) as u8),
                )
            })
            .collect::<Vec<_>>();
        if !pills.is_empty() {
            blocks.push(Block::Buttons(pills));
        }
    } else if !candidates.is_empty() && !typing.is_empty() {
        let line = candidates
            .iter()
            .map(|&w| language.word(w))
            .collect::<Vec<_>>()
            .join(" ");
        blocks.push(Block::Heading(Shown::made(Text::formatted(format_args!(
            "{line}"
        )))));
    }
    blocks.push(Block::Buttons(vec![button(
        state,
        view,
        s.seed_check_continue,
        Style::Filled,
        Press::Words,
    )]));
    blocks
}

fn passphrase_card<'s>(
    state: &State,
    f: &'s Flow,
    view: &View<'_>,
    s: &'static Strings,
) -> Vec<Block<'s, Press>> {
    if f.facts.is_some() {
        // Check a multisig setup's flow ends here: the key is read.
        return vec![
            Block::Heading(Shown::made(summary(f, step::PASSPHRASE, s))),
            Block::Buttons(vec![
                button(
                    state,
                    view,
                    s.seed_check_another_seed,
                    Style::Tonal,
                    Press::AnotherSeed,
                ),
                button(state, view, s.seed_check_done, Style::Filled, Press::Done),
            ]),
        ];
    }
    if !f.adding {
        return vec![Block::Buttons(vec![
            button(
                state,
                view,
                s.seed_check_no_passphrase,
                Style::Tonal,
                Press::NoPass,
            ),
            button(
                state,
                view,
                s.seed_check_add_passphrase,
                Style::Tonal,
                Press::AddPass,
            ),
        ])];
    }
    let typing = view.facts.may_load_keys();
    let mut blocks = vec![Block::Pass(pass_model(
        f.pass.read(pass::Which::First, typing, view.mode.practice),
        Press::Pass,
    ))];
    blocks.push(Block::Pass(pass_model(
        f.pass.read(pass::Which::Again, typing, view.mode.practice),
        Press::Pass,
    )));
    blocks.push(Block::Buttons(vec![button(
        state,
        view,
        s.seed_check_use_passphrase,
        Style::Filled,
        Press::UsePass,
    )]));
    blocks
}

fn account_card<'s>(
    state: &State,
    f: &'s Flow,
    view: &View<'_>,
    s: &'static Strings,
) -> Vec<Block<'s, Press>> {
    let net = view.mode.network;
    let rows = ACCOUNTS
        .iter()
        .map(|a| RowModel {
            headline: Shown::plain(a.name()),
            supporting: Shown::made(Text::formatted(format_args!(
                "m/{} · {}",
                a.path(coin(net)).as_str(),
                a.starts(net).as_str()
            ))),
            trailing: None,
            offered: gate(state, view, Press::Pick(*a)),
            chosen: f.account == Some(*a),
            whole: false,
            chevron: false,
        })
        .collect();
    let mut blocks = vec![Block::Rows(rows)];
    if !f.path_open {
        blocks.push(Block::Buttons(vec![button(
            state,
            view,
            s.seed_check_other_account,
            Style::Tonal,
            Press::Other,
        )]));
        return blocks;
    }
    blocks.push(Block::Field(FieldModel {
        edit: None,
        label: Some(Shown::plain(s.seed_check_path)),
        text: Shown::plain(&f.path),
        focused: f.path_focus,
        error: None,
        offered: gate(state, view, Press::PathField),
    }));
    blocks.push(Block::Buttons(
        ScriptType::ALL
            .iter()
            .enumerate()
            .map(|(i, t)| {
                choice(
                    state,
                    view,
                    script_name(*t),
                    Press::Script(i as u8),
                    *t == f.script,
                )
            })
            .collect(),
    ));
    blocks.push(Block::Buttons(vec![button(
        state,
        view,
        s.seed_check_use_path,
        Style::Filled,
        Press::UsePath,
    )]));
    blocks
}

fn result_card<'s>(
    state: &State,
    f: &'s Flow,
    view: &View<'_>,
    s: &'static Strings,
) -> Vec<Block<'s, Press>> {
    let Some(m) = &f.made else {
        return Vec::new();
    };
    let fact = |label: &'static str, value: Shown<'s>, mono: bool| Block::Fact {
        label: Shown::plain(label),
        value,
        mono,
    };
    let mut blocks = vec![fact(
        s.seed_check_fingerprint,
        Shown::made(Text::formatted(format_args!("{}", m.fingerprint))),
        false,
    )];
    if let Some(w) = m.without {
        blocks.push(fact(
            s.seed_check_without,
            Shown::made(Text::formatted(format_args!("{w}"))),
            false,
        ));
    }
    blocks.push(fact(s.seed_check_path, Shown::plain(&m.path), false));
    blocks.push(fact(s.seed_check_script, Shown::plain(m.script), false));
    if let Some(sp) = &m.spelled {
        // Each spelling by its first characters (zpub, xpub).
        let spelling = |text: &Text, press: Press, chosen: bool| ButtonModel {
            label: Shown::made(Text::formatted(format_args!(
                "{}",
                text.get(..4).unwrap_or(text.as_str())
            ))),
            style: Style::Tonal,
            offered: gate(state, view, press),
            chosen,
            icon: None,
        };
        blocks.push(Block::Buttons(vec![
            spelling(sp, Press::Spelling(false), !f.plain),
            spelling(&m.plain, Press::Spelling(true), f.plain),
        ]));
    }
    blocks.push(Block::Heading(Shown::plain(&m.origin)));
    let shown = match (&m.spelled, f.plain) {
        (Some(sp), false) => sp,
        _ => &m.plain,
    };
    blocks.push(fact(s.seed_check_xpub, Shown::plain(shown), true));
    if let Some(r) = &m.receive {
        blocks.push(fact(s.seed_check_receive, Shown::plain(r), true));
    }
    if let Some(c) = &m.change {
        blocks.push(fact(s.seed_check_change_address, Shown::plain(c), true));
    }
    let mut codes = vec![choice(
        state,
        view,
        s.seed_check_xpub_code,
        Press::Qr(0),
        f.code.as_ref().is_some_and(|c| c.0 == 0),
    )];
    if m.receive.is_some() {
        codes.push(choice(
            state,
            view,
            s.seed_check_receive_code,
            Press::Qr(1),
            f.code.as_ref().is_some_and(|c| c.0 == 1),
        ));
    }
    blocks.push(Block::Buttons(codes));
    if let Some((which, matrix)) = &f.code {
        blocks.push(Block::Code(QrModel {
            code: matrix,
            caption: Shown::plain(if *which == 0 {
                s.seed_check_xpub_code
            } else {
                s.seed_check_receive_code
            }),
        }));
    }
    blocks.push(Block::Buttons(vec![
        button(
            state,
            view,
            s.seed_check_another_account,
            Style::Tonal,
            Press::Another,
        ),
        button(
            state,
            view,
            s.seed_check_another_seed,
            Style::Tonal,
            Press::AnotherSeed,
        ),
        button(state, view, s.seed_check_done, Style::Filled, Press::Done),
    ]));
    blocks
}

impl Present for SeedChecks {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let s = show.strings();
        let Some(f) = state.flow() else {
            return Model {
                content: Content(Vec::new()),
                scroll: ANCHORS[0],
            };
        };
        let (scroll, title) = if f.for_check {
            (ANCHORS[1], s.mscheck_check_seed)
        } else {
            (ANCHORS[0], s.seed_check_title)
        };
        // Check a multisig setup's flow has the Seed and Passphrase cards only.
        let last = if f.for_check {
            step::PASSPHRASE
        } else {
            step::RESULT
        };
        let open = f.open.min(last);
        let mut blocks = vec![Block::Heading(Shown::plain(title))];
        for k in step::SEED..=last {
            if k == open {
                blocks.push(Block::Heading(Shown::plain(card_title(k, s))));
                blocks.extend(match k {
                    step::SEED => seed_card(state, f, view, s),
                    step::PASSPHRASE => passphrase_card(state, f, view, s),
                    step::ACCOUNT => account_card(state, f, view, s),
                    _ => result_card(state, f, view, s),
                });
            } else if f.answered(k) {
                let press = if k < open {
                    Press::Step(k)
                } else {
                    Press::Show(k)
                };
                blocks.push(Block::Rows(vec![RowModel {
                    headline: Shown::plain(card_title(k, s)),
                    supporting: Shown::made(summary(f, k, s)),
                    trailing: None,
                    offered: gate(state, view, press),
                    chosen: false,
                    whole: false,
                    chevron: true,
                }]));
            }
        }
        if let Some(p) = &f.problem {
            blocks.push(Block::Heading(Shown::made(problem_text(p, s))));
        }
        blocks.push(Block::Buttons(vec![button(
            state,
            view,
            s.seed_check_cancel,
            Style::Text,
            Press::Cancel,
        )]));
        Model {
            content: Content(blocks),
            scroll,
        }
    }
}
