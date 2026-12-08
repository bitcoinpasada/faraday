//! The nonce check's card as blocks: the one wording of a check (`faraday_nonce_check`), which
//! Spend's Finish card and Decode's Nonce check page both show (`docs/FLOWS.md`, Nonce check and
//! Nonce history: "the same on Send it and on the Nonce check page"). The part holds the rules
//! and no words; this is where its findings become words, once.

use faraday_kernel::vaults::History;
use faraday_nonce_check::{Headline, NonceCheck, NonceRow, Rest, Unmatched};
use faraday_organisms::content::Block;
use faraday_organisms::{
    BODY_M, CautionModel, CautionSize, FlowText, Offered, Paint, Role, RowModel, Shown,
};
use faraday_psbt::verify::{NonceMode, Unchecked, Verdict};
use faraday_strings::Strings;
use faraday_text::Text;

/// The most signature rows a card lists; the rest are summed up in one line that never reads
/// "none wrong" for an input not known to be fine.
pub const SHOWN: usize = 12;

/// How a line of the card is toned.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    /// Sound: every signature valid and checked.
    Good,
    /// Not known: a signature not checked, records that do not read.
    Warning,
    /// Wrong: a signature wrong, a nonce used twice or used before.
    Error,
    /// A plain statement.
    Plain,
}

/// The check's headline in words, and its tone: good only when the check is sound, the error
/// tone when it is wrong, else the warning tone (an unchecked signature never reads valid). A
/// lookup per row.
#[must_use]
pub fn headline(s: &'static Strings, check: &NonceCheck) -> (Text, Tone) {
    let tone = if check.sound() {
        Tone::Good
    } else if check.wrong() {
        Tone::Error
    } else {
        Tone::Warning
    };
    let noun = |n: usize| {
        if n == 1 {
            s.nonce_check_signature
        } else {
            s.nonce_check_signatures
        }
    };
    let n = |v: usize| Text::num(v as u64);
    let words = match check.headline() {
        Headline::FieldsRefused => Text::of(s.nonce_check_fields_refused),
        Headline::WitnessWrong => Text::of(s.nonce_check_witness_wrong),
        Headline::Disagree(k) => Text::fill(s.nonce_disagree_head, &[n(k).as_str()]),
        Headline::Wrong => Text::of(s.nonce_check_nonce_check),
        Headline::Unread(k) => Text::fill(s.nonce_unread_head, &[n(k).as_str()]),
        Headline::ScriptNotRun => Text::of(s.nonce_check_script_not_run),
        Headline::NoSignatures => Text::of(s.nonce_check_no_signatures),
        Headline::Unchecked { unchecked, total } => Text::fill(
            s.nonce_unchecked_head,
            &[n(unchecked).as_str(), n(total).as_str(), noun(total)],
        ),
        Headline::Valid { total, here } => Text::fill(
            s.nonce_check_nonce_check_valid,
            &[n(total).as_str(), noun(total), n(here).as_str()],
        ),
    };
    (words, tone)
}

/// The line under the headline: one per key whose nonce was used before (error), then what the
/// history was compared against ("Not seen before …", or records that do not read, amber), none
/// with the history off or no vault open. A lookup per key found.
#[must_use]
pub fn history_lines(s: &'static Strings, check: &NonceCheck) -> Vec<(Text, Tone)> {
    let mut out: Vec<(Text, Tone)> = check
        .used_before
        .iter()
        .map(|u| {
            (
                Text::fill(
                    s.nonce_history_used,
                    &[u.name.as_str(), inputs(&u.inputs).as_str()],
                ),
                Tone::Error,
            )
        })
        .collect();
    match check.history {
        History::Off => {}
        History::Clean { .. } if !check.used_before.is_empty() => {}
        History::Clean { vaults } if vaults > 1 => out.push((
            Text::fill(
                s.nonce_history_clean_vaults,
                &[Text::num(vaults as u64).as_str()],
            ),
            Tone::Plain,
        )),
        History::Clean { .. } => out.push((Text::of(s.nonce_history_clean), Tone::Plain)),
        History::Unread { records, .. } => out.push((
            Text::fill(
                s.nonce_history_unread,
                &[Text::num(records as u64).as_str()],
            ),
            Tone::Warning,
        )),
    }
    out
}

