use faraday_kernel::session::FileKind;
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{ButtonModel, FieldModel, Offered, RowModel, Shown, Style};
use faraday_pass_field::Which;
use faraday_port::values::Medium;
use faraday_present::{Present, offer, pass_model};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::cost::SIZES;
use crate::form::{Card, CreateForm, Focus};
use crate::{Model, Msg, Press, Problem, Refusal, State, VaultList};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match *self {}
    }
}

impl Refused for Refusal {}

/// The form's error line: what Create says is wrong, in the words of the strings.
pub fn problem_line(p: Problem, medium: Medium, s: &Strings) -> Text {
    let noun = match medium {
        Medium::SdCard => s.medium_card_or_stick_inline,
        Medium::Stick | Medium::Desktop => s.medium_stick_inline,
    };
    match p {
        Problem::RemoveFirst => Text::fill(s.vaults_remove_the_first, &[noun]),
        Problem::FinishStep(n) => Text::fill(s.vaults_finish_step, &[&Text::num(n as u64)]),
        Problem::EveryPassphrase => Text::of(s.vaults_every_passphrase),
        Problem::EachPassphrase => Text::of(s.vaults_each_passphrase),
        Problem::KeyFile | Problem::NotMade => Text::of(s.vault_error_other_inner),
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
            offered: Offered::No,
            chosen: false,
            whole: false,
            chevron: false,
        });
    }
    let mut blocks = vec![Block::Heading(Shown::plain(s.vault_vaults))];
    if rows.is_empty() {
        blocks.push(Block::Heading(Shown::plain(s.vault_no_vault_in_files)));
    } else {
        blocks.push(Block::Rows(rows));
    }
    blocks.push(Block::Buttons(vec![button(
        state,
        view,
        s.vault_new_vault,
        Style::Filled,
        Press::Create,
    )]));
    Content(blocks)
}

fn create<'s>(
    state: &'s State,
    form: &'s CreateForm,
    view: &View<'s>,
    s: &'static Strings,
) -> Content<'s, Press> {
    let mut blocks = vec![Block::Heading(Shown::plain(s.vault_create_a_vault))];
    let typing = !crate::state::stick(view);
    // The size rows: the one chosen, each with the machines it opens on.
    let labels = [
        s.vaults_every_pc_and_pi,
        s.vaults_pcs_and_a_pi_zero,
        s.vaults_pcs_and_a_pi_3,
        s.vaults_pcs_only,
    ];
    let chosen = form.size_row();
    let rows = (0..SIZES.len())
        .map(|k| RowModel {
            headline: Shown::plain(labels[k]),
            supporting: Shown::plain(""),
            trailing: None,
            offered: gate(state, view, Press::Card(Card::SizeRow(k))),
            chosen: chosen == Some(k),
            whole: false,
            chevron: false,
        })
        .collect();
    blocks.push(Block::Rows(rows));
    blocks.push(Block::Field(FieldModel {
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
    if let Some(p) = form.error {
        let line = problem_line(p, view.facts.medium, s);
        blocks.push(Block::Lost(faraday_organisms::CautionModel {
            text: Shown::made(line),
            size: faraday_organisms::CautionSize::Body,
        }));
    }
    blocks.push(Block::Buttons(vec![
        button(state, view, s.vault_create_vault, Style::Filled, Press::Go),
        button(state, view, s.vault_cancel, Style::Text, Press::Leave),
    ]));
    Content(blocks)
}
