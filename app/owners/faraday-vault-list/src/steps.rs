//! Create's Where and Cost step cards and the warnings at its foot, as blocks (`main`'s
//! `vault/screen.rs:1098-1280` and `vault/screen/create.rs:10-100`).

use faraday_organisms::content::Block;
use faraday_organisms::{ButtonModel, CautionModel, CautionSize, Offered, RowModel, Shown, Style};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::cost::{
    CUSTOM, CUSTOM_MEMORY, MACHINE_MIB, PRESETS, Weakest, cost_bits, here_limit, machine_seconds,
    need_mib, new_file_len, weakest_of,
};
use crate::form::{Card, CreateForm, Step};
use crate::{Press, State};

/// Memory in MiB as a person reads it.
pub fn mib_text(mib: u32, s: &Strings) -> Text {
    if mib >= 1024 {
        if mib.is_multiple_of(1024) {
            Text::fill(s.vaults_gib, &[&Text::num(u64::from(mib / 1024))])
        } else {
            Text::fill(
                s.vaults_gib,
                &[&Text::formatted(format_args!(
                    "{:.1}",
                    f64::from(mib) / 1024.0
                ))],
            )
        }
    } else {
        Text::fill(s.vaults_mib, &[&Text::num(u64::from(mib))])
    }
}

/// "~1.8 s": one decimal under 10 s as shown, whole seconds from there.
pub fn seconds_text(secs: f64, s: &Strings) -> Text {
    if !shown_ten_or_more(secs) {
        Text::fill(
            s.vaults_about_s,
            &[&Text::formatted(format_args!("{secs:.1}"))],
        )
    } else {
        Text::fill(s.vaults_about_s, &[&Text::num(secs.round() as u64)])
    }
}

/// Whether a time shows as ten seconds or more.
pub fn shown_ten_or_more(secs: f64) -> bool {
    secs >= 9.95
}

/// Machine `k`: its label, its short name and its memory as shown.
fn machine(k: usize, s: &Strings) -> (&'static str, &'static str, &'static str) {
    match k {
        0 => (s.vaults_other_pcs, s.vaults_other_pcs_inline, "4 GB"),
        1 => (s.vaults_raspberry_pi_5, s.vaults_pi_5, "4 GB"),
        2 => (s.vaults_raspberry_pi_4, s.vaults_pi_4, "2 GB"),
        3 => (s.vaults_raspberry_pi_3, s.vaults_pi_3, "1 GB"),
        _ => (s.vaults_pi_zero_2_w, s.vaults_pi_zero_2_w, "512 MB"),
    }
}

pub(crate) fn preset_name(k: usize, s: &Strings) -> &'static str {
    match k {
        0 => s.vaults_light,
        1 => s.vaults_pi_zero,
        2 => s.vaults_standard,
        3 => s.vaults_medium,
        4 => s.vaults_strong,
        _ => s.vault_custom,
    }
}

/// A machine as the summary names it, long or short.
pub(crate) fn name_of(w: Weakest, short: bool, s: &Strings) -> Text {
    match w {
        Weakest::ThisComputer => Text::of(s.vaults_this_computer_name),
        Weakest::Machine(k) => {
            let (long, inline, _) = machine(k, s);
            Text::of(if short { inline } else { long })
        }
    }
}

fn row<'s>(
    headline: Shown<'s>,
    supporting: Shown<'s>,
    offered: Offered<Press>,
    chosen: bool,
) -> RowModel<'s, Press> {
    RowModel {
        headline,
        supporting,
        trailing: None,
        offered,
        chosen,
        whole: false,
        chevron: false,
    }
}

fn next<'s>(
    s: &'static Strings,
    step: Step,
    gate: &dyn Fn(Press) -> Offered<Press>,
) -> Block<'s, Press> {
    Block::Buttons(vec![ButtonModel {
        label: Shown::plain(s.vault_continue),
        style: Style::Filled,
        offered: gate(Press::Card(Card::Next(step))),
        chosen: false,
        icon: None,
    }])
}

