use faraday_kernel::session::FileKind;
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{ButtonModel, FieldModel, Offered, RowModel, Shown, Style};
use faraday_pass_field::Which;
use faraday_port::values::Medium;
use faraday_present::{Present, offer, pass_model};
use faraday_strings::Strings;
use faraday_text::Text;
use faraday_vault::file::Error;
use faraday_vault::kdbx::{Error as Kdbx, Unsupported};

use crate::CREATE_HOLD;
use crate::cost::{PRESETS, SIZES};
use crate::form::{Card, CreateForm, Focus};
use crate::steps;
use crate::{Model, Msg, Press, Problem, Refusal, State, VaultList};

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

/// The form's error line: what Create says is wrong, in the words of the strings.
pub fn problem_line(
    p: Problem,
    key_name: &str,
    medium: Medium,
    failed: Option<&Error>,
    s: &Strings,
) -> Text {
    let noun = match medium {
        Medium::SdCard => s.medium_card_or_stick_inline,
        Medium::Stick | Medium::Desktop => s.medium_stick_inline,
    };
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

/// What the vault crate's refusal says, in a few words (`main`'s `errors::error_text`).
pub fn error_line(e: &Error, s: &Strings) -> Text {
    match e {
        Error::Kdbx(k) => kdbx_line(k, s),
        Error::Xml(_) => Text::of(s.vault_error_contents),
        Error::Unwritable(_) => Text::of(s.vault_error_unwritable),
        Error::ReadOnly => Text::of(s.vault_error_read_only),
        Error::Full { .. } => Text::of(s.vault_error_full),
        Error::Memory(mib) => Text::fill(s.vault_error_memory, &[&Text::num(u64::from(*mib))]),
    }
}

fn kdbx_line(k: &Kdbx, s: &Strings) -> Text {
    match k {
        Kdbx::NotKdbx => Text::of(s.vault_error_not_kdbx),
        Kdbx::Older { .. } => Text::of(s.vault_error_older),
        Kdbx::Newer { major, minor } => Text::fill(
            s.vault_error_newer,
            &[&Text::formatted(format_args!("{major}.{minor}"))],
        ),
        Kdbx::UnknownField(n) => {
            Text::fill(s.vault_error_unknown_field, &[&Text::num(u64::from(*n))])
        }
        Kdbx::Unsupported(u) => Text::of(match u {
            Unsupported::Twofish => s.vault_error_twofish,
            Unsupported::OtherCipher => s.vault_error_other_cipher,
            Unsupported::AesKdf => s.vault_error_aes_kdf,
            Unsupported::OtherKdf => s.vault_error_other_kdf,
            Unsupported::Compression => s.vault_error_compression,
            Unsupported::Salsa20 => s.vault_error_salsa20,
            Unsupported::OtherInnerStream => s.vault_error_other_inner,
        }),
        Kdbx::Cost => Text::of(s.vault_error_cost),
        Kdbx::Memory(mib) => Text::fill(s.vault_error_memory, &[&Text::num(u64::from(*mib))]),
        Kdbx::Passphrase => Text::of(s.vault_error_wrong),
        Kdbx::EmptyPassphrase => Text::of(s.vault_error_empty_passphrase),
        Kdbx::Damaged => Text::of(s.vault_error_damaged),
        Kdbx::TooLarge => Text::of(s.vault_error_too_large),
        Kdbx::Full(_) => Text::of(s.vault_error_full),
        Kdbx::ReadBack => Text::of(s.vault_error_read_back),
    }
}

fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, VaultList>(state, &Msg::Press(press.clone()), press, view)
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

impl Present for VaultList {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let s = show.strings();
        match state.form() {
            Some(form) => Model(create(state, form, view, s)),
            None => Model(list(state, view, s)),
        }
    }
}

/// The vault files in Files, the Outbox's first (`vault_files`): each is listed once.
fn list<'s>(state: &State, view: &View<'s>, s: &'static Strings) -> Content<'s, Press> {
    let mut seen: Vec<&str> = Vec::new();
    let mut rows = Vec::new();
    for file in view
        .session
        .outbox()
        .iter()
        .chain(view.session.inbox())
        .filter(|f| f.kind == FileKind::Vault)
    {
        if seen.iter().any(|n| n.eq_ignore_ascii_case(&file.name)) {
            continue;
        }
        seen.push(&file.name);
        rows.push(RowModel {
            headline: Shown::made(file.name.clone()),
            supporting: Shown::plain(""),
            trailing: None,
            offered: gate(state, view, Press::Open(file.id)),
            chosen: false,
            whole: false,
            chevron: true,
        });
    }
    let mut blocks = vec![Block::Heading(Shown::plain(s.vault_vaults))];
    if rows.is_empty() {
        blocks.push(Block::Heading(Shown::plain(s.vault_no_vault_in_files)));
    } else {
        blocks.push(Block::Rows(rows));
    }
    let buttons = vec![button(
        state,
        view,
        s.vault_new_vault,
        Style::Filled,
        Press::Create,
    )];
    blocks.push(Block::Buttons(buttons));
    Content(blocks)
}

