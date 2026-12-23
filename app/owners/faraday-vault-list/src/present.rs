use faraday_kernel::medium::Words;
use faraday_kernel::session::{FileKind, FileView};
use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_organisms::content::{Block, Content, EmptyModel};
use faraday_organisms::{BODY_M, ButtonModel, FlowText, Icon, Offered, RowModel, Shown, Style};
use faraday_pass_field::Which;
use faraday_port::values::Medium;
use faraday_present::aids::Aids;
use faraday_present::{
    ChipLine, ChoiceLine, FlowPress, Present, SessionPress, ShowFlow, offer, pass_model_keyed,
};
use faraday_strings::{Strings, fill};
use faraday_templates::menu_page::{Body, Face, Mark, MenuPageModel, PairTile, Section};
use faraday_templates::panes::{Left, Mode, Narrow, Panes, Tile};
use faraday_text::Text;
use faraday_vault::file::Error;

use crate::cost::{MACHINE_MIB, PRESETS, SIZES, here_limit, new_file_len};
use crate::flow::{Answer, CreateRefusal};
use crate::form::{Card, CreateForm, Focus, KeyChoice, Step};
use crate::steps::{self, P};
use crate::{CREATE_HOLD, SCROLL, TILE_SCROLL};
use crate::{
    CreatePress, Marks, Model, Msg, NewVault, Own, Press, Problem, Refusal, State, VaultList,
    VaultMark,
};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match *self {
            Refusal::Making(mib, passes) => Line::Filled(Text::fill(
                s.vault_creating,
                &[&steps::seconds_text(
                    crate::cost::machine_seconds(0, mib, passes * 2),
                    s,
                )],
            )),
        }
    }
}

impl Refused for Refusal {}

impl Worded for CreateRefusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match *self {
            CreateRefusal::FinishStep(n) => Line::Filled(problem_line(
                Problem::FinishStep(n),
                "",
                Medium::Stick,
                None,
                s,
            )),
            CreateRefusal::EveryPassphrase => Line::Fixed(s.vaults_every_passphrase),
            CreateRefusal::EachPassphrase => Line::Fixed(s.vaults_each_passphrase),
            CreateRefusal::Making(mib, passes) => Refusal::Making(mib, passes).words(show),
        }
    }
}

impl Refused for CreateRefusal {}

/// The form's error line: what Create says is wrong, in the words of the strings.
pub fn problem_line(
    p: Problem,
    key_name: &str,
    medium: Medium,
    failed: Option<&Error>,
    s: &Strings,
) -> Text {
    let noun = Words::of(s, medium).noun();
    match p {
        Problem::RemoveFirst => Text::fill(s.vaults_remove_the_first, &[noun]),
        Problem::FinishStep(n) => Text::fill(s.vaults_finish_step, &[&Text::num(n as u64)]),
        Problem::EveryPassphrase => Text::of(s.vaults_every_passphrase),
        Problem::EachPassphrase => Text::of(s.vaults_each_passphrase),
        Problem::KeyGone => faraday_keys::parts::key_file_gone_line(key_name, s),
        Problem::KeyFile(e) => faraday_keys::parts::key_file_line(e, key_name, s),
        // The reason the file could not be made; with none (the Outbox refused it), that it was
        // put in the Outbox.
        Problem::NotMade => {
            failed.map_or_else(|| Text::of(s.vault_not_put_in_files), |e| error_line(e, s))
        }
        Problem::ChooseACost => Text::of(s.vaults_choose_a_cost),
        Problem::MemoryUnknown => Text::fill(
            s.vaults_memory_unknown_create,
            &[&Text::fill(
                "{} MiB",
                &[&Text::num(u64::from(crate::LIGHT_MIB))],
            )],
        ),
        Problem::NoRandomness => Text::of(s.no_randomness),
        Problem::CostNotWritten => Text::of(s.vault_cost_not_written),
        Problem::KeyNotKept => Text::of(s.vault_key_file_not_kept),
    }
}

