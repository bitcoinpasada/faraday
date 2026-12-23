//! The nonce check's card in words: what its headline and its summed-up rows say of signatures
//! the check could not check, and what choosing an input shows (`docs/FLOWS.md`, Nonce check).

use faraday_kernel::vaults::History;
use faraday_nonce_check::{NonceCheck, NonceRow, UsedBefore};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_psbt::SigKind;
use faraday_psbt::verify::{NonceMode, NonceReuse, Unchecked, Verdict};
use faraday_strings::EN;
use faraday_text::Text;

use crate::nonce_card::{SHOWN, Tone, card, headline, input_list, row_verdict};

fn row(input: usize, verdict: Verdict) -> NonceRow {
    NonceRow {
        input,
        name: Text::of("abcd1234"),
        verdict,
        preimage: false,
        recomputed: matches!(verdict, Verdict::Valid).then_some(Some(NonceMode::LowR)),
        unmatched: None,
        entry: None,
    }
}

fn check(rows: Vec<NonceRow>) -> NonceCheck {
    NonceCheck {
        rows,
        reused: Vec::new(),
        mismatched: Vec::new(),
        unread: 0,
        disagree: 0,
        not_evaluated: Vec::new(),
        fields_refused: Vec::new(),
        tx: [0; 32],
        partials: Vec::new(),
        used_before: Vec::new(),
        history: History::Off,
        history_gen: 0,
    }
}

/// The card's toned lines, in order.
fn lines(c: &NonceCheck) -> Vec<String> {
    card::<()>(&EN, c, None)
        .into_iter()
        .filter_map(|b| match b {
            Block::Lost(m) | Block::Caution(m) | Block::Good(m) => {
                Some(m.text.as_str().to_string())
            }
            Block::Para(p) => p.runs.first().map(|(t, _)| t.as_str().to_string()),
            _ => None,
        })
        .collect()
}

/// Invariant: A check with a signature it could not check never reads valid: its headline says how many were not checked, in the warning tone, and only a check whose every signature is valid and checked reads valid, in the good tone.
/// Regression: A signature that could not be checked still let the Nonce check headline read valid (main 091ca12fe).
/// Owner: app
#[test]
fn an_unchecked_signature_never_reads_valid() {
    let some = check(vec![
        row(0, Verdict::Valid),
        row(1, Verdict::Unchecked(Unchecked::NoPrevout)),
    ]);
    let (words, tone) = headline(&EN, &some);
    assert_eq!(tone, Tone::Warning);
    let not_checked = Text::fill(
        EN.nonce_unchecked_head,
        &["1", "2", EN.nonce_check_signatures],
    );
    assert_eq!(words.as_str(), not_checked.as_str());
    let all = check(vec![row(0, Verdict::Valid), row(1, Verdict::Valid)]);
    let (words, tone) = headline(&EN, &all);
    assert_eq!(tone, Tone::Good);
    let valid = Text::fill(
        EN.nonce_check_nonce_check_valid,
        &["2", EN.nonce_check_signatures, "2"],
    );
    assert_eq!(words.as_str(), valid.as_str());
}

/// Invariant: Past the rows a card lists, the line that sums up the rest reads "none wrong" only when every input of the rest is known to be fine: an unchecked signature, or an unread input anywhere, leaves it saying only how many more there are.
/// Regression: The row for an input past the twelfth and "N more" read an unread or unchecked input as fine (main c287628be).
/// Owner: app
#[test]
fn the_rows_past_the_listed_read_not_known_for_an_unchecked_input() {
    let mut rows: Vec<NonceRow> = (0..SHOWN + 2).map(|i| row(i, Verdict::Valid)).collect();
    let fine = lines(&check(
        (0..SHOWN + 2).map(|i| row(i, Verdict::Valid)).collect(),
    ));
    let more = |rest: &str| {
        let line = Text::fill(EN.nonce_check_more, &["2", rest]);
        Some(line.as_str().trim_end().to_string())
    };
    assert_eq!(fine.last().cloned(), more(EN.nonce_check_none_wrong));
    rows[SHOWN + 1] = row(SHOWN + 1, Verdict::Unchecked(Unchecked::UnknownKey));
    let unchecked = lines(&check(rows));
    assert_eq!(unchecked.last().cloned(), more(""));
    let mut unread = check((0..SHOWN + 2).map(|i| row(i, Verdict::Valid)).collect());
    unread.unread = 1;
    assert_eq!(lines(&unread).last().cloned(), more(""));
}

