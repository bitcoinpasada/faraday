use faraday_bip::keys::{Fingerprint, ScriptType};
use faraday_forms::Form;
use faraday_kernel::{Line, Public, Refused, Show, StepFlow, View, Worded};

use faraday_kernel::session::Compared;
use faraday_organisms::content::{Block, Content, Organism};
use faraday_organisms::{
    AddressModel, ButtonModel, CautionModel, CautionSize, FieldEdit, FieldModel, Look, Offered,
    QrModel, RowModel, Shown, Style,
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
use crate::multisig_check::{SeedAnswer, Worked};
use crate::{Field, Own, Press, Refusal};

type Pressing = FlowPress<Step, Press>;

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match self {
            Refusal::SelfTest => Line::Fixed(_show.strings().vault_load_after_selftest),
            Refusal::NotOffered => Line::Fixed(_show.strings().flow_refused_not_offered),
            Refusal::Stick(medium) => Line::Filled(faraday_text::Text::fill(
                _show.strings().stick_keys_keys_load,
                &[_show.medium(*medium).noun()],
            )),
        }
    }
}

impl Refused for Refusal {}

/// What a key kept says.
#[derive(Public, PartialEq, Eq)]
pub enum Said {
    /// The key of this fingerprint was kept.
    Added(Fingerprint),
    /// The wallet of this name was added from the setup, with this many of its keys not checked.
    WalletAdded(Text, usize),
}

impl Worded for Said {
    fn names_key(&self) -> Option<Fingerprint> {
        match self {
            Said::Added(fp) => Some(*fp),
            Said::WalletAdded(..) => None,
        }
    }

    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Said::Added(fp) => Line::Filled(Text::fill(
                show.strings().entry_add_key_added,
                &[&Text::formatted(format_args!("{fp}"))],
            )),
            Said::WalletAdded(name, 0) => Line::Filled(Text::fill(
                show.strings().wallet_confirm_added,
                &[name.as_str()],
            )),
            Said::WalletAdded(name, 1) => Line::Filled(Text::fill(
                show.strings().keycheck_added_one,
                &[name.as_str()],
            )),
            Said::WalletAdded(name, n) => Line::Filled(Text::fill(
                show.strings().keycheck_added_many,
                &[name.as_str(), Text::num(*n as u64).as_str()],
            )),
        }
    }
}

/// What the last refusal says.
fn problem_text(p: &Problem, s: &'static Strings) -> Text {
    match p {
        Problem::NotSeed => Text::of(s.seed_check_not_seed),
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
        Problem::Shares(e) => Text::fill(
            s.forms_the_shares_do,
            &[&faraday_strings::bip::slip39_error(e)],
        ),
        Problem::Strings(e) => Text::fill(
            s.forms_the_strings_do,
            &[&faraday_strings::bip::codex32_error(e)],
        ),
        Problem::Keys(r) => keys_text(r, s),
        Problem::Path(e) => Text::of(e.words()),
        Problem::Setup(line) => line.clone(),
    }
}

