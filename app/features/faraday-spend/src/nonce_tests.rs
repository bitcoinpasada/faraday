//! Spend's nonce check against the history (`docs/FLOWS.md`, Nonce history; F227): a nonce used
//! before holds the spend until it is closed, the line under the headline says what the history
//! was compared against, and the entries found are noted.

use faraday_app_test::TestView;
use faraday_kernel::shared::{AnyChange, Changed};
use faraday_kernel::vaults::{self, NonceEntry, Nonces};
use faraday_kernel::{CodeOf, Line, Notice, StepFlow, Worded};
use faraday_organisms::content::Block;
use faraday_port::bytes::Bytes;
use faraday_present::ShowFlow;
use faraday_strings::EN;
use faraday_testkit::{kits, spend};

use crate::finish_tests::{buttons, press};
use crate::{Out, Own, Press, Spend, Step};

/// The cosigned Savings spend offered with `tv`'s session, at Finish.
fn offered(tv: &TestView) -> Spend {
    let (_, cosigned) = spend().expect("the savings spend");
    let mut s = Spend::new();
    let _ = s.own(
        Own::Offer {
            name: faraday_port::Text::of("pay.psbt"),
            bytes: Bytes::new(cosigned),
        },
        &tv.ctx(),
    );
    let w = &mut s.open.as_mut().expect("opened").work;
    // Finish is reached with Review gone through.
    for step in w.steps.clone() {
        w.done[step.index()] = true;
    }
    w.mark_reviewed();
    w.open = Some(Step::Finish);
    s
}

/// The texts of Finish's card, and whether its gate lets the finished transaction out.
fn finish(s: &Spend, tv: &TestView) -> (Vec<String>, bool) {
    tv.showing(|view, show| {
        let mut texts = Vec::new();
        for block in ShowFlow::card(s, view, show).0 {
            match block {
                Block::Lost(m) | Block::Caution(m) | Block::Good(m) => {
                    texts.push(m.text.as_str().to_string());
                }
                Block::Para(p) => texts.extend(p.runs.iter().map(|(t, _)| t.as_str().to_string())),
                _ => {}
            }
        }
        // Whether the gate lets the finished transaction out (Make again, Write, Decode it).
        let offers = StepFlow::refuses(s, &Own::from(Press::TxToOutbox), view).is_none();
        (texts, offers)
    })
}

/// What the gate says of the finished transaction's press (Make again, and so Write and Decode
/// it), which a held spend does not draw: it has no finished transaction.
fn finish_refused(s: &Spend, tv: &TestView) -> Option<String> {
    tv.showing(|view, show| {
        StepFlow::refuses(s, &Own::from(Press::TxToOutbox), view).map(|why| match why.words(show) {
            Line::Fixed(t) => t.to_string(),
            Line::Filled(t) => t.as_str().to_string(),
        })
    })
}

/// The history moved: the spend hears of it with `tv`'s view.
fn history_moved(s: &mut Spend, tv: &TestView) -> faraday_kernel::FlowFx<Spend> {
    let moved = Changed::Vaults(vaults::Changed::Nonces);
    StepFlow::notice(s, &Notice::Shared(&moved), &tv.ctx())
}

/// The notes of the history a step asked for.
fn noted(fx: faraday_kernel::FlowFx<Spend>) -> Vec<vaults::NoteNonces> {
    faraday_app_test::seen(fx)
        .changes
        .into_iter()
        .filter_map(|c| match faraday_app_test::changed(c).0 {
            AnyChange::Vaults(vaults::Change::NoteNonces(n)) => Some(n),
            _ => None,
        })
        .collect()
}

/// The spend's entries, each over another message: what a vault holds when the same keys used
/// the same nonces on another transaction.
fn reused(s: &Spend) -> Vec<NonceEntry> {
    let check = &s
        .open()
        .expect("open")
        .work
        .nonce
        .as_ref()
        .expect("checked")
        .check;
    let entries = check.entries();
    assert!(
        !entries.is_empty(),
        "the Savings wallet proves its cosigner's keys"
    );
    entries
        .iter()
        .map(|e| NonceEntry { msg: [7; 32], ..*e })
        .collect()
}

