//! The fee bump result as words and as blocks (`docs/COMPARE.md` §3.4): the one wording of
//! `faraday_psbt::bump`, which Check a signer's Result and Sign a transaction's review both show
//! (`docs/SIGNER-CHECK.md` §11.5, `docs/COMPARE.md` §4.2), and the transaction words its lines
//! and the comparison's differences are made of. Each match is exhaustive, with no `_` arm, so a
//! line added to the crate fails to compile here until it has words. Made once with the result,
//! never while drawing.

use faraday_bip::bitcoin::{Amount, OutPoint, Sequence};
use faraday_organisms::content::Block;
use faraday_organisms::{ButtonModel, CautionModel, CautionSize, Offered, Shown, Style};
use faraday_psbt::Locktime;
use faraday_psbt::bump::{Bump, Fee, Line, Outcome};
use faraday_psbt::diff::{OutputRef, Which};
use faraday_strings::Strings;
use faraday_text::{Text, text};

/// An amount in BTC, as Decode words one.
#[must_use]
pub fn btc_text(s: &Strings, sats: u64) -> Text {
    Text::fill(s.decode_btc, &[faraday_organisms::btc(sats).as_str()])
}

/// What a sequence number says, as Decode words it.
#[must_use]
pub fn sequence_text(s: &Strings, n: u32) -> Text {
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

/// What a locktime says: none, a block height or a time.
#[must_use]
pub fn locktime_text(s: &Strings, n: u32) -> Text {
    match n {
        0 => Text::of(s.decode_0_none),
        n if n < 500_000_000 => {
            Text::fill(s.decode_block_height, &[Text::num(u64::from(n)).as_str()])
        }
        n => Text::fill(s.decode_unix_time, &[Text::num(u64::from(n)).as_str()]),
    }
}

/// A count.
#[must_use]
pub fn n(v: usize) -> Text {
    text!("{v}")
}

/// An outpoint: its transaction's short form and the output's number.
#[must_use]
pub fn outpoint(o: &OutPoint) -> Text {
    let id = faraday_organisms::short(text!("{}", o.txid).as_str());
    text!("{}:{}", id.as_str(), o.vout)
}

/// An amount in BTC.
#[must_use]
pub fn amount(s: &Strings, a: Amount) -> Text {
    btc_text(s, a.to_sat())
}

/// A sequence number's words.
#[must_use]
pub fn seq(s: &Strings, q: Sequence) -> Text {
    sequence_text(s, q.0)
}

/// A locktime's words.
#[must_use]
pub fn lock(s: &Strings, l: Locktime) -> Text {
    locktime_text(s, l.raw)
}

/// `line` and then the output it names: its whole address, or its script's length where it has
/// no address.
#[must_use]
pub fn naming(s: &Strings, line: Text, o: &OutputRef) -> Text {
    let what = if o.address.is_empty() {
        Text::fill(s.compare_script_bytes, &[n(o.script.len()).as_str()])
    } else {
        Text::of(o.address.as_str())
    };
    text!("{} {}", line.as_str(), what.as_str())
}

/// A fee rate in whole and tenths of sat/vB.
#[must_use]
pub fn rate(sat_vb: f64) -> Text {
    text!("{sat_vb:.1}")
}

/// A fee and its rate, or "Not known".
#[must_use]
pub fn fee_value(s: &Strings, fee: Option<(Text, f64)>) -> Text {
    match fee {
        Some((sat, r)) => Text::fill(s.compare_fee_value, &[sat.as_str(), rate(r).as_str()]),
        None => Text::of(s.compare_fee_not_known),
    }
}

/// A whole number of sat per 1,000 vB as sat/vB.
#[expect(
    clippy::cast_precision_loss,
    reason = "a fee rate shown to a tenth of a sat/vB"
)]
fn per_vb(sat_per_kvb: i64) -> f64 {
    sat_per_kvb as f64 / 1e3
}