/// The cards Customise opens in place of the sizes: the open step's card, and the other steps
/// as rows that open them. `gate` offers a press.
pub(crate) fn customised<'s>(
    state: &State,
    form: &CreateForm,
    s: &'static Strings,
    gate: &dyn Fn(Press) -> Offered<Press>,
) -> Vec<Block<'s, Press>> {
    let here = here_limit(state.free_mib, new_file_len());
    let (weakest, limit) = weakest_of(here, form.not_here, &form.on);
    let mut blocks = Vec::new();
    for step in [Step::Where, Step::Cost] {
        let title = if step == Step::Where {
            s.vault_where_will_you
        } else {
            s.vault_unlock_cost
        };
        blocks.push(Block::Heading(Shown::plain(title)));
        if form.open != Some(step) {
            blocks.push(Block::Rows(vec![row(
                Shown::plain(title),
                Shown::plain(if form.done[step.index()] {
                    ""
                } else {
                    s.vault_choose_memory
                }),
                gate(Press::Card(Card::Step(step))),
                false,
            )]));
            continue;
        }
        if step == Step::Where {
            blocks.push(Block::Rows(where_rows(state, form, here, s, gate)));
            blocks.push(next(s, step, gate));
        } else {
            blocks.extend(cost_blocks(form, (weakest, limit), here, s, gate));
        }
    }
    blocks
}

fn where_rows<'s>(
    state: &State,
    form: &CreateForm,
    here: u32,
    s: &'static Strings,
    gate: &dyn Fn(Press) -> Offered<Press>,
) -> Vec<RowModel<'s, Press>> {
    let side = match state.free_mib {
        Some(free) => Text::fill(s.vault_free, &[&mib_text(here, s), &mib_text(free, s)]),
        None => Text::of(s.vault_memory_not_reported),
    };
    let mut rows = vec![row(
        Shown::plain(s.vault_this_computer),
        Shown::made(side),
        gate(Press::Card(Card::Here)),
        !form.not_here,
    )];
    for k in 0..MACHINE_MIB.len() {
        let (label, _, memory) = machine(k, s);
        rows.push(row(
            Shown::plain(label),
            Shown::plain(memory),
            gate(Press::Card(Card::Machine(k))),
            form.on[k],
        ));
    }
    rows
}

