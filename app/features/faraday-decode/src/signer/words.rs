//! Check a signer's words: every finding, stated line, difference and fact of
//! `faraday_psbt::signer` and `diff` as text, in the wording of `docs/SIGNER-CHECK.md` §6 and
//! `docs/COMPARE.md` §2.5 and §2.7; a fee bump's are `faraday_present::fee_bump`'s, which the
//! review says too. Each match is exhaustive, with no `_` arm, so a
//! kind added to the crate fails to compile here until it has words. Made once with the result,
//! never while drawing.

use faraday_bip::bitcoin::{Address, Script};
use faraday_bip::keys::Network;
use faraday_present::fee_bump::{
    Fact, amount, btc_text, fee_value, lock, n, naming, outpoint, seq,
};
use faraday_psbt::diff::{Difference, Differences, Which};
use faraday_psbt::signer::{FieldName, Finding, Info, Kind, NotChecked, Stated};
use faraday_psbt::verify::{Field, Unchecked, Where};
use faraday_psbt::{Level, SighashKind};
use faraday_strings::Strings;
use faraday_text::{Text, text};

/// A finding's level word: the one that leads its line.
pub(crate) fn level_word(s: &Strings, level: Level) -> &'static str {
    match level {
        Level::Blocked => s.signer_level_blocked,
        Level::Danger => s.signer_level_danger,
        Level::Caution => s.signer_level_caution,
        Level::Info => s.signer_level_info,
    }
}

/// Where a line is: "Transaction", "Input {i}" or "Output {i}", from 0.
fn place(s: &Strings, at: Where) -> Text {
    match at {
        Where::Transaction => Text::of(s.signer_at_transaction),
        Where::Input(i) => Text::fill(s.signer_at_input, &[Text::num(i as u64).as_str()]),
        Where::Output(i) => Text::fill(s.signer_at_output, &[Text::num(i as u64).as_str()]),
    }
}

/// A script as its whole address for `network`, or its length where it has none.
fn script(s: &Strings, sc: &Script, network: Network) -> Text {
    match Address::from_script(sc, faraday_bip::bitcoin::Network::from(network)) {
        Ok(a) => text!("{a}"),
        Err(_) => Text::fill(s.signer_script_bytes, &[n(sc.len()).as_str()]),
    }
}

/// A pair's type byte.
fn type_byte(t: u8) -> Text {
    text!("0x{t:02x}")
}

fn field(s: &Strings, f: Field) -> &'static str {
    match f {
        Field::Version => s.signer_field_version,
        Field::Locktime => s.signer_field_locktime,
        Field::InputCount => s.signer_field_input_count,
        Field::OutputCount => s.signer_field_output_count,
        Field::Spends => s.signer_field_spends,
        Field::Sequence => s.signer_field_sequence,
        Field::Amount => s.signer_field_amount,
        Field::Script => s.signer_field_script,
        Field::PreviousTransaction => s.signer_field_previous_transaction,
        Field::SpentOutput => s.signer_field_spent_output,
        Field::RedeemScript => s.signer_field_redeem_script,
        Field::WitnessScript => s.signer_field_witness_script,
        Field::Sighash => s.signer_field_sighash,
        Field::KeyOrigins => s.signer_field_key_origins,
        Field::TaprootKeyOrigins => s.signer_field_taproot_key_origins,
        Field::InternalKey => s.signer_field_internal_key,
        Field::MerkleRoot => s.signer_field_merkle_root,
        Field::LeafScripts => s.signer_field_leaf_scripts,
        Field::Unknown => s.signer_field_unknown,
        Field::Proprietary => s.signer_field_proprietary,
        Field::Xpubs => s.signer_field_xpubs,
        Field::Preimages => s.signer_field_preimages,
        Field::TapTree => s.signer_field_tap_tree,
        Field::PsbtVersion => s.signer_field_psbt_version,
        Field::V2Fields => s.signer_field_v2_fields,
        Field::ModifiableFlags => s.signer_field_modifiable,
    }
}

fn field_name(s: &Strings, f: FieldName) -> &'static str {
    match f {
        FieldName::Compared(f) => field(s, f),
        FieldName::MusigParticipants => s.signer_field_musig_participants,
        FieldName::MusigNonce => s.signer_field_musig_nonce,
        FieldName::MusigPartialSig => s.signer_field_musig_partial_sig,
    }
}

fn stated_field(s: &Strings, f: Stated) -> &'static str {
    match f {
        Stated::WitnessScript => s.signer_field_witness_script,
        Stated::RedeemScript => s.signer_field_redeem_script,
        Stated::SpentOutput => s.signer_field_spent_output,
        Stated::PreviousTransaction => s.signer_field_previous_transaction,
        Stated::TaprootKey => s.signer_field_internal_key,
        Stated::Sighash => s.signer_field_sighash,
    }
}

