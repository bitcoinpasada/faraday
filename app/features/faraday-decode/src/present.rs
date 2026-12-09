use crate::Press;
use faraday_kernel::session::FileKind;
use faraday_kernel::{Line, Refused as Refused_, Show, StepFlow, View, Worded};
use faraday_organisms::content::{Block, Content, EmptyModel};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, FieldModel, Offered, Role, RowModel, Shown, Style,
};
use faraday_present::aids::Aids;
use faraday_present::{ChoiceLine, FlowPress, PickDecl, PickTake, Present, ShowFlow};
use faraday_strings::Strings;
use faraday_text::{Text, text};

use crate::flow::holds_transaction;
use crate::model::{self, Apart, Row, Tone};
use crate::state::Shown as OnShow;
use crate::tx::{AmountsFrom, Decoded, DecodedInput, DecodedOutput, ScriptKind, Source, grouped};
use crate::{
    Decode, DecodeFlow, DecodePress, DecodeStep, Model, Refusal, Refused, Said, State, Why,
};

/// A press on the flow's card.
type Of = FlowPress<DecodeStep, DecodePress>;

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match *self {}
    }
}

impl Refused_ for Refusal {}

impl Worded for Said {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Said::Refused(Refused::OutputsOverMaxMoney) => {
                Line::Fixed(s.decode_outputs_over_max_money)
            }
            Said::Refused(Refused::InputsOverMaxMoney) => {
                Line::Fixed(s.decode_inputs_over_max_money)
            }
            Said::Why(why) => Line::Fixed(why_words(show, *why)),
            Said::NotATransaction => Line::Fixed(s.compare_not_a_transaction),
            Said::NoSuchFile => Line::Fixed(s.decode_file_gone),
        }
    }
}