/// A check of three inputs: input 0 signed by `aaaa0000` and named by every warning (a nonce
/// reused, a nonce used before, its signing data not matching), input 1 signed by `bbbb1111`
/// alone, input 2 not signed.
fn two_signed_of_three() -> NonceCheck {
    let named = |input: usize, name: &str| NonceRow {
        name: Text::of(name),
        ..row(input, Verdict::Valid)
    };
    let mut c = check(vec![named(0, "aaaa0000"), named(1, "bbbb1111")]);
    c.reused = vec![NonceReuse {
        keys: Vec::new(),
        unread: Vec::new(),
        kind: SigKind::Ecdsa,
        nonce: Text::of("02ab"),
        inputs: vec![0],
    }];
    c.used_before = vec![UsedBefore {
        key: [1; 32],
        name: Text::of("cccc2222"),
        inputs: vec![0],
    }];
    c.mismatched = vec![0];
    c
}

/// Every text the card for `only` draws: its lines and its signature rows' headlines.
fn drawn(c: &NonceCheck, only: Option<usize>) -> Vec<String> {
    let mut out = Vec::new();
    for b in card::<()>(&EN, c, only) {
        match b {
            Block::Lost(m) | Block::Caution(m) | Block::Good(m) => {
                out.push(m.text.as_str().to_string());
            }
            Block::Para(p) => out.extend(p.runs.iter().map(|(t, _)| t.as_str().to_string())),
            Block::Rows(rows) => out.extend(rows.iter().map(|r| r.headline.as_str().to_string())),
            _ => {}
        }
    }
    out
}

/// Invariant: Choosing an input shows only that input's signatures, every warning of the transaction (a nonce reused, a nonce used before, an input that does not match) staying above them, and an input with no signature says so.
/// Regression: The Nonce check page's input rows chose nothing: every input's signatures stayed listed, or a warning on another input went with the choice (FLOWS, Nonce check).
/// Owner: app
#[test]
fn choosing_an_input_lists_its_signatures_under_every_warning() {
    let c = two_signed_of_three();
    let one = drawn(&c, Some(1));
    let has = |words: &str| one.iter().any(|t| t.contains(words));
    assert!(has("bbbb1111"), "{one:?}");
    assert!(
        !has("aaaa0000"),
        "input 0's signature is not listed: {one:?}"
    );
    let reused = c.reused[0].name();
    for warning in [
        Text::fill(EN.nonce_check_one_nonce, &[reused.as_str(), "0"]),
        Text::fill(EN.nonce_history_used, &["cccc2222", "0"]),
        Text::fill(EN.psbt_warn_witness_mismatch, &["0"]),
    ] {
        assert!(has(warning.as_str()), "{warning:?}: {one:?}");
    }
    assert!(!one.iter().any(|t| t == EN.nonce_card_input_none));
    let none = drawn(&c, Some(2));
    assert!(
        none.iter().any(|t| t == EN.nonce_card_input_none),
        "{none:?}"
    );
    assert!(
        !none
            .iter()
            .any(|t| t.contains("bbbb1111") || t.contains("aaaa0000"))
    );
    let all = drawn(&c, None);
    assert!(
        all.iter().any(|t| t.contains("aaaa0000")) && all.iter().any(|t| t.contains("bbbb1111"))
    );
}

/// Invariant: The inputs to choose from list All inputs and every input, past the card's listed count too, each choosable and saying how many signatures it has and its warning or else its verdict; the one chosen is marked.
/// Regression: Inputs past the twelfth could not be chosen, and an input with no warning showed no verdict (FLOWS, Nonce check).
/// Owner: app
#[test]
fn every_input_is_listed_with_its_verdict_or_warning() {
    let c = two_signed_of_three();
    let Some(Block::Rows(rows)) = input_list(&EN, &c, &[1, 1, 0], Some(1), |at| at) else {
        panic!("three inputs are listed");
    };
    assert_eq!(rows.len(), 4, "All inputs and a row per input");
    assert!(matches!(rows[0].offered, Offered::Yes(None)) && !rows[0].chosen);
    assert!(rows[2].chosen && matches!(rows[2].offered, Offered::Yes(Some(1))));
    let trailing = |i: usize| {
        rows[i + 1]
            .trailing
            .as_ref()
            .map(|(t, _)| t.as_str().to_string())
    };
    assert_eq!(trailing(0).as_deref(), Some(EN.nonce_pane_mismatch));
    let verdict = row_verdict(&EN, &c.rows[1]).0;
    assert_eq!(trailing(1).as_deref(), Some(verdict.as_str()));
    assert_eq!(rows[3].supporting.as_str(), EN.nonce_pane_no_signature);

    let many = check((0..SHOWN + 2).map(|i| row(i, Verdict::Valid)).collect());
    let Some(Block::Rows(rows)) = input_list(&EN, &many, &[1; SHOWN + 2], None, |at| at) else {
        panic!("the inputs are listed");
    };
    assert_eq!(rows.len(), SHOWN + 3);
    assert!(matches!(rows[SHOWN + 2].offered, Offered::Yes(Some(i)) if i == SHOWN + 1));
}