/// What a refusal of the key store says: the check's refusals, and a refused compare's.
pub(crate) fn keys_text(r: &faraday_keys::Refusal, s: &'static Strings) -> Text {
    faraday_present::refused::refusal_words(s, r)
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

fn card_title(k: u8, for_check: bool, s: &'static Strings) -> &'static str {
    match k {
        step::SETUP => s.mscheck_setup,
        step::RESULT if for_check => s.mscheck_result,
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
            Text::formatted(format_args!("{} · {}", x.source.as_str(), shape.as_str()))
        }),
        step::SEED if f.loaded_key().is_some() => Text::of(s.seed_check_loaded),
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
        step::RESULT if f.for_check => f
            .setup
            .as_ref()
            .map_or_else(Text::default, |x| checksum_line(&x.worked, s)),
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

/// The setup's descriptor checksum with what it is: "holds" where the setup gave it, else
/// "worked out here, none given".
fn checksum_line(w: &Worked, s: &'static Strings) -> Text {
    Text::fill(checksum_template(w, s), &[w.rows.checksum()])
}

fn checksum_template(w: &Worked, s: &'static Strings) -> &'static str {
    if w.given {
        s.mscheck_checksum_holds
    } else {
        s.mscheck_checksum_worked_out
    }
}

/// Check a multisig setup's Result: where the setup came from, the confirmation sheet's rows with
/// the key block's marks and ticks (F286; a seed given marking its cosigners "This seed"), Quorum and Ways to spend where the script states no plain quorum, the
/// first receive address, the answer for a seed given, and "Loaded here as" once the wallet is.
fn check_result<'s>(f: &'s Flow, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
    let Some(setup) = &f.setup else {
        return Vec::new();
    };
    let w = &setup.worked;
    let this_seed: &[usize] = match &f.seed_answer {
        Some(SeedAnswer::Key(places, _)) => places,
        _ => &[],
    };
    let fact = |label: &'static str, value: Text, mono: bool| Block::Fact {
        label: Shown::plain(label),
        value: Shown::made(value),
        mono,
    };
    // Where the setup came from and what it is: the Setup row of Your choices, which stands only
    // beside the card on a wide window, so the Result says it too.
    let mut blocks = vec![fact(
        s.mscheck_setup,
        Text::formatted(format_args!(
            "{} · {}",
            setup.source.as_str(),
            faraday_kernel::session::kind_line(&setup.policy, s).as_str()
        )),
        false,
    )];
    blocks.extend(w.rows.lead(s, None));
    let ticks = f.shown_ticks(view);
    let waits = faraday_present::confirm::held_keys(view);
    blocks.extend(w.rows.key_block(s, this_seed, &waits, &ticks, |i| {
        gate(f, view, Press::Tick(u8::try_from(i).unwrap_or(u8::MAX)))
    }));
    blocks.extend(w.rows.foot(s, checksum_template(w, s)));
    if let Some((m, n)) = w.quorum {
        blocks.push(fact(
            s.mscheck_quorum,
            Text::fill(
                s.mscheck_quorum_seeds,
                &[&Text::num(m as u64), &Text::num(n as u64)],
            ),
            false,
        ));
    }
    if let Some(ways) = &w.ways {
        blocks.push(Block::Heading(Shown::plain(s.mscheck_ways)));
        if ways.is_empty() {
            blocks.push(Block::Heading(Shown::plain(s.mscheck_ways_too_many)));
        }
        blocks.extend(ways.iter().map(|line| Block::Heading(Shown::plain(line))));
    }
    // The first receive address, whole, opening its QR sheet; for a BIP 129 record, with what the
    // record states.
    if let Some(first) = &w.first {
        let value = if w.record {
            Text::fill(s.mscheck_as_record_states, &[first])
        } else {
            first.clone()
        };
        blocks.push(Block::Address(
            AddressModel {
                label: Shown::plain(s.mscheck_first_receive),
                address: Shown::made(value),
                mark: None,
            },
            gate(f, view, Press::FirstCode),
        ));
    }
    let good = |text: Text| {
        Block::Good(CautionModel {
            text: Shown::made(text),
            size: CautionSize::Body,
        })
    };
    let lost = |text: Text| {
        Block::Lost(CautionModel {
            text: Shown::made(text),
            size: CautionSize::Body,
        })
    };
    match &f.seed_answer {
        Some(SeedAnswer::Key(places, warning)) => {
            let mut joined = Text::with_room(places.len() * 4);
            for (n, k) in places.iter().enumerate() {
                if n > 0 {
                    joined.push_str(", ");
                }
                joined.push_str(Text::num(*k as u64 + 1).as_str());
            }
            blocks.push(good(if places.len() == 1 {
                Text::fill(s.mscheck_seed_is_key, &[joined.as_str()])
            } else {
                Text::fill(s.mscheck_seed_is_keys, &[joined.as_str()])
            }));
            if let Some(line) = warning {
                blocks.push(lost(line.clone()));
            }
        }
        Some(SeedAnswer::Not(without)) => {
            blocks.push(lost(Text::of(s.app_not_wallet_key)));
            if *without {
                blocks.push(Block::Heading(Shown::plain(s.seed_check_without_pass)));
            }
        }
        Some(SeedAnswer::Changed(line)) => {
            blocks.push(lost(Text::of(s.app_not_wallet_key)));
            blocks.push(lost(line.clone()));
        }
        None => {}
    }
    // By every answer: a wrong repair gives a seed that is not the wallet's.
    if f.seed_answer.is_some() {
        blocks.extend(f.mark().map(faraday_present::correction::mark_line));
    }
    if let Some(w) = f.loaded(view) {
        blocks.push(good(Text::fill(s.mscheck_loaded_as, &[&w.name])));
    }
    blocks
}

/// Check a multisig setup's Setup card's pick: the wallets of several keys loaded here, then the
/// files of Files read as a wallet, each with its shape, a file of one key refused with its line
/// (FLOWS, Check a multisig setup). With neither, the pick says there is no setup to check.
fn setup_pick<'s>(view: &View<'s>, s: &'static Strings) -> PickDecl<'s, Press> {
    let session = view.session;
    let several = crate::setup_pick::several;
    let (wallets, files) = crate::setup_pick::waiting(session);
    let mut decl = PickDecl::new(s.mscheck_choose_setup);
    if wallets {
        decl = decl
            .wallets(move |w| several(w).then(|| PickTake::of(false, Press::SetupWallet(w.id))));
    }
    if files || !wallets {
        decl = decl.none(s.mscheck_nothing_waits).files(move |f| {
            if !crate::setup_pick::offered(f.kind, f.secret) {
                return None;
            }
            let found = crate::setup_pick::file_wallet(session, f.id)?;
            let take = PickTake::of(false, Press::SetupFile(f.id)).line(found.shape.clone());
            Some(if found.keys.len() < 2 {
                take.refused(Text::of(s.mscheck_refused_one_key))
            } else {
                take
            })
        });
    }
    decl
}

/// Check a multisig setup's Setup card: its Scan, drawn by the ways in, and Open Files and
/// Bring in from a stick where no setup waits. From Files and the wallets loaded here are the
/// step's pick ([`setup_pick`]), which the fill lists.
fn setup_card<'s>(view: &View<'_>, show: &Show<'_>) -> Vec<Block<'s, Pressing>> {
    let mut blocks = vec![Block::Part(Organism::WaysIn(faraday_present::ways_model(
        &faraday_present::Ways {
            opening: faraday_ways_in::Opening::MultisigSetup,
            to: |p| FlowPress::Own(Press::Ways(p)),
            drawn: |w| matches!(w, Way::Scan),
            chosen: None,
            open: false,
            look: Look::Tonal,
        },
    )))];
    if crate::setup_pick::waiting(view.session) == (false, false) {
        blocks.push(Block::Buttons(faraday_present::stick_way::files(
            view,
            show,
            FlowPress::Own(Press::SetupFiles),
            FlowPress::Own(Press::SetupStick),
        )));
    }
    blocks
}

fn seed_card<'s>(f: &'s Flow, view: &View<'s>, show: &Show<'_>) -> Vec<Block<'s, Pressing>> {
    let s = show.strings();
    if f.reads_krux() {
        return vec![faraday_present::krux_way::ways(
            view,
            show,
            |from| match from {
                faraday_kernel::KruxFrom::Scan => gate(f, view, Press::KruxScan),
                faraday_kernel::KruxFrom::File(id) => gate(f, view, Press::KruxFile(id)),
                faraday_kernel::KruxFrom::Code(_) => Offered::No,
            },
        )];
    }
    if f.takes_parts() {
        return parts_blocks(f, view, s);
    }
    if f.typing {
        return typing_blocks(f, view, s);
    }
    // The ways in of My seed makes my wallet: the words, the scan of a SeedQR, the forms typed
    // one part at a time and the Krux code (`main`'s `seed_check::FORMS`).
    let opening = if f.for_check {
        faraday_ways_in::Opening::SeedAgainst
    } else {
        faraday_ways_in::Opening::SeedMakesWallet
    };
    vec![Block::Part(Organism::WaysIn(faraday_present::ways_model(
        &faraday_present::Ways {
            opening,
            to: |p| FlowPress::Own(Press::Ways(p)),
            drawn: |w| match w {
                Way::Scan | Way::Form(Form::Words | Form::Krux) => true,
                Way::Form(form) => faraday_ways_in::Parts::takes(form),
                _ => false,
            },
            chosen: None,
            open: f.ways.other_forms(),
            look: Look::Tonal,
        },
    )))]
}

