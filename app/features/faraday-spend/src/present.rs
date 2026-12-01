use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, FieldModel, HoldModel, HoldTone, Offered, Role,
    RowModel, Shown, Style,
};
use faraday_port::Text;
use faraday_port::values::Anchor;
use faraday_present::{ChoiceLine, FlowPress, ShowFlow};
use faraday_strings::Strings;

use crate::register::Mark;
use crate::review::{Stop, review_stop};
use crate::work::Work;
use crate::{Answer, Own, Press, Refusal, Said, Spend, Step};

type P = FlowPress<Step, Press>;

/// The hold on Review that holds the holdable dangers.
const HOLD: Anchor = Anchor {
    scope: "spend hold",
    n: 0,
};

/// The hold on the register sheet.
const REGISTER_HOLD: Anchor = Anchor {
    scope: "spend register hold",
    n: 0,
};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            // A press with no spend open: no PSBT is there to act on.
            Refusal::NoSpend => Line::Fixed(show.strings().spend_no_transaction),
        }
    }
}

impl Refused for Refusal {}

impl Worded for Said {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            // As `main` said it: a wallet whose keys all vouch is "registered", one with keys not
            // checked says how many.
            Said::Registered {
                name, unchecked, ..
            } => {
                let s = show.strings();
                Line::Filled(match unchecked {
                    0 => Text::fill(s.register_added, &[name.as_str()]),
                    1 => Text::fill(s.keycheck_registered_one, &[name.as_str()]),
                    n => Text::fill(
                        s.keycheck_registered_many,
                        &[name.as_str(), Text::num(*n as u64).as_str()],
                    ),
                })
            }
        }
    }
}

/// Whole bitcoin of a count of satoshis, as eight places.
fn btc(sat: u64) -> Text {
    Text::of(&format!("{}.{:08}", sat / 100_000_000, sat % 100_000_000))
}

