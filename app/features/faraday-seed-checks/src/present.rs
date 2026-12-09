use faraday_bip::keys::{Fingerprint, ScriptType};
use faraday_forms::Form;
use faraday_kernel::{Line, Public, Refused, Show, StepFlow, View, Worded};

use faraday_kernel::session::Compared;
use faraday_organisms::content::{Block, Content, Organism};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, FieldEdit, FieldModel, Look, Offered, QrModel,
    RowModel, Shown, Style,
};
use faraday_pass_field as pass;
use faraday_present::aids::Aids;
use faraday_present::{ChoiceLine, FlowPress, PickDecl, PickTake, ShowFlow, pass_model_keyed};
use faraday_strings::Strings;
use faraday_text::Text;
use faraday_ways_in::Way;

use crate::account::{ACCOUNTS, coin};
use crate::compare::{self, Comparing};
use crate::flow::{Facts, Flow, Problem, Step, step};
use crate::{Field, Own, Press, Refusal};

type Pressing = FlowPress<Step, Press>;

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match self {
            Refusal::SelfTest => Line::Fixed(_show.strings().vault_load_after_selftest),
            Refusal::Stick(card) => {
                let s = _show.strings();
                Line::Filled(faraday_text::Text::fill(
                    s.stick_keys_keys_load,
                    &[crate::account::stick_noun(*card)],
                ))
            }
        }
    }
}

impl Refused for Refusal {}

/// What a key kept says.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Said {
    /// The key of this fingerprint was kept.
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
        Problem::Keys(r) => keys_text(r, s),
        Problem::Path(e) => Text::of(e.words()),
        Problem::Setup(line) => line.clone(),
    }
}

/// What a refusal of the key store says: the check's refusals, and a refused compare's.
pub(crate) fn keys_text(r: &faraday_keys::Refusal, s: &'static Strings) -> Text {
    match r {
        faraday_keys::Refusal::Duplicate(fp) => Text::fill(
            s.wallet_is_already_loaded,
            &[&Text::formatted(format_args!("{fp}"))],
        ),
        faraday_keys::Refusal::Words(t) => Text::fill(s.wallet_not_a_valid, &[t]),
        faraday_keys::Refusal::StickAttached(noun) => Text::fill(s.stick_keys_keys_load, &[*noun]),
        faraday_keys::Refusal::NotAllowed(fp) => Text::fill(s.wallet_is_not_a_key, &[fp]),
        faraday_keys::Refusal::Network { offered, loaded } => Text::fill(
            s.wallet_is_not_the_network,
            &[
                faraday_strings::network_name(*offered),
                faraday_strings::network_name(*loaded),
            ],
        ),
        _ => Text::of(s.seed_check_not_valid),
    }
}

/// A press as the card offers it: refused where the one gate refuses it.
fn gate(f: &Flow, view: &View<'_>, press: Press) -> Offered<Pressing> {
    match StepFlow::refuses(f, &Own::from(press.clone()), view) {
        None => Offered::Yes(FlowPress::Own(press)),
        Some(why) => Offered::Refused(FlowPress::Own(press), faraday_present::refused(&why)),
    }
}

fn button<'s>(
    f: &Flow,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    press: Press,
) -> ButtonModel<'s, Pressing> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: gate(f, view, press),
        chosen: false,
        icon: None,
    }
}

/// A button that stands for a choice: it reads as chosen where it is.
fn choice<'s>(
    f: &Flow,
    view: &View<'_>,
    label: &'static str,
    press: Press,
    chosen: bool,
) -> ButtonModel<'s, Pressing> {
    ButtonModel {
        chosen,
        ..button(f, view, label, Style::Tonal, press)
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
        step::SETUP => s.mscheck_setup,
        step::SEED => s.seed_check_card_seed,
        step::PASSPHRASE => s.seed_check_card_passphrase,
        step::ACCOUNT => s.seed_check_card_account,
        _ => s.seed_check_card_result,
    }
}