/// A signature row's verdict and its tone. A lookup.
#[must_use]
pub fn row_verdict(s: &'static Strings, r: &NonceRow) -> (Text, Tone) {
    match (r.verdict, r.recomputed) {
        (Verdict::Invalid, _) => (Text::of(s.nonce_check_invalid), Tone::Error),
        (Verdict::Unchecked(_), _) if r.preimage => (Text::of(s.nonce_check_preimage), Tone::Plain),
        (Verdict::Unchecked(why), _) => (
            Text::fill(s.nonce_check_not_checked, &[unchecked_text(s, why)]),
            Tone::Warning,
        ),
        (Verdict::Valid, Some(Some(mode))) => (
            Text::fill(s.nonce_check_valid_nonce, &[mode_text(s, mode)]),
            Tone::Good,
        ),
        (Verdict::Valid, Some(None)) => (Text::of(s.nonce_check_wrong_nonce), Tone::Error),
        (Verdict::Valid, None) => (
            Text::of(match r.unmatched {
                Some(Unmatched::NoOrigin) => s.nonce_check_no_origin,
                Some(Unmatched::Finalized) => s.nonce_check_finalized_here,
                Some(Unmatched::NotRun) => s.nonce_check_script_not_run_key,
                None => s.nonce_check_valid_signed,
            }),
            Tone::Plain,
        ),
    }
}

/// Costs a pass over the rows, and a lookup per input in the warnings. The inputs to choose from (`docs/FLOWS.md`, Nonce
/// check): **All inputs**, then a row per input, every one listed and choosable (the page
/// scrolls): its number, how many signatures (`sigs`, one count per input, worked out with the
/// check), and the warning that names it (a nonce reused, its nonce used before, an input that
/// does not match), or else its verdict, the worst of its signatures', in its tone. The row of
/// `only` (All inputs with `None`) is chosen; `pick` is the press of each. `None` for a
/// transaction of one input, which has nothing to choose.
#[must_use]
pub fn input_list<A>(
    s: &'static Strings,
    check: &NonceCheck,
    sigs: &[usize],
    only: Option<usize>,
    pick: impl Fn(Option<usize>) -> A,
) -> Option<Block<'static, A>> {
    if sigs.len() < 2 {
        return None;
    }
    // Each input's worst signature, in one pass over the rows.
    let mut worst: Vec<Option<(Text, Tone)>> = sigs.iter().map(|_| None).collect();
    for r in &check.rows {
        if let Some(w) = worst.get_mut(r.input) {
            let v = row_verdict(s, r);
            if w.as_ref().is_none_or(|(_, t)| rank(v.1) > rank(*t)) {
                *w = Some(v);
            }
        }
    }
    let mut rows = vec![RowModel {
        headline: Shown::plain(s.nonce_pane_all),
        supporting: Shown::plain(""),
        trailing: None,
        offered: Offered::Yes(pick(None)),
        chosen: only.is_none(),
        whole: false,
        chevron: false,
    }];
    for (i, (&n, worst)) in sigs.iter().zip(worst).enumerate() {
        let count = match n {
            0 => Text::of(s.nonce_pane_no_signature),
            1 => Text::of(s.nonce_pane_one_signature),
            n => Text::fill(s.nonce_pane_signatures, &[Text::num(n as u64).as_str()]),
        };
        rows.push(RowModel {
            headline: Shown::made(Text::fill(
                s.nonce_check_input,
                &[Text::num(i as u64).as_str()],
            )),
            supporting: Shown::made(count),
            trailing: input_verdict(s, check, i, worst).map(|(words, tone)| {
                let role = match tone {
                    Tone::Error => Role::Error,
                    Tone::Warning => Role::Warning,
                    Tone::Good | Tone::Plain => Role::OnSurfaceVariant,
                };
                (Shown::made(words), Paint::Role(role, 255))
            }),
            offered: Offered::Yes(pick(Some(i))),
            chosen: only == Some(i),
            whole: false,
            chevron: false,
        });
    }
    Some(Block::Rows(rows))
}