/// A fact: a label over one value or several, each with its own label where there is more
/// than one.
pub struct Fact {
    /// The fact's label.
    pub label: &'static str,
    /// Its values, each with its own label where there is more than one.
    pub values: Vec<(Option<&'static str>, Text)>,
}

/// A fact as blocks: its label over its first value, each further value under it, a value with
/// its own label as "{label} · {value}".
pub fn fact_blocks<'s, A>(s: &Strings, f: &'s Fact, blocks: &mut Vec<Block<'s, A>>) {
    for (i, (sub, value)) in f.values.iter().enumerate() {
        let value = match sub {
            Some(sub) => Shown::made(Text::fill(s.signer_finding_line, &[sub, value.as_str()])),
            None => Shown::plain(value),
        };
        blocks.push(Block::Fact {
            label: Shown::plain(if i == 0 { f.label } else { "" }),
            value,
            mono: false,
        });
    }
}

/// A result's tone: `OK`, `WARN` or `ERR` (`docs/COMPARE.md` §3.4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    /// Only the fee is raised.
    Ok,
    /// Cannot tell.
    Warn,
    /// More than the fee changed.
    Err,
}

/// A fee bump result in words: its result line and tone, its lines in the rules' order, and its
/// facts.
pub struct Words {
    /// What the result came to.
    pub outcome: Outcome,
    /// The result line's tone.
    pub tone: Tone,
    /// The result line.
    pub result: Text,
    /// The lines, in the rules' order.
    pub lines: Vec<Text>,
    /// The facts under them.
    pub facts: Vec<Fact>,
}

fn tone(o: Outcome) -> Tone {
    match o {
        Outcome::OnlyFee => Tone::Ok,
        Outcome::MoreChanged => Tone::Err,
        Outcome::CannotTell => Tone::Warn,
    }
}

/// Check a signer's words for `b`: "Only the fee is raised" and its siblings.
#[must_use]
pub fn checked(s: &Strings, b: &Bump) -> Words {
    let result = Text::of(match b.result {
        Outcome::OnlyFee => s.bump_only_fee,
        Outcome::MoreChanged => s.bump_more_changed,
        Outcome::CannotTell => s.bump_cannot_tell,
    });
    words(s, b, result)
}

/// The review's words for `b`, its original the file `name`: "Only the fee is raised from
/// {name}" and its siblings.
#[must_use]
pub fn from_review(s: &Strings, b: &Bump, name: &str) -> Words {
    let result = Text::fill(
        match b.result {
            Outcome::OnlyFee => s.bump_only_fee_from,
            Outcome::MoreChanged => s.bump_more_changed_from,
            Outcome::CannotTell => s.bump_cannot_tell_from,
        },
        &[name],
    );
    words(s, b, result)
}

fn words(s: &Strings, b: &Bump, result: Text) -> Words {
    Words {
        outcome: b.result,
        tone: tone(b.result),
        result,
        lines: b.lines.iter().map(|l| line(s, l)).collect(),
        facts: bump_facts(s, b),
    }
}

/// One line of a fee bump's result.
#[must_use]
pub fn line(s: &Strings, l: &Line) -> Text {
    let fill = Text::fill;
    match l {
        Line::InputDropped(o) => fill(s.bump_input_dropped, &[outpoint(o).as_str()]),
        Line::InputAddedNotYours(o) => fill(s.bump_input_added, &[outpoint(o).as_str()]),
        Line::Sequence {
            outpoint: o,
            original,
            replacement,
        } => fill(
            s.bump_sequence,
            &[
                outpoint(o).as_str(),
                seq(s, *original).as_str(),
                seq(s, *replacement).as_str(),
            ],
        ),
        Line::Spends {
            outpoint: o,
            original,
            replacement,
        } => fill(
            s.bump_spends,
            &[
                outpoint(o).as_str(),
                amount(s, *original).as_str(),
                amount(s, *replacement).as_str(),
            ],
        ),
        Line::SpentTwice { outpoint: o, side } => fill(
            match side {
                Which::First => s.bump_spent_twice_original,
                Which::Second => s.bump_spent_twice_replacement,
            },
            &[outpoint(o).as_str()],
        ),
        Line::Version {
            original,
            replacement,
        } => fill(
            s.bump_version,
            &[
                text!("{original}").as_str(),
                text!("{replacement}").as_str(),
            ],
        ),
        Line::Locktime {
            original,
            replacement,
        } => fill(
            s.bump_locktime,
            &[lock(s, *original).as_str(), lock(s, *replacement).as_str()],
        ),
        Line::PaysOther {
            output,
            original,
            replacement,
        } => {
            let first = naming(
                s,
                fill(s.bump_pays_other, &[amount(s, *replacement).as_str()]),
                output,
            );
            text!(
                "{} {}",
                first.as_str(),
                fill(s.bump_pays_other_original, &[amount(s, *original).as_str()]).as_str()
            )
        }
        Line::NoLongerPays { output, original } => naming(
            s,
            fill(s.bump_no_longer_pays, &[amount(s, *original).as_str()]),
            output,
        ),
        Line::PaysNew {
            output,
            replacement,
        } => naming(
            s,
            fill(s.bump_pays_new, &[amount(s, *replacement).as_str()]),
            output,
        ),
        Line::Fee {
            original,
            replacement,
        } => fill(
            s.bump_fee,
            &[
                text!("{original}").as_str(),
                text!("{replacement}").as_str(),
            ],
        ),
        Line::FeeRate {
            original,
            replacement,
        } => fill(
            s.bump_fee_rate,
            &[
                rate(per_vb(*original)).as_str(),
                rate(per_vb(*replacement)).as_str(),
            ],
        ),
        Line::AmountNotStated(o) => fill(s.bump_amount_not_stated, &[outpoint(o).as_str()]),
        Line::ChangeNotLoaded { output, key } => naming(
            s,
            fill(s.bump_change_not_loaded, &[text!("{key}").as_str()]),
            output,
        ),
        Line::InputNotLoaded { outpoint: o, key } => fill(
            s.bump_input_not_loaded,
            &[outpoint(o).as_str(), text!("{key}").as_str()],
        ),
        Line::NotStatedYours(o) => naming(s, Text::of(s.bump_not_stated_yours), o),
    }
}

