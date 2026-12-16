//! Restore's first question, the Vault (F351 point 11): asked before Kind, as Make a new wallet
//! asks it, through the shared part `faraday_present::vault_first`. Every press is one the card
//! draws.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{FlowMsg, Line, Onward, StepFlow, route};
use faraday_organisms::content::Block;
use faraday_organisms::{Drawn, Offered};
use faraday_present::vault_first::{VaultFirst, VaultPress};
use faraday_present::{FlowPress, ShowFlow};
use faraday_testkit::test_seeds;
use faraday_text::secret::SecretText;

use super::{DESCRIPTION, opened};
use crate::{Out, Own, Press, Refusal, Restore, State, Step};

/// What the step's card draws: its headings and caution lines in order, and its buttons (label,
/// live or dimmed, press).
type Card = (Vec<String>, Vec<(String, &'static str, Press)>);

fn card_of(flow: &State, tv: &TestView) -> Card {
    tv.showing(|view, show| {
        let (mut lines, mut buttons) = (Vec::new(), Vec::new());
        for block in ShowFlow::card(flow.inner(), view, show).0 {
            match block {
                Block::Heading(h) => lines.push(h.as_str().to_owned()),
                Block::Caution(c) => lines.push(c.text.as_str().to_owned()),
                Block::Buttons(list) => {
                    for b in list {
                        let (how, p) = match b.offered {
                            Offered::Yes(FlowPress::Own(p)) => ("live", p),
                            Offered::Refused(FlowPress::Own(p), Drawn::Dimmed) => ("dimmed", p),
                            _ => continue,
                        };
                        buttons.push((b.label.as_str().to_owned(), how, p));
                    }
                }
                _ => {}
            }
        }
        (lines, buttons)
    })
}

/// The Vault row of Your choices as drawn, if it has an answer.
fn vault_row(flow: &State, tv: &TestView) -> Option<String> {
    let answer = StepFlow::answer(flow.inner(), Step::Vault)?;
    Some(tv.showing(
        |_, show| match ShowFlow::choice(flow.inner(), &answer, show).line {
            Line::Fixed(t) => t.to_owned(),
            Line::Filled(t) => t.as_str().to_owned(),
        },
    ))
}

/// A press the card draws live, sent as the drawn press is.
#[track_caller]
fn tap(flow: &mut State, tv: &TestView, p: Press) {
    let (_, buttons) = card_of(flow, tv);
    assert!(
        buttons.iter().any(|(_, how, b)| *b == p && *how == "live"),
        "the card draws the press live"
    );
    let _ = seen(route::<Restore>(
        flow,
        FlowMsg::Own(Own::from(p)),
        &tv.ctx(),
    ));
}

/// Invariant: Restore opens on the Vault question, "Use a vault you already have on a stick?", before Kind: Kind and Scan it wait for it; with nothing loaded, Open a vault on a stick asks the parent for Vaults and keeps the question, and No answers "Vault: None" and moves on to Kind, which alone is no work begun; Back from Kind returns to the question and Back from it leaves.
/// Regression: Restore opens on Kind, so a vault already on a stick is asked about only once seeds are loaded, when its stick can no longer be opened (F351 point 11).
/// Owner: app
#[test]
fn restore_asks_the_vault_first() {
    let e = &faraday_strings::EN;
    let tv = TestView::device();
    let mut flow = opened(&tv);
    assert_eq!(flow.inner().at, Step::Vault);
    assert_eq!(
        StepFlow::steps(flow.inner()).list.first(),
        Some(&Step::Vault)
    );
    assert!(vault_row(&flow, &tv).is_none(), "nothing is chosen yet");
    let cx = tv.ctx();
    for waits in [Own::Kind(0), Own::Scan] {
        assert!(
            StepFlow::refuses(flow.inner(), &waits, &cx.view).is_some(),
            "Kind waits for the Vault question"
        );
    }
    let (lines, buttons) = card_of(&flow, &tv);
    assert_eq!(
        lines.first().map(String::as_str),
        Some(e.vault_first_question)
    );
    assert!(
        buttons
            == vec![
                (
                    e.vault_first_on_stick.to_owned(),
                    "live",
                    Press::Vault(VaultPress::Stick)
                ),
                (
                    e.vault_first_no.to_owned(),
                    "live",
                    Press::Vault(VaultPress::No)
                ),
            ],
        "Open a vault on a stick and No live"
    );
    let stick = FlowMsg::Own(Own::Vault(VaultPress::Stick));
    let fx = seen(route::<Restore>(&mut flow, stick, &tv.ctx()));
    assert!(matches!(fx.outs.as_slice(), [Out::Vaults]));
    assert_eq!(flow.inner().at, Step::Vault, "the question stays");
    tap(&mut flow, &tv, Press::Vault(VaultPress::No));
    assert_eq!(flow.inner().at, Step::Kind);
    assert_eq!(vault_row(&flow, &tv).as_deref(), Some(e.vault_first_none));
    assert!(!StepFlow::begun(flow.inner()), "an answer alone is no work");
    let _ = seen(route::<Restore>(&mut flow, FlowMsg::Back, &tv.ctx()));
    assert_eq!(flow.inner().at, Step::Vault, "Back from Kind asks again");
    let left = seen(route::<Restore>(&mut flow, FlowMsg::Back, &tv.ctx()));
    assert!(matches!(left.outs.as_slice(), [Out::Leave(_)]));
}

/// Invariant: With a seed loaded, Open a vault on a stick keeps Restore on the Vault step and shows the warning that a vault already on a stick cannot be opened now; its answers are Continue without it, which answers "Vault: None" and moves on to Kind, and Lock and start again, drawn dimmed (not built); No is not offered under the warning, and Back from the warning returns to the question.
/// Regression: With a key in memory Restore offers to read a vault's stick, leaves the person no way past the question but Cancel, or Back from the warning leaves Restore (F351 point 10).
/// Owner: app
#[test]
fn with_a_seed_loaded_a_vault_on_a_stick_brings_the_warning() {
    let e = &faraday_strings::EN;
    let [a, ..] = test_seeds();
    let tv = TestView::device().with_key(a);
    let mut flow = opened(&tv);
    tap(&mut flow, &tv, Press::Vault(VaultPress::Stick));
    assert_eq!(flow.inner().at, Step::Vault);
    let (lines, buttons) = card_of(&flow, &tv);
    assert_eq!(
        lines,
        vec![
            e.vault_first_warning_head.to_owned(),
            e.vault_first_warning.to_owned()
        ]
    );
    assert!(
        buttons
            == vec![
                (
                    e.vault_first_without.to_owned(),
                    "live",
                    Press::Vault(VaultPress::Without)
                ),
                (
                    e.vault_first_lock_again.to_owned(),
                    "dimmed",
                    Press::Vault(VaultPress::LockAgain)
                ),
            ],
        "Continue without it live, Lock and start again dimmed"
    );
    assert!(StepFlow::refuses(flow.inner(), &Own::Vault(VaultPress::No), &tv.ctx().view).is_some());
    let _ = seen(route::<Restore>(&mut flow, FlowMsg::Back, &tv.ctx()));
    assert_eq!(flow.inner().at, Step::Vault, "Back stays on the question");
    assert_eq!(
        card_of(&flow, &tv).0.first().map(String::as_str),
        Some(e.vault_first_question)
    );
    tap(&mut flow, &tv, Press::Vault(VaultPress::Stick));
    tap(&mut flow, &tv, Press::Vault(VaultPress::Without));
    assert_eq!(flow.inner().at, Step::Kind);
    assert_eq!(vault_row(&flow, &tv).as_deref(), Some(e.vault_first_none));
}

/// Invariant: A Restore begun from a wallet's description (Home's scan, a file's Load the wallet) asks the Vault question first as every Restore does, the description kept; its answer goes on to Seeds with the description's slots, and an answer already given is not asked again; a wallet whose Vault question has no answer (a vault chosen that has since closed) is not made: Make the wallet is refused until the question is answered.
/// Regression: A description read first skipped the Vault question, so the wallet was made with no answer to where it is kept, or Make the wallet adds a wallet whose vault answer is gone (main 0e1315252).
/// Owner: app
#[test]
fn a_restore_begun_from_a_description_asks_the_vault_question_first() {
    let e = &faraday_strings::EN;
    let tv = TestView::device();
    let mut flow = opened(&tv);
    let _ = seen(route::<Restore>(
        &mut flow,
        FlowMsg::Own(Own::Described(SecretText::of(DESCRIPTION))),
        &tv.ctx(),
    ));
    assert_eq!(flow.inner().at, Step::Vault, "the question comes first");
    assert_eq!(
        card_of(&flow, &tv).0.first().map(String::as_str),
        Some(e.vault_first_question)
    );
    tap(&mut flow, &tv, Press::Vault(VaultPress::No));
    assert_eq!(
        flow.inner().at,
        Step::Seeds,
        "its answer goes on to the description's seeds"
    );
    assert_eq!(vault_row(&flow, &tv).as_deref(), Some(e.vault_first_none));
    // A description read after the answer is not asked again.
    let _ = seen(route::<Restore>(
        &mut flow,
        FlowMsg::Own(Own::Described(SecretText::of(DESCRIPTION))),
        &tv.ctx(),
    ));
    assert_eq!(flow.inner().at, Step::Seeds);
    assert_eq!(vault_row(&flow, &tv).as_deref(), Some(e.vault_first_none));
    let cx = tv.ctx();
    let mut r = Restore::new();
    let _ = StepFlow::own(&mut r, Own::Described(SecretText::of(DESCRIPTION)), &cx);
    assert!(matches!(
        StepFlow::forward(&mut r, &cx),
        Err(Refusal::VaultUnanswered)
    ));
    let _ = StepFlow::own(&mut r, Own::Vault(VaultPress::No), &cx);
    for _ in 0..3 {
        let _ = StepFlow::own(&mut r, Own::NotHere, &cx);
    }
    assert!(matches!(StepFlow::onward(&r, &cx.view), Onward::Ready));
    // The answer goes, as a vault chosen that closes takes it.
    r.vault = VaultFirst::new();
    assert!(matches!(
        StepFlow::onward(&r, &cx.view),
        Onward::Refused(Refusal::VaultUnanswered)
    ));
    assert!(matches!(
        StepFlow::forward(&mut r, &cx),
        Err(Refusal::VaultUnanswered)
    ));
}