/// A step's title.
fn name(s: &'static Strings, step: Step) -> &'static str {
    match step {
        Step::Wallet => s.app_wallet,
        Step::Check => s.app_check,
        Step::Transaction => s.app_transaction,
        Step::Txid => s.app_transaction_id,
        Step::Signers => s.app_signers,
        Step::Sign => s.app_sign,
        Step::Collect => s.app_step_signatures,
        Step::Finish => s.app_finish,
        Step::Path => s.app_path,
        Step::Nonces => s.app_nonces,
    }
}

/// A key as the register sheet's row names it: its number and fingerprint.
fn key_name(
    s: &'static Strings,
    number: usize,
    fp: Option<faraday_bip::keys::Fingerprint>,
) -> Text {
    let n = Text::fill(s.mscheck_key, &[Text::num(number as u64).as_str()]);
    match fp {
        Some(fp) => Text::of(&format!("{} · {fp}", n.as_str())),
        None => n,
    }
}

/// The summary of a step in Your choices, as `main`'s `step_summary` says it.
fn summary(s: &'static Strings, w: &Work, step: Step) -> Text {
    let i = &w.inspection;
    match step {
        Step::Wallet => match &w.wallet_name {
            Some(name) => Text::of(name.as_str()),
            None => Text::of(s.step_summary_no_loaded),
        },
        Step::Check => Text::of(s.step_summary_addresses),
        Step::Transaction => {
            let sends = btc(i.amount_to_others.to_sat());
            match i.fee_rate_sat_vb {
                Some(rate) => Text::fill(
                    s.step_summary_sends,
                    &[sends.as_str(), &format!("{rate:.1}")],
                ),
                None => Text::fill(s.step_summary_sends_fee_not_known, &[sends.as_str()]),
            }
        }
        Step::Txid => Text::of(&w.spend.txid.to_string()),
        Step::Signers => Text::fill(
            s.step_summary_here_needed,
            &[
                Text::num(w.held_here as u64).as_str(),
                Text::num(w.needed as u64).as_str(),
            ],
        ),
        Step::Sign => {
            if w.spend.signed_here.is_empty() {
                Text::of(s.step_summary_not_signed)
            } else {
                let fps: Vec<String> = w.spend.signed_here.iter().map(|f| f.to_string()).collect();
                Text::fill(s.step_summary_signed_keys, &[&fps.join(", ")])
            }
        }
        Step::Collect => Text::fill(
            s.step_summary_count,
            &[
                Text::num(w.signers.len() as u64).as_str(),
                Text::num(w.needed as u64).as_str(),
            ],
        ),
        Step::Path => Text::of(s.step_summary_not_reached),
        Step::Nonces => Text::of(s.step_summary_not_reached),
        Step::Finish => Text::of(if w.spend.finished.is_some() {
            s.step_summary_signed
        } else {
            s.step_summary_not_finished
        }),
    }
}

impl Spend {
    /// A press as the card offers it: refused where the one gate refuses it.
    fn offered(&self, view: &View<'_>, press: Press) -> Offered<P> {
        match StepFlow::refuses(self, &Own::from(press.clone()), view) {
            None => Offered::Yes(FlowPress::Own(press)),
            Some(why) => Offered::Refused(FlowPress::Own(press), faraday_present::refused(&why)),
        }
    }

    fn button<'s>(
        &self,
        view: &View<'_>,
        label: Shown<'s>,
        style: Style,
        press: Press,
    ) -> ButtonModel<'s, P> {
        ButtonModel {
            label,
            style,
            offered: self.offered(view, press),
            chosen: false,
            icon: None,
        }
    }

    /// Continue: the open step's own move on.
    fn go<'s>(&self, s: &'static Strings) -> Block<'s, P> {
        Block::Buttons(vec![ButtonModel {
            label: Shown::plain(s.signers_count_continue),
            style: Style::Filled,
            offered: Offered::Yes(FlowPress::Forward),
            chosen: false,
            icon: None,
        }])
    }

    fn fact<'s>(label: &'static str, value: Text) -> Block<'s, P> {
        Block::Fact {
            label: Shown::plain(label),
            value: Shown::made(value),
            mono: false,
        }
    }

    /// Review's warnings, each in its own words and tone: a blocked one or a danger is what is
    /// lost, a caution is in the warning tone, a notice is stated plain. None says there are none.
    fn warning_blocks<'s>(s: &'static Strings, i: &faraday_psbt::Inspection) -> Vec<Block<'s, P>> {
        use faraday_psbt::Level;
        if i.warnings.is_empty() {
            return vec![Block::Heading(Shown::plain(s.step_no_warnings))];
        }
        i.warnings
            .iter()
            .map(|w| {
                let text = Shown::made(crate::warnings::warning_words(&w.detail, s));
                match w.level {
                    Level::Blocked | Level::Danger => Block::Lost(CautionModel {
                        text,
                        size: CautionSize::Body,
                    }),
                    Level::Caution => Block::Caution(CautionModel {
                        text,
                        size: CautionSize::Body,
                    }),
                    Level::Info => Block::Heading(text),
                }
            })
            .collect()
    }

    /// The inputs and outputs: what each is and how much, its outpoint or address under it; the
    /// wallet's own outputs say they are verified; then the fee.
    fn table_rows<'s>(s: &'static Strings, t: &crate::table::Table) -> Block<'s, P> {
        use crate::table::Whose;
        let amount = |sat: u64| (Shown::made(btc(sat)), Role::OnSurface.paint());
        let row = |headline: Shown<'s>, supporting: Shown<'s>, trailing, whole| RowModel {
            headline,
            supporting,
            trailing: Some(trailing),
            offered: Offered::No,
            chosen: false,
            whole,
            chevron: false,
        };
        let mut rows = Vec::new();
        for inp in &t.inputs {
            rows.push(row(
                Shown::plain(s.step_input),
                Shown::made(Text::of(&inp.outpoint)),
                match inp.sat {
                    Some(sat) => amount(sat),
                    None => (Shown::plain("?"), Role::OnSurface.paint()),
                },
                false,
            ));
        }
        for o in &t.outputs {
            let what = match o.whose {
                Whose::Others => Shown::plain(s.step_sends),
                Whose::Own { change, .. } => Shown::made(Text::of(&format!(
                    "{} · {}",
                    if change {
                        s.step_change
                    } else {
                        s.step_receive
                    },
                    s.step_verified
                ))),
            };
            // The whole address in groups of four, wrapped and never cut; what it is stays under it.
            rows.push(row(
                Shown::made(grouped(&o.address)),
                what,
                amount(o.sat),
                true,
            ));
        }
        rows.push(row(
            Shown::plain(s.step_fee),
            Shown::plain(""),
            match t.fee {
                Some(sat) => amount(sat),
                None => (Shown::plain(s.step_fee_not_known), Role::OnSurface.paint()),
            },
            false,
        ));
        Block::Rows(rows)
    }

    /// The register sheet as a card: the wallet's shape, the readings, the name field, the
    /// refusal of the last hold, each cosigner's key with its mark and tick, the checksum and the
    /// hold that registers.
    fn register_card<'s>(
        &'s self,
        view: &View<'s>,
        s: &'static Strings,
        w: &'s Work,
    ) -> Vec<Block<'s, P>> {
        let (Some(ask), Some(offer)) = (w.register.as_ref(), w.inspection.register.as_ref()) else {
            return Vec::new();
        };
        let mut blocks = vec![Block::Headline(Shown::plain(s.register_head))];
        blocks.push(Block::Heading(Shown::made(crate::words::shape_line(
            offer,
            ask.reading,
            s,
        ))));
        if offer.readings.len() > 1 {
            blocks.push(Block::Heading(Shown::plain(s.register_reading_line)));
            let pick = |k: u8, label: &'static str| ButtonModel {
                label: Shown::plain(label),
                style: Style::Tonal,
                offered: self.offered(view, Press::RegisterReading(k)),
                chosen: ask.reading == usize::from(k),
                icon: None,
            };
            blocks.push(Block::Buttons(vec![
                pick(0, s.register_reading_sorted),
                pick(1, s.register_reading_in_order),
            ]));
        }
        blocks.push(Block::Field(FieldModel {
            label: Some(Shown::plain(s.register_name)),
            text: Shown::made(Text::of(&ask.name)),
            focused: ask.typing,
            error: ask.refused.as_ref().map(|why| Shown::made(why.words(s))),
            offered: self.offered(view, Press::RegisterField),
        }));
        if let Some(rows) = &ask.rows {
            let list = rows
                .keys
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    let tickable = matches!(k.mark, Mark::Unchecked | Mark::Checked);
                    RowModel {
                        headline: Shown::made(key_name(s, k.number, k.fingerprint)),
                        supporting: Shown::made(Text::of(&k.xpub)),
                        trailing: None,
                        offered: if tickable {
                            self.offered(
                                view,
                                Press::RegisterTick(u8::try_from(i).unwrap_or(u8::MAX)),
                            )
                        } else {
                            Offered::No
                        },
                        chosen: k.mark == Mark::Checked || k.mark == Mark::Yours,
                        whole: true,
                        chevron: false,
                    }
                })
                .collect();
            blocks.push(Block::Rows(list));
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.mscheck_checksum_worked_out,
                &[rows.checksum.as_str()],
            ))));
            blocks.push(Block::Heading(Shown::plain(s.wallet_confirm_compare)));
        }
        blocks.push(Block::Hold(HoldModel {
            label: Shown::plain(s.register_hold),
            tone: HoldTone::Primary,
            id: REGISTER_HOLD,
            offered: self.offered(view, Press::RegisterHold),
        }));
        blocks.push(Block::Buttons(vec![self.button(
            view,
            Shown::plain(s.register_cancel),
            Style::Outlined,
            Press::RegisterCancel,
        )]));
        blocks
    }
}