/// A lookup per warning. What an input's row says of it: the warning that names it, in the
/// error tone, else `worst`, the worst of its signatures' verdicts; `None` with no signature (its
/// count says so).
fn input_verdict(
    s: &'static Strings,
    check: &NonceCheck,
    i: usize,
    worst: Option<(Text, Tone)>,
) -> Option<(Text, Tone)> {
    let warning = if check.mismatched.contains(&i) {
        Some(s.nonce_pane_mismatch)
    } else if check.reused.iter().any(|r| r.inputs.contains(&i)) {
        Some(s.nonce_pane_reused)
    } else if check.used_before.iter().any(|u| u.inputs.contains(&i)) {
        Some(s.nonce_pane_used_before)
    } else {
        None
    };
    match warning {
        Some(w) => Some((Text::of(w), Tone::Error)),
        None => worst,
    }
}

/// How bad a tone is, to find an input's worst signature.
fn rank(t: Tone) -> u8 {
    match t {
        Tone::Error => 3,
        Tone::Warning => 2,
        Tone::Plain => 1,
        Tone::Good => 0,
    }
}

/// Costs a pass over the rows. The card: the headline in its tone; a line per nonce used twice
/// in the transaction; the history's lines; a line per input whose final fields do not match
/// its output; then each signature of `only` (every input's with `None`) as a row, at most
/// [`SHOWN`], and one line for the rest, whose inputs read "not known" unless every one is
/// known (an unread, unrun or unchecked one never reads "none wrong").
#[must_use]
pub fn card<A>(
    s: &'static Strings,
    check: &NonceCheck,
    only: Option<usize>,
) -> Vec<Block<'static, A>> {
    let mut out = Vec::new();
    let (head, tone) = headline(s, check);
    out.push(line(head, tone));
    for reuse in &check.reused {
        out.push(line(
            Text::fill(
                s.nonce_check_one_nonce,
                &[reuse.name().as_str(), inputs(&reuse.inputs).as_str()],
            ),
            Tone::Error,
        ));
    }
    for (words, tone) in history_lines(s, check) {
        out.push(line(words, tone));
    }
    for input in check.mismatched.iter().take(SHOWN) {
        let words = if check.fields_refused.contains(input) {
            s.psbt_final_signature_refused
        } else {
            s.psbt_warn_witness_mismatch
        };
        out.push(line(
            Text::fill(words, &[Text::num(*input as u64).as_str()]),
            Tone::Error,
        ));
    }
    let rows: Vec<&NonceRow> = check
        .rows
        .iter()
        .filter(|r| only.is_none_or(|i| r.input == i))
        .collect();
    if only.is_some() && rows.is_empty() {
        out.push(line(Text::of(s.nonce_card_input_none), Tone::Plain));
    }
    let listed: Vec<RowModel<'static, A>> = rows
        .iter()
        .take(SHOWN)
        .map(|r| RowModel {
            headline: Shown::made(Text::fill(
                s.nonce_pane_line,
                &[
                    Text::fill(s.nonce_check_input, &[Text::num(r.input as u64).as_str()]).as_str(),
                    r.name.as_str(),
                ],
            )),
            supporting: Shown::made(row_verdict(s, r).0),
            trailing: None,
            offered: Offered::No,
            chosen: false,
            whole: false,
            chevron: false,
        })
        .collect();
    if !listed.is_empty() {
        out.push(Block::Rows(listed));
    }
    if rows.len() > SHOWN {
        let rest = &rows[SHOWN..];
        let (words, tone) = match check.rest(rest.iter().map(|r| r.input)) {
            Rest::Fine => (s.nonce_check_none_wrong, Tone::Plain),
            Rest::Wrong => (s.nonce_check_one_wrong, Tone::Error),
            Rest::Unknown => ("", Tone::Warning),
        };
        let more = Text::fill(
            s.nonce_check_more,
            &[Text::num(rest.len() as u64).as_str(), words],
        );
        out.push(line(Text::of(more.as_str().trim_end()), tone));
    }
    out
}

