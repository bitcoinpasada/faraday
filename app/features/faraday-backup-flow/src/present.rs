use faraday_kernel::feature::UnlockAnswer;
use faraday_kernel::medium::Words;
use faraday_kernel::vaults::{CopyStop, Need, Part, Unread};
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content, Organism};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, KeyFn, Offered, PublicField, RowModel, Shown,
    StepperModel, Style, Typing,
};
use faraday_paperkey::Fault;
use faraday_pass_field::Which;
use faraday_port::values::Medium;
use faraday_present::board;
use faraday_present::paperkey::{Presses, fault_text, head_blocks, line_blocks};
use faraday_present::{ChoiceLine, FlowPress, Question, ShowFlow, pass_model_keyed, refused};
use faraday_strings::Strings;
use faraday_text::{Text, text};

use crate::Stays;
use crate::edit;
use crate::kind::Kind;
use crate::live::Purpose;
use crate::make::{Entry, MakeWhy};
use crate::plan::Target;
use crate::round_copy::FromCopy;
use crate::sticks::{Confirm, Lack, Problem};
use crate::{Answer, BackupFlow, KeepPress, Press, Refusal, Said, Step};
use faraday_present::lock_read::Wiped;
use faraday_present::vault_put::string_letter;

type P = FlowPress<Step, Press>;

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::AtLeast(n) => {
                Line::Filled(Text::fill(s.backup_flow_at_least, &[&Text::num(*n as u64)]))
            }
            Refusal::Waiting => Line::Fixed(s.backup_flow_figure_waiting),
            Refusal::KeyLost => Line::Fixed(s.backup_flow_key_would_be_lost),
            Refusal::Practice => Line::Fixed(s.practice_refused),
            Refusal::Making => Line::Fixed(s.backup_flow_making),
            Refusal::SelfTest => Line::Fixed(s.vault_load_after_selftest),
            Refusal::PullFirst => Line::Fixed(s.backup_flow_pull_to_unlock_toast),
            Refusal::OnNoStick(v) => Line::Filled(Text::fill(
                s.backup_flow_layout_on_no_stick,
                &[&vault_name(s, *v)],
            )),
            Refusal::UnlockFirst => Line::Fixed(s.backup_flow_unlock_first),
            Refusal::NameFirst => Line::Fixed(s.gpg_a_key_needs_a_name),
        }
    }
}

impl Refused for Refusal {}

impl Worded for Said {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Said::Dropped => Line::Fixed(show.strings().backup_flow_dropped),
            Said::CopyGone => Line::Fixed(show.strings().backup_flow_first_gone_toast),
            Said::PastLock => Line::Fixed(show.strings().backup_flow_past_lock),
            Said::Stays(why) => {
                let s = show.strings();
                let of =
                    |line, v: usize| Line::Filled(Text::fill(line, &[&Text::num(v as u64 + 1)]));
                match *why {
                    Stays::Files => Line::Fixed(s.backup_flow_files_after_lock),
                    Stays::Written => Line::Fixed(s.backup_flow_written_stays),
                    Stays::KeyWaits => Line::Fixed(s.backup_flow_held_stays),
                    Stays::WasThere(v) => of(s.backup_flow_held_before, v),
                    Stays::OtherWallet(v) => of(s.backup_flow_other_wallet_key, v),
                    Stays::Nowhere => Line::Fixed(s.backup_flow_nowhere_stays),
                    Stays::Done => Line::Fixed(s.backup_flow_done_stays),
                }
            }
            Said::Certificate(medium) => Line::Filled(Text::fill(
                show.strings().vaults_made_the_certificate,
                &[show.medium(*medium).for_the()],
            )),
        }
    }
}

fn vault_name(s: &Strings, v: usize) -> Text {
    Text::fill(s.backup_flow_vault_n, &[&Text::num(v as u64 + 1)])
}

fn place_name(s: &Strings, p: usize) -> Text {
    Text::fill(s.backup_flow_place_n, &[&Text::num(p as u64 + 1)])
}

fn vault_names(s: &Strings, vs: &[usize]) -> Text {
    let names: Vec<Text> = vs.iter().map(|&v| vault_name(s, v)).collect();
    Text::joined(&names, ", ")
}

pub(crate) fn kind_name(s: &Strings, kind: Kind) -> &'static str {
    match kind {
        Kind::Gpg => s.backup_flow_kind_gpg,
        Kind::SecureBoot => s.backup_flow_kind_sb,
        Kind::Wallet => s.backup_flow_kind_wallet,
    }
}

impl BackupFlow {
    /// What the flow in progress under Wallets (`wallet`) or under Tools backs up, for its row in
    /// the session pane: the one shown, else the first beside it. A named wallet by its name, any
    /// other key by its kind. None where there is none, or where it sets up the vaults of a wallet
    /// whose keys are not made yet, which is a part of making that wallet.
    #[must_use]
    pub fn row_name(&self, wallet: bool, s: &Strings) -> Option<Text> {
        use faraday_kernel::StepFlow;
        let its = |f: &&BackupFlow| f.begun() && f.kind.is_wallet() == wallet;
        let mut all = core::iter::once(self).chain(self.beside.iter());
        let f = all.find(its).filter(|f| !f.setup)?;
        let name = f.wallet.as_ref().map(|w| &w.name);
        Some(match name.filter(|n| wallet && !n.is_empty()) {
            Some(n) => Text::fill(s.sidebar_flow_backup_wallet, &[n.as_str()]),
            None => Text::of(kind_name(s, f.kind)),
        })
    }
}

fn button<'s>(
    label: Shown<'s>,
    style: Style,
    offered: Offered<P>,
    chosen: bool,
) -> ButtonModel<'s, P> {
    ButtonModel {
        label,
        style,
        offered,
        chosen,
        icon: None,
    }
}

fn own(p: Press) -> P {
    FlowPress::Own(p)
}

/// A Where press: live, or refused where it would leave the made key in no vault it was made in.
fn edit_offer(press: Press, key_lost: bool) -> Offered<P> {
    if key_lost {
        Offered::Refused(own(press), refused(&Refusal::KeyLost))
    } else {
        Offered::Yes(own(press))
    }
}

impl BackupFlow {
    /// What the stick of `t` is called, in the medium's noun.
    fn target_name(&self, s: &Strings, medium: Medium, t: &Target) -> Text {
        let m = Words::of(s, medium).noun();
        let vaults = |t: &Target| self.target_vaults(s, t);
        match t {
            t if t.vault_stick() && self.setup => {
                Text::fill(s.backup_flow_stick_for_vault, &[m, &vaults(t)])
            }
            t if t.vault_stick() => {
                let place = t.place().map(|p| place_name(s, p)).unwrap_or_default();
                Text::fill(s.backup_flow_vault_stick, &[m, &vaults(t), &place])
            }
            Target::Files => Text::fill(s.backup_flow_files_stick, &[m]),
            Target::Public => Text::fill(s.backup_flow_public_stick, &[m]),
            Target::PlaceFiles(p) | Target::Another(p, None, _) => {
                Text::fill(s.backup_flow_place_files, &[&place_name(s, *p)])
            }
            _ => Text::new(),
        }
    }

    /// What the stick of `t` is for, after its pill's name: "Vault 2 (Place 2)", "Files".
    fn target_what(&self, s: &Strings, medium: Medium, t: &Target) -> Text {
        let vaults = self.target_vaults(s, t);
        match t {
            t if t.vault_stick() && self.setup => vaults,
            t if t.vault_stick() => {
                let place = t.place().map(|p| place_name(s, p)).unwrap_or_default();
                Text::formatted(format_args!("{} ({})", vaults.as_str(), place.as_str()))
            }
            Target::Files => Text::of(s.backup_flow_for_files),
            Target::Public => Text::of(s.backup_flow_for_public),
            _ => self.target_name(s, medium, t),
        }
    }

    /// The names of the vaults on the stick of `t`.
    fn target_vaults(&self, s: &Strings, t: &Target) -> Text {
        match t {
            Target::Place(p) => self
                .plan
                .places
                .get(*p)
                .map(|vs| vault_names(s, vs))
                .unwrap_or_default(),
            Target::PlaceVault(_, v) | Target::Another(_, Some(v), _) => vault_name(s, *v),
            _ => Text::new(),
        }
    }