/// What the vault crate's refusal says, in a few words: the vault pages' one wording
/// (`faraday_present::vault_error`).
pub fn error_line(e: &Error, s: &Strings) -> Text {
    faraday_present::vault_error(e, s)
}

fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, VaultList>(state, &Msg::from(press.clone()), press, view)
}

impl Present for VaultList {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        if state.inner().creating() {
            return Model::Create(Box::new(<NewVault as Present>::present(state, view, show)));
        }
        Model::List(Box::new(list(state, view, show.strings())), Vec::new())
    }

    /// Make a new vault's aids, as its flow handed them (`ShowFlow::aids`); the list hands none.
    fn aids<'s>(model: &Model<'s>, _view: &View<'s>, _show: &Show<'s>) -> Aids<'s, Press> {
        match model {
            // The list is a menu page, which offers no aid.
            Model::List(..) => Aids::none(),
            Model::Create(m) => Aids::flow(m).lifted(Press::Flow),
        }
    }
}

impl Model<'_> {
    /// The list with the vault marks of the pane's rows (`docs/SESSION-PANE.md` §2, Vaults'
    /// mode), as the vault owner read them: each key's and wallet's mark, and Save under a wallet
    /// not saved and under a key not saved that a vault can hold (it has words or seed bytes)
    /// where the one open vault can be written. Make a new vault takes none.
    #[must_use]
    pub fn with_marks(
        mut self,
        marks: &Marks,
        state: &State,
        view: &View<'_>,
        show: &Show<'_>,
    ) -> Self {
        let s = show.strings();
        if let Model::List(_, rows) = &mut self {
            let word = |m: VaultMark| {
                Shown::plain(match m {
                    VaultMark::InVault => s.session_mark_in_a_vault,
                    VaultMark::Words => s.session_mark_words_in_a_vault,
                    VaultMark::NotSaved => s.session_mark_not_saved,
                })
            };
            let saves: Vec<_> = marks.saves().collect();
            let keys = marks.keys().map(|(id, fp, m, _)| {
                let save = saves.contains(&(id, fp)).then(|| {
                    (
                        Shown::plain(s.vault_save),
                        gate(state, view, Press::SaveKey(id, fp)),
                    )
                });
                (Press::Session(SessionPress::Key(id)), (word(m), save))
            });
            let wallets = marks.wallets().map(|(id, m)| {
                let save = (m == VaultMark::NotSaved && marks.writable()).then(|| {
                    (
                        Shown::plain(s.vault_save),
                        gate(state, view, Press::SaveWallet(id)),
                    )
                });
                (Press::Session(SessionPress::Wallet(id)), (word(m), save))
            });
            *rows = keys.chain(wallets).collect();
        }
        self
    }
}

/// The panes the list declares: This session in Vaults' mode at the left, the page's tile at the
/// right (`docs/HUB-LAYOUT.md` §1).
fn panes() -> Panes {
    Panes {
        left: Left::Session(Mode::Vaults),
        tile: Tile::Card,
        narrow: Narrow::OneColumn,
        tile_scroll: TILE_SCROLL,
    }
}

/// The vault files in Files, the Outbox's first (`vault_files`), each listed once whatever case
/// its name takes, and the copies of one vault as one row, the first's, whatever their names.
fn vault_files<'v>(view: &View<'v>) -> Vec<&'v FileView> {
    let mut seen: Vec<&FileView> = Vec::new();
    for file in view
        .session
        .outbox()
        .iter()
        .chain(view.session.inbox())
        .filter(|f| f.kind == FileKind::Vault)
    {
        if !seen.iter().any(|f| {
            f.name.eq_ignore_ascii_case(&file.name) || view.vaults.same_vault(f.id, file.id)
        }) {
            seen.push(file);
        }
    }
    seen
}

/// What a vault file's card says of it: its state line and, under it, its currency line (`main`'s
/// `currency`). An open vault with changes says how many ("Open · 2 unsaved changes") and no
/// more; one without says "On {stick} · current" where a stick is known to hold its bytes, else
/// "Never written" from the Outbox, else "Unchanged". A locked vault read from Files says the
/// same of its file, and one made and kept in the Outbox alone reads "Locked · not written yet".
struct Said {
    state: String,
    currency: Option<String>,
}