/// What the field says under it for a text it did not take.
fn why_words(show: &Show<'_>, why: Why) -> &'static str {
    let s = show.strings();
    match why {
        Why::PastedNothing => s.pasted_nothing,
        Why::TooLarge => s.decode_typed_too_large,
        Why::NotATransaction => s.compare_not_a_transaction,
    }
}

/// Satoshis as bitcoin, eight places.
fn amount(show: &Show<'_>, sats: u64) -> Text {
    btc_text(show.strings(), sats)
}

/// Satoshis as bitcoin, eight places, in `s`'s words.
pub(crate) fn btc_text(s: &Strings, sats: u64) -> Text {
    Text::fill(s.decode_btc, &[faraday_organisms::btc(sats).as_str()])
}

/// What a sequence number says.
pub(crate) fn sequence_text(s: &Strings, n: u32) -> Text {
    let what = if n == 0xffff_ffff {
        s.decode_final
    } else if n == 0xffff_fffe {
        s.decode_locktime_no_rbf
    } else if n & (1 << 31) == 0 && n & (1 << 22) != 0 {
        s.decode_relative_time
    } else if n & (1 << 31) == 0 {
        s.decode_relative_block
    } else {
        s.decode_replace_by_fee
    };
    Text::fill(s.decode_sequence_text, &[text!("{n:08x}").as_str(), what])
}

/// What a locktime says.
pub(crate) fn locktime_text(s: &Strings, n: u32) -> Text {
    match n {
        0 => Text::of(s.decode_0_none),
        n if n < 500_000_000 => {
            Text::fill(s.decode_block_height, &[Text::num(u64::from(n)).as_str()])
        }
        n => Text::fill(s.decode_unix_time, &[Text::num(u64::from(n)).as_str()]),
    }
}

fn kind_name(show: &Show<'_>, kind: ScriptKind) -> &'static str {
    match kind {
        ScriptKind::P2wpkh => "P2WPKH",
        ScriptKind::P2wsh => "P2WSH",
        ScriptKind::P2tr => "P2TR",
        ScriptKind::P2sh => "P2SH",
        ScriptKind::P2pkh => "P2PKH",
        ScriptKind::OpReturn => "OP_RETURN",
        ScriptKind::Other => show.strings().decode_other_script,
    }
}

/// An input's line under its outpoint: its sequence, its witness and its scriptSig's size.
fn input_line(show: &Show<'_>, input: &DecodedInput) -> Text {
    let s = show.strings();
    let wit = if input.witness.is_empty() {
        Text::of(s.decode_no_witness)
    } else {
        let sizes: Vec<Text> = input
            .witness
            .iter()
            .map(|w| Text::of(Text::num(w.len() as u64).as_str()))
            .collect();
        Text::fill(
            s.decode_witness_bytes,
            &[
                Text::num(input.witness.len() as u64).as_str(),
                if input.witness.len() == 1 {
                    s.decode_item
                } else {
                    s.decode_items
                },
                Text::joined(&sizes, ", ").as_str(),
            ],
        )
    };
    let script_sig = if input.script_sig > 0 {
        let bytes = Text::fill(
            s.decode_script_sig_bytes,
            &[Text::num(input.script_sig as u64).as_str()],
        );
        text!(" {}", bytes.as_str())
    } else {
        Text::new()
    };
    Text::fill(
        s.decode_sequence,
        &[
            sequence_text(show.strings(), input.sequence).as_str(),
            wit.as_str(),
            script_sig.as_str(),
        ],
    )
}

/// Whose an output is: change or a receive address of a wallet loaded here, or a payment away
/// from them.
fn whose(show: &Show<'_>, view: &View<'_>, out: &DecodedOutput) -> (Text, Tone) {
    let s = show.strings();
    match out.ours {
        Some(o) => {
            let name = view
                .session
                .wallet(o.wallet)
                .map_or(Text::new(), |w| w.name.duplicate());
            let index = Text::num(u64::from(o.index));
            let template = if o.change {
                s.decode_change_back
            } else {
                s.decode_back_to_receive
            };
            (
                Text::fill(template, &[name.as_str(), index.as_str()]),
                Tone::Ours,
            )
        }
        None => (Text::of(s.decode_pays_from_loaded), Tone::Away),
    }
}

fn amounts_text(show: &Show<'_>, from: &AmountsFrom) -> Text {
    let s = show.strings();
    match from {
        AmountsFrom::Psbt(Source::File(name)) => {
            Text::fill(s.decode_amounts_from, &[name.as_str()])
        }
        AmountsFrom::Psbt(Source::Typed) => {
            Text::fill(s.decode_amounts_from, &[s.decode_typed_source])
        }
        AmountsFrom::Psbt(Source::Scanned) => {
            Text::fill(s.decode_amounts_from, &[s.decode_scanned_source])
        }
        AmountsFrom::None => Text::of(s.decode_amounts_none),
        AmountsFrom::Disagree => Text::of(s.decode_amounts_disagree),
    }
}

fn source_text(show: &Show<'_>, source: &Source) -> Text {
    match source {
        Source::Typed => Text::of(show.strings().decode_typed_source),
        Source::Scanned => Text::of(show.strings().decode_scanned_source),
        Source::File(name) => name.duplicate(),
    }
}

/// The transaction on show, as the Result card draws it.
pub(crate) fn result<'s>(show: &Show<'_>, view: &View<'_>, on: &'s OnShow) -> Apart<'s> {
    let s = show.strings();
    let d: &Decoded = &on.decoded;
    let fee = match d.fee {
        Some(f) => Text::fill(
            s.decode_sat_sat_vb,
            &[
                Text::num(f).as_str(),
                text!("{:.1}", f as f64 / d.size.1.max(1) as f64).as_str(),
            ],
        ),
        None => Text::of(s.decode_fee_not_stated),
    };
    let facts = vec![
        (s.decode_transaction, grouped(&d.txid.to_string()), true),
        (s.decode_witness_id, grouped(&d.wtxid.to_string()), true),
        (s.decode_version, text!("{}", d.version), false),
        (
            s.decode_locktime,
            locktime_text(show.strings(), d.locktime),
            false,
        ),
        (
            s.decode_size,
            Text::fill(
                s.decode_bytes_vb_wu,
                &[
                    Text::num(d.size.0 as u64).as_str(),
                    Text::num(d.size.1 as u64).as_str(),
                    Text::num(d.size.2).as_str(),
                ],
            ),
            false,
        ),
        (s.decode_fee, fee, false),
        (
            s.decode_amounts_in,
            amounts_text(show, &d.amounts_from),
            false,
        ),
    ];
    let inputs = d
        .inputs
        .iter()
        .enumerate()
        .map(|(i, input)| model::Row {
            head: text!("{i} · {}:{}", input.outpoint.0, input.outpoint.1),
            under: input_line(show, input),
            amount: input.amount.map(|a| amount(show, a)),
            whose: None,
            whole: false,
        })
        .collect();
    let outputs = d
        .outputs
        .iter()
        .map(|o| {
            let (whose, tone) = whose(show, view, o);
            model::Row {
                head: o.head.duplicate(),
                under: Text::of(kind_name(show, o.kind)),
                amount: Some(amount(show, o.amount)),
                whose: Some((whose, tone)),
                whole: true,
            }
        })
        .collect();
    let hex = on.show_hex.then_some(&on.hex);
    Apart {
        source: source_text(show, &d.source),
        facts,
        inputs_heading: Text::fill(
            s.decode_inputs,
            &[Text::num(d.inputs.len() as u64).as_str()],
        ),
        inputs,
        outputs_heading: Text::fill(
            s.decode_outputs,
            &[Text::num(d.outputs.len() as u64).as_str()],
        ),
        outputs,
        hex,
        hex_shown: on.show_hex,
    }
}