    /// The Where card: a key's is the Sticks and vaults card; a wallet's is the backup board over
    /// the plan the flow keeps (`docs/BACKUP-FLOW.md` §15.8).
    fn where_card<'s>(&'s self, view: &View<'s>, s: &Strings) -> Vec<Block<'s, P>> {
        if !self.kind.is_wallet() {
            return self.layout_card(view, s);
        }
        // The board, as the plan stands: what it takes after the lock, and what it says stays, is
        // the flow's own answer to each press.
        let Some(board) = self.live.board.view.as_ref() else {
            return Vec::new();
        };
        vec![Block::Part(Organism::Board(board::model(
            board,
            &self.live.board.state,
            None,
            &board::Presses {
                board: |p| own(Press::Board(Box::new(p))),
                passphrase: None,
            },
        )))]
    }

    /// A press that changes the plan: live, or refused while the key that goes into it is made
    /// (`refuses`).
    fn plan_press(&self, press: Press) -> Offered<P> {
        if self.live.wait.live() {
            Offered::Refused(own(press), refused(&Refusal::Making))
        } else {
            Offered::Yes(own(press))
        }
    }

    /// The Sticks and vaults card of a key's flow (`docs/STICK-SETUP.md` §2): the two counts,
    /// each stick with the vaults it holds, the vaults on no stick, the checks, and each vault's
    /// New or Already on a stick. A vault is placed by tapping its chip, then the stick: the ⋮
    /// menu and dragging are the kit's to come.
    fn layout_card<'s>(&self, view: &View<'s>, s: &Strings) -> Vec<Block<'s, P>> {
        use crate::layout::{self, MAX_STICKS, MAX_VAULTS};
        let words = Words::of(s, view.facts.medium);
        let card = words.nouns() == s.medium_cards_or_sticks_inline;
        // The card's sticks are Stick 2, Stick 3, …: the boot stick is chosen when the sticks
        // are brought in (§2.3, §3.3).
        let stick = |p: usize| Text::fill(words.numbered(), &[&Text::num(p as u64 + 2)]);
        let offer = |press: Press, answer: Result<(), edit::Declined>| match answer {
            Ok(()) => self.plan_press(press),
            Err(edit::Declined::KeyLost) => {
                Offered::Refused(own(press), refused(&Refusal::KeyLost))
            }
            // Once the key is made; before, a count at one stick is at its end.
            Err(edit::Declined::AtMinimum) if self.made => {
                let fewest = Refusal::AtLeast(self.kind.min_places());
                Offered::Refused(own(press), refused(&fewest))
            }
            Err(_) => Offered::No,
        };
        let n = self.plan.vaults.len();
        let m = self.plan.places.len();
        // A restore's plan starts with the public key it is for.
        let mut blocks = match &self.restore {
            Some(from) if !self.made => head_blocks(from, view.settings.zone_min, s),
            _ => Vec::new(),
        };
        blocks.extend([
            Block::Stepper(StepperModel {
                label: Shown::plain(s.backup_flow_card_vaults),
                value: n,
                minus: offer(
                    Press::Vaults(false),
                    self.layout_answer(|pl, r| layout::vaults(pl, r, false)),
                ),
                plus: if n >= MAX_VAULTS {
                    Offered::No
                } else {
                    offer(
                        Press::Vaults(true),
                        self.layout_answer(|pl, r| layout::vaults(pl, r, true)),
                    )
                },
                tips: (s.tip_decrease, s.tip_increase),
            }),
            Block::Stepper(StepperModel {
                label: Shown::plain(if card {
                    s.medium_cards_or_sticks
                } else {
                    s.medium_sticks
                }),
                value: m,
                minus: offer(
                    Press::Sticks(false),
                    self.layout_answer(|pl, r| layout::sticks(pl, r, false)),
                ),
                plus: if m >= MAX_STICKS {
                    Offered::No
                } else {
                    offer(
                        Press::Sticks(true),
                        self.layout_answer(|pl, r| layout::sticks(pl, r, true)),
                    )
                },
                tips: (s.tip_decrease, s.tip_increase),
            }),
        ]);
        let chip = self.live.chip;
        for p in 0..m {
            let on = layout::on_stick(&self.plan, p);
            blocks.push(Block::Fact {
                label: Shown::made(stick(p)),
                value: Shown::made(vault_names(s, &on)),
                mono: false,
            });
            let mut buttons: Vec<ButtonModel<'s, P>> = on
                .iter()
                .map(|&v| {
                    button(
                        Shown::made(vault_name(s, v)),
                        Style::Outlined,
                        self.plan_press(Press::Chip(v, Some(p))),
                        chip == Some((v, Some(p))),
                    )
                })
                .collect();
            match chip {
                // The chip chosen is on this stick: it can be taken off.
                Some((v, Some(from))) if from == p => buttons.push(button(
                    Shown::made(Text::fill(
                        s.backup_flow_layout_take_off,
                        &[&vault_name(s, v)],
                    )),
                    Style::Text,
                    offer(
                        Press::TakeOff(p, v),
                        self.layout_answer(|pl, r| layout::take_off(pl, r, p, v)),
                    ),
                    false,
                )),
                // From another stick: moved here, or copied here and kept there.
                Some((v, Some(from))) => {
                    buttons.push(button(
                        Shown::made(Text::fill(s.backup_flow_layout_move_to, &[&stick(p)])),
                        Style::Tonal,
                        offer(
                            Press::PutOn(p, false),
                            self.layout_answer(|pl, r| layout::move_to(pl, r, from, p, v)),
                        ),
                        false,
                    ));
                    buttons.push(button(
                        Shown::made(Text::fill(s.backup_flow_layout_copy_to, &[&stick(p)])),
                        Style::Text,
                        offer(
                            Press::PutOn(p, true),
                            self.layout_answer(|pl, r| layout::put_on(pl, r, p, v)),
                        ),
                        false,
                    ));
                }
                // From the list of vaults on no stick: put here.
                Some((v, None)) => buttons.push(button(
                    Shown::made(Text::fill(s.backup_flow_layout_put_on_n, &[&stick(p)])),
                    Style::Tonal,
                    offer(
                        Press::PutOn(p, false),
                        self.layout_answer(|pl, r| layout::put_on(pl, r, p, v)),
                    ),
                    false,
                )),
                None => {}
            }
            if !on.is_empty() {
                let here = self.plan.public_at == p;
                buttons.push(button(
                    Shown::plain(s.backup_flow_public_here),
                    Style::Text,
                    if here {
                        Offered::No
                    } else {
                        self.plan_press(Press::PublicAt(p))
                    },
                    here,
                ));
            }
            let written = self
                .slots_at(p)
                .iter()
                .any(|&k| self.slots.get(k).is_some_and(|k| k.written.is_some()));
            if written && self.plan.stick_places().len() > self.kind.min_places() {
                buttons.push(button(
                    Shown::plain(s.backup_flow_destroyed),
                    Style::Tonal,
                    edit_offer(
                        Press::Destroyed(p),
                        self.would_lose_key(|pl, r| edit::remove_place(pl, r, p)),
                    ),
                    false,
                ));
            }
            blocks.push(Block::Buttons(buttons));
        }
        let used = self.plan.used_vaults();
        let nowhere: Vec<usize> = (0..n).filter(|v| !used.contains(v)).collect();
        if !nowhere.is_empty() {
            blocks.push(Block::Heading(Shown::plain(s.backup_flow_layout_list)));
            blocks.push(Block::Buttons(
                nowhere
                    .iter()
                    .map(|&v| {
                        button(
                            Shown::made(vault_name(s, v)),
                            Style::Outlined,
                            self.plan_press(Press::Chip(v, None)),
                            chip == Some((v, None)),
                        )
                    })
                    .collect(),
            ));
        }
        // The checks (§2.5): a vault on no stick holds Continue; the others warn.
        for &v in &nowhere {
            blocks.push(lost(Text::fill(
                s.backup_flow_layout_on_no_stick,
                &[&vault_name(s, v)],
            )));
        }
        for p in 0..m {
            let on = layout::on_stick(&self.plan, p);
            let line = match on.split_last() {
                None => Text::fill(s.backup_flow_layout_holds_none, &[&stick(p)]),
                Some((_, [])) => continue,
                Some((last, rest)) => {
                    let both = Text::fill(
                        s.backup_flow_layout_and,
                        &[&vault_names(s, rest), &vault_name(s, *last)],
                    );
                    Text::fill(s.backup_flow_layout_share, &[&both, &stick(p)])
                }
            };
            blocks.push(Block::Caution(CautionModel {
                text: Shown::made(line),
                size: CautionSize::Body,
            }));
        }
        for v in used {
            let Some(vp) = self.plan.vaults.get(v) else {
                continue;
            };
            let line = Text::fill(
                if vp.existing {
                    s.backup_flow_vault_existing
                } else {
                    s.backup_flow_vault_new
                },
                &[&vault_name(s, v)],
            );
            let on: Vec<Text> = (0..m)
                .filter(|&p| layout::on_stick(&self.plan, p).contains(&v))
                .map(stick)
                .collect();
            blocks.push(Block::Fact {
                label: Shown::made(line),
                value: Shown::made(Text::joined(&on, ", ")),
                mono: false,
            });
            // The other choice, while no file is chosen or known for the vault (§2.4).
            if !vp.found() {
                blocks.push(Block::Buttons(vec![button(
                    Shown::plain(if vp.existing {
                        s.backup_flow_new_vault
                    } else {
                        s.backup_flow_existing_vault
                    }),
                    Style::Tonal,
                    self.plan_press(Press::VaultExisting(v)),
                    false,
                )]));
            }
        }
        blocks
    }

    /// The Sticks card: a figure for each stick asked for, then Continue.
    fn sticks_card<'s>(&self, view: &View<'s>, s: &Strings) -> Vec<Block<'s, P>> {
        // A session that still holds what was made or typed brings in no stick: only the lock.
        if !view.facts.clean {
            return Vec::new();
        }
        let card = Words::of(s, view.facts.medium).nouns() == s.medium_cards_or_sticks_inline;
        let rows = self
            .slots
            .iter()
            .enumerate()
            .map(|(k, slot)| {
                let reading = self.live.reading.as_ref().is_some_and(|r| r.slot == k);
                let supporting = match &slot.bound {
                    Some(b) => Text::fill(
                        s.backup_flow_figure_about,
                        &[s.backup_flow_figure_checked, &b.label],
                    ),
                    None if reading => Text::of(s.backup_flow_figure_reading),
                    None if self.is_later(k) => Text::of(s.backup_flow_figure_later),
                    None => Text::of(s.backup_flow_figure_waiting),
                };
                // A checked figure's press opens its sheet (`sheet`).
                let live = self.step == Step::Sticks
                    && (self.needs_bind(k) || self.is_later(k) || slot.bound.is_some());
                // The slot the boot stick serves is named for it (`docs/STICK-SETUP.md` §3.3).
                let title = if self.boot_holds(k) {
                    Text::of(if card {
                        s.medium_boot_sd_card
                    } else {
                        s.medium_boot_stick
                    })
                } else {
                    self.target_name(s, view.facts.medium, &slot.target)
                };
                RowModel::pick(
                    Shown::made(title),
                    Shown::made(self.with_mark(k, supporting, view, s)),
                    if live {
                        Offered::Yes(own(Press::Want(k)))
                    } else {
                        Offered::No
                    },
                )
                .chosen(self.live.want == Some(k))
            })
            .collect();
        let mut blocks = vec![Block::Rows(rows)];
        if self.step == Step::Sticks {
            blocks.extend(self.stick_in(view, s));
        }
        // Check it later, for the figure pressed last, else the first that may be put off: drawn
        // only where it acts, so never refused. An earlier card looked at again has none.
        let later = self
            .live
            .want
            .filter(|&k| self.can_put_off(k))
            .or_else(|| (0..self.slots.len()).find(|&k| self.can_put_off(k)));
        let boot_in = crate::figures::boot_data_in(view);
        let boot = self
            .live
            .want
            .filter(|&k| self.can_use_boot(k, boot_in))
            .or_else(|| (0..self.slots.len()).find(|&k| self.can_use_boot(k, boot_in)));
        let mut buttons = Vec::new();
        if let Some(k) = later {
            buttons.push(button(
                Shown::plain(s.backup_flow_later_button),
                Style::Outlined,
                Offered::Yes(own(Press::AskLater(k))),
                false,
            ));
        }
        // **Use the boot stick**, for the same figure: drawn only where it acts.
        if let Some(k) = boot {
            buttons.push(button(
                Shown::plain(if card {
                    s.medium_use_boot_sd_card
                } else {
                    s.medium_use_boot_stick
                }),
                Style::Outlined,
                Offered::Yes(own(Press::UseBoot(k))),
                false,
            ));
        }
        if !buttons.is_empty() {
            blocks.push(Block::Buttons(buttons));
        }
        blocks
    }

    /// Under the figures, the stick the flow asks for, or what the one in is and asks.
    fn stick_in<'s>(&self, view: &View<'s>, s: &Strings) -> Vec<Block<'s, P>> {
        let medium = view.facts.medium;
        let m = Words::of(s, medium).noun();
        let mut blocks = Vec::new();
        let reading = self.live.reading.as_ref();
        if reading.is_none()
            && !self.live.crowd
            && let Some(k) = self.wanted_to_bind()
        {
            blocks.extend(self.insert_line(k, view, s));
        }
        blocks.extend(self.stick_lines(view, s));
        blocks.extend(self.stick_questions(view, s));
        if let Some(r) = reading {
            if r.bound {
                let pull = Text::fill(s.backup_flow_pull, &[m]);
                blocks.push(Block::Heading(Shown::made(pull)));
            } else if r.problem.is_none() && !r.space_pending && r.pending.is_empty() {
                blocks.push(self.use_another_button(m, s));
            }
        }
        blocks
    }

    /// The stick of slot `k` asked for.
    fn insert_line<'s>(&self, k: usize, view: &View<'_>, s: &Strings) -> Option<Block<'s, P>> {
        let at = self.slots.get(k)?;
        let medium = view.facts.medium;
        let words = Words::of(s, medium);
        // On a device by its pill's name first, "Insert Stick 3: Vault 2 (Place 2)".
        let insert = match self.pill_of(k, view) {
            Some(n) => Text::fill(
                s.backup_flow_insert_n,
                &[
                    &words.pill_name(n),
                    &self.target_what(s, medium, &at.target),
                ],
            ),
            None => Text::fill(
                s.backup_flow_insert,
                &[&self.target_name(s, medium, &at.target)],
            ),
        };
        Some(Block::Heading(Shown::made(insert)))
    }

    /// Use another stick.
    fn use_another_button<'s>(&self, m: &str, s: &Strings) -> Block<'s, P> {
        Block::Buttons(vec![button(
            Shown::made(Text::fill(s.backup_flow_use_another, &[m])),
            Style::Outlined,
            Offered::Yes(own(Press::UseAnother)),
            false,
        )])
    }

    /// **Change the plan**, under every card but Where, which is the plan, and Done; none while a write is
    /// under way, where pulling the stick is the way to stop.
    fn with_change_plan<'s>(
        &self,
        mut blocks: Vec<Block<'s, P>>,
        s: &Strings,
    ) -> Vec<Block<'s, P>> {
        let plan_open = matches!(self.shown(), Step::Where | Step::Done);
        if !plan_open && self.live.writing.is_none() {
            blocks.push(Block::Buttons(vec![button(
                Shown::plain(s.backup_flow_change_plan),
                Style::Outlined,
                Offered::Yes(own(Press::ChangePlan)),
                false,
            )]));
        }
        blocks
    }

    /// The vaults the key goes in (BACKUP-FLOW §4.3), each on its own row: where it is kept, or
    /// that it is unlocked. At the step a new vault of the plan offers **Make {vault}**; an existing
    /// vault, or one made here, that is not open offers the vault files to try
    /// it with, then **Open {file}**, its passphrase and **Unlock {file}**, and **I do not have
    /// its passphrase**; why its last unlock left it locked shows under it.
    fn vaults_card<'s>(&'s self, view: &View<'s>, s: &Strings) -> Vec<Block<'s, P>> {
        let files = crate::vaults_step::vault_files(view);
        let mut blocks: Vec<Block<'s, P>> = Vec::new();
        // In the round, those it needs alone: another may be put away at its place.
        let mut needed = self.needed_vaults();
        needed.sort_unstable();
        for v in needed {
            let value = if self.vault_open(v) {
                Text::of(s.backup_flow_unlocked)
            } else if self.live.unlocking == Some(v) {
                Text::of(s.backup_flow_unlocking)
            } else {
                Text::joined(
                    &self
                        .plan
                        .places_of(v)
                        .iter()
                        .map(|&p| place_name(s, p))
                        .collect::<Vec<_>>(),
                    ", ",
                )
            };
            blocks.push(Block::Fact {
                label: Shown::made(vault_name(s, v)),
                value: Shown::made(value),
                mono: false,
            });
            if self.step == Step::Vaults
                && let Some((_, lack)) = self
                    .wallet
                    .as_ref()
                    .and_then(|w| w.lacks.iter().find(|(u, _)| *u == v))
            {
                let why = Problem::NotWhole(v, Some(lack.clone()));
                let line = self.problem_line(s, view.facts.medium, &why, "");
                blocks.push(Block::Lost(CautionModel {
                    text: Shown::made(line),
                    size: CautionSize::Body,
                }));
            }
            if self.step != Step::Vaults || self.vault_open(v) || self.live.unlocking == Some(v) {
                continue;
            }
            // A new vault has no file to try: it is made first, and unlocked from its file after.
            let made = self
                .plan
                .vaults
                .get(v)
                .is_some_and(|p| p.existing || p.found());
            if !made {
                blocks.push(Block::Buttons(vec![button(
                    Shown::made(Text::fill(
                        s.backup_flow_create_vault,
                        &[vault_name(s, v).as_str()],
                    )),
                    Style::Tonal,
                    if self.can_create(v) {
                        Offered::Yes(own(Press::Create(v)))
                    } else {
                        Offered::No
                    },
                    false,
                )]));
                continue;
            }
            blocks.extend(self.vault_row(v, &files, view, s));
        }
        blocks
    }

    /// An existing vault's presses at the Vaults step, and why its last unlock left it locked.
    fn vault_row<'s>(
        &'s self,
        v: usize,
        files: &[(faraday_kernel::FileId, Text)],
        view: &View<'s>,
        s: &Strings,
    ) -> Vec<Block<'s, P>> {
        let mut blocks: Vec<Block<'s, P>> = Vec::new();
        // One unlock runs at a time: while another vault's runs, this row's presses take none.
        let offer = |press: Press| {
            if self.live.unlocking.is_some() {
                Offered::No
            } else {
                Offered::Yes(own(press))
            }
        };
        let no_pass = || {
            button(
                Shown::plain(s.backup_flow_no_passphrase),
                Style::Text,
                offer(Press::NoPassphrase(v)),
                false,
            )
        };
        let why = match (&self.live.vault_why, &self.live.not_it) {
            (Some((w, why)), _) if *w == v => match why {
                UnlockAnswer::Wrong => Some(Text::of(s.vault_error_wrong)),
                UnlockAnswer::Refused(why) => Some(faraday_present::unlock_why(
                    why,
                    Words::of(s, view.facts.medium).noun(),
                    s,
                )),
                UnlockAnswer::Opened
                | UnlockAnswer::Asks
                | UnlockAnswer::Ended
                | UnlockAnswer::Another => None,
            },
            (_, Some((w, file))) if *w == v => Some(Text::fill(
                s.backup_flow_not_this_vault,
                &[file.as_str(), vault_name(s, v).as_str()],
            )),
            _ => None,
        };
        // Why the last unlock left it locked: under the passphrase field while it is open, as a
        // field's error reads, else under the row's presses.
        let mut lost = why.map(|line| {
            Block::Lost(CautionModel {
                text: Shown::made(line),
                size: CautionSize::Body,
            })
        });
        match (self.vault_file(v), self.live.pass.as_ref()) {
            (Some(file), Some(st)) if self.live.opening == Some(v) => {
                // The field itself takes no key with a stick in (the shared gate).
                blocks.push(Block::Pass(pass_model_keyed(
                    st.read(Which::First, true, view),
                    |p| FlowPress::Own(Press::Pass(p)),
                    KeyFn::new(Typing::Private, |t| FlowPress::Own(Press::PassKey(t))),
                )));
                blocks.extend(lost.take());
                blocks.push(Block::Buttons(vec![
                    button(
                        Shown::made(Text::fill(s.backup_flow_unlock_vault, &[file.as_str()])),
                        Style::Tonal,
                        offer(Press::Unlock(v)),
                        false,
                    ),
                    no_pass(),
                ]));
            }
            (Some(file), _) => {
                blocks.push(Block::Buttons(vec![
                    button(
                        Shown::made(Text::fill(s.backup_flow_open_vault, &[file.as_str()])),
                        Style::Tonal,
                        offer(Press::Open(v)),
                        false,
                    ),
                    no_pass(),
                ]));
            }
            (None, _) => blocks.push(self.files_for(v, files, s, &offer)),
        }
        blocks.extend(lost);
        if self.without_passphrase(v) {
            let stick = Words::of(s, view.facts.medium).noun();
            blocks.push(Block::Buttons(vec![
                button(
                    Shown::plain(s.backup_flow_new_vault_beside),
                    Style::Outlined,
                    offer(Press::BesideIt(v)),
                    false,
                ),
                button(
                    Shown::made(Text::fill(s.backup_flow_use_another, &[stick])),
                    Style::Outlined,
                    offer(Press::AnotherStick(v)),
                    false,
                ),
            ]));
            // The other files, for a vault the plan does not know yet.
            let known = self.plan.vaults.get(v).is_some_and(|vp| vp.salt.is_some());
            let tried = self.vault_file(v);
            let rest: Vec<_> = files
                .iter()
                .filter(|(_, file)| Some(file) != tried)
                .cloned()
                .collect();
            if tried.is_some() && !known && !rest.is_empty() {
                blocks.push(self.files_for(v, &rest, s, &offer));
            }
        }
        blocks
    }

    /// **Use {file} for {vault}**, for each of `files`.
    fn files_for<'s>(
        &self,
        v: usize,
        files: &[(faraday_kernel::FileId, Text)],
        s: &Strings,
        offer: &impl Fn(Press) -> Offered<P>,
    ) -> Block<'s, P> {
        let name = vault_name(s, v);
        let line =
            |file: &Text| Text::fill(s.backup_flow_use_file, &[file.as_str(), name.as_str()]);
        Block::Buttons(
            files
                .iter()
                .map(|(id, file)| {
                    button(
                        Shown::made(line(file)),
                        Style::Outlined,
                        offer(Press::UseFile(v, *id)),
                        false,
                    )
                })
                .collect(),
        )
    }

    /// The key as made or not (BACKUP-FLOW §4.4): made, the vaults it is in; at the step, a GPG
    /// key's name, email and term, or, in the round for a vault added after the key was made,
    /// that the new vault takes the key from one that holds it; why the last make or copy wrote
    /// nothing under it.
    fn make_card<'s>(&'s self, view: &View<'s>, s: &Strings) -> Vec<Block<'s, P>> {
        if self.restoring() {
            let mut blocks = self.lines_card(view, s);
            blocks.extend(self.make_why_line(s));
            return blocks;
        }
        let making = self.live.asked.is_some() && !self.adding;
        let value = match &self.subject {
            Some(sub) => sub.name.clone(),
            None if making => Text::of(s.backup_flow_making),
            None => Text::of(s.backup_flow_not_made),
        };
        let mut blocks = vec![Block::Fact {
            label: Shown::plain(kind_name(s, self.kind)),
            value: Shown::made(value),
            mono: false,
        }];
        if let Some(from) = self.restore.as_ref().filter(|_| self.made) {
            // The key restored, the vaults it is in and what its record does not keep (`main`'s
            // `result`).
            blocks.push(Block::Fact {
                label: Shown::plain(s.vault_fingerprint),
                value: Shown::made(from.fingerprint_text()),
                mono: true,
            });
            let good = |text| {
                Block::Good(CautionModel {
                    text: Shown::made(text),
                    size: CautionSize::Body,
                })
            };
            for &v in &self.made_in {
                let vault = vault_name(s, v);
                blocks.push(good(Text::fill(s.gpg_restore_into, &[vault.as_str()])));
            }
            if from.set_aside > 0 {
                blocks.push(Block::Fact {
                    label: Shown::made(Text::fill(
                        s.gpg_restore_set_aside,
                        &[&Text::num(from.set_aside as u64)],
                    )),
                    value: Shown::plain(""),
                    mono: false,
                });
            }
        } else if self.made {
            for &v in &self.made_in {
                blocks.push(Block::Fact {
                    label: Shown::made(Text::fill(
                        s.backup_flow_in_vault,
                        &[vault_name(s, v).as_str()],
                    )),
                    value: Shown::made(Text::fill(s.backup_flow_made, &[kind_name(s, self.kind)])),
                    mono: false,
                });
            }
        }
        if self.step == Step::Make && self.adding {
            blocks.push(Block::Heading(Shown::plain(s.backup_flow_copy_across)));
        } else if self.step == Step::Make && self.kind == Kind::Gpg && !self.made {
            blocks.push(self.entry_field(Entry::Name, s.backup_flow_name));
            blocks.push(self.entry_field(Entry::Email, s.vaults_email));
            blocks.push(Block::Heading(Shown::plain(s.gpg_expires)));
            let terms = [
                (s.vault_1_year, 1),
                (s.vault_2_years, 2),
                (s.vault_3_years, 3),
                (s.vault_5_years, 5),
                (s.vault_never, 0),
            ];
            blocks.push(Block::Buttons(
                terms
                    .into_iter()
                    .map(|(label, years)| {
                        button(
                            Shown::plain(label),
                            Style::Tonal,
                            Offered::Yes(own(Press::Term(years))),
                            self.term() == years,
                        )
                    })
                    .collect(),
            ));
        }
        if self.step == Step::Make && !self.adding && self.kind == Kind::SecureBoot && !self.made {
            blocks.push(self.entry_field(Entry::Name, s.vaults_owner_name));
        }
        blocks.extend(self.make_why_line(s));
        blocks.extend(self.typed_back_button(view, s));
        blocks
    }

    /// The way to type back what the last copy stopped for: the key, or one codex32 string by its
    /// letter.
    fn typed_back_button<'s>(&self, view: &View<'_>, s: &Strings) -> Option<Block<'s, P>> {
        let label = match self.typed_back(view)? {
            FromCopy::String(w) => Text::fill(s.c32_round_type, &[&w.letter()]),
            FromCopy::Key(_) => Text::of(s.backup_flow_add_from_copy),
        };
        Some(Block::Buttons(vec![button(
            Shown::made(label),
            Style::Tonal,
            Offered::Yes(own(Press::FromCopy)),
            false,
        )]))
    }

    /// Why the last make or copy wrote nothing.
    fn make_why_line<'s>(&self, s: &Strings) -> Option<Block<'s, P>> {
        let why = self.live.make_why.as_ref().map(|why| match why {
            MakeWhy::NoRandomness => Text::of(s.no_randomness),
            MakeWhy::Clock => Text::of(s.secureboot_this_computer),
            MakeWhy::KeyFailed => Text::of(s.secureboot_error_key),
            MakeWhy::NoCopy => Text::of(s.backup_flow_unlock_first),
            MakeWhy::Refused(r) => faraday_present::vault_put::put_words(
                s,
                r.why,
                Some(&r.vault).filter(|n| !n.is_empty()),
            ),
            MakeWhy::Copy(stop) => self.copy_stop_words(s, stop),
        });
        why.map(lost)
    }

    /// Why a wallet's **Copy the key** changed no vault.
    fn copy_stop_words(&self, s: &Strings, stop: &CopyStop) -> Text {
        let seed = |i: usize| {
            let part = self.wallet.as_ref();
            let seed = part.and_then(|w| w.shape.seeds.get(i));
            seed.map(|x| x.name.clone()).unwrap_or_default()
        };
        let set = |i, j| self.wanted(i, j).map(|w| w.identifier).unwrap_or_default();
        match stop {
            // Seeds to ask about open the sheet that asks (`keep_line`).
            CopyStop::Locked(_) | CopyStop::Asks(_) => Text::of(s.backup_flow_unlock_first),
            CopyStop::NotHere(Part::String(i, j)) => {
                Text::fill(s.c32_round_not_here, &[&string_letter(*j), &set(*i, *j)])
            }
            CopyStop::NotHere(part) => {
                Text::fill(s.backup_flow_on_paper_only, &[&self.named_part(s, *part)])
            }
            CopyStop::Unread(Part::String(i, j), Unread::FewStrings) => {
                Text::fill(s.c32_round_unproved, &[&string_letter(*j), &set(*i, *j)])
            }
            CopyStop::Unread(Part::String(i, _), Unread::NoKey) => {
                Text::fill(s.c32_round_no_key, &[&seed(*i)])
            }
            CopyStop::Unread(part, _) => {
                Text::fill(s.backup_flow_on_paper_only, &[&self.named_part(s, *part)])
            }
            CopyStop::Taken(vault, _) => Text::fill(s.backup_flow_set_up_holds_other, &[vault]),
            CopyStop::Another(vault, Part::String(i, j)) => Text::fill(
                s.backup_flow_another_string,
                &[vault, &string_letter(*j), &set(*i, *j)],
            ),
            CopyStop::Another(vault, part) => {
                Text::fill(s.backup_flow_stays, &[&self.named_part(s, *part), vault])
            }
            CopyStop::Stays(vault, what) => {
                let part = self.stays_part(what);
                let what = part.map(|p| self.named_part(s, p)).unwrap_or_default();
                Text::fill(s.backup_flow_stays, &[&what, vault])
            }
            CopyStop::OtherWallet(v) => {
                Text::fill(s.backup_flow_other_wallet_key, &[&Text::num(*v as u64 + 1)])
            }
            CopyStop::OtherOrder(vault) => Text::fill(
                s.vault_fault_wallet_why,
                &[vault, s.backup_flow_copy_plan_kept],
            ),
            CopyStop::OnPaper(i) => Text::fill(s.backup_flow_on_paper_only, &[&seed(*i)]),
            CopyStop::NoDescription => Text::of(s.backup_flow_no_description),
            CopyStop::NoPlan(vault) => Text::fill(s.backup_flow_no_plan, &[vault]),
            CopyStop::Vault(vault, why) => faraday_present::vault_put::put_words(
                s,
                *why,
                Some(vault).filter(|n| !n.is_empty()),
            ),
        }
    }

    /// A restore's Make card (`docs/GPG-PAPERKEY.md` §4.2): the paperkey's lines checked and the
    /// one being typed, and why the key was not restored.
    fn lines_card<'s>(&'s self, view: &View<'s>, s: &Strings) -> Vec<Block<'s, P>> {
        let Some(live) = self.live.restoring.as_ref() else {
            return Vec::new();
        };
        let names: Vec<_> = view
            .vaults
            .open()
            .ids()
            .filter_map(|id| Some((id, view.vaults.name_of(id)?.clone())))
            .collect();
        // Only the step's own card takes lines; one looked at again shows them.
        let takes = self.step == Step::Make && !self.live.wait.live();
        let press = |p: Press| {
            if takes {
                Offered::Yes(own(p))
            } else {
                Offered::No
            }
        };
        let scan = match self.make_barred(view) {
            Some(why) if takes => Offered::Refused(own(Press::ScanPaperkey), refused(&why)),
            _ => press(Press::ScanPaperkey),
        };
        let mut blocks = line_blocks(
            live,
            Presses {
                line: press(Press::Line),
                at: |p| own(Press::LineAt(p)),
                key: |t| own(Press::LineKey(t)),
                next: press(Press::NextLine),
                again: press(Press::LineAgain(u32::try_from(live.checked()).unwrap_or(0))),
                scan,
            },
            &names,
            takes,
            s,
        );
        blocks.extend(live.refused().map(|f| lost(fault_text(s, f, &names))));
        // The vault that holds the key already, by its name: it opens that vault.
        if let Some(Fault::InVault(id)) = live.refused()
            && let Some((_, name)) = names.iter().find(|(v, _)| v == id)
        {
            blocks.push(Block::Buttons(vec![button(
                Shown::made(name.clone()),
                Style::Outlined,
                press(Press::ShowVault(*id)),
                false,
            )]));
        }
        blocks
    }

    /// The Make card's name or email field: a press puts typing in it, and its keys come by its
    /// own route.
    fn entry_field<'s>(&'s self, e: Entry, label: &'static str) -> Block<'s, P> {
        Block::Field(faraday_present::text_field_model(
            &self.field(e).read(0),
            Some(Shown::plain(label)),
            self.live.entry == Some(e),
            Offered::Yes(own(Press::Entry(e))),
            move |p| FlowPress::Own(Press::EntryAt(e, p)),
            KeyFn::new(Typing::Public(PublicField::Name), |t| {
                FlowPress::Own(Press::EntryKey(t))
            }),
        ))
    }

    fn lock_card<'s>(&self, view: &View<'s>, s: &Strings) -> Vec<Block<'s, P>> {
        let mut blocks = Vec::new();
        if !self.kind.is_wallet()
            && let Some(sub) = &self.subject
        {
            blocks.push(Block::Fact {
                label: Shown::plain(kind_name(s, self.kind)),
                value: Shown::made(Text::fill(
                    s.backup_flow_key_in_vaults,
                    &[&sub.name, &vault_names(s, &self.made_in)],
                )),
                mono: false,
            });
        }
        let list = self.lock_list(view, s);
        if !list.kept.is_empty() {
            blocks.push(Block::Heading(Shown::plain(s.backup_flow_kept)));
            for line in list.kept {
                blocks.push(Block::Fact {
                    label: Shown::made(line),
                    value: Shown::plain(""),
                    mono: false,
                });
            }
        }
        if !list.wiped.is_empty() {
            blocks.push(Block::Heading(Shown::plain(s.backup_flow_wiped)));
            for Wiped { line, nowhere } in list.wiped {
                blocks.push(if nowhere {
                    Block::Lost(CautionModel {
                        text: Shown::made(line),
                        size: CautionSize::Body,
                    })
                } else {
                    Block::Fact {
                        label: Shown::made(line),
                        value: Shown::plain(""),
                        mono: false,
                    }
                });
            }
        }
        blocks
    }

    /// One thing the wallet's plan puts in a vault, by name.
    fn part_name(&self, s: &Strings, need: &Need) -> Text {
        let shape = self.wallet.as_ref().map(|w| &w.shape);
        let seed = |i: usize| shape.and_then(|x| x.seeds.get(i)).map(|x| x.name.clone());
        let keys = shape.map_or(0, |x| x.keys);
        faraday_present::vault_put::part_words(s, need, &|i| seed(i).unwrap_or_default(), keys)
    }

    /// The same for a thing told by its number alone.
    fn named_part(&self, s: &Strings, part: Part) -> Text {
        let need = Need {
            part,
            is: None,
            more: None,
        };
        self.part_name(s, &need)
    }

    /// What a stick refused, or a write stopped, says: `label` is the stick's.
    fn problem_line(&self, s: &Strings, medium: Medium, p: &Problem, label: &str) -> Text {
        let m = Words::of(s, medium).noun();
        let asked = self.write_slot().and_then(|k| self.slots.get(k));
        let asked = asked.map_or_else(Text::new, |at| self.target_name(s, medium, &at.target));
        match p {
            Problem::Boot => Text::fill(s.backup_flow_boot_part, &[m]),
            Problem::NotFat => Text::fill(s.backup_flow_not_fat, &[m, m]),
            Problem::ReadOnly => Text::fill(s.backup_flow_read_only, &[m]),
            Problem::NoRoom(need, free) => Text::fill(
                s.backup_flow_no_room,
                &[&size_text(s, *need), &size_text(s, *free)],
            ),
            Problem::NoVault(v) => Text::fill(s.backup_flow_no_vault, &[&vault_name(s, *v)]),
            Problem::NotWhole(v, Some(Lack::Holds(part))) => {
                let held = self.named_part(s, *part);
                Text::fill(s.backup_flow_sealed_with, &[&vault_name(s, *v), &held])
            }
            Problem::NotWhole(v, Some(Lack::Need(need))) => Text::fill(
                s.backup_flow_sealed_without,
                &[&vault_name(s, *v), &self.part_name(s, need)],
            ),
            Problem::NotWhole(v, Some(Lack::Unknown(need))) => Text::fill(
                s.backup_flow_sealed_unread,
                &[&vault_name(s, *v), &self.part_name(s, need)],
            ),
            Problem::NotWhole(v, None) => {
                Text::fill(s.backup_flow_not_whole, &[&vault_name(s, *v)])
            }
            Problem::TwoCopies(v, a, b) => {
                Text::fill(s.backup_flow_two_copies, &[label, &vault_name(s, *v), a, b])
            }
            Problem::NotRead(t) => Text::fill(
                s.backup_flow_not_read,
                &[m, &self.target_name(s, medium, t)],
            ),
            Problem::HasFirst => Text::fill(s.backup_flow_has_first, &[m]),
            Problem::HasFilesOf(t) | Problem::BoundTo(t) => Text::fill(
                s.backup_flow_other_files,
                &[m, &self.target_name(s, medium, t)],
            ),
            Problem::NotChecked => Text::fill(s.backup_flow_not_checked, &[label]),
            Problem::Owes(Some(file)) => Text::fill(s.backup_flow_owes, &[file, &asked]),
            Problem::Owes(None) => Text::fill(s.backup_flow_owes_public, &[&asked]),
            Problem::FileGone(n) => Text::fill(s.backup_flow_file_gone, &[n]),
            Problem::Replaced(n) => Text::fill(s.backup_flow_replaced, &[n]),
            Problem::Nothing => Text::fill(s.backup_flow_nothing, &[&asked]),
            Problem::NoReadBack(n) => Text::fill(s.backup_flow_no_read_back, &[n, label]),
            Problem::NameTaken(n) => Text::fill(s.backup_flow_name_taken, &[n]),
            Problem::Pulled => Text::of(s.backup_flow_pulled),
            Problem::PublicSecret(n) => {
                let public = self
                    .public_slot()
                    .and_then(|k| self.slots.get(k))
                    .map(|slot| self.target_name(s, medium, &slot.target))
                    .unwrap_or_default();
                Text::fill(s.backup_flow_public_secret, &[n, &public])
            }
            Problem::Unreadable => Text::fill(s.backup_flow_unreadable, &[m, m]),
            Problem::Memory(need, free) => faraday_present::memory_short(s, *need, *free),
        }
    }

    /// What the stick in is: two in at once, why it is refused and which of the backup's it is, or
    /// which other one it reads as.
    fn stick_lines<'s>(&self, view: &View<'s>, s: &Strings) -> Vec<Block<'s, P>> {
        let medium = view.facts.medium;
        let words = Words::of(s, medium);
        let m = words.noun();
        let mut blocks = Vec::new();
        let reading = self.live.reading.as_ref();
        let label = reading.map(|r| r.label.clone()).unwrap_or_default();
        if self.live.crowd {
            blocks.push(lost(Text::fill(s.backup_flow_one_at_a_time, &[m])));
        }
        let problem = reading
            .and_then(|r| r.problem.as_ref())
            .or(self.live.problem.as_ref());
        if let Some(p) = problem {
            blocks.push(lost(self.problem_line(s, medium, p, &label)));
            // Which of the backup's sticks it is, if any.
            if let Some(is) = self.refused_as(view) {
                let numbered = is.and_then(|k| self.pill_of(k, view));
                let which = match numbered {
                    Some(n) => Some(words.pill_line(s.backup_flow_this_is_n, n)),
                    None if view.facts.abilities.names_sticks => {
                        Some(Text::fill(s.backup_flow_not_ours, &[words.nouns()]))
                    }
                    None => None,
                };
                blocks.extend(which.map(|w| Block::Heading(Shown::made(w))));
            }
            if reading.is_some_and(|r| r.problem.is_some()) {
                blocks.push(self.use_another_button(m, s));
            }
        }
        // A stick not yet settled that reads as another of them: said above its hold.
        let like = self
            .reads_as_other(view)
            .and_then(|k| self.pill_of(k, view));
        if let Some(n) = like {
            let line = words.pill_line(s.backup_flow_reads_as, n);
            blocks.push(Block::Heading(Shown::made(line)));
        }
        blocks
    }

    /// The questions about the stick read at Bring in the sticks (BACKUP-FLOW §4.2): which copy of a
    /// vault to unlock, which file is a vault, and the files a vault goes beside.
    fn stick_questions<'s>(&self, view: &View<'s>, s: &Strings) -> Vec<Block<'s, P>> {
        let mut blocks = Vec::new();
        let Some(r) = self.live.reading.as_ref() else {
            return blocks;
        };
        if r.bound || r.problem.is_some() || r.space_pending || !r.pending.is_empty() {
            return blocks;
        }
        let choice = |text: Text, style: Style, press: Press| {
            button(Shown::made(text), style, Offered::Yes(own(press)), false)
        };
        if let Some((v, _, from)) = &r.differs {
            blocks.push(lost(Text::fill(
                s.backup_flow_copies_differ,
                &[&r.label, &vault_name(s, *v), from],
            )));
            let copy = |label: &Text| Text::fill(s.backup_flow_use_copy, &[label]);
            blocks.push(Block::Buttons(vec![
                choice(copy(&r.label), Style::Outlined, Press::UseCopy(true)),
                choice(copy(from), Style::Outlined, Press::UseCopy(false)),
            ]));
            return blocks;
        }
        if let Some(v) = self.unsettled() {
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.backup_flow_which_vault,
                &[&vault_name(s, v)],
            ))));
            let new = self.plan.vaults.get(v).is_some_and(|p| !p.existing);
            if new {
                blocks.push(Block::Buttons(vec![choice(
                    Text::of(s.backup_flow_beside),
                    Style::Outlined,
                    Press::PickBeside(v),
                )]));
            }
            let rows = self.offered(v, view).into_iter().map(|f| {
                let size = size_text(s, f.len as u64);
                // What this session has seen of it tells two apart.
                let about = match view.vaults.vault_of_copy(&f.sha) {
                    Some((_, name)) => Text::fill(s.backup_flow_figure_about, &[&size, &name]),
                    None => size,
                };
                RowModel::pick(
                    Shown::made(f.name.clone()),
                    Shown::made(about),
                    Offered::Yes(own(Press::PickFile(v, f.name))),
                )
            });
            blocks.push(Block::Rows(rows.collect()));
            return blocks;
        }
        for (v, files) in self.goes_beside(view) {
            let name = vault_name(s, v);
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.backup_flow_goes_beside,
                &[&name],
            ))));
            let rows = files.iter().map(|f| {
                RowModel::info(
                    Shown::made(f.name.clone()),
                    Shown::made(size_text(s, f.len as u64)),
                )
            });
            blocks.push(Block::Rows(rows.collect()));
            let uses = files.into_iter().map(|f| {
                choice(
                    Text::fill(s.backup_flow_use_file, &[&f.name, &name]),
                    Style::Outlined,
                    Press::UseBeside(v, f.name),
                )
            });
            blocks.push(Block::Buttons(uses.collect()));
        }
        blocks
    }

    /// The bound stick's row says which pill to mark on it, while it is in: `about`, then that.
    fn with_mark(&self, k: usize, about: Text, view: &View<'_>, s: &Strings) -> Text {
        let mark = self.to_mark().filter(|m| *m == k);
        let Some(n) = mark.and_then(|k| self.pill_of(k, view)) else {
            return about;
        };
        let words = Words::of(s, view.facts.medium);
        let line = words.pill_line(s.backup_flow_mark_as, n);
        Text::fill(s.backup_flow_figure_about, &[&about, &line])
    }

    /// The Write card (BACKUP-FLOW §4.6): the stick asked for and the files it takes, what its
    /// read or write found, and a row for each stick with what was written to it.
    fn write_card<'s>(&self, view: &View<'s>, s: &Strings) -> Vec<Block<'s, P>> {
        let medium = view.facts.medium;
        let words = Words::of(s, medium);
        let m = words.noun();
        let mut blocks = Vec::new();
        let slot = self
            .write_slot()
            .filter(|_| self.step == Step::Write && !self.all_written());
        if let Some(k) = slot {
            blocks.extend(self.insert_line(k, view, s));
            match self.sends(k, view) {
                // No stick helps: said before one is put in, as after.
                Err(
                    p @ (Problem::Owes(_)
                    | Problem::FileGone(_)
                    | Problem::Replaced(_)
                    | Problem::Nothing),
                ) if self.live.problem.is_none() && self.live.reading.is_none() => {
                    blocks.push(lost(self.problem_line(s, medium, &p, "")));
                }
                Err(_) => {}
                Ok(sends) => blocks.push(Block::Rows(
                    sends
                        .iter()
                        .map(|f| {
                            RowModel::info(
                                Shown::made(f.name.clone()),
                                Shown::made(size_text(s, f.len)),
                            )
                        })
                        .collect(),
                )),
            }
        }
        let reading = self.live.reading.as_ref();
        blocks.extend(self.stick_lines(view, s));
        if let Some(w) = &self.live.writing {
            match (&w.taken, w.queue.first()) {
                (Some(t), _) => {
                    blocks.push(lost(Text::of(if t.sha.is_some() {
                        s.vault_taken_unknown
                    } else {
                        s.vault_taken_unreadable
                    })));
                    blocks.push(Block::Buttons(vec![button(
                        Shown::made(Text::fill(s.vault_taken_beside, &[&t.beside])),
                        Style::Outlined,
                        Offered::Yes(own(Press::SaveBeside)),
                        false,
                    )]));
                }
                (None, Some(f)) => blocks.push(Block::Working(Shown::made(Text::fill(
                    s.backup_flow_writing,
                    &[&f.name],
                )))),
                (None, None) => {}
            }
        } else if let Some(r) = reading.filter(|r| r.bound) {
            blocks.push(Block::Good(CautionModel {
                text: Shown::made(Text::fill(s.backup_flow_written, &[&r.label])),
                size: CautionSize::Body,
            }));
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.backup_flow_pull,
                &[m],
            ))));
        }
        let rows = self
            .slots
            .iter()
            .enumerate()
            .map(|(k, slot)| {
                let about = match &slot.written {
                    Some(w) => Text::fill(s.backup_flow_written_place, &[&w.label]),
                    None => Text::of(s.backup_flow_figure_waiting),
                };
                RowModel::info(
                    Shown::made(self.target_name(s, medium, &slot.target)),
                    Shown::made(self.with_mark(k, about, view, s)),
                )
            })
            .collect();
        blocks.push(Block::Rows(rows));
        blocks
    }

    fn done_card<'s>(&self, view: &View<'s>, s: &Strings) -> Vec<Block<'s, P>> {
        if !self.all_written() {
            return Vec::new();
        }
        let rows = self
            .slots
            .iter()
            .filter_map(|slot| {
                let w = slot.written.as_ref()?;
                let files: Vec<&str> = w.files.iter().map(|(n, _)| n.as_str()).collect();
                Some(RowModel::info(
                    Shown::made(self.target_name(s, view.facts.medium, &slot.target)),
                    Shown::made(Text::fill(
                        s.backup_flow_slot_row,
                        &[&w.label, &files.join(", ")],
                    )),
                ))
            })
            .collect();
        vec![
            Block::Heading(Shown::plain(s.backup_flow_done)),
            Block::Rows(rows),
        ]
    }
}

