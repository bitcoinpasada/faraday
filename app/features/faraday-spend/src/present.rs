use faraday_bip::keys::Fingerprint;
use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, FieldModel, HoldModel, HoldTone, Offered, RowModel,
    Shown, Style, TableColumn, TableModel, TableRow,
};
use faraday_organisms::{fp_text, thousands};
use faraday_port::Text;
use faraday_port::values::Anchor;
use faraday_present::{ChoiceLine, FlowPress, KeyLine, ShowFlow};
use faraday_strings::Strings;

use crate::register::{KeyRow, Mark};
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
            Refusal::Stopped(stop) => Line::Fixed(stop.words(show.strings())),
            // The one wording of the check (`nonce_card`): a nonce used before reads so.
            Refusal::NonceHeld(why) => {
                Line::Filled(faraday_present::nonce_card::not_finished_words(show.strings(), why).0)
            }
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
            Said::NotOpened(why) => Line::Fixed(why.words(show.strings())),
            Said::NoSuchFile => Line::Fixed(show.strings().decode_file_gone),
        }
    }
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
            let sends = faraday_organisms::btc(i.amount_to_others.to_sat());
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
            let signed = w.signed_keys();
            if signed.is_empty() {
                Text::of(s.step_summary_not_signed)
            } else {
                let fps: Vec<String> = signed.iter().map(|f| f.to_string()).collect();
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

    /// The previous transactions, which open themselves where an input's amount cannot be
    /// checked without one (WALLETS 3.3): the finished transactions Files holds, each a row that
    /// takes the file as a previous transaction of the inputs that spend it.
    fn previous_blocks<'s>(
        s: &'static Strings,
        view: &View<'_>,
        i: &faraday_psbt::Inspection,
    ) -> Vec<Block<'s, P>> {
        if !i
            .warnings
            .iter()
            .any(|w| w.kind == faraday_psbt::WarningKind::AmountUnverified)
        {
            return Vec::new();
        }
        let mut blocks = vec![Block::Heading(Shown::plain(s.step_previous_head))];
        let rows: Vec<RowModel<'s, P>> = view
            .session
            .inbox()
            .iter()
            .filter(|f| f.kind == faraday_kernel::session::FileKind::Transaction)
            .map(|f| RowModel {
                headline: Shown::made(f.name.clone()),
                supporting: Shown::plain(s.step_previous_use),
                trailing: None,
                offered: Offered::Yes(FlowPress::Own(Press::Previous(f.id))),
                chosen: false,
                whole: false,
                chevron: true,
            })
            .collect();
        if rows.is_empty() {
            blocks.push(Block::Heading(Shown::plain(s.step_previous_none)));
        } else {
            blocks.push(Block::Rows(rows));
        }
        blocks
    }

    /// The Sign card, as `main`'s `step_sign`: the keys that signed here and are no longer to
    /// sign, or the keys of this session still to sign on its button, or why none signs here.
    fn sign_blocks<'s>(&self, s: &'static Strings, view: &View<'_>, w: &Work) -> Vec<Block<'s, P>> {
        let names = |fps: &[Fingerprint]| {
            let fps: Vec<Text> = fps.iter().map(|f| fp_text(f.0)).collect();
            Text::joined(&fps, ", ")
        };
        let signed = w.signed_keys();
        if !signed.is_empty() {
            return vec![Block::Good(CautionModel {
                text: Shown::made(Text::fill(s.step_signed_keys, &[&names(&signed)])),
                size: CautionSize::Body,
            })];
        }
        let mine: Vec<Fingerprint> = w
            .held_keys
            .iter()
            .copied()
            .filter(|fp| w.to_sign.contains(fp))
            .collect();
        if mine.is_empty() {
            // A key of this session whose partial signature is in the file is not "no key": it
            // signed, and is not signed again.
            let line = if w.held_keys.iter().any(|fp| w.in_file.contains(fp)) {
                s.step_in_file_unconfirmed
            } else {
                s.step_no_signing_key
            };
            return vec![Block::Heading(Shown::plain(line))];
        }
        vec![Block::Buttons(vec![self.button(
            view,
            Shown::made(Text::fill(s.step_sign_with_keys, &[&names(&mine)])),
            Style::Filled,
            Press::SignHere,
        )])]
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

    /// How many of the signatures the spend needs are in.
    fn signatures_box<'s>(s: &'static Strings, w: &Work) -> Block<'s, P> {
        Self::fact(
            s.spend_panel_signatures,
            Text::fill(
                s.spend_panel_count,
                &[
                    Text::num(w.signers.len() as u64).as_str(),
                    Text::num(w.needed as u64).as_str(),
                ],
            ),
        )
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
    fn warning_blocks<'s>(
        s: &'static Strings,
        i: &faraday_psbt::Inspection,
        key_path: Option<Text>,
    ) -> Vec<Block<'s, P>> {
        use faraday_psbt::Level;
        if i.warnings.is_empty() && key_path.is_none() {
            return vec![Block::Heading(Shown::plain(s.step_no_warnings))];
        }
        // A key that is not one of the wallet's spends it alone (F132): its danger line, as a
        // caution, first.
        let danger = key_path.map(|text| {
            Block::Caution(CautionModel {
                text: Shown::made(text),
                size: CautionSize::Body,
            })
        });
        danger
            .into_iter()
            .chain(i.warnings.iter().map(|w| {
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
            }))
            .collect()
    }

    /// The danger line of the wallet's key path (F132): who can spend alone by a key that is not
    /// one of the wallet's. A lookup.
    fn key_path_danger(s: &'static Strings, view: &View<'_>, w: &Work) -> Option<Text> {
        use faraday_bip::policy::KeyPath;
        let policy = &view.session.wallets().get(w.wallet?)?.policy;
        match policy.key_path()? {
            KeyPath::Other(key) => Some(Text::fill(
                s.wallet_key_path_other,
                &[grouped(key).as_str()],
            )),
            KeyPath::Unspendable | KeyPath::WalletKey(_) => None,
        }
    }

    /// The keys of a wallet of several keys while any is not checked, each with its state and
    /// the count under them (F286); one line once every key is.
    fn key_blocks<'s>(s: &'static Strings, keys: &[KeyRow]) -> Vec<Block<'s, P>> {
        if keys.len() < 2 {
            return Vec::new();
        }
        let not_checked = keys.iter().filter(|k| k.mark == Mark::Unchecked).count();
        let wrong = keys.iter().any(|k| k.mark == Mark::Wrong);
        if not_checked == 0 && !wrong {
            return vec![Block::Good(CautionModel {
                text: Shown::plain(s.keycheck_line_all),
                size: CautionSize::Body,
            })];
        }
        let rows = keys
            .iter()
            .map(|k| {
                let state = match k.mark {
                    Mark::Yours => Text::of(s.mscheck_yours),
                    Mark::Checked => Text::of(s.keycheck_checked),
                    Mark::Unchecked => Text::of(s.keycheck_unchecked),
                    Mark::Wrong => Text::fill(
                        s.mscheck_wrong_key,
                        &[
                            k.fingerprint
                                .map(|f| f.to_string())
                                .unwrap_or_default()
                                .as_str(),
                            k.path
                                .as_ref()
                                .map(ToString::to_string)
                                .unwrap_or_default()
                                .as_str(),
                        ],
                    ),
                };
                RowModel {
                    headline: Shown::made(key_name(s, k.number, k.fingerprint)),
                    supporting: Shown::made(state),
                    trailing: None,
                    offered: Offered::No,
                    chosen: false,
                    whole: false,
                    chevron: false,
                }
            })
            .collect();
        let mut blocks = vec![Block::Rows(rows)];
        match not_checked {
            0 => {}
            1 => blocks.push(Block::Heading(Shown::plain(s.keycheck_line_one))),
            n => blocks.push(Block::Heading(Shown::made(Text::fill(
                s.keycheck_line_many,
                &[Text::num(n as u64).as_str()],
            )))),
        }
        blocks
    }

    /// The inputs and outputs as a table as wide as its columns: what each is, its outpoint or
    /// whole address in groups of four, and how much; the wallet's own outputs say they are
    /// verified; then the fee.
    fn table_rows<'s>(s: &'static Strings, t: &crate::table::Table) -> Block<'s, P> {
        use crate::table::Whose;
        let amount = |sat: u64| Shown::made(faraday_organisms::btc(sat));
        let row = |what: Shown<'s>, at: Shown<'s>, sat: Shown<'s>| TableRow {
            cells: vec![what, at, sat],
            offered: Offered::No,
            action: None,
        };
        let mut rows = Vec::new();
        for inp in &t.inputs {
            rows.push(row(
                Shown::plain(s.step_input),
                Shown::made(Text::of(&inp.outpoint)),
                match inp.sat {
                    Some(sat) => amount(sat),
                    None => Shown::plain("?"),
                },
            ));
        }
        for o in &t.outputs {
            let what = match (&o.whose, &o.pays) {
                (Whose::Others, Some(pays)) => Shown::made(Text::of(&format!(
                    "{} · {}",
                    s.step_sends,
                    Text::fill(s.step_to_wallet, &[pays_name(s, pays).as_str()]).as_str()
                ))),
                (Whose::Others, None) => Shown::plain(s.step_sends),
                (Whose::Own { change, .. }, _) => Shown::made(Text::of(&format!(
                    "{} · {}",
                    if *change {
                        s.step_change
                    } else {
                        s.step_receive
                    },
                    s.step_verified
                ))),
            };
            rows.push(row(what, Shown::made(grouped(&o.address)), amount(o.sat)));
        }
        rows.push(row(
            Shown::plain(s.step_fee),
            Shown::plain(""),
            match t.fee {
                Some(sat) => amount(sat),
                None => Shown::plain(s.step_fee_not_known),
            },
        ));
        let column = |end: bool, mono: bool, muted: bool| TableColumn {
            heading: Shown::plain(""),
            end,
            mono,
            muted,
        };
        Block::Table(TableModel {
            columns: vec![
                column(false, false, true),
                column(false, true, false),
                column(true, true, false),
            ],
            rows,
        })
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
            keys: faraday_organisms::KeyFn::root(),
            label: Some(Shown::plain(s.register_name)),
            text: Shown::made(Text::of(&ask.name)),
            focused: ask.typing,
            error: ask.refused.as_ref().map(|why| Shown::made(why.words(s))),
            offered: self.offered(view, Press::RegisterField),
            edit: None,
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

    fn onward_label(&self, _at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        show.strings().signers_count_continue
    }

    fn title(&self, step: Step, show: &Show<'_>) -> Line {
        Line::Fixed(name(show.strings(), step))
    }

    /// The signing's sequence line: which of the four steps (pull the stick, load the key,
    /// sign, write) the transaction is at.
    fn note(&self, view: &View<'_>, show: &Show<'_>) -> Option<Line> {
        let w = &self.open.as_ref()?.work;
        let s = show.strings();
        let noun = match view.facts.medium {
            faraday_port::values::Medium::SdCard => s.medium_card_or_stick_inline,
            _ => s.medium_stick_inline,
        };
        let key_here = w.held_keys.iter().any(|fp| w.to_sign.contains(fp));
        let stick_in = view.facts.sticks.attached || !view.facts.sticks.listed.is_empty();
        let (n, name) = if w.spend.finished.is_some() {
            (4, Text::fill(s.seq_write, &[noun]))
        } else if key_here || w.complete {
            (3, Text::of(s.seq_sign))
        } else if !stick_in {
            (2, Text::of(s.seq_load))
        } else {
            (1, Text::fill(s.seq_pull, &[noun]))
        };
        Some(Line::Filled(Text::fill(
            s.seq_step,
            &[Text::num(n).as_str(), name.as_str()],
        )))
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let line = match &self.open {
            Some(o) => Line::Filled(summary(show.strings(), &o.work, a.0)),
            None => Line::Fixed(show.strings().step_summary_not_reached),
        };
        // The transaction id is data: set in the mono face.
        match a.0 {
            Step::Txid => ChoiceLine::mono(line),
            _ => ChoiceLine::plain(line),
        }
    }

    /// The keys that take part, under Signers, or under Sign where there is no Signers step and
    /// Sign has been reached: each by fingerprint and name, marked "Signs here" while it is to
    /// sign here and "Signed" once it has.
    fn rows_under(&self, step: Step, view: &View<'_>, show: &Show<'_>) -> Vec<KeyLine> {
        let Some(o) = self.open.as_ref() else {
            return Vec::new();
        };
        let w = &o.work;
        let place = |of: Step| w.steps.iter().position(|&k| k == of);
        let home = if w.steps.contains(&Step::Signers) {
            step == Step::Signers
        } else {
            step == Step::Sign && place(Step::Sign) <= place(self.at())
        };
        if !home {
            return Vec::new();
        }
        let s = show.strings();
        let signed = w.signed_keys();
        let names: Vec<(Fingerprint, Text)> = view
            .session
            .key_ids()
            .into_iter()
            .filter_map(|id| view.session.key(id))
            .map(|k| (k.fingerprint, k.name.clone()))
            .collect();
        w.inspection
            .participating_keys
            .iter()
            .map(|fp| {
                let mark = if signed.contains(fp) {
                    Some(Line::Fixed(s.step_choice_signed))
                } else if w.held_keys.contains(fp) && w.to_sign.contains(fp) {
                    Some(Line::Fixed(s.step_signs_here))
                } else {
                    None
                };
                let name = names
                    .iter()
                    .find(|(f, _)| f == fp)
                    .map_or_else(|| Text::of(""), |(_, n)| n.clone());
                KeyLine {
                    fingerprint: Line::Filled(fp_text(fp.0)),
                    name: Line::Filled(name),
                    mark,
                }
            })
            .collect()
    }

    /// The six facts of the review, plain lines with no press, from the Transaction step on; at
    /// Sign the signatures box after them, so no way to sign is in view before the facts.
    fn under<'s>(&'s self, _view: &View<'s>, show: &Show<'s>) -> Option<Content<'s, P>> {
        let o = self.open.as_ref()?;
        let w = &o.work;
        let seen = |step| w.steps.iter().position(|&k| k == step);
        let reviewed = seen(Step::Transaction)? <= seen(self.at())?;
        if !reviewed {
            return None;
        }
        let s = show.strings();
        let fact = |label: &'static str, value: Text, mono: bool| Block::Fact {
            label: Shown::plain(label),
            value: Shown::made(value),
            mono,
        };
        let i = &w.inspection;
        let others: Vec<Text> = w
            .table
            .outputs
            .iter()
            .filter(|row| row.whose == crate::table::Whose::Others)
            .map(|row| faraday_organisms::short(&row.address))
            .collect();
        let change: u64 = w
            .table
            .outputs
            .iter()
            .filter(|row| matches!(row.whose, crate::table::Whose::Own { change: true, .. }))
            .map(|row| row.sat)
            .sum();
        let fee = match i.fee_rate_sat_vb {
            Some(rate) => Text::fill(
                s.spend_panel_sat_sat,
                &[&i.fee.to_sat().to_string(), &format!("{rate:.1}")],
            ),
            None => Text::of(s.step_fee_not_known),
        };
        let mut blocks = vec![
            fact(s.spend_panel_wallet, summary(s, w, Step::Wallet), false),
            fact(
                s.spend_panel_sends,
                Text::fill(
                    s.spend_panel_btc,
                    &[faraday_organisms::btc(i.amount_to_others.to_sat()).as_str()],
                ),
                false,
            ),
            fact(
                s.spend_panel_to_label,
                if others.is_empty() {
                    Text::of(s.spend_panel_none)
                } else {
                    Text::joined(&others, ", ")
                },
                true,
            ),
            fact(s.spend_panel_fee, fee, false),
            fact(
                s.spend_panel_change,
                if change == 0 {
                    Text::of(s.spend_panel_none)
                } else {
                    Text::fill(
                        s.spend_panel_btc,
                        &[faraday_organisms::btc(change).as_str()],
                    )
                },
                false,
            ),
            fact(
                s.spend_panel_txid,
                Text::of(&w.spend.txid.to_string()),
                true,
            ),
        ];
        if self.at() == Step::Sign {
            blocks.push(Self::signatures_box(s, w));
        }
        Some(Content(blocks))
    }

    /// The signatures box where the primary does not sign: pinned at the pane's foot once the
    /// keys have signed and Finish shows what was made.
    fn foot<'s>(&'s self, _view: &View<'s>, show: &Show<'s>) -> Option<Content<'s, P>> {
        let w = &self.open.as_ref()?.work;
        (self.at() == Step::Finish).then(|| Content(vec![Self::signatures_box(show.strings(), w)]))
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
            blocks.push(Block::Refused(Shown::made(error.words(s))));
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
            }
            Step::Check => {
                blocks.push(Self::fact(
                    s.spend_panel_wallet,
                    summary(s, w, Step::Wallet),
                ));
                blocks.push(Block::Heading(Shown::plain(s.step_summary_addresses)));
            }
            Step::Transaction => {
                blocks.push(Self::fact(
                    s.spend_panel_sends,
                    Text::fill(
                        s.spend_panel_btc,
                        &[faraday_organisms::btc(i.amount_to_others.to_sat()).as_str()],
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
                // A height lock is no warning: a plain line, where it holds.
                if let (true, faraday_psbt::LocktimeKind::Height(h)) =
                    (i.locktime.holds, i.locktime.kind)
                {
                    blocks.push(Self::fact(
                        s.step_locked_until,
                        Text::fill(s.psbt_locktime_block, &[&h.to_string()]),
                    ));
                }
                blocks.extend(Self::warning_blocks(
                    s,
                    i,
                    Self::key_path_danger(s, view, w),
                ));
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
                blocks.extend(Self::key_blocks(s, &w.key_rows));
                blocks.push(Self::table_rows(s, &w.table));
                blocks.extend(Self::previous_blocks(s, view, i));
                match review_stop(i, &w.held) {
                    // A fee a hold accepts (F136, `main`'s `review_stop_block`): the fee, its
                    // rate and its share of what is sent in the error tone, the cases such a fee
                    // is for, and the hold.
                    Some(Stop::HoldFirst) if w.held.is_empty() => {
                        // A figure the device cannot work out reads "Not known", never zero.
                        let fee = thousands(i.fee.to_sat());
                        let facts = match (i.fee_rate_sat_vb, i.fee_share_pct()) {
                            (Some(rate), Some(pct)) => Text::fill(
                                s.step_fee_hold_facts,
                                &[fee.as_str(), &format!("{rate:.1}"), &pct.to_string()],
                            ),
                            (Some(rate), None) => Text::fill(
                                s.step_fee_hold_facts_unshared,
                                &[fee.as_str(), &format!("{rate:.1} sat/vB")],
                            ),
                            (None, _) => Text::fill(
                                s.step_fee_hold_facts_unshared,
                                &[fee.as_str(), s.step_fee_not_known],
                            ),
                        };
                        blocks.push(Block::Lost(CautionModel {
                            text: Shown::made(facts),
                            size: CautionSize::Body,
                        }));
                        blocks.push(Block::Heading(Shown::plain(s.step_fee_hold_cases)));
                        blocks.push(Block::Hold(HoldModel {
                            label: Shown::plain(s.step_fee_hold),
                            tone: HoldTone::Warning,
                            id: HOLD,
                            offered: self.offered(view, Press::Hold),
                        }));
                    }
                    Some(stop) => blocks.push(Block::Lost(CautionModel {
                        text: Shown::plain(stop.words(s)),
                        size: CautionSize::Body,
                    })),
                    None => {}
                }
            }
            Step::Txid => {
                blocks.push(Self::fact(
                    s.spend_panel_txid,
                    Text::of(&w.spend.txid.to_string()),
                ));
            }
            Step::Signers => {
                blocks.push(Self::fact(s.app_signers, summary(s, w, Step::Signers)));
            }
            Step::Sign => blocks.extend(self.sign_blocks(s, view, w)),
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
            }
            Step::Finish => {
                // The nonce check of what was signed, as the Nonce check page says it.
                if let Some(k) = &w.nonce {
                    blocks.extend(faraday_present::nonce_card::card(s, &k.check, None));
                }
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

/// The wallet an output pays into, as `main`'s `own_wallet_name` words it: a wallet by its name,
/// else the key and the kind of account.
fn pays_name(s: &'static Strings, pays: &crate::table::Pays) -> Text {
    use crate::table::Pays;
    const H: u32 = 0x8000_0000;
    match pays {
        Pays::Wallet(name) => Text::of(name),
        Pays::Account { key, purpose } => {
            let kind = match purpose {
                Some(n) if *n == H | 44 => s.explore_legacy,
                Some(n) if *n == H | 49 => s.explore_nested_segwit,
                Some(n) if *n == H | 84 => s.explore_native_segwit,
                Some(n) if *n == H | 86 => s.explore_taproot,
                _ => return Text::of(key),
            };
            Text::of(&format!("{key} · {kind}"))
        }
    }
}