/// A form typed one part at a time, as Add a key draws it: how many are in, the question over a
/// string at an index already in, the line and Add share. Continue puts the parts together.
fn parts_blocks<'s>(f: &'s Flow, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
    let form = f.ways.form();
    let mut blocks: Vec<Block<'s, Pressing>> =
        faraday_present::parts_in_marked(&f.parts, form, |s| f.correction.mark_of(s));
    if f.takes_strings() {
        blocks.push(faraday_present::correction::tick(&f.correction, |p| {
            FlowPress::Own(Press::Correct(p))
        }));
    }
    if let Some(clash) = &f.clash {
        blocks.extend(faraday_present::part_clash(
            clash,
            gate(f, view, Press::KeepString),
            gate(f, view, Press::ReplaceString),
        ));
    }
    let keys = || {
        faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, |t| {
            FlowPress::Own(Press::Key(Field::Line, t))
        })
        .of(faraday_present::correction::line_kind(&f.correction, form))
    };
    // What the correction shows stands in place of the line.
    if f.correction.is_open() {
        blocks.extend(faraday_present::correction::blocks(
            &f.correction,
            |p| FlowPress::Own(Press::Correct(p)),
            (keys(), gate(f, view, Press::Retype)),
        ));
    } else {
        let field = |p| Press::Ways(faraday_ways_in::Press::Field(p));
        blocks.push(Block::Field(faraday_present::text_field_model(
            &faraday_ways_in::Read::of(&f.ways).field(),
            Some(Shown::plain(form.name())),
            true,
            gate(f, view, field(faraday_text_field::Press::Field)),
            move |p| FlowPress::Own(field(p)),
            keys().tab(faraday_ways_in::tab_ready(&f.ways)),
        )));
        blocks.extend(faraday_present::never_real_seed(view.mode.online));
    }
    if f.takes_strings() {
        blocks.extend(faraday_present::check_string::found(
            &f.string_check,
            crate::CHECKED,
            |p| FlowPress::Own(Press::Check(p)),
        ));
        let toggle = Press::Check(faraday_ways_in::check::Press::Toggle);
        blocks.push(Block::Buttons(vec![faraday_present::check_string::button(
            &f.string_check,
            gate(f, view, toggle),
        )]));
    }
    let add = if f.string_check.on() {
        s.codex32_form_check_it
    } else {
        s.entry_form_add_share
    };
    let scan = Press::Ways(faraday_ways_in::Press::Scan);
    blocks.push(Block::Buttons(vec![
        button(f, view, add, Style::Tonal, Press::Part),
        button(f, view, s.entry_form_scan_a_qr, Style::Tonal, scan),
    ]));
    blocks
}