/// What a card that is answered says of its answer.
fn summary(f: &Flow, k: u8, s: &'static Strings) -> Text {
    match k {
        step::SETUP => f.setup.as_ref().map_or_else(Text::default, |x| {
            let shape = faraday_kernel::session::kind_line(&x.policy, s);
            Text::formatted(format_args!("{} · {}", s.mscheck_scanned, shape.as_str()))
        }),
        step::SEED => match f.facts {
            Some(Facts { words: Some(n), .. }) => {
                Text::fill(s.seed_check_words_n, &[&Text::num(n as u64)])
            }
            // A master seed with no words (a codex32 secret): the card closes on its fingerprint.
            Some(x) => Text::fill(
                s.seed_check_fingerprint_is,
                &[&Text::formatted(format_args!("{}", x.fingerprint))],
            ),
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

/// Check a multisig setup's Setup card: its Scan, drawn by the ways in. From Files and the wallets
/// loaded here are a step's pick, which the fill lists and which is not built (04 §12.6.10): no
/// flow lists the session's files or wallets itself.
fn setup_card<'s>() -> Vec<Block<'s, Pressing>> {
    vec![Block::Part(Organism::WaysIn(faraday_present::ways_model(
        &faraday_present::Ways {
            opening: faraday_ways_in::Opening::MultisigSetup,
            to: |p| FlowPress::Own(Press::Ways(p)),
            drawn: |w| matches!(w, Way::Scan),
            chosen: None,
            open: false,
            look: Look::Tonal,
        },
    )))]
}

fn seed_card<'s>(f: &'s Flow, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
    if f.typing {
        return typing_blocks(f, view, s);
    }
    // The ways in of My seed makes my wallet: the words and the scan of a SeedQR. Its other forms
    // and the loaded keys are not built here: no way is drawn that cannot be finished.
    let opening = if f.for_check {
        faraday_ways_in::Opening::SeedAgainst
    } else {
        faraday_ways_in::Opening::SeedMakesWallet
    };
    vec![Block::Part(Organism::WaysIn(faraday_present::ways_model(
        &faraday_present::Ways {
            opening,
            to: |p| FlowPress::Own(Press::Ways(p)),
            drawn: |w| matches!(w, Way::Scan | Way::Form(Form::Words)),
            chosen: None,
            open: false,
            look: Look::Tonal,
        },
    )))]
}

/// The word grid as the Seed card draws it: the count chips, the words taken in their places, the
/// word being typed, and what it can still become (a pill each on the word keyboard, a line on
/// the computer's keys).
fn typing_blocks<'s>(
    f: &'s Flow,
    view: &View<'_>,
    s: &'static Strings,
) -> Vec<Block<'s, Pressing>> {
    let read = faraday_word_grid::Read::of(f.ways.grid());
    let count = |n: u8| {
        gate(
            f,
            view,
            Press::Ways(faraday_ways_in::Press::Grid(
                faraday_word_grid::Press::Count(n),
            )),
        )
    };
    faraday_present::word_grid(
        &read,
        &faraday_present::Grid {
            count_label: s.seed_check_words_n,
            heading: Some(s.seed_check_words_n),
            count: &count,
            key: |t| FlowPress::Own(Press::Key(Field::Words, t)),
            pick: |n| FlowPress::Own(Press::Candidate(n)),
            place: |to| FlowPress::Own(Press::WordsAt(to)),
            focused: true,
            field: if f.typing {
                Offered::Yes(FlowPress::Own(Press::WordsField))
            } else {
                Offered::No
            },
        },
    )
}

fn passphrase_card<'s>(
    f: &'s Flow,
    view: &View<'_>,
    s: &'static Strings,
) -> Vec<Block<'s, Pressing>> {
    if f.facts.is_some() {
        // Check a multisig setup's flow ends here: the key is read.
        return vec![
            Block::Heading(Shown::made(summary(f, step::PASSPHRASE, s))),
            Block::Buttons(vec![button(
                f,
                view,
                s.seed_check_another_seed,
                Style::Tonal,
                Press::AnotherSeed,
            )]),
        ];
    }
    if !f.adding {
        return vec![Block::Buttons(vec![
            button(
                f,
                view,
                s.seed_check_no_passphrase,
                Style::Tonal,
                Press::NoPass,
            ),
            button(
                f,
                view,
                s.seed_check_add_passphrase,
                Style::Tonal,
                Press::AddPass,
            ),
        ])];
    }
    let keys = || {
        faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, |t| {
            FlowPress::Own(Press::Key(Field::Pass, t))
        })
    };
    let mut blocks = vec![Block::Pass(pass_model_keyed(
        f.pass.read(pass::Which::First, true, view),
        |p| FlowPress::Own(Press::Pass(p)),
        keys(),
    ))];
    blocks.push(Block::Pass(pass_model_keyed(
        f.pass.read(pass::Which::Again, true, view),
        |p| FlowPress::Own(Press::Pass(p)),
        keys(),
    )));
    blocks
}

