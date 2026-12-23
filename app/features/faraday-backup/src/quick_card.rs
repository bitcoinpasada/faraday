//! The quick paper backup's screens, as the card declares them (`docs/BACKUP-FLOW.md` §19.2):
//! **Make a copy** (the seed behind Show the seed, with Show the SeedQR, Krux code and Blank
//! template beside it), **Check my copy** (the typed check, with Show the seed and Blank
//! template), each with the **Make a backup plan** row; the Krux code's card; and the end card,
//! **Backup done · {wallet}**, with the plan's three checks, the wallet's chart, its first receive address,
//! Show wallet QR, Lock, Power off and Change the plan. Draws only through the content's headings, rows and buttons and the parts the
//! checklist's cards draw with.

use faraday_kernel::medium::Words;
use faraday_kernel::{Line, Show, View};
use faraday_organisms::board::Fact;
use faraday_organisms::content::{Block, Content, Organism};
use faraday_organisms::{ButtonModel, Offered, RowModel, Shown, Style};
use faraday_present::{FlowPress, FlowSheet};
use faraday_strings::EN;
use faraday_text::Text;

use crate::quick::QuickAt;
use crate::{BackUp, Press, QuickPress, Step};

type Pressed = FlowPress<Step, Press>;

fn button<'s>(label: &'static str, style: Style, press: QuickPress) -> ButtonModel<'s, Pressed> {
    ButtonModel::new(
        Shown::plain(label),
        style,
        Offered::Yes(FlowPress::Own(Press::Quick(press))),
    )
}

/// A row that opens what `press` opens.
fn row<'s>(headline: Shown<'s>, supporting: Shown<'s>, press: QuickPress) -> RowModel<'s, Pressed> {
    RowModel::opens(
        headline,
        supporting,
        Offered::Yes(FlowPress::Own(Press::Quick(press))),
    )
}

/// **Make a backup plan**: the board, on the plan as it stands.
fn plan_row<'s>() -> RowModel<'s, Pressed> {
    row(
        Shown::plain(EN.quick_more_ways),
        Shown::plain(""),
        QuickPress::Plan,
    )
}

impl BackUp {
    /// The screen shown, where the quick paper backup is under way.
    fn quick_at(&self) -> Option<QuickAt> {
        self.quick().map(|q| q.at)
    }

    /// The card's face: 0 for the board and the checklist, and one for each quick screen.
    pub(crate) fn quick_face(&self) -> u16 {
        match self.quick_at() {
            None => 0,
            Some(QuickAt::Copy) => 1,
            Some(QuickAt::Check) => 2,
            Some(QuickAt::Kef) => 3,
            Some(QuickAt::End) => 4,
        }
    }

    /// The quick paper backup's titles: Make a copy, Check my copy, the Krux code's item title,
    /// and the end card's **Backup done · {wallet}**.
    pub(crate) fn quick_title(&self, s: Step) -> Option<Line> {
        let q = self.quick()?;
        Some(match (s, q.at) {
            (Step::Item(faraday_plan::Item::Copy(_)), QuickAt::Copy) => {
                Line::Fixed(EN.quick_write_title)
            }
            (Step::Item(faraday_plan::Item::Copy(_)), _) => Line::Fixed(EN.quick_check_title),
            (Step::Checklist, _) => {
                Line::Filled(Text::fill(EN.wallet_done_backup, &[q.name.as_str()]))
            }
            (Step::Item(_) | Step::Plan, _) => return None,
        })
    }