impl Present for Decode {
    type Model<'s> = Model<'s>;

    /// The step-flow template's model of Decode's flow.
    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        Box::new(<DecodeFlow as Present>::present(&state.flow, view, show))
    }

    /// The aids its flow handed (`ShowFlow::aids`), carried in its model.
    fn aids<'s>(model: &Model<'s>, _view: &View<'s>, _show: &Show<'s>) -> Aids<'s, Press> {
        Aids::flow(model)
    }
}

impl Decode {
    /// The step-flow template's model of the Nonce check's flow.
    #[must_use]
    pub fn present_nonce<'s>(
        state: &'s State,
        view: &View<'s>,
        show: &Show<'s>,
    ) -> crate::NonceModel<'s> {
        Box::new(<crate::NonceFlow as Present>::present(
            &state.nonce,
            view,
            show,
        ))
    }

    /// What `present` works out for Check a signer's page.
    pub fn present_signer<'s>(
        state: &'s State,
        view: &View<'s>,
        show: &Show<'s>,
    ) -> crate::SignerModel<'s> {
        Box::new(<crate::SignerFlow as Present>::present(
            &state.signer,
            view,
            show,
        ))
    }
}

fn button<'s>(label: &'static str, style: Style, press: DecodePress) -> ButtonModel<'s, Of> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: Offered::Yes(FlowPress::Own(press)),
        chosen: false,
        icon: None,
    }
}

fn line_row(l: &Row) -> RowModel<'static, Of> {
    RowModel {
        headline: Shown::made(l.head.duplicate()),
        supporting: Shown::made(l.under.duplicate()),
        trailing: l
            .amount
            .as_ref()
            .map(|a| (Shown::made(a.duplicate()), Role::OnSurface.paint())),
        offered: Offered::No,
        chosen: false,
        whole: l.whole,
        chevron: false,
    }
}