impl ShowFlow for BackupFlow {
    type Press = Press;

    fn cancel_question(&self, show: &Show<'_>) -> &'static str {
        show.strings().flow_cancel_backup
    }

    fn onward_label(&self, at: Step, view: &View<'_>, show: &Show<'_>) -> &'static str {
        let s = show.strings();
        match at {
            Step::Where | Step::Vaults | Step::Write => s.backup_flow_continue_make,
            Step::Sticks if !view.facts.clean => s.backup_flow_lock_then_sticks,
            Step::Sticks => s.backup_flow_continue_make,
            Step::Make if self.adding => s.backup_flow_copy_key,
            Step::Make if self.kind.is_wallet() => s.backup_flow_make_the_keys,
            Step::Make if self.restore.is_some() => s.gpg_restore_button,
            Step::Make => s.backup_flow_make_the_key,
            Step::Lock => s.backup_flow_lock_and_write,
            Step::Done => s.backup_flow_done_button,
        }
    }

    /// At Bring in the sticks, **This is {stick}** or its hold on the stick read. At Write: **Hold:
    /// overwrite {file}** on a vault's name taken (F203); **This is {stick}** or a second copy's hold
    /// on the stick read.
    fn onward_text(&self, at: Step, view: &View<'_>, show: &Show<'_>) -> Option<Text> {
        let s = show.strings();
        let medium = view.facts.medium;
        if at == Step::Sticks && self.step == Step::Sticks {
            let line = match self.confirms()? {
                Confirm::Tap => s.backup_flow_confirm_place,
                Confirm::Hold => s.backup_flow_hold_confirm_place,
            };
            let slot = self.slots.get(self.live.reading.as_ref()?.slot)?;
            return Some(Text::fill(
                line,
                &[&self.target_name(s, medium, &slot.target)],
            ));
        }
        if at != Step::Write || self.step != Step::Write {
            return None;
        }
        let m = Words::of(s, medium).noun();
        if let Some(t) = self.overwritable() {
            return Some(Text::fill(s.vault_taken_overwrite, &[&t.on_stick]));
        }
        let hold = self.awaiting()?;
        let r = self.live.reading.as_ref()?;
        let copy = self
            .vaults_of(r.slot)
            .iter()
            .map(|&v| self.copy_number(v, r.slot))
            .max()
            .unwrap_or(0);
        let name = self
            .slots
            .get(r.slot)
            .map(|k| self.target_name(s, medium, &k.target))
            .unwrap_or_default();
        Some(match (hold, r.purpose) {
            (true, Purpose::Bind) => Text::fill(s.backup_flow_hold_confirm_place, &[&name]),
            (true, Purpose::Check) if copy > 1 => Text::fill(s.backup_flow_hold_another, &[m]),
            (true, Purpose::Check) => Text::fill(s.backup_flow_hold_second, &[m]),
            (false, _) => Text::fill(s.backup_flow_confirm_place, &[&name]),
        })
    }