fn not_checked(s: &Strings, u: NotChecked) -> &'static str {
    match u {
        NotChecked::Signature(Unchecked::NoPrevout) => s.nonce_unchecked_no_prevout,
        NotChecked::Signature(Unchecked::UnsupportedScript) => s.nonce_unchecked_script,
        NotChecked::Signature(Unchecked::UnknownKey) => s.nonce_unchecked_no_key,
        NotChecked::MusigWallet => s.signer_unchecked_musig_wallet,
        NotChecked::MusigNonce => s.signer_unchecked_musig_nonce,
    }
}

/// A sighash by its name, or one no algorithm accepts.
fn sighash_text(s: &Strings, k: SighashKind) -> Text {
    match k {
        SighashKind::Ecdsa(t) => text!("{t}"),
        SighashKind::Taproot(t) => text!("{t}"),
        SighashKind::NonStandard(v) => {
            Text::fill(s.psbt_sighash_nonstandard, &[text!("0x{v:02x}").as_str()])
        }
    }
}

/// A line about a signature's sighash and the one asked for.
fn sighash(
    s: &Strings,
    line: &str,
    (at, key): (&Text, &str),
    (signed, asked): (SighashKind, SighashKind),
) -> Text {
    Text::fill(
        line,
        &[
            at.as_str(),
            key,
            sighash_text(s, signed).as_str(),
            sighash_text(s, asked).as_str(),
        ],
    )
}

/// A finding as one line, led by its level's word (`docs/SIGNER-CHECK.md` §4, Findings).
pub(crate) fn finding(s: &Strings, f: &Finding, network: Network) -> Text {
    let words = finding_words(s, f, network);
    Text::fill(
        s.signer_finding_line,
        &[level_word(s, f.level), words.as_str()],
    )
}