    /// The quick paper backup's own Continue labels: **I wrote them down**, then **Next** on to
    /// the Krux code's card or **Done**, and the end card's **Open the wallet**.
    pub(crate) fn quick_label(&self, s: Step) -> Option<&'static str> {
        let at = self.quick_at()?;
        match (s, at) {
            (Step::Item(_), QuickAt::Copy) => Some(EN.quick_wrote_them),
            (Step::Item(_), QuickAt::Check) if self.quick_copied() && self.quick_has_kef() => {
                Some(EN.quick_next)
            }
            (Step::Item(_), QuickAt::Check | QuickAt::Kef) if self.quick_onward() => {
                Some(EN.item_action_done)
            }
            (Step::Checklist, _) => Some(EN.backup_done_open_wallet),
            _ => None,
        }
    }

    /// The quick paper backup's card for the screen shown, none on the board's way.
    pub(crate) fn quick_blocks<'s>(
        &'s self,
        view: &View<'s>,
        show: &Show<'s>,
    ) -> Option<Content<'s, Pressed>> {
        let at = self.quick_at()?;
        let mut blocks = Vec::new();
        match at {
            QuickAt::Copy => {
                blocks.extend(self.copy_blocks(view));
                let mut beside = Vec::new();
                if self.quick_seedqr_offered(view) {
                    beside.push(button(EN.quick_seedqr, Style::Tonal, QuickPress::SeedQr));
                }
                if !self.quick_has_kef() && self.kef_offered(view, 0) {
                    beside.push(button(EN.forms_krux_code, Style::Tonal, QuickPress::Kef));
                }
                beside.push(button(EN.quick_template, Style::Text, QuickPress::Template));
                blocks.push(Block::Buttons(beside));
                blocks.push(Block::Rows(vec![plan_row()]));
            }
            QuickAt::Check => {
                blocks.extend(self.copy_blocks(view));
                // Show the seed hides the check and goes back to Make a copy.
                if !self.quick_copied() {
                    blocks.push(Block::Buttons(vec![
                        ButtonModel::new(
                            Shown::plain(EN.backup_show_the_seed),
                            Style::Tonal,
                            Offered::Yes(FlowPress::Own(Press::CopyShow)),
                        ),
                        button(EN.quick_template, Style::Text, QuickPress::Template),
                    ]));
                }
                blocks.push(Block::Rows(vec![plan_row()]));
            }
            QuickAt::Kef => blocks.extend(self.kef_blocks(0, view, show.strings())),
            QuickAt::End => {
                let check = self.quick().and_then(|q| q.check.as_ref());
                if let Some(check) = check {
                    blocks.extend(faraday_present::board::check_lines(check).map(
                        |(label, value, tone)| {
                            let (label, value) = (Shown::plain(label), Shown::plain(value));
                            match tone {
                                Fact::Warns => Block::Warned { label, value },
                                Fact::Good | Fact::Neutral => Block::Fact {
                                    label,
                                    value,
                                    mono: false,
                                },
                            }
                        },
                    ));
                }
                // The recommendation under the checks and its action, as the board has them.
                if check.is_some_and(|c| c.passphrase_apart) {
                    blocks.push(Block::Rows(vec![RowModel::opens(
                        Shown::plain(EN.plan_add_passphrase),
                        Shown::plain(EN.plan_passphrase_apart),
                        Offered::Yes(FlowPress::Own(Press::AddPassphrase)),
                    )]));
                }
                // The wallet's chart, with no press on it: its own page has the one that takes them.
                let wallet = self.wallet().and_then(|id| view.session.wallet(id));
                let chart = self.quick().and_then(|q| q.chart.as_ref());
                if let (Some(w), Some(chart)) = (wallet, chart) {
                    let loaded: Vec<_> = view.session.keys().all().map(|k| k.fingerprint).collect();
                    let medium = Words::of(show.strings(), view.facts.medium).cap();
                    blocks.push(Block::Part(Organism::Chart(
                        faraday_present::plan_row::chart(chart, w, &loaded, medium, show.strings()),
                    )));
                }
                if !self.quick_receive_held(view) {
                    let address = self.quick().and_then(|q| q.receive.as_ref());
                    blocks.push(Block::Rows(vec![row(
                        Shown::plain(EN.compact_first_receive),
                        address.map_or(Shown::plain(""), |a| Shown::made(a.clone())),
                        QuickPress::Receive,
                    )]));
                }
                let leave = if view.mode.online {
                    EN.settings_quit
                } else {
                    EN.nav_power_off
                };
                blocks.push(Block::Buttons(vec![
                    button(EN.compact_show_wallet, Style::Filled, QuickPress::WalletQr),
                    button(EN.tip_lock, Style::Text, QuickPress::Lock),
                    button(leave, Style::Text, QuickPress::PowerOff),
                    button(EN.backup_done_change, Style::Outlined, QuickPress::Plan),
                ]));
            }
        }
        Some(Content(blocks))
    }

    /// Blank template's sheet: the templates to print, as the Templates item names them.
    pub(crate) fn quick_sheet<'s>(&'s self, view: &View<'s>) -> Option<FlowSheet<'s, Step, Press>> {
        if !self.quick()?.sheet {
            return None;
        }
        Some(FlowSheet {
            head: EN.quick_template,
            body: Content(self.templates_blocks(view)),
            close: Press::Quick(QuickPress::Close),
            opening: 0,
        })
    }
}