/// Invariant: A signature whose key used its nonce before over another message, in an open vault's history, holds the spend: Finish says the key's nonce was used before and offers no finished transaction, its press refused as "Not finished: a nonce was used before" as the Nonce check page says it; the hold stays when the vault closes or the history is turned off, and when the session's keys change, until the spend is closed.
/// Regression: A spend held for nonce reuse was released by closing the vault, turning history off or opening another vault (main 432aaae12).
/// Owner: app
#[test]
fn a_nonce_used_before_holds_the_spend_until_it_is_closed() {
    let kit = kits()[0].clone();
    let clean = TestView::device()
        .with_loaded_wallet(kit.clone())
        .with_nonces(Nonces::of_entries(&[]));
    let mut s = offered(&clean);
    let (texts, offers) = finish(&s, &clean);
    assert!(
        texts.iter().any(|t| t == "Not seen before in this vault"),
        "{texts:?}"
    );
    assert!(offers, "a clean spend offers its finished transaction");
    assert!(!s.open().expect("open").work.spend.nonce_hold);

    let used = TestView::device()
        .with_loaded_wallet(kit.clone())
        .with_nonces(Nonces::of_entries(&reused(&s)));
    let _ = history_moved(&mut s, &used);
    let (texts, offers) = finish(&s, &used);
    assert!(
        texts
            .iter()
            .any(|t| t.contains("nonce used before, on another transaction")),
        "{texts:?}"
    );
    assert!(!offers);
    assert!(s.open().expect("open").work.spend.nonce_hold);
    assert_eq!(
        finish_refused(&s, &used).as_deref(),
        Some("Not finished: a nonce was used before")
    );

    // The vault closed, or the setting turned off: the history is off, the hold stays.
    let off = TestView::device().with_loaded_wallet(kit.clone());
    let _ = history_moved(&mut s, &off);
    let (texts, offers) = finish(&s, &off);
    assert!(
        texts.iter().any(|t| t.contains("nonce used before")),
        "{texts:?}"
    );
    assert!(!offers);
    assert!(s.open().expect("open").work.spend.nonce_hold);

    // Another vault, clean, and the session changed: the check is made again, the key stays.
    let mut other = TestView::device()
        .with_loaded_wallet(kit)
        .with_nonces(Nonces::of_entries(&[]));
    other.edit_session();
    let _ = history_moved(&mut s, &other);
    let (texts, offers) = finish(&s, &other);
    assert!(
        texts.iter().any(|t| t.contains("nonce used before")),
        "{texts:?}"
    );
    assert!(!offers);
    assert!(s.open().expect("open").work.spend.nonce_hold);
}

/// Invariant: The entries the spend's check found valid are noted in the history once, with a vault open and the history on, and again only when they change; with the history off nothing is noted, and a vault opened later gets them.
/// Regression: Spend never noted what it signed or collected, so a later spend reusing the nonce passed; or noted it at every refresh.
/// Owner: app
#[test]
fn a_spends_entries_are_noted_once_with_a_vault_open() {
    let kit = kits()[0].clone();
    let off = TestView::device().with_loaded_wallet(kit.clone());
    let (_, cosigned) = spend().expect("the savings spend");
    let mut s = Spend::new();
    let fx = s.own(
        Own::Offer {
            name: faraday_port::Text::of("pay.psbt"),
            bytes: Bytes::new(cosigned),
        },
        &off.ctx(),
    );
    assert!(noted(fx).is_empty(), "nothing is noted with no vault open");

    let on = TestView::device()
        .with_loaded_wallet(kit)
        .with_nonces(Nonces::of_entries(&[]));
    let notes = noted(history_moved(&mut s, &on));
    assert_eq!(notes.len(), 1);
    let check = &s
        .open()
        .expect("open")
        .work
        .nonce
        .as_ref()
        .expect("checked")
        .check;
    assert_eq!(notes[0].entries, check.entries());
    assert_eq!(notes[0].tx, check.tx);
    assert!(noted(history_moved(&mut s, &on)).is_empty(), "noted once");
}

/// Invariant: A part the nonce check holds gives no code: Collect draws Show as QR for a clean spend, and its press gives the PSBT for the next signer; with the same nonce in the vault's history it draws none, and each of the spend's code presses is refused.
/// Regression: A part held back from the Outbox and the stick was still read off the screen as a code (F227).
/// Owner: app
#[test]
fn a_part_held_back_gives_no_code() {
    let kit = kits()[0].clone();
    let clean = TestView::device()
        .with_loaded_wallet(kit.clone())
        .with_nonces(Nonces::of_entries(&[]));
    let mut s = offered(&clean);
    s.open.as_mut().expect("open").work.open = Some(Step::Collect);
    let fx = faraday_app_test::seen(press(&mut s, &clean, EN.show_as_qr, 0));
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Code(CodeOf::NextPsbt, _)]
    ));

    let used = TestView::device()
        .with_loaded_wallet(kit)
        .with_nonces(Nonces::of_entries(&reused(&s)));
    let _ = history_moved(&mut s, &used);
    assert!(s.open().expect("open").work.spend.nonce_hold);
    for step in [Step::Collect, Step::Finish] {
        s.open.as_mut().expect("open").work.open = Some(step);
        let drawn = buttons(&s, &used);
        assert!(
            !drawn.iter().any(|(l, _)| l == EN.show_as_qr),
            "none is drawn at {step:?}"
        );
    }
    for p in [Press::QrPart, Press::QrSigned, Press::QrTx] {
        let why = StepFlow::refuses(&s, &Own::from(p), &used.ctx().view);
        assert!(why.is_some(), "refused while held");
    }
}