/// Why a file is not finished, as the check says it ([`why_not_finished`]); what a refusal
/// carries so it is worded here, once ([`not_finished_words`]).
#[derive(PartialEq, Eq, faraday_kernel::Public)]
pub enum NotFinished {
    /// Only final fields that fail the script.
    Fields,
    /// Only signing data that does not match its output.
    Witness,
    /// An input states an output its previous transaction does not.
    Disagree,
    /// A nonce was used before, on another transaction.
    UsedBefore,
    /// A signature is wrong, or a nonce repeats.
    Wrong,
    /// An output that cannot be read.
    Unread,
    /// A PSBT that wants more signatures: not a refusal.
    MoreWanted,
}

/// Why the file is not finished, in the order the check says it (`docs/FLOWS.md`, Nonce check):
/// only final fields that fail the script, only signing data that does not match its output, an
/// input stating an output its previous transaction does not, a nonce used before, a signature
/// wrong, an output that cannot be read; else, for a PSBT (`finished` false), more signatures
/// are wanted. `None` for a finished transaction nothing refuses. A lookup per row.
#[must_use]
pub fn why_not_finished(check: &NonceCheck, finished: bool) -> Option<NotFinished> {
    Some(
        if check.only_witness_wrong() && check.only_fields_refused() {
            NotFinished::Fields
        } else if check.only_witness_wrong() {
            NotFinished::Witness
        } else if check.disagree_first() {
            NotFinished::Disagree
        } else if !check.used_before.is_empty() && check.reused.is_empty() {
            NotFinished::UsedBefore
        } else if check.wrong() || check.held_back() {
            NotFinished::Wrong
        } else if check.refused(finished) {
            NotFinished::Unread
        } else if finished {
            return None;
        } else {
            NotFinished::MoreWanted
        },
    )
}

/// The words of why a file is not finished, and their tone: a refusal in the error tone, more
/// signatures wanted a neutral line.
#[must_use]
pub fn not_finished_words(s: &'static Strings, why: &NotFinished) -> (Text, Tone) {
    let words = match why {
        NotFinished::Fields => s.nonce_screen_refused_fields,
        NotFinished::Witness => s.nonce_screen_refused_witness,
        NotFinished::Disagree => s.nonce_screen_refused_disagree,
        NotFinished::UsedBefore => s.nonce_screen_refused_used,
        NotFinished::Wrong => s.nonce_screen_refused,
        NotFinished::Unread => s.nonce_screen_refused_unread,
        NotFinished::MoreWanted => return (Text::of(s.nonce_screen_more_wanted), Tone::Plain),
    };
    (Text::of(words), Tone::Error)
}

/// Why the file is not finished, in words and tone ([`why_not_finished`],
/// [`not_finished_words`]). `None` for a finished transaction nothing refuses. A lookup per row.
#[must_use]
pub fn not_finished(
    s: &'static Strings,
    check: &NonceCheck,
    finished: bool,
) -> Option<(Text, Tone)> {
    why_not_finished(check, finished).map(|why| not_finished_words(s, &why))
}

/// One line of the card in its tone, through the kit's toned lines.
pub fn line<A>(text: Text, tone: Tone) -> Block<'static, A> {
    let m = CautionModel {
        text: Shown::made(text),
        size: CautionSize::Label,
    };
    match tone {
        Tone::Good => Block::Good(m),
        Tone::Warning => Block::Caution(m),
        Tone::Error => Block::Lost(m),
        Tone::Plain => Block::Para(FlowText {
            runs: vec![(m.text, false)],
            role: BODY_M,
        }),
    }
}

/// Inputs as "0, 2".
fn inputs(list: &[usize]) -> Text {
    let names: Vec<Text> = list
        .iter()
        .map(|i| Text::of(Text::num(*i as u64).as_str()))
        .collect();
    Text::joined(&names, ", ")
}

fn unchecked_text(s: &'static Strings, why: Unchecked) -> &'static str {
    match why {
        Unchecked::NoPrevout => s.nonce_unchecked_no_prevout,
        Unchecked::UnsupportedScript => s.nonce_unchecked_script,
        Unchecked::UnknownKey => s.nonce_unchecked_no_key,
    }
}

fn mode_text(s: &'static Strings, m: NonceMode) -> &'static str {
    match m {
        NonceMode::LowR => s.nonce_mode_low_r,
        NonceMode::First => s.nonce_mode_first,
        NonceMode::Bip340 => s.nonce_mode_bip340,
    }
}