fn account_card<'s>(f: &'s Flow, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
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
            offered: gate(f, view, Press::Pick(*a)),
            chosen: f.account == Some(*a),
            whole: false,
            chevron: false,
        })
        .collect();
    let mut blocks = vec![Block::Rows(rows)];
    if !f.path_open {
        blocks.push(Block::Buttons(vec![button(
            f,
            view,
            s.seed_check_other_account,
            Style::Tonal,
            Press::Other,
        )]));
        return blocks;
    }
    blocks.push(Block::Field(FieldModel {
        keys: faraday_organisms::KeyFn::new(
            faraday_organisms::Typing::Public(faraday_organisms::PublicField::Path),
            |t| FlowPress::Own(Press::Key(Field::Path, t)),
        )
        .of(faraday_organisms::KeyKind::Path),
        edit: None,
        label: Some(Shown::plain(s.seed_check_path)),
        text: Shown::plain(&f.path),
        focused: f.path_focus,
        error: None,
        offered: gate(f, view, Press::PathField),
    }));
    blocks.push(Block::Buttons(
        ScriptType::ALL
            .iter()
            .enumerate()
            .map(|(i, t)| {
                choice(
                    f,
                    view,
                    script_name(*t),
                    Press::Script(i as u8),
                    *t == f.script,
                )
            })
            .collect(),
    ));
    blocks
}

fn result_card<'s>(f: &'s Flow, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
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
            offered: gate(f, view, press),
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
        f,
        view,
        s.seed_check_xpub_code,
        Press::Qr(0),
        f.code.as_ref().is_some_and(|c| c.0 == 0),
    )];
    if m.receive.is_some() {
        codes.push(choice(
            f,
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
            f,
            view,
            s.seed_check_another_account,
            Style::Tonal,
            Press::Another,
        ),
        button(
            f,
            view,
            s.seed_check_another_seed,
            Style::Tonal,
            Press::AnotherSeed,
        ),
    ]));
    // Compare with the wallet app's: My seed makes my wallet's alone, after Another seed.
    if let Some(Block::Buttons(row)) = blocks.last_mut() {
        if !f.for_check {
            row.push(ButtonModel {
                chosen: f.compare.is_some(),
                ..button(f, view, s.seed_check_compare, Style::Text, Press::Compare)
            });
        }
        row.push(button(
            f,
            view,
            s.seed_check_keep,
            Style::Tonal,
            Press::Keep,
        ));
    }
    if let Some(c) = f.compare.as_ref().filter(|_| !f.for_check) {
        blocks.extend(compare_blocks(f, c, view, s));
    }
    blocks
}

/// The compare under the Result: the field, its refusal, Compare, Scan and From Files in one row,
/// and the answer's line under them. The files From Files offers are the step's pick, which the
/// fill lists; the page lists none itself.
fn compare_blocks<'s>(
    f: &'s Flow,
    c: &'s Comparing,
    view: &View<'_>,
    s: &'static Strings,
) -> Vec<Block<'s, Pressing>> {
    let read = c.field.read(view.clock.now_ms);
    let edit = read.window_edit();
    let mut blocks = vec![Block::Field(FieldModel {
        keys: faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, |t| {
            FlowPress::Own(Press::Key(Field::Compare, t))
        })
        .placed(|p| {
            FlowPress::Own(Press::CompareField(faraday_text_field::Press::placed(
                p.to, p.double, p.drag,
            )))
        }),
        edit: Some(FieldEdit {
            first: read.first(),
            caret: edit.caret,
            anchor: edit.anchor,
        }),
        label: Some(Shown::plain(s.seed_check_compare_field)),
        text: Shown::secret(read.window()),
        focused: true,
        error: None,
        offered: gate(
            f,
            view,
            Press::CompareField(faraday_text_field::Press::Field),
        ),
    })];
    if let Some(Compared::Refused(t) | Compared::Secret(t)) = &c.answer {
        blocks.push(Block::Refused(Shown::plain(t)));
    }
    let fits = compare::fits_any(view);
    let unless = |offered: bool, b: ButtonModel<'s, Pressing>| ButtonModel {
        offered: if offered { b.offered } else { Offered::No },
        ..b
    };
    blocks.push(Block::Buttons(vec![
        unless(
            !c.field.is_empty(),
            button(
                f,
                view,
                s.seed_check_compare_go,
                Style::Tonal,
                Press::CompareGo,
            ),
        ),
        button(
            f,
            view,
            s.seed_check_compare_scan,
            Style::Tonal,
            Press::CompareScan,
        ),
        unless(
            fits,
            choice(
                f,
                view,
                s.seed_check_compare_files,
                Press::CompareFiles,
                c.files,
            ),
        ),
    ]));
    let line = |t: &'s Option<Text>| t.as_ref().map(Shown::plain);
    match &c.answer {
        Some(Compared::Matches(t)) => {
            blocks.push(Block::Good(CautionModel {
                text: Shown::plain(s.seed_check_matches),
                size: CautionSize::Body,
            }));
            if let Some(t) = line(t) {
                blocks.push(Block::Heading(t));
            }
        }
        Some(Compared::Differs(t, warn)) => {
            blocks.push(Block::Lost(CautionModel {
                text: Shown::plain(s.seed_check_differs),
                size: CautionSize::Body,
            }));
            if let Some(t) = line(t) {
                blocks.push(if *warn {
                    Block::Caution(CautionModel {
                        text: t,
                        size: CautionSize::Body,
                    })
                } else {
                    Block::Heading(t)
                });
            }
        }
        Some(Compared::Refused(_) | Compared::Secret(_) | Compared::Replaced) | None => {}
    }
    blocks
}

