use faraday_bip::bitcoin::{Amount, consensus};
use faraday_kernel::session::FileKind;
use faraday_kernel::{Line, Refused as Refused_, Show, View, Worded};
use faraday_present::Present;
use faraday_text::{Text, text};

use crate::model::{self, Landing, LandingWords, ResultWords, Tone, Typing};
use crate::state::Shown as OnShow;
use crate::tx::{AmountsFrom, Decoded, DecodedInput, DecodedOutput, ScriptKind, Source};
use crate::{Decode, Model, Page, Refusal, Refused, Said, State, Why};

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
            Said::NoSuchFile => Line::Fixed(s.compare_not_a_transaction),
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

/// An address or an id in groups of four, so a long one wraps.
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

/// Hex in groups of sixteen, so a long run wraps.
fn spaced(hex: &str) -> Text {
    let mut out = Text::with_room(hex.len() + hex.len() / 16);
    for (i, c) in hex.as_bytes().chunks(16).enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(&Text::from_utf8_lossy(c));
    }
    out
}

/// Satoshis as bitcoin, eight places.
fn btc(show: &Show<'_>, sats: u64) -> Text {
    Text::fill(
        show.strings().decode_btc,
        &[text!("{}", Amount::from_sat(sats).to_btc()).as_str()],
    )
}

/// What a sequence number says.
fn sequence_text(show: &Show<'_>, n: u32) -> Text {
    let s = show.strings();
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
fn locktime_text(show: &Show<'_>, n: u32) -> Text {
    let s = show.strings();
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
            sequence_text(show, input.sequence).as_str(),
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
                .wallets()
                .iter()
                .find(|w| w.id == o.wallet)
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
        AmountsFrom::None => Text::of(s.decode_amounts_none),
        AmountsFrom::Disagree => Text::of(s.decode_amounts_disagree),
    }
}

fn source_text(show: &Show<'_>, source: &Source) -> Text {
    match source {
        Source::Typed => Text::of(show.strings().decode_typed_source),
        Source::File(name) => name.duplicate(),
    }
}

fn result(show: &Show<'_>, view: &View<'_>, on: &OnShow) -> model::Apart {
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
        (s.decode_locktime, locktime_text(show, d.locktime), false),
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
            amount: input.amount.map(|a| btc(show, a)),
            tone: Tone::Plain,
            whole: false,
        })
        .collect();
    let outputs = d
        .outputs
        .iter()
        .map(|o| {
            let (whose, tone) = whose(show, view, o);
            model::Row {
                head: o
                    .address
                    .as_ref()
                    .map_or(Text::new(), |a| grouped(&a.to_string())),
                under: text!("{} · {}", kind_name(show, o.kind), whose.as_str()),
                amount: Some(btc(show, o.amount)),
                tone,
                whole: true,
            }
        })
        .collect();
    let hex = on
        .show_hex
        .then(|| spaced(faraday_crypto::hex::encode_string(&consensus::serialize(&d.tx)).as_str()));
    model::Apart {
        words: ResultWords {
            heading: s.decode_decode_a_transaction,
            back: match on.back {
                Page::NonceCheck => s.decode_back_nonce_check,
                Page::Decode | Page::SignerCheck => s.decode_back_back,
            },
            source_label: s.decode_card_transaction,
            show_hex: s.decode_show_the_hex,
            hide_hex: s.decode_hide_the_hex,
            hex_shown: on.show_hex,
        },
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
    }
}

impl Present for Decode {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        if let Some(on) = state.shown() {
            return Model::Apart(Box::new(result(show, view, on)));
        }
        let s = show.strings();
        Model::Landing(Landing {
            words: LandingWords {
                heading: s.decode_decode_a_transaction,
                choose: s.decode_choose_transaction,
                none_waiting: s.decode_no_transaction_waits,
                type_it: s.decode_way_type,
                scan: s.compact_scan,
                field: s.decode_field,
                next: s.decode_next,
                clear: s.decode_clear,
            },
            files: view
                .session
                .inbox()
                .iter()
                .filter(|f| f.kind == FileKind::Transaction)
                .map(|f| (f.id, f.name.duplicate()))
                .collect(),
            typed: state.typed().map(|t| Typing { text: t.text() }),
            why: state
                .typed()
                .and_then(|t| t.refused())
                .map(|w| (w, why_words(show, w))),
            held: core::marker::PhantomData,
        })
    }
}
