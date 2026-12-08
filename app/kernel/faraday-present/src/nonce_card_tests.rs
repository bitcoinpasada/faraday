//! The nonce check's card in words: what its headline and its summed-up rows say of signatures
//! the check could not check (`docs/FLOWS.md`, Nonce check).

use faraday_kernel::vaults::History;
use faraday_nonce_check::{NonceCheck, NonceRow};
use faraday_organisms::content::Block;
use faraday_psbt::verify::{NonceMode, Unchecked, Verdict};
use faraday_strings::EN;
use faraday_text::Text;

use crate::nonce_card::{SHOWN, Tone, card, headline};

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
    assert_eq!(
        words.as_str(),
        "Nonce check · 1 of 2 signatures not checked"
    );
    let all = check(vec![row(0, Verdict::Valid), row(1, Verdict::Valid)]);
    let (words, tone) = headline(&EN, &all);
    assert_eq!(tone, Tone::Good);
    assert!(
        words.as_str().contains("2 signatures valid"),
        "{}",
        words.as_str()
    );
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
    assert_eq!(fine.last().map(String::as_str), Some("2 more · none wrong"));
    rows[SHOWN + 1] = row(SHOWN + 1, Verdict::Unchecked(Unchecked::UnknownKey));
    let unchecked = lines(&check(rows));
    assert_eq!(unchecked.last().map(String::as_str), Some("2 more"));
    let mut unread = check((0..SHOWN + 2).map(|i| row(i, Verdict::Valid)).collect());
    unread.unread = 1;
    assert_eq!(lines(&unread).last().map(String::as_str), Some("2 more"));
}