impl DecodeFlow {
    /// The Transaction card: Type it's field while it is open; otherwise the held transactions
    /// to choose from and the ways in, or, with none held, the line that says so over the ways
    /// in (DESIGN §5, Nothing to work on).
    fn transaction_card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Vec<Block<'s, Of>> {
        let s = show.strings();
        if let Some(t) = self.typed() {
            let (text, edit) = t.drawn();
            return vec![
                Block::Field(FieldModel {
                    keys: faraday_organisms::KeyFn::root(faraday_organisms::Typing::Secret).placed(
                        |p| {
                            FlowPress::Own(DecodePress::Field(faraday_text_field::Press::placed(
                                p.to, p.double, p.drag,
                            )))
                        },
                    ),
                    edit: Some(edit),
                    label: Some(Shown::plain(s.decode_field)),
                    text: Shown::secret(text),
                    focused: true,
                    error: t.refused().map(|w| Shown::plain(why_words(show, w))),
                    // The kit's offered field: the caret, and the end of the text in view.
                    offered: Offered::Yes(FlowPress::Own(DecodePress::Field(
                        faraday_text_field::Press::Field,
                    ))),
                }),
                Block::Buttons(vec![button(
                    s.decode_clear,
                    Style::Outlined,
                    DecodePress::Clear,
                )]),
            ];
        }
        // The held transactions are the step's pick (`ShowFlow::pick`); the card keeps the ways in.
        if holds_transaction(view) {
            return vec![Block::Buttons(vec![
                button(s.decode_way_type, Style::Outlined, DecodePress::TypeIt),
                button(s.compact_scan, Style::Outlined, DecodePress::Scan),
                button(s.parts_open_files, Style::Outlined, DecodePress::Files),
            ])];
        }
        vec![Block::List {
            rows: Vec::new(),
            empty: EmptyModel {
                line: Shown::plain(s.decode_no_transaction_waits),
                ways: vec![
                    button(s.compact_scan, Style::Filled, DecodePress::Scan),
                    button(s.parts_open_files, Style::Outlined, DecodePress::Files),
                    button(s.decode_way_type, Style::Outlined, DecodePress::TypeIt),
                ],
            },
        }]
    }

    /// The Result card: the transaction taken apart, Show the hex and Another.
    fn result_card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Vec<Block<'s, Of>> {
        let Some(on) = self.shown() else {
            return Vec::new();
        };
        let s: &Strings = show.strings();
        let r = result(show, view, on);
        let mut blocks = vec![Block::Fact {
            label: Shown::plain(s.decode_card_transaction),
            value: Shown::made(r.source),
            mono: false,
        }];
        for (label, value, mono) in r.facts {
            blocks.push(Block::Fact {
                label: Shown::plain(label),
                value: Shown::made(value),
                mono,
            });
        }
        blocks.push(Block::Heading(Shown::made(r.inputs_heading)));
        blocks.push(Block::Rows(r.inputs.iter().map(line_row).collect()));
        blocks.push(Block::Heading(Shown::made(r.outputs_heading)));
        // An output's "whose" line stands under its row in the warning or good tone, where
        // `main` coloured it: the row's one trailing paint is the amount's.
        for o in &r.outputs {
            blocks.push(Block::Rows(vec![line_row(o)]));
            if let Some((words, tone)) = &o.whose {
                let line = CautionModel {
                    text: Shown::made(words.duplicate()),
                    size: CautionSize::Label,
                };
                blocks.push(match tone {
                    Tone::Ours => Block::Good(line),
                    Tone::Away => Block::Caution(line),
                });
            }
        }
        let mut buttons = vec![
            button(
                if r.hex_shown {
                    s.decode_hide_the_hex
                } else {
                    s.decode_show_the_hex
                },
                Style::Outlined,
                DecodePress::Hex,
            ),
            button(s.show_as_qr, Style::Outlined, DecodePress::Code),
            button(s.decode_another, Style::Outlined, DecodePress::Another),
        ];
        // With no wallet loaded no output can be named as change: the way to load one, which
        // comes back here (`docs/WALLETS.md`).
        if view.session.wallets().is_empty() {
            buttons.push(button(
                s.decode_load_a_wallet,
                Style::Outlined,
                DecodePress::LoadWallet,
            ));
        }
        blocks.push(Block::Buttons(buttons));
        if let Some(hex) = r.hex {
            blocks.push(Block::Fact {
                label: Shown::plain(""),
                value: Shown::plain(hex),
                mono: true,
            });
        }
        blocks
    }
}

impl ShowFlow for DecodeFlow {
    type Press = DecodePress;

    /// The Transaction step takes a held transaction (04 §12.6.10): the fill lists each file of
    /// the Inbox read as one, a press opening it. None while Type it's field is open or where
    /// the Inbox holds none, and the card says so.
    fn pick<'s>(
        &'s self,
        at: DecodeStep,
        view: &View<'s>,
        show: &Show<'s>,
    ) -> Option<PickDecl<'s, DecodePress>> {
        if at != DecodeStep::Transaction || self.typed().is_some() || !holds_transaction(view) {
            return None;
        }
        Some(
            PickDecl::new(show.strings().decode_choose_transaction).files(|f| {
                (f.kind == FileKind::Transaction)
                    .then(|| PickTake::of(false, DecodePress::File(f.id)).opens())
            }),
        )
    }

    fn title(&self, step: DecodeStep, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match step {
            DecodeStep::Transaction => s.decode_card_transaction,
            DecodeStep::Result => s.decode_card_result,
        })
    }

    fn onward_label(&self, at: DecodeStep, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        let s = show.strings();
        match at {
            DecodeStep::Transaction => s.decode_next,
            DecodeStep::Result => s.flow_done,
        }
    }

    fn choice(&self, a: &Source, show: &Show<'_>) -> ChoiceLine {
        ChoiceLine::plain(match a {
            Source::File(name) => Line::Filled(name.duplicate()),
            Source::Typed => Line::Fixed(show.strings().decode_typed_source),
            Source::Scanned => Line::Fixed(show.strings().decode_scanned_source),
        })
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, Of> {
        Content(match self.at() {
            DecodeStep::Transaction => self.transaction_card(view, show),
            DecodeStep::Result => self.result_card(view, show),
        })
    }
}