/// The word grid as the Seed card draws it: the count chips, the words taken in their places, the
/// word being typed, and what it can still become, a pill each.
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
            online: view.mode.online,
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
    // It stays beside any comparison of the fingerprint (`docs/CODEX32.md` §8.4).
    blocks.extend(f.mark().map(faraday_present::correction::mark_line));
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
        // A loaded key is kept already.
        if f.loaded_key().is_none() {
            row.push(button(
                f,
                view,
                s.seed_check_keep,
                Style::Tonal,
                Press::Keep,
            ));
        }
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

    /// Over a codex32 string's correction on the Seed card Back gives the string back as typed.
    fn back_says(&self) -> Option<&'static str> {
        (self.open_card() == step::SEED && self.correction.is_open())
            .then_some(faraday_strings::EN.codex32_correct_check_boxes)
    }

    /// Practice's **Use faraday** while the passphrase pair is open and offers it (empty and
    /// untouched this visit): handed to the host strip, never drawn in the card. The pair hands
    /// one, which fills both.
    fn aids<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Pressing> {
        let s = show.strings();
        let mut aids = Aids::new(view);
        // Practice's Use a sample on the Setup card, where the app has samples: the next sample
        // setup is taken as if scanned (`docs/MODES.md` §6).
        if self.begun
            && self.for_check
            && self.open_card() == step::SETUP
            && view.mode.samples.is_some()
        {
            let b = button(self, view, s.use_a_sample, Style::Outlined, Press::Sample);
            aids.offer(b.label, Shown::plain(s.samples_aid_short), b.offered);
        }
        // Practice's sample seed on the Seed card, and the account's own key for Compare's field.
        let label = if self.sample_words(view).is_some() {
            Some(s.scan_sample_seed)
        } else {
            crate::compare::sample(self, view).map(|_| s.use_a_sample)
        };
        if let Some(label) = label {
            let b = button(self, view, label, Style::Outlined, Press::Sample);
            aids.offer(b.label, Shown::plain(s.samples_aid_short), b.offered);
        }
        if self.begun && self.open_card() == step::PASSPHRASE && self.adding {
            aids.pass_chip(
                &self.pass.read(pass::Which::First, true, view),
                Offered::Yes(FlowPress::Own(Press::UseFaraday)),
                show,
            );
        }
        aids
    }

    fn onward_label(&self, at: Step, view: &View<'_>, show: &Show<'_>) -> &'static str {
        let s = show.strings();
        match at {
            Step::Result if self.for_check && self.loaded(view).is_some() => s.made_wallet_open,
            Step::Result if self.for_check => s.mscheck_add,
            Step::Setup | Step::Seed => s.seed_check_continue,
            Step::Passphrase if self.facts.is_some() => s.seed_check_done,
            Step::Passphrase => s.seed_check_use_passphrase,
            Step::Account => s.seed_check_use_path,
            Step::Result => s.seed_check_done,
        }
    }

    /// The Result's From Files, while it is open: the held files a compare takes (a wallet, a
    /// key or plain text, none that holds a secret), each a row the fill draws. Check a multisig
    /// setup's Setup card: the files of Files read as a wallet and the wallets of several keys
    /// loaded here.
    fn pick<'s>(
        &'s self,
        at: Step,
        view: &View<'s>,
        show: &Show<'s>,
    ) -> Option<PickDecl<'s, Press>> {
        if self.for_check {
            return (at == Step::Setup).then(|| setup_pick(view, show.strings()));
        }
        if at == Step::Seed && !self.typing && self.facts.is_none() && self.begun {
            let keys = view.session.key_ids().len();
            return (keys > 0).then(|| {
                PickDecl::new(show.strings().seed_check_which_key)
                    .keys(|id, _| [PickTake::of(false, Press::Loaded(id))])
            });
        }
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
        Line::Fixed(card_title(step.number(), self.for_check, show.strings()))
    }

    /// Check a seed against it's Seed and Passphrase are questions of a flow run inside this one:
    /// they read as the Result's step and do not add to the count (F351 point 7).
    fn counted(&self, step: Step) -> bool {
        !(self.for_check && matches!(step, Step::Seed | Step::Passphrase))
    }

    /// Check a multisig setup's Result: Check a seed against it, Another setup and Done.
    fn ways_on(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> Vec<(&'static str, Press)> {
        let s = show.strings();
        if !self.for_check || at != Step::Result {
            return Vec::new();
        }
        vec![
            (s.mscheck_check_seed, Press::CheckSeed),
            (s.mscheck_another, Press::AnotherSetup),
            (s.mscheck_done, Press::Done),
        ]
    }

    /// The wallet confirmation sheet over the Result while the session holds the wallet for it
    /// (F254): its hold adds the wallet, Cancel leaves it unadded.
    fn confirm_line(
        &self,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<faraday_present::ConfirmLine<'_, Press>> {
        let sheet = self.sheet.as_ref()?;
        Some(faraday_present::ConfirmLine {
            sheet,
            hold: Press::Confirm,
            cancel: Press::Decline,
            ticks: self
                .setup
                .as_ref()
                .map(|setup| faraday_present::ConfirmTicks {
                    ticked: &setup.ticks,
                    press: |i| Press::Tick(u8::try_from(i).unwrap_or(u8::MAX)),
                }),
        })
    }

    /// What the last press could not do: the open card's refusal, at the step's foot.
    fn failure(&self, _view: &View<'_>, show: &Show<'_>) -> Option<Line> {
        if !self.begun {
            return None;
        }
        self.problem
            .as_ref()
            .map(|p| Line::Filled(problem_text(p, show.strings())))
    }

    /// Check a multisig setup's page title, which its container's heading carries.
    fn page_title(&self, show: &Show<'_>) -> Option<Text> {
        self.for_check
            .then(|| Text::of(show.strings().mscheck_title))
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
        let blocks = match self.open_card() {
            step::SETUP => setup_card(view, show),
            step::SEED => seed_card(f, view, show),
            step::PASSPHRASE => passphrase_card(f, view, s),
            step::ACCOUNT => account_card(f, view, s),
            _ if f.for_check => check_result(f, view, s),
            _ => result_card(f, view, s),
        };
        Content(blocks)
    }
}