    /// Overwrite, a stick's second or later copy, and a stick that reads as another's are held.
    fn onward_held(&self, at: Step, _view: &View<'_>, _show: &Show<'_>) -> bool {
        let bind = at == Step::Sticks && self.confirms() == Some(Confirm::Hold);
        let write = at == Step::Write
            && self.step == Step::Write
            && (self.overwritable().is_some() || self.awaiting() == Some(true));
        bind || write
    }

    fn title(&self, s: Step, show: &Show<'_>) -> Line {
        let w = show.strings();
        Line::Fixed(match s {
            Step::Where if self.kind.is_wallet() => w.backup_flow_card_plan,
            Step::Where => w.backup_flow_card_where,
            Step::Sticks => w.medium_bring_in_sticks,
            Step::Vaults => w.backup_flow_card_vaults,
            Step::Make if self.kind.is_wallet() => w.backup_flow_card_make_wallet,
            Step::Make if self.restore.is_some() => w.gpg_restore_card,
            Step::Make => w.backup_flow_card_make,
            Step::Lock => w.backup_flow_card_lock,
            Step::Write => w.medium_write_the_sticks,
            Step::Done => w.backup_flow_card_done,
        })
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        let n = |n: usize| Text::num(n as u64);
        ChoiceLine::plain(match a {
            Answer::Where { places, vaults } => Line::Filled(Text::fill(
                s.backup_flow_places_vaults,
                &[&n(*places), &n(*vaults)],
            )),
            Answer::Sticks { bound, of } => {
                Line::Filled(Text::fill(s.backup_flow_read_count, &[&n(*bound), &n(*of)]))
            }
            Answer::Vaults(1) => Line::Fixed(s.backup_flow_vaults_one),
            Answer::Vaults(count) => {
                Line::Filled(Text::fill(s.backup_flow_vaults_n, &[&n(*count)]))
            }
            Answer::Made => match &self.subject {
                Some(sub) => Line::Filled(sub.name.clone()),
                None => Line::Fixed(s.backup_flow_not_made),
            },
            Answer::Locked => Line::Fixed(s.backup_flow_locked),
            Answer::Written { written, of } => Line::Filled(Text::fill(
                s.backup_flow_written_count,
                &[&n(*written), &n(*of)],
            )),
        })
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, FlowPress<Step, Press>> {
        let s = show.strings();
        let blocks = match self.shown() {
            Step::Where => self.where_card(view, s),
            Step::Sticks => self.sticks_card(view, s),
            Step::Vaults => self.vaults_card(view, s),
            Step::Make => self.make_card(view, s),
            Step::Lock => self.lock_card(view, s),
            Step::Write => self.write_card(view, s),
            Step::Done => self.done_card(view, s),
        };
        Content(self.with_change_plan(blocks, s))
    }

    /// A checked figure's sheet (BACKUP-FLOW §4.2, `docs/STICK-SETUP.md` §5), over Bring in the
    /// sticks: what was read of the stick, where known, from the flow's `Bound`. Close is its only
    /// press; nothing on it changes the plan.
    fn sheet<'s>(
        &'s self,
        view: &View<'s>,
        show: &Show<'s>,
    ) -> Option<faraday_present::FlowSheet<'s, Step, Press>> {
        let k = self
            .live
            .stick_sheet
            .filter(|_| self.step == Step::Sticks)?;
        let b = self.slots.get(k)?.bound.as_ref()?;
        let s = show.strings();
        Some(faraday_present::FlowSheet {
            head: Words::of(s, view.facts.medium).cap(),
            body: Content(stick_sheet(b, s)),
            close: Press::SheetClose,
            opening: u32::try_from(k).unwrap_or(u32::MAX),
        })
    }

    /// What the records of the seeds a wallet's copy writes keep, asked before it writes any.
    fn keep_line(
        &self,
        _view: &View<'_>,
        show: &Show<'_>,
    ) -> Option<faraday_present::KeepLine<'_, Press>> {
        let asks = &self.live.keeping;
        (!asks.is_empty()).then(|| faraday_present::KeepLine {
            asks,
            into: vault_names(show.strings(), &self.round_vaults()),
            tick: |i, n| Press::Keep(KeepPress::Tick(i, n)),
            save: Press::Keep(KeepPress::Save),
            cancel: Press::Keep(KeepPress::Cancel),
        })
    }

    /// Check it later's dialog (BACKUP-FLOW §4.2), over the card while a figure's ask stands.
    fn question(&self, view: &View<'_>, show: &Show<'_>) -> Option<Question<Press>> {
        let s = show.strings();
        let slot_n = self.live.later_ask?;
        let slot = self.slots.get(slot_n)?;
        let m = Words::of(s, view.facts.medium).noun();
        let name = self.target_name(s, view.facts.medium, &slot.target);
        Some(Question {
            head: Line::Filled(Text::fill(s.backup_flow_later_title, &[&name])),
            lines: vec![
                Text::fill(s.backup_flow_later_when, &[m, m]),
                Text::fill(s.backup_flow_later_sealed, &[m]),
                Text::fill(
                    s.backup_flow_later_checks,
                    &[m, &size_text(s, self.later_room(slot_n))],
                ),
                Text::fill(s.backup_flow_later_fails, &[m]),
            ],
            answers: vec![
                (s.backup_flow_later_cancel, Press::LaterCancel),
                (s.backup_flow_later_button, Press::PutOff),
            ],
            close: Press::LaterCancel,
        })
    }

    /// What the flow backs up, before the step count: a named wallet by its name, any other key by
    /// its kind.
    fn page_title(&self, show: &Show<'_>) -> Option<Text> {
        let s = show.strings();
        let named = self.wallet.as_ref().filter(|w| !w.name.is_empty());
        Some(match named {
            _ if self.restore.is_some() => Text::of(s.gpg_restore_title),
            Some(w) if self.kind.is_wallet() => {
                Text::fill(s.sidebar_flow_backup_wallet, &[w.name.as_str()])
            }
            _ => Text::of(kind_name(s, self.kind)),
        })
    }
}

