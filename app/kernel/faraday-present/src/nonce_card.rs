//! The nonce check's card as blocks: the one wording of a check (`faraday_nonce_check`), which
//! Spend's Finish card and Decode's Nonce check page both show (`docs/FLOWS.md`, Nonce check and
//! Nonce history: "the same on Send it and on the Nonce check page"). The part holds the rules
//! and no words; this is where its findings become words, once.

use faraday_kernel::vaults::History;
use faraday_nonce_check::{Headline, NonceCheck, NonceRow, Rest, Unmatched};
use faraday_organisms::content::Block;
use faraday_organisms::{BODY_M, CautionModel, CautionSize, FlowText, Offered, RowModel, Shown};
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

/// Why the file is not finished, in the order the check says it (`docs/FLOWS.md`, Nonce check):
/// only final fields that fail the script, only signing data that does not match its output, an
/// input stating an output its previous transaction does not, a nonce used before, a signature
/// wrong, an output that cannot be read; else, for a PSBT (`finished` false), more signatures
/// are wanted, a neutral line. `None` for a finished transaction nothing refuses. A lookup per
/// row.
#[must_use]
pub fn not_finished(
    s: &'static Strings,
    check: &NonceCheck,
    finished: bool,
) -> Option<(Text, Tone)> {
    let refused = |words: &'static str| Some((Text::of(words), Tone::Error));
    if check.only_witness_wrong() && check.only_fields_refused() {
        refused(s.nonce_screen_refused_fields)
    } else if check.only_witness_wrong() {
        refused(s.nonce_screen_refused_witness)
    } else if check.disagree_first() {
        refused(s.nonce_screen_refused_disagree)
    } else if !check.used_before.is_empty() && check.reused.is_empty() {
        refused(s.nonce_screen_refused_used)
    } else if check.wrong() || check.held_back() {
        refused(s.nonce_screen_refused)
    } else if check.refused(finished) {
        refused(s.nonce_screen_refused_unread)
    } else if finished {
        None
    } else {
        Some((Text::of(s.nonce_screen_more_wanted), Tone::Plain))
    }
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