fn currency(s: &Strings, on_stick: Option<&Text>, outbox: bool) -> String {
    match on_stick {
        Some(label) => fill(s.vaults_on_current, &[label.as_str()]),
        None if outbox => s.vaults_never_written.to_owned(),
        None => s.vaults_unchanged.to_owned(),
    }
}

fn said(view: &View<'_>, file: &FileView, s: &Strings) -> Said {
    let vaults = view.vaults;
    if let Some(i) = vaults.open_at(file.id) {
        let at = vaults.standings().get(i).cloned().unwrap_or_default();
        if at.changed {
            let noun = if at.changes == 1 {
                s.vault_change
            } else {
                s.vault_changes
            };
            return Said {
                state: fill(s.vault_open_unsaved, &[&at.changes.to_string(), noun]),
                currency: None,
            };
        }
        let outbox = view.session.outbox().iter().any(|f| f.id == file.id);
        return Said {
            state: s.vault_open_button.to_owned(),
            currency: Some(currency(s, at.on_stick.as_ref(), outbox)),
        };
    }
    // A locked vault does not unlock with a stick in the way: the card says what to do first.
    if let Some(noun) = faraday_kernel::medium::stick_in_the_way(view.facts) {
        return Said {
            state: fill(s.vault_remove_to_unlock, &[noun]),
            currency: None,
        };
    }
    match vaults.files_kept().iter().find(|k| k.file == file.id) {
        Some(k) if k.outbox && k.on_stick.is_none() => Said {
            state: s.vault_locked_not_written.to_owned(),
            currency: None,
        },
        Some(k) => Said {
            state: s.vault_locked.to_owned(),
            currency: Some(currency(s, k.on_stick.as_ref(), k.outbox)),
        },
        None => Said {
            state: s.vault_locked.to_owned(),
            currency: None,
        },
    }
}

/// The vault files as cards, in the tile where the list fits and in the one column of the
/// phone-size window and the Pi: each with its name, its state and currency lines and its buttons
/// (`docs/MENU-PAGE.md` §8): an open vault's View contents and Lock, a locked one's Unlock, the
/// first the list's Open of the file.
fn files<'s>(state: &State, view: &View<'s>, s: &'static Strings) -> Vec<Content<'s, Press>> {
    vault_files(view)
        .into_iter()
        .map(|file| {
            let is_open = view.vaults.open_at(file.id).is_some();
            let button = if is_open {
                s.vault_view_contents
            } else {
                s.vault_unlock
            };
            let said = said(view, file, s);
            // An open vault's View contents beside its Lock, the card's main action; a locked
            // one's Unlock, its only one (`main`'s `card`).
            let open_style = if is_open {
                Style::Outlined
            } else {
                Style::Filled
            };
            let mut buttons = vec![ButtonModel::new(
                Shown::plain(button),
                open_style,
                gate(state, view, Press::Open(file.id)),
            )];
            // An open vault's Lock: the app's Lock, which asks first on its sheet.
            if is_open {
                buttons.push(ButtonModel::new(
                    Shown::plain(s.vault_lock),
                    Style::Filled,
                    gate(state, view, Press::Lock(file.id)),
                ));
            }
            // The state line, and the currency line after it where the state does not say it.
            let line = match said.currency {
                Some(currency) => format!("{} \u{b7} {currency}", said.state),
                None => said.state,
            };
            let mut blocks = vec![
                Block::Heading(Shown::made(file.name.clone())),
                Block::Para(FlowText {
                    runs: vec![(Shown::made(Text::of(&line)), false)],
                    role: BODY_M,
                }),
            ];
            blocks.push(Block::Buttons(buttons));
            Content(blocks)
        })
        .collect()
}

/// The neutral row at the list's foot: Make a new vault.
fn ways<'s>(state: &State, view: &View<'s>, s: &'static Strings) -> Vec<Face<'s, Press>> {
    vec![Face {
        mark: Mark::Beside(Icon::Vault.into()),
        name: Shown::plain(s.vault_new_vault),
        line: Shown::plain(""),
        warn: false,
        tags: Vec::new(),
        offered: gate(state, view, Press::Create),
    }]
}