/// What a checked stick's sheet holds, each where known: its name, maker and model, size, FAT
/// volume serial and free room, then the files at its top with their sizes and the vaults on it.
fn stick_sheet<'s>(b: &crate::Bound, s: &Strings) -> Vec<Block<'s, P>> {
    let fact = |label: &'static str, value: Text, mono: bool| Block::Fact {
        label: Shown::plain(label),
        value: Shown::made(value),
        mono,
    };
    let mut blocks = Vec::new();
    if !b.label.is_empty() {
        blocks.push(fact(s.backup_flow_sheet_name, b.label.clone(), false));
    }
    let make: Vec<&str> = [b.make.maker.as_ref(), b.make.model.as_ref()]
        .into_iter()
        .flatten()
        .map(Text::as_str)
        .filter(|t| !t.is_empty())
        .collect();
    if !make.is_empty() {
        blocks.push(fact(
            s.backup_flow_sheet_make,
            Text::of(&make.join(" ")),
            false,
        ));
    }
    if let Some(size) = b.make.size {
        blocks.push(fact(s.backup_flow_sheet_size, size_text(s, size), false));
    }
    if let Some(n) = b.serial {
        blocks.push(fact(
            s.backup_flow_sheet_serial,
            text!("{:04X}-{:04X}", n >> 16, n & 0xffff),
            true,
        ));
    }
    if let Some(free) = b.free {
        blocks.push(fact(s.backup_flow_sheet_free, size_text(s, free), false));
    }
    if !b.listing.is_empty() {
        blocks.push(Block::Heading(Shown::plain(s.backup_flow_sheet_files)));
        for (name, len) in &b.listing {
            blocks.push(Block::Fact {
                label: Shown::made(name.clone()),
                value: Shown::made(size_text(s, *len)),
                mono: false,
            });
        }
    }
    if !b.vaults.is_empty() {
        let names: Vec<&str> = b.vaults.iter().map(|v| v.name.as_str()).collect();
        blocks.push(fact(
            s.backup_flow_sheet_vaults,
            Text::of(&names.join(", ")),
            false,
        ));
    }
    blocks
}

/// A line in the error tone.
fn lost<'s>(text: Text) -> Block<'s, P> {
    Block::Lost(CautionModel {
        text: Shown::made(text),
        size: CautionSize::Body,
    })
}

/// A size as Faraday writes one: decimal units, one decimal from KB up.
fn size_text(s: &Strings, bytes: u64) -> Text {
    let one = |unit: f64| text!("{:.1}", bytes as f64 / unit);
    if bytes >= 1_000_000_000 {
        Text::fill(s.kind_line_gb, &[&one(1e9)])
    } else if bytes >= 1_000_000 {
        Text::fill(s.kind_line_mb, &[&one(1e6)])
    } else if bytes >= 1000 {
        Text::fill(s.kind_line_kb, &[&one(1e3)])
    } else {
        Text::fill(s.stick_visit_size_bytes, &[&text!("{bytes}")])
    }
}