impl ShowFlow for Flow {
    type Press = Press;

    /// Practice's **Use faraday** while the passphrase pair is open and offers it (empty and
    /// untouched this visit): handed to the host strip, never drawn in the card. The pair hands
    /// one, which fills both.
    fn aids<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Pressing> {
        let mut aids = Aids::new(view);
        if self.begun && self.open_card() == step::PASSPHRASE && self.adding {
            aids.pass_chip(
                &self.pass.read(pass::Which::First, true, view),
                Offered::Yes(FlowPress::Own(Press::UseFaraday)),
                show,
            );
        }
        aids
    }

    fn onward_label(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        let s = show.strings();
        match at {
            Step::Setup | Step::Seed => s.seed_check_continue,
            Step::Passphrase if self.facts.is_some() => s.seed_check_done,
            Step::Passphrase => s.seed_check_use_passphrase,
            Step::Account => s.seed_check_use_path,
            Step::Result => s.seed_check_done,
        }
    }

    /// The Result's From Files, while it is open: the held files a compare takes (a wallet, a
    /// key or plain text, none that holds a secret), each a row the fill draws.
    fn pick<'s>(
        &'s self,
        at: Step,
        _view: &View<'s>,
        show: &Show<'s>,
    ) -> Option<PickDecl<'s, Press>> {
        let open = self.compare.as_ref().is_some_and(|c| c.files);
        if at != Step::Result || self.for_check || !open {
            return None;
        }
        Some(
            PickDecl::new(show.strings().seed_check_compare_files).files(|file| {
                compare::fits(file.kind, file.secret)
                    .then(|| PickTake::of(false, Press::CompareFile(file.id)))
            }),
        )
    }

    fn title(&self, step: Step, show: &Show<'_>) -> Line {
        Line::Fixed(card_title(step.number(), show.strings()))
    }

    /// Check a multisig setup's page title, which its container's heading carries.
    fn page_title(&self, show: &Show<'_>) -> Option<&'static str> {
        self.for_check.then_some(show.strings().mscheck_title)
    }

    fn choice(&self, a: &crate::Answer, show: &Show<'_>) -> ChoiceLine {
        let k = match a {
            crate::Answer::Setup => step::SETUP,
            crate::Answer::Words => step::SEED,
            crate::Answer::Key => step::PASSPHRASE,
            crate::Answer::Account => step::ACCOUNT,
            crate::Answer::Made => step::RESULT,
        };
        ChoiceLine::plain(Line::Filled(summary(self, k, show.strings())))
    }

    /// The open card, then the line of what the last press refused.
    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, Pressing> {
        let s = show.strings();
        if !self.begun {
            return Content(Vec::new());
        }
        let f = self;
        let mut blocks = match self.open_card() {
            step::SETUP => setup_card(),
            step::SEED => seed_card(f, view, s),
            step::PASSPHRASE => passphrase_card(f, view, s),
            step::ACCOUNT => account_card(f, view, s),
            _ => result_card(f, view, s),
        };
        if let Some(p) = &self.problem {
            blocks.push(Block::Refused(Shown::made(problem_text(p, s))));
        }
        Content(blocks)
    }
}
