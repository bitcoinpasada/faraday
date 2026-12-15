//! Make a new vault's Opens on and Unlock cost cards and the warnings of its summary, as blocks (`main`'s
//! `vault/screen.rs:1098-1280` and `vault/screen/create.rs:10-100`).

use faraday_organisms::content::Block;
use faraday_organisms::{ButtonModel, CautionModel, CautionSize, Offered, RowModel, Shown, Style};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::cost::{
    CUSTOM, CUSTOM_MEMORY, PRESETS, Weakest, cost_bits, here_limit, machine_seconds, need_mib,
    new_file_len, weakest_of,
};
use crate::form::{Card, CreateForm, Step};
use crate::{CreatePress, NewVault};

/// A press on Make a new vault, as its card holds it.
pub(crate) type P = faraday_present::PressOf<NewVault>;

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
pub(crate) use faraday_present::vault_machines::name_of;

fn row<'s>(
    headline: Shown<'s>,
    supporting: Shown<'s>,
    offered: Offered<P>,
    chosen: bool,
) -> RowModel<'s, P> {
    RowModel::pick(headline, supporting, offered).chosen(chosen)
}

/// The open step's card when Customise has opened Opens on and Unlock cost: the machines, or
/// the costs. `gate` offers a press; the container draws the step's Continue.
pub(crate) fn customised<'s>(
    state: &NewVault,
    form: &CreateForm,
    step: Step,
    s: &'static Strings,
    gate: &dyn Fn(CreatePress) -> Offered<P>,
) -> Vec<Block<'s, P>> {
    let here = here_limit(state.free_mib, new_file_len());
    let (weakest, limit) = weakest_of(here, form.not_here, &form.on);
    match step {
        Step::Where => vec![Block::Rows(where_rows(state, form, here, s, gate))],
        _ => cost_blocks(form, (weakest, limit), here, s, gate),
    }
}

fn where_rows<'s>(
    state: &NewVault,
    form: &CreateForm,
    here: u32,
    s: &'static Strings,
    gate: &dyn Fn(CreatePress) -> Offered<P>,
) -> Vec<RowModel<'s, P>> {
    let ticks = faraday_present::vault_machines::Ticks {
        not_here: form.not_here,
        on: form.on,
    };
    faraday_present::vault_machines::rows(state.free_mib, here, ticks, s, &|k| {
        gate(CreatePress::Card(match k {
            None => Card::Here,
            Some(k) => Card::Machine(k),
        }))
    })
}

fn cost_blocks<'s>(
    form: &CreateForm,
    (weakest, limit): (Weakest, u32),
    here: u32,
    s: &'static Strings,
    gate: &dyn Fn(CreatePress) -> Offered<P>,
) -> Vec<Block<'s, P>> {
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
            gate(CreatePress::Card(Card::Preset(k))),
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
                .map(|(i, m)| {
                    let style = if *m == form.memory {
                        Style::Tonal
                    } else {
                        Style::Text
                    };
                    ButtonModel::new(
                        Shown::made(mib_text(*m, s)),
                        style,
                        gate(CreatePress::Card(Card::Memory(i))),
                    )
                    .chosen(*m == form.memory)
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
    // A preset pressed moves on; Custom's memory keeps the step for the container's Continue.
    blocks
}

/// The warnings about the cost, in Make a new vault's summary: this computer cannot allocate it, it is
/// more than the weakest machine chosen gives, an unlock that takes ten seconds or more, and the
/// estimate on each other machine chosen (`create_summary`).
pub(crate) fn warnings<'s>(
    state: &NewVault,
    form: &CreateForm,
    s: &'static Strings,
) -> Vec<Block<'s, P>> {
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