fn bump_fee(s: &Strings, f: Option<Fee>) -> Text {
    fee_value(s, f.map(|f| (text!("{}", f.sat), per_vb(f.sat_per_kvb))))
}

/// The facts under a fee bump's lines: the fees, the inputs added where the replacement adds
/// any, and whether the original signals replace-by-fee.
#[must_use]
pub fn bump_facts(s: &Strings, b: &Bump) -> Vec<Fact> {
    let mut facts = vec![Fact {
        label: s.compare_fact_fee,
        values: vec![
            (Some(s.bump_fact_original), bump_fee(s, b.original_fee)),
            (
                Some(s.bump_fact_replacement),
                bump_fee(s, b.replacement_fee),
            ),
        ],
    }];
    if b.added_inputs > 0 {
        facts.push(Fact {
            label: s.bump_fact_inputs_added,
            values: vec![(None, n(b.added_inputs))],
        });
    }
    facts.push(Fact {
        label: s.bump_fact_rbf,
        values: vec![(
            None,
            Text::of(if b.signalled {
                s.bump_signalled
            } else {
                s.bump_not_signalled
            }),
        )],
    });
    facts
}

/// A line in a tone: good, a warning, or an error.
fn toned<'s, A>(text: Shown<'s>, tone: Tone) -> Block<'s, A> {
    let line = CautionModel {
        text,
        size: CautionSize::Label,
    };
    match tone {
        Tone::Ok => Block::Good(line),
        Tone::Warn => Block::Caution(line),
        Tone::Err => Block::Lost(line),
    }
}

/// A result as blocks, in `docs/COMPARE.md` §3.4's order: the result line in its tone, its lines
/// in the same tone, its facts, then **Compare** where the host offers it (the review's).
pub fn blocks<'s, A>(
    s: &'static Strings,
    w: &'s Words,
    compare: Option<Offered<A>>,
    out: &mut Vec<Block<'s, A>>,
) {
    out.push(toned(Shown::plain(&w.result), w.tone));
    for l in &w.lines {
        out.push(toned(Shown::plain(l), w.tone));
    }
    for f in &w.facts {
        fact_blocks(s, f, out);
    }
    if let Some(offered) = compare {
        out.push(Block::Buttons(vec![ButtonModel {
            label: Shown::plain(s.compare_from_review),
            style: Style::Text,
            offered,
            chosen: false,
            icon: None,
        }]));
    }
}

/// The section's label, "Fee bump", over the results that follow it.
#[must_use]
pub fn heading<'s, A>(s: &'static Strings) -> Block<'s, A> {
    Block::Heading(Shown::plain(s.compare_fee_bump_label))
}