/// The sizes, the one chosen marked; one this computer has too little free for says what it has.
fn size_rows<'s>(
    state: &State,
    form: &CreateForm,
    view: &View<'s>,
    s: &'static Strings,
) -> Vec<RowModel<'s, Press>> {
    let labels = [
        s.vaults_every_pc_and_pi,
        s.vaults_pcs_and_a_pi_zero,
        s.vaults_pcs_and_a_pi_3,
        s.vaults_pcs_only,
    ];
    let chosen = form.size_row();
    (0..SIZES.len())
        .map(|k| {
            let short = state.free_mib.filter(|free| {
                crate::cost::need_mib(PRESETS[SIZES[k].0].0, crate::cost::new_file_len()) > *free
            });
            RowModel {
                headline: Shown::plain(labels[k]),
                supporting: match short {
                    Some(free) => Shown::made(Text::fill(
                        s.vault_this_computer_has,
                        &[&steps::mib_text(free, s)],
                    )),
                    None => Shown::plain(""),
                },
                trailing: None,
                offered: gate(state, view, Press::Card(Card::SizeRow(k))),
                chosen: chosen == Some(k),
                whole: false,
                chevron: false,
            }
        })
        .collect()
}

fn create<'s>(
    state: &'s State,
    form: &'s CreateForm,
    view: &View<'s>,
    s: &'static Strings,
) -> Content<'s, Press> {
    let mut blocks = vec![Block::Heading(Shown::plain(s.vault_create_a_vault))];
    let typing = !crate::state::stick(view);
    if form.customise {
        blocks.extend(steps::customised(state, form, s, &|p| gate(state, view, p)));
    } else {
        blocks.push(Block::Rows(size_rows(state, form, view, s)));
        blocks.push(Block::Buttons(vec![button(
            state,
            view,
            s.vault_customize,
            Style::Text,
            Press::Card(Card::Customise),
        )]));
    }
    blocks.push(Block::Field(FieldModel {
        keys: faraday_organisms::KeyFn::root(),
        edit: None,
        label: Some(Shown::plain(s.vault_name)),
        text: Shown::made(form.name.clone()),
        focused: state.create.focus == Some(Focus::Name),
        error: None,
        offered: gate(state, view, Press::Card(Card::Name)),
    }));
    if let Some(field) = form.phrases.first() {
        for which in [Which::First, Which::Again] {
            blocks.push(Block::Pass(pass_model(
                field.read(which, typing, view.mode.practice),
                |p| Press::Pass(0, p),
            )));
        }
    }
    let (_, mem, passes) = form.cost(crate::cost::here_limit(
        state.free_mib,
        crate::cost::new_file_len(),
    ));
    let line = match crate::strength::weakest(
        form,
        crate::cost::cost_bits(mem, passes),
        view.mode.practice,
    ) {
        crate::Strength::Public => None,
        crate::Strength::NoPassphrase => Some(Text::of(s.vault_no_passphrase)),
        crate::Strength::Bits(b) => Some(Text::fill(
            s.vault_bits,
            &[&Text::formatted(format_args!("{b:.1}"))],
        )),
        crate::Strength::NotMeasured => Some(Text::of(s.vault_not_measured)),
    };
    if let Some(line) = line {
        blocks.push(Block::Caution(faraday_organisms::CautionModel {
            text: Shown::made(line),
            size: faraday_organisms::CautionSize::Body,
        }));
    }
    blocks.extend(steps::warnings(state, form, s));
    if state.making.is_some() {
        blocks.push(Block::Busy(faraday_organisms::BusyModel {
            line: Shown::made(creating_line(state, s)),
            done: None,
            phase: None,
        }));
    }
    if let Some(p) = form.error {
        let line = problem_line(
            p,
            form.key_name(),
            view.facts.medium,
            state.failed.as_ref(),
            s,
        );
        blocks.push(Block::Lost(faraday_organisms::CautionModel {
            text: Shown::made(line),
            size: faraday_organisms::CautionSize::Body,
        }));
    }
    if matches!(form.key, crate::form::KeyChoice::Make) {
        // The key file drawn is saved without encryption: the hold asks first and makes the vault.
        let names = crate::name::key_file_name(&form.name, view);
        blocks.extend(faraday_present::plain_hold(
            s,
            view.facts.medium,
            &names,
            CREATE_HOLD,
            gate(state, view, Press::GoHold),
        ));
    } else {
        blocks.push(Block::Buttons(vec![button(
            state,
            view,
            s.vault_create_vault,
            Style::Filled,
            Press::Go,
        )]));
    }
    blocks.push(Block::Buttons(vec![button(
        state,
        view,
        s.vault_cancel,
        Style::Text,
        Press::Leave,
    )]));
    Content(blocks)
}

/// "Creating · ~1.8 s": a seal runs Argon2id twice, the second checks the key.
fn creating_line(state: &State, s: &Strings) -> Text {
    let secs = state.making.as_ref().map_or(0.0, |m| {
        crate::cost::machine_seconds(0, m.cost.memory_kib / 1024, m.cost.passes * 2)
    });
    Text::fill(s.vault_creating, &[&steps::seconds_text(secs, s)])
}