/// The list's page: a card for each vault file under "Vaults" in the tile, Make a new vault at
/// the tile's foot where the list fits (`docs/MENU-PAGE.md` §8), and in one column, where the
/// window is not wide, the same cards and the same foot.
fn list<'s>(state: &State, view: &View<'s>, s: &'static Strings) -> MenuPageModel<'s, Press> {
    let held = files(state, view, s);
    let listed = if held.is_empty() {
        Section {
            label: Some(Shown::plain(s.vault_vaults)),
            body: Body::Block(Content(vec![Block::Empty(EmptyModel {
                line: Shown::plain(s.vault_no_vault_in_files),
                ways: Vec::new(),
            })])),
        }
    } else {
        Section {
            label: Some(Shown::plain(s.vault_vaults)),
            body: Body::Cards(held),
        }
    };
    let sections = vec![
        listed,
        Section {
            label: None,
            body: Body::Tiles(ways(state, view, s)),
        },
    ];
    let held = files(state, view, s);
    let tile = PairTile {
        sections: if held.is_empty() {
            Vec::new()
        } else {
            vec![Section {
                label: Some(Shown::plain(s.vault_vaults)),
                body: Body::Cards(held),
            }]
        },
        foot: Some(Section {
            label: None,
            body: Body::Tiles(ways(state, view, s)),
        }),
    };
    MenuPageModel::new(SCROLL, usize::MAX, sections, panes())
        .with_search(None)
        .with_tile(tile)
}

/// The size row labels, in `SIZES`' order.
fn size_labels(s: &'static Strings) -> [&'static str; 4] {
    [
        s.vaults_every_pc_and_pi,
        s.vaults_pcs_and_a_pi_zero,
        s.vaults_pcs_and_a_pi_3,
        s.vaults_pcs_only,
    ]
}

impl NewVault {
    /// A press on the card, offered or refused by the flow's own gate.
    pub(crate) fn offer(&self, view: &View<'_>, press: CreatePress) -> Offered<P> {
        match self.refuses(&Own::Press(press.clone()), view) {
            None => Offered::Yes(FlowPress::Own(press)),
            Some(why) => Offered::Refused(FlowPress::Own(press), faraday_present::refused(&why)),
        }
    }