/// What a finding says, in the wording of §6: a script as its whole address, amounts in BTC,
/// an unknown or proprietary pair by its type and sizes and never its content (§6.6).
#[expect(
    clippy::too_many_lines,
    reason = "one exhaustive match over the check's kinds, so a kind added fails to compile here"
)]
fn finding_words(s: &Strings, f: &Finding, network: Network) -> Text {
    let at = place(s, f.at);
    let a = at.as_str();
    let fill = Text::fill;
    match &f.kind {
        Kind::Version { sent, returned } => fill(
            s.signer_t_version,
            &[a, text!("{sent}").as_str(), text!("{returned}").as_str()],
        ),
        Kind::Locktime { sent, returned } => fill(
            s.signer_t_locktime,
            &[a, text!("{sent}").as_str(), text!("{returned}").as_str()],
        ),
        Kind::InputCount { sent, returned } => fill(
            s.signer_t_inputs,
            &[a, n(*sent).as_str(), n(*returned).as_str()],
        ),
        Kind::OutputCount { sent, returned } => fill(
            s.signer_t_outputs,
            &[a, n(*sent).as_str(), n(*returned).as_str()],
        ),
        Kind::Spends { sent, returned } => fill(
            s.signer_t_spends,
            &[a, outpoint(returned).as_str(), outpoint(sent).as_str()],
        ),
        Kind::Sequence { sent, returned } => fill(
            s.signer_t_sequence,
            &[a, text!("{sent}").as_str(), text!("{returned}").as_str()],
        ),
        Kind::OutputAmount { sent, returned } => fill(
            s.signer_t_amount,
            &[
                a,
                btc_text(s, *returned).as_str(),
                btc_text(s, *sent).as_str(),
            ],
        ),
        Kind::OutputScript { sent, returned } => text!(
            "{} {} {} {}",
            fill(s.signer_t_pays, &[a]).as_str(),
            script(s, returned, network).as_str(),
            s.signer_t_pays_not,
            script(s, sent, network).as_str()
        ),
        Kind::SignatureInvalid { key } => fill(s.signer_s_invalid, &[a, key]),
        Kind::SignatureUnchecked { key, reason } => {
            fill(s.signer_s_unchecked, &[a, key, not_checked(s, *reason)])
        }
        Kind::SignatureUnnamed { key } => fill(s.signer_s_unnamed, &[a, key]),
        Kind::SignatureLeafUnknown { key } => fill(s.signer_s_leaf, &[a, key]),
        Kind::SighashOther { key, signed, asked } => {
            sighash(s, s.signer_s_sighash, (&at, key), (*signed, *asked))
        }
        Kind::SighashNone { key, signed, asked } => {
            sighash(s, s.signer_s_sighash_none, (&at, key), (*signed, *asked))
        }
        Kind::SighashStricter { key, signed, asked } => {
            sighash(s, s.signer_s_sighash_more, (&at, key), (*signed, *asked))
        }
        Kind::RepeatedNonce { key, inputs } => {
            let list: Vec<Text> = inputs.iter().map(|i| n(*i)).collect();
            fill(
                s.signer_s_nonce_reuse,
                &[key, Text::joined(&list, ", ").as_str()],
            )
        }
        Kind::NonceNotDeterministic { fingerprint } => fill(
            s.signer_s_not_reproduced,
            &[a, text!("{fingerprint}").as_str()],
        ),
        Kind::NonceNotRecomputed { fingerprint } => fill(
            s.signer_s_not_recomputed,
            &[a, text!("{fingerprint}").as_str()],
        ),
        Kind::SignatureRemoved { key } => fill(s.signer_s_removed, &[a, key]),
        Kind::SignatureChanged { key } => fill(s.signer_s_changed, &[a, key]),
        Kind::NoSignatureAdded => Text::of(s.signer_s_none_added),
        Kind::FinalDiffers => fill(s.signer_f_differs, &[a]),
        Kind::FinalNotCompared => fill(s.signer_f_not_compared, &[a]),
        Kind::FinalChanged => fill(s.signer_f_changed, &[a]),
        Kind::FinalRemoved => fill(s.signer_f_removed, &[a]),
        Kind::FieldAdded(x) => fill(s.signer_m_added, &[a, field_name(s, *x)]),
        Kind::FieldChanged(x) => fill(s.signer_m_changed, &[a, field_name(s, *x)]),
        Kind::FieldRemoved(x) => fill(s.signer_m_removed, &[a, field_name(s, *x)]),
        Kind::UnknownAdded {
            type_value,
            key_len,
            value_len,
        } => fill(
            s.signer_p_unknown_added,
            &[
                a,
                type_byte(*type_value).as_str(),
                n(*key_len).as_str(),
                n(*value_len).as_str(),
            ],
        ),
        Kind::UnknownChanged {
            type_value,
            from,
            to,
        } => fill(
            s.signer_p_unknown_changed,
            &[
                a,
                type_byte(*type_value).as_str(),
                n(*from).as_str(),
                n(*to).as_str(),
            ],
        ),
        Kind::ProprietaryAdded {
            prefix_len,
            subtype,
            value_len,
        } => fill(
            s.signer_p_proprietary_added,
            &[
                a,
                n(*prefix_len).as_str(),
                text!("{subtype}").as_str(),
                n(*value_len).as_str(),
            ],
        ),
        Kind::ProprietaryChanged {
            prefix_len,
            subtype,
            from,
            to,
        } => fill(
            s.signer_p_proprietary_changed,
            &[
                a,
                n(*prefix_len).as_str(),
                text!("{subtype}").as_str(),
                n(*from).as_str(),
                n(*to).as_str(),
            ],
        ),
        Kind::UnknownRemoved { type_value } => fill(
            s.signer_p_unknown_removed,
            &[a, type_byte(*type_value).as_str()],
        ),
        Kind::ProprietaryRemoved {
            prefix_len,
            subtype,
        } => fill(
            s.signer_p_proprietary_removed,
            &[a, n(*prefix_len).as_str(), text!("{subtype}").as_str()],
        ),
        Kind::UnaccountedBytes { count } => fill(s.signer_e_unaccounted, &[n(*count).as_str()]),
        Kind::Unnamed(x) => fill(s.signer_unnamed, &[a, field(s, *x)]),
    }
}

/// A line the report states that is no finding (`docs/SIGNER-CHECK.md` §6.8).
pub(crate) fn stated(s: &Strings, i: &Info) -> Text {
    match i {
        Info::NonceAdded { input, key } => Text::fill(
            s.signer_i_nonce_added,
            &[place(s, Where::Input(*input)).as_str(), key],
        ),
        Info::Finalized { input } => Text::fill(
            s.signer_i_finalized,
            &[place(s, Where::Input(*input)).as_str()],
        ),
        Info::FieldStated { at, field } => Text::fill(
            s.signer_m_added,
            &[place(s, *at).as_str(), stated_field(s, *field)],
        ),
    }
}