impl ShowFlow for Spend {
    type Press = Press;

    fn title(&self, step: Step, show: &Show<'_>) -> Line {
        Line::Fixed(name(show.strings(), step))
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let line = match &self.open {
            Some(o) => Line::Filled(summary(show.strings(), &o.work, a.0)),
            None => Line::Fixed(show.strings().step_summary_not_reached),
        };
        ChoiceLine(line)
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, P> {
        let s = show.strings();
        let Some(o) = self.open.as_ref() else {
            return Content(vec![Block::Headline(Shown::plain(s.spend_no_transaction))]);
        };
        let w = &o.work;
        if w.register.is_some() {
            return Content(self.register_card(view, s, w));
        }
        let mut blocks = Vec::new();
        if let Some(error) = &w.error {
            blocks.push(Block::Lost(CautionModel {
                text: Shown::made(error.words(s)),
                size: CautionSize::Body,
            }));
        }
        let i = &w.inspection;
        match self.at() {
            Step::Wallet => {
                blocks.push(Self::fact(
                    s.spend_panel_wallet,
                    Text::of(
                        w.wallet_name
                            .as_ref()
                            .map_or(s.step_no_loaded_wallet, |name| name.as_str()),
                    ),
                ));
                blocks.push(self.go(s));
            }
            Step::Check => {
                blocks.push(Self::fact(
                    s.spend_panel_wallet,
                    summary(s, w, Step::Wallet),
                ));
                blocks.push(Block::Heading(Shown::plain(s.step_summary_addresses)));
                blocks.push(self.go(s));
            }
            Step::Transaction => {
                blocks.push(Self::fact(
                    s.spend_panel_sends,
                    Text::fill(
                        s.spend_panel_btc,
                        &[btc(i.amount_to_others.to_sat()).as_str()],
                    ),
                ));
                blocks.push(Self::fact(
                    s.spend_panel_fee,
                    match i.fee_rate_sat_vb {
                        Some(rate) => Text::fill(
                            s.spend_panel_sat_sat,
                            &[&i.fee.to_sat().to_string(), &format!("{rate:.1}")],
                        ),
                        None => Text::of(s.step_fee_not_known),
                    },
                ));
                blocks.extend(Self::warning_blocks(s, i));
                // A wallet of several keys is signed only once registered: where the PSBT carries
                // every key it offers to, else the descriptor is to be loaded (`main`'s Review).
                if i.warnings
                    .iter()
                    .any(|wn| wn.kind == faraday_psbt::WarningKind::WalletNotRegistered)
                {
                    if i.register.is_some() {
                        blocks.push(Block::Heading(Shown::plain(s.step_review_register)));
                        blocks.push(Block::Buttons(vec![self.button(
                            view,
                            Shown::plain(s.register_head),
                            Style::Tonal,
                            Press::RegisterOpen,
                        )]));
                    } else {
                        blocks.push(Block::Heading(Shown::plain(s.register_load_descriptor)));
                    }
                }
                blocks.push(Self::table_rows(s, &w.table));
                if let Some(stop) = review_stop(i, &w.held) {
                    blocks.push(Block::Lost(CautionModel {
                        text: Shown::plain(stop.words(s)),
                        size: CautionSize::Body,
                    }));
                }
                if w.held.is_empty() && review_stop(i, &[]) == Some(Stop::HoldFirst) {
                    blocks.push(Block::Hold(HoldModel {
                        label: Shown::plain(s.step_review_hold_first),
                        tone: HoldTone::Warning,
                        id: HOLD,
                        offered: self.offered(view, Press::Hold),
                    }));
                }
                blocks.push(self.go(s));
            }
            Step::Txid => {
                blocks.push(Self::fact(
                    s.spend_panel_txid,
                    Text::of(&w.spend.txid.to_string()),
                ));
                blocks.push(self.go(s));
            }
            Step::Signers => {
                blocks.push(Self::fact(s.app_signers, summary(s, w, Step::Signers)));
                blocks.push(self.go(s));
            }
            Step::Sign => {
                blocks.push(Self::fact(s.app_sign, summary(s, w, Step::Sign)));
                blocks.push(Block::Buttons(vec![self.button(
                    view,
                    Shown::plain(s.spend_status_sign_here),
                    Style::Filled,
                    Press::SignHere,
                )]));
            }
            Step::Collect => {
                blocks.push(Self::fact(
                    s.spend_panel_signatures,
                    Text::fill(
                        s.spend_panel_count,
                        &[
                            Text::num(w.signers.len() as u64).as_str(),
                            Text::num(w.needed as u64).as_str(),
                        ],
                    ),
                ));
                blocks.push(self.go(s));
            }
            Step::Finish => {
                blocks.push(Self::fact(s.app_finish, summary(s, w, Step::Finish)));
                blocks.push(Block::Buttons(vec![
                    self.button(
                        view,
                        Shown::plain(s.act_finished_tx),
                        Style::Filled,
                        Press::TxToOutbox,
                    ),
                    self.button(
                        view,
                        Shown::plain(s.app_step_signatures),
                        Style::Tonal,
                        Press::SignedToOutbox,
                    ),
                ]));
            }
            Step::Path | Step::Nonces => {
                blocks.push(Self::fact(name(s, self.at()), summary(s, w, self.at())));
                blocks.push(self.go(s));
            }
        }
        Content(blocks)
    }
}

/// An address in groups of four, so a long one wraps and none of it is cut.
fn grouped(s: &str) -> Text {
    let mut out = Text::with_room(s.len() + s.len() / 4);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && i % 4 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}