    /// The sizes, the one chosen marked; one this computer has too little free for says what it
    /// has.
    fn size_rows<'s>(
        &self,
        form: &CreateForm,
        view: &View<'_>,
        s: &'static Strings,
    ) -> Vec<RowModel<'s, P>> {
        let labels = size_labels(s);
        let chosen = form.size_row();
        (0..SIZES.len())
            .map(|k| {
                let short = self.free_mib.filter(|free| {
                    crate::cost::need_mib(PRESETS[SIZES[k].0].0, new_file_len()) > *free
                });
                RowModel::pick(
                    Shown::plain(labels[k]),
                    match short {
                        Some(free) => Shown::made(Text::fill(
                            s.vault_this_computer_has,
                            &[&steps::mib_text(free, s)],
                        )),
                        None => Shown::plain(""),
                    },
                    self.offer(view, CreatePress::Card(Card::SizeRow(k))),
                )
                .chosen(chosen == Some(k))
            })
            .collect()
    }

    /// What the unlock cost adds to a passphrase's bits, at the cost in force.
    pub(crate) fn cost_bits(&self, form: &CreateForm) -> f32 {
        let (_, mem, passes) = form.cost(here_limit(self.free_mib, new_file_len()));
        crate::cost::cost_bits(mem, passes)
    }

    /// The name and passphrases, the strength line, and with a key file drawn for the vault its
    /// hold, which makes the vault in place of the container's Continue.
    fn phrases_card<'s>(
        &'s self,
        form: &'s CreateForm,
        view: &View<'s>,
        s: &'static Strings,
    ) -> Vec<Block<'s, P>> {
        let mut blocks = vec![Block::Field(faraday_present::text_field_model(
            &form.name.read(0),
            Some(Shown::plain(s.vault_name)),
            self.create.focus == Some(Focus::Name),
            self.offer(view, CreatePress::Card(Card::Name)),
            |p| FlowPress::Own(CreatePress::Name(p)),
            // Tab leaves the name for the passphrase, as the field's own key does.
            faraday_organisms::KeyFn::new(
                faraday_organisms::Typing::Public(faraday_organisms::PublicField::Name),
                |t| FlowPress::Own(CreatePress::NameKey(t)),
            )
            .tab(true),
        ))];
        if let Some(field) = form.phrases.first() {
            // Two ways to make it: dice, or typed in the boxes under the button.
            blocks.push(Block::Buttons(vec![ButtonModel::new(
                Shown::plain(s.vault_generate_dice),
                if field.is_empty() && !self.create.dice.is_open() {
                    Style::Filled
                } else {
                    Style::Tonal
                },
                self.offer(view, CreatePress::Dice(0)),
            )]));
            for which in [Which::First, Which::Again] {
                let mut pass = pass_model_keyed(
                    field.read(which, true, view),
                    |p| FlowPress::Own(CreatePress::Pass(0, p)),
                    faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, |t| {
                        FlowPress::Own(CreatePress::PassKey(t))
                    }),
                );
                // Typing goes to the one field the form's focus is on: the name, or a box.
                pass.focused &= self.create.focus == Some(Focus::Phrase(0, which == Which::Again));
                blocks.push(Block::Pass(pass));
            }
        }
        blocks.extend(self.key_slot(form, view, s));
        let cost = self.cost_bits(form);
        // Words the dice made have bits of their own, strong from six words of the long list.
        if let Some(own) = form.phrase_bits(0, crate::PUBLIC_PASSPHRASE) {
            let bits = |b: f32| Text::formatted(format_args!("{b:.1}"));
            let line = faraday_organisms::CautionModel {
                text: Shown::made(Text::fill(
                    s.vault_bits_from_dice,
                    &[&bits(own), &bits(cost), &bits(own + cost)],
                )),
                size: faraday_organisms::CautionSize::Body,
            };
            blocks.push(if own >= faraday_dice::STRONG_BITS as f32 {
                Block::Good(line)
            } else {
                Block::Caution(line)
            });
        }
        let line = match crate::strength::weakest(form, cost, view.mode.practice) {
            crate::Strength::Public => None,
            crate::Strength::NoPassphrase => Some(Text::of(s.vault_no_passphrase)),
            // The dice's line gives them with the unlock cost's.
            crate::Strength::Bits(_) => None,
            crate::Strength::NotMeasured => Some(Text::of(s.vault_not_measured)),
        };
        if let Some(line) = line {
            blocks.push(Block::Caution(faraday_organisms::CautionModel {
                text: Shown::made(line),
                size: faraday_organisms::CautionSize::Body,
            }));
        }
        if matches!(form.key, KeyChoice::Make) {
            // The key file drawn is saved without encryption: the hold asks first and makes the
            // vault.
            let names = crate::name::key_file_name(form.name_text(), view);
            blocks.extend(faraday_present::plain_hold(
                s,
                view.facts.medium,
                &names,
                CREATE_HOLD,
                self.offer(view, CreatePress::GoHold),
            ));
        }
        blocks
    }
}

impl ShowFlow for NewVault {
    type Press = CreatePress;