/// One difference of the comparison as a line, naming the two files sent and returned.
pub(crate) fn difference(s: &Strings, d: &Difference) -> Text {
    let fill = Text::fill;
    match d {
        Difference::Version { first, second } => fill(
            s.compare_version,
            &[text!("{first}").as_str(), text!("{second}").as_str()],
        ),
        Difference::Locktime { first, second } => fill(
            s.compare_locktime,
            &[lock(s, *first).as_str(), lock(s, *second).as_str()],
        ),
        Difference::PsbtVersion { first, second } => fill(
            s.compare_psbt_version,
            &[text!("{first}").as_str(), text!("{second}").as_str()],
        ),
        Difference::InputOnly { outpoint: o, side } => fill(
            match side {
                Which::First => s.compare_input_sent_only,
                Which::Second => s.compare_input_returned_only,
            },
            &[outpoint(o).as_str()],
        ),
        Difference::Sequence {
            outpoint: o,
            first,
            second,
        } => fill(
            s.compare_sequence,
            &[
                outpoint(o).as_str(),
                seq(s, *first).as_str(),
                seq(s, *second).as_str(),
            ],
        ),
        Difference::Spends {
            outpoint: o,
            first,
            second,
        } => fill(
            s.compare_spends,
            &[
                outpoint(o).as_str(),
                amount(s, *first).as_str(),
                amount(s, *second).as_str(),
            ],
        ),
        Difference::AmountStatedOnly { outpoint: o, side } => fill(
            match side {
                Which::First => s.compare_amount_sent_only,
                Which::Second => s.compare_amount_returned_only,
            },
            &[outpoint(o).as_str()],
        ),
        Difference::Signatures {
            outpoint: o,
            first,
            second,
        } => fill(
            s.compare_signatures,
            &[
                outpoint(o).as_str(),
                text!("{first}").as_str(),
                text!("{second}").as_str(),
            ],
        ),
        Difference::FinalOnly { outpoint: o, side } => fill(
            match side {
                Which::First => s.compare_final_sent_only,
                Which::Second => s.compare_final_returned_only,
            },
            &[outpoint(o).as_str()],
        ),
        Difference::OutputOnly {
            output,
            amount: a,
            side,
        } => naming(
            s,
            fill(
                match side {
                    Which::First => s.compare_output_sent_only,
                    Which::Second => s.compare_output_returned_only,
                },
                &[amount(s, *a).as_str()],
            ),
            output,
        ),
        Difference::OutputAmount {
            output,
            first,
            second,
        } => naming(
            s,
            fill(
                s.compare_output_amount,
                &[amount(s, *first).as_str(), amount(s, *second).as_str()],
            ),
            output,
        ),
        Difference::SpentTwice { outpoint: o, side } => fill(
            match side {
                Which::First => s.compare_spent_twice_sent,
                Which::Second => s.compare_spent_twice_returned,
            },
            &[outpoint(o).as_str()],
        ),
        Difference::YoursOnly { output, side } => naming(
            s,
            Text::of(match side {
                Which::First => s.compare_yours_sent_only,
                Which::Second => s.compare_yours_returned_only,
            }),
            output,
        ),
    }
}

/// The lines of the Differences section: one per difference, or "No differences".
pub(crate) fn differences(s: &Strings, d: &Differences) -> Vec<Text> {
    if d.list.is_empty() {
        vec![Text::of(s.compare_no_differences)]
    } else {
        d.list.iter().map(|x| difference(s, x)).collect()
    }
}

fn counted(
    s: &Strings,
    both: usize,
    first: usize,
    second: usize,
) -> Vec<(Option<&'static str>, Text)> {
    let mut v = vec![(
        None,
        Text::fill(s.compare_fact_in_both, &[n(both).as_str()]),
    )];
    if first > 0 {
        v.push((
            None,
            Text::fill(s.compare_fact_sent_only, &[n(first).as_str()]),
        ));
    }
    if second > 0 {
        v.push((
            None,
            Text::fill(s.compare_fact_returned_only, &[n(second).as_str()]),
        ));
    }
    v
}

/// The comparison's facts, where the check did not run on one unsigned transaction: the
/// transaction (one id where the two are one, else both), the fees, and the counts of inputs and
/// outputs (`docs/COMPARE.md` §2.7).
pub(crate) fn compare_facts(s: &Strings, d: &Differences) -> Vec<Fact> {
    let id = |t: faraday_bip::bitcoin::Txid| faraday_organisms::grouped(text!("{t}").as_str());
    let transaction = if d.same_transaction() {
        vec![(None, id(d.first_txid))]
    } else {
        vec![
            (Some(s.signer_sent), id(d.first_txid)),
            (Some(s.signer_returned), id(d.second_txid)),
        ]
    };
    let side = |f: &faraday_psbt::diff::Facts| {
        fee_value(
            s,
            match (f.fee, f.fee_rate_sat_vb) {
                (Some(fee), Some(r)) => Some((text!("{}", fee.to_sat()), f64::from(r))),
                _ => None,
            },
        )
    };
    let c = d.counts();
    vec![
        Fact {
            label: s.compare_fact_transaction,
            values: transaction,
        },
        Fact {
            label: s.compare_fact_fee,
            values: vec![
                (Some(s.signer_sent), side(&d.first)),
                (Some(s.signer_returned), side(&d.second)),
            ],
        },
        Fact {
            label: s.compare_fact_inputs,
            values: counted(s, c.inputs_both, c.inputs_first_only, c.inputs_second_only),
        },
        Fact {
            label: s.compare_fact_outputs,
            values: counted(
                s,
                c.outputs_both,
                c.outputs_first_only,
                c.outputs_second_only,
            ),
        },
    ]
}