fn cost_blocks<'s>(
    form: &CreateForm,
    (weakest, limit): (Weakest, u32),
    here: u32,
    s: &'static Strings,
    gate: &dyn Fn(Press) -> Offered<Press>,
) -> Vec<Block<'s, Press>> {
    let (current, mem, passes) = form.cost(here);
    let mut rows = Vec::new();
    for (k, preset) in PRESETS.iter().copied().map(Some).chain([None]).enumerate() {
        let (m, p) = preset.unwrap_or((form.memory, faraday_vault::file::PASSES));
        let note = if k == CUSTOM {
            Text::of(s.vault_choose_memory)
        } else if m <= limit {
            Text::of(s.vault_fits)
        } else {
            Text::fill(s.vault_too_large, &[&name_of(weakest, false, s)])
        };
        let detail = Text::fill(
            s.vault_memory_passes_bits,
            &[
                &mib_text(m, s),
                &Text::num(u64::from(p)),
                &Text::formatted(format_args!("{:.1}", cost_bits(m, p))),
            ],
        );
        rows.push(row(
            Shown::plain(preset_name(k, s)),
            Shown::made(Text::fill("{} · {}", &[&note, &detail])),
            gate(Press::Card(Card::Preset(k))),
            k == current,
        ));
    }
    let mut blocks = vec![Block::Rows(rows)];
    if current == CUSTOM {
        blocks.push(Block::Heading(Shown::plain(s.vault_memory)));
        blocks.push(Block::Buttons(
            CUSTOM_MEMORY
                .iter()
                .enumerate()
                .map(|(i, m)| ButtonModel {
                    label: Shown::made(mib_text(*m, s)),
                    style: if *m == form.memory {
                        Style::Tonal
                    } else {
                        Style::Text
                    },
                    offered: gate(Press::Card(Card::Memory(i))),
                    chosen: *m == form.memory,
                    icon: None,
                })
                .collect(),
        ));
    }
    // The unlock memory against the most the weakest machine gives a vault.
    blocks.push(Block::Heading(Shown::made(Text::fill(
        s.vault_unlock_memory_n,
        &[&mib_text(mem, s)],
    ))));
    blocks.push(Block::Heading(Shown::made(Text::fill(
        s.vault_memory_limit,
        &[&name_of(weakest, false, s), &mib_text(limit, s)],
    ))));
    let here_secs = machine_seconds(0, mem, passes);
    blocks.push(Block::Heading(Shown::made(Text::fill(
        s.vault_unlocks_in_here,
        &[&seconds_text(here_secs, s)],
    ))));
    blocks.push(Block::Heading(Shown::made(Text::fill(
        s.vault_cost_bits,
        &[&Text::formatted(format_args!(
            "{:.1}",
            cost_bits(mem, passes)
        ))],
    ))));
    // A preset pressed moves on; Custom's memory row keeps it.
    if current == CUSTOM {
        blocks.push(next(s, Step::Cost, gate));
    }
    blocks
}

/// The warnings about the cost, at the foot of Create: this computer cannot allocate it, it is
/// more than the weakest machine chosen gives, an unlock that takes ten seconds or more, and the
/// estimate on each other machine chosen (`create_summary`).
pub(crate) fn warnings<'s>(
    state: &State,
    form: &CreateForm,
    s: &'static Strings,
) -> Vec<Block<'s, Press>> {
    let here = here_limit(state.free_mib, new_file_len());
    let (k, mem, _) = form.cost(here);
    let (weakest, limit) = weakest_of(here, form.not_here, &form.on);
    let mut out: Vec<(Text, bool)> = Vec::new();
    if let Some(free) = state.free_mib
        && need_mib(mem, new_file_len()) > free
    {
        out.push((
            Text::fill(s.vault_this_computer_n, &[&mib_text(mem, s)]),
            true,
        ));
    }
    if mem > limit {
        out.push((
            Text::fill(
                s.vault_memory_mismatch,
                &[
                    &Text::of(preset_name(k, s)),
                    &mib_text(mem, s),
                    &name_of(weakest, false, s),
                    &mib_text(limit, s),
                ],
            ),
            false,
        ));
    }
    let times = form.times(here, machine_seconds(0, mem, form.cost(here).2));
    if let Some((w, secs)) = times
        .iter()
        .filter_map(|(w, secs)| w.map(|w| (w, *secs)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        && shown_ten_or_more(secs)
    {
        out.push((
            Text::fill(
                s.vault_unlocking_takes,
                &[&name_of(w, false, s), &seconds_text(secs, s)],
            ),
            false,
        ));
    }
    // This computer's own figure is the summary's; the line names the others.
    let skip = usize::from(!form.not_here);
    let parts: Vec<Text> = times
        .iter()
        .skip(skip)
        .filter_map(|(w, secs)| {
            w.map(|w| {
                Text::fill(
                    s.vault_time_on,
                    &[&seconds_text(*secs, s), &name_of(w, true, s)],
                )
            })
        })
        .collect();
    if !parts.is_empty() {
        out.push((Text::joined(&parts, ", "), false));
    }
    out.into_iter()
        .map(|(text, bad)| {
            let model = CautionModel {
                text: Shown::made(text),
                size: CautionSize::Body,
            };
            if bad {
                Block::Lost(model)
            } else {
                Block::Caution(model)
            }
        })
        .collect()
}