    fn title(&self, step: Step, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match step {
            Step::Preset => s.vault_size,
            Step::Where => s.vault_opens_on_label,
            Step::Cost => s.vault_unlock_cost,
            Step::Phrases => s.vault_name_and_passphrases,
        })
    }

    fn page_title(&self, show: &Show<'_>) -> Option<Text> {
        Some(Text::of(show.strings().vault_create_a_vault))
    }

    /// The size's row stands for Opens on and Unlock cost until Customise.
    fn row_of(&self, step: Step) -> Step {
        self.form().map_or(step, |form| form.row_of(step))
    }

    /// The bar's way back is named after the step Back opens: the one before in the steps walked.
    fn before(&self, at: Step, _steps: &[Step]) -> Option<Step> {
        let order = self.form()?.steps();
        let n = order.iter().position(|s| *s == at)?;
        order.get(n.checked_sub(1)?).copied()
    }

    /// Create vault ends the last card; the steps before it go on with Continue.
    fn onward_label(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        let s = show.strings();
        if at == Step::Phrases {
            s.vault_create_vault
        } else {
            s.vault_continue
        }
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        ChoiceLine::plain(match a {
            Answer::Size(k) => Line::Fixed(size_labels(s).get(*k).copied().unwrap_or("")),
            Answer::Custom => Line::Fixed(s.vault_custom),
            Answer::Where(here, on) => {
                let mut names = Vec::new();
                if *here {
                    names.push(steps::name_of(crate::cost::Weakest::ThisComputer, true, s));
                }
                for k in (0..MACHINE_MIB.len()).filter(|&k| on[k]) {
                    names.push(steps::name_of(crate::cost::Weakest::Machine(k), true, s));
                }
                Line::Filled(Text::joined(&names, ", "))
            }
            Answer::Cost(k, mem) => Line::Filled(Text::fill(
                "{} · {}",
                &[
                    &Text::of(steps::preset_name(*k, s)),
                    &steps::mib_text(*mem, s),
                ],
            )),
            Answer::Phrases(name) if name.is_empty() => Line::Fixed(s.vault_no_name),
            Answer::Phrases(name) => Line::Filled(name.clone()),
        })
    }

    /// "Then: {the item's page}" where an item waits for the vault; its press goes back there.
    fn chip(&self, _view: &View<'_>, show: &Show<'_>) -> Option<ChipLine<CreatePress>> {
        let title = self.then.as_ref()?;
        let s = show.strings();
        let item = title.clone().unwrap_or_else(|| Text::of(s.vault_the_item));
        Some(ChipLine {
            label: Line::Filled(Text::fill(s.vault_then, &[&item])),
            press: Some(CreatePress::Then),
        })
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, P> {
        let s = show.strings();
        let Some(form) = self.form() else {
            return Content(Vec::new());
        };
        let gate = |p: CreatePress| self.offer(view, p);
        let mut blocks = match self.at() {
            Step::Preset => vec![
                Block::Rows(self.size_rows(form, view, s)),
                Block::Buttons(vec![ButtonModel::new(
                    Shown::plain(s.vault_customize),
                    Style::Text,
                    gate(CreatePress::Card(Card::Customise)),
                )]),
            ],
            step @ (Step::Where | Step::Cost) => steps::customised(self, form, step, s, &gate),
            Step::Phrases => self.phrases_card(form, view, s),
        };
        // What went wrong after the press: the key file, the memory, the randomness, the make.
        if let Some(p) = form.error {
            let line = problem_line(
                p,
                form.key_name(),
                view.facts.medium,
                self.failed.as_ref(),
                s,
            );
            blocks.push(Block::Lost(faraday_organisms::CautionModel {
                text: Shown::made(line),
                size: faraday_organisms::CautionSize::Body,
            }));
        }
        Content(blocks)
    }

    /// The summary of what will be made, in the pane under Your choices (after the card where no
    /// pane stands): the file it gets, and what its cost means on the machines chosen.
    fn under<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Option<Content<'s, P>> {
        let s = show.strings();
        let form = self.form()?;
        let names = view
            .session
            .outbox()
            .iter()
            .chain(view.session.inbox())
            .map(|f| f.name.as_str());
        let file = crate::name::free_vault_name(&crate::name::vault_stem(form.name_text()), names);
        let mut blocks = vec![
            Block::Heading(Shown::plain(s.vault_will_create)),
            Block::Heading(Shown::made(Text::fill(
                "{}: {}",
                &[&Text::of(s.vault_file), &file],
            ))),
        ];
        blocks.extend(steps::warnings(self, form, s));
        Some(Content(blocks))
    }
}
