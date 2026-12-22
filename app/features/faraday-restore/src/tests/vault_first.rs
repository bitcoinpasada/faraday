//! Restore's first question, the Vault (F351 point 11): asked before Kind, as Make a new wallet
//! asks it, through the shared part `faraday_present::vault_first`. Every press is one the card
//! draws.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{Feature, FlowMsg, Line, Notice, Onward, StepFlow, route, vaults};
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_organisms::content::Block;
use faraday_organisms::{Drawn, Offered};
use faraday_present::vault_first::VaultPress;
use faraday_present::{FlowPress, ShowFlow};
use faraday_testkit::test_seeds;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use super::{DESCRIPTION, opened, say, scanned};
use crate::{Out, Own, Press, Restore, State, Step};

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

/// Invariant: With a seed loaded, Open a vault on a stick keeps Restore on the Vault step under its warning: Back returns to the question, and Continue without it answers "Vault: None" and moves on to Kind.
/// Regression: Back from the warning leaves Restore, or the person has no way past the question but Cancel (F351 point 10).
/// Owner: app
#[test]
fn back_from_the_vault_warning_returns_to_the_question() {
    let e = &faraday_strings::EN;
    let head = |flow: &State, tv: &TestView| card_of(flow, tv).0.remove(0);
    let [a, ..] = test_seeds();
    let tv = TestView::device().with_key(a);
    let mut flow = opened(&tv);
    tap(&mut flow, &tv, Press::Vault(VaultPress::Stick));
    assert_eq!(head(&flow, &tv), e.vault_first_warning_head);
    let back = seen(route::<Restore>(&mut flow, FlowMsg::Back, &tv.ctx()));
    assert!(back.outs.is_empty(), "Back stays in Restore");
    assert_eq!(head(&flow, &tv), e.vault_first_question);
    tap(&mut flow, &tv, Press::Vault(VaultPress::Stick));
    tap(&mut flow, &tv, Press::Vault(VaultPress::Without));
    assert_eq!(flow.inner().at, Step::Kind);
    assert_eq!(vault_row(&flow, &tv).as_deref(), Some(e.vault_first_none));
}

/// Invariant: A Restore begun from a wallet's description (Home's scan, a file's Load the wallet) asks the Vault question first as every Restore does, the description kept; its answer goes on to Seeds with the description's slots, and an answer already given is not asked again.
/// Regression: A description read first skipped the Vault question, so the wallet was made with no answer to where it is kept.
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
    // A piece of one goes on to Description, which counts its keys.
    let mut pieces = opened(&tv);
    let piece = SecretText::of(&super::share(&[0, 1]));
    let _ = say(&mut pieces, &tv, Own::Described(piece));
    tap(&mut pieces, &tv, Press::Vault(VaultPress::No));
    assert_eq!(pieces.inner().at, Step::Description);
    // A description read after the answer is not asked again.
    let _ = seen(route::<Restore>(
        &mut flow,
        FlowMsg::Own(Own::Described(SecretText::of(DESCRIPTION))),
        &tv.ctx(),
    ));
    assert_eq!(flow.inner().at, Step::Seeds);
    assert_eq!(vault_row(&flow, &tv).as_deref(), Some(e.vault_first_none));
}

/// The one open vault of a session, by the name the vaults' owner reads.
struct Family(OpenVaults, Text);

impl vaults::Read for Family {
    fn open(&self) -> &OpenVaults {
        &self.0
    }
    fn current(&self) -> Option<VaultId> {
        None
    }
    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }
    fn name_of(&self, _: VaultId) -> Option<&Text> {
        Some(&self.1)
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "A35: the vaults' owner opens a vault; the test opens one to choose it"
)]
fn family() -> (Family, VaultId) {
    use faraday_keys::job::StretchJob;
    use faraday_keys::vault::SEAL_RANDOM_LEN;
    // The stretch is the least a vault file takes: most of the test's third of a second.
    let c = faraday_app_test::test_compute();
    let cost = faraday_vault::Cost {
        memory_kib: 64 * 1024,
        passes: 3,
        lanes: faraday_vault::file::LANES,
    };
    let made = StretchJob::make(
        [7; 16],
        Text::of("t"),
        cost,
        SecretText::of("abc"),
        faraday_crypto::Zeroizing::new([9; SEAL_RANDOM_LEN]),
        None,
    )
    .run(c)
    .into_made()
    .unwrap_or_default();
    let mut store = OpenVaults::default();
    let Ok((id, _)) = store.adopt(StretchJob::open(made, SecretText::of("abc")).run(c)) else {
        panic!("the vault file opens")
    };
    (Family(store, Text::of("Family")), id)
}

/// Invariant: A vault chosen for the wallet that closes takes its answer with it: a wallet waiting on its confirmation sheet is not added, and Make the wallet asks the session for nothing until the question is answered again.
/// Regression: Make the wallet adds a wallet whose vault answer is gone (main 0e1315252).
/// Owner: app
#[test]
fn a_vault_that_closed_is_no_answer_to_make_the_wallet_with() {
    let (vaults, id) = family();
    let tv = TestView::device().with_vaults(Box::new(vaults));
    let mut flow = opened(&tv);
    let _ = say(&mut flow, &tv, Own::Vault(VaultPress::Open(id)));
    assert_eq!(vault_row(&flow, &tv).as_deref(), Some("Family"));
    let _ = scanned(&mut flow, &tv, DESCRIPTION);
    for _ in 0..3 {
        let _ = say(&mut flow, &tv, Own::NotHere);
    }
    let live = |flow: &State, tv: &TestView| {
        matches!(
            StepFlow::onward(flow.inner(), &tv.ctx().view),
            Onward::Ready
        )
    };
    assert!(live(&flow, &tv));
    super::stands::held_back(&mut flow, &tv);
    let sheet = |flow: &State, tv: &TestView| {
        tv.showing(|view, show| ShowFlow::confirm_line(flow.inner(), view, show).is_some())
    };
    assert!(sheet(&flow, &tv));
    let closed = TestView::device();
    let _ = <Restore as Feature>::notice(&mut flow, &Notice::Hide, &closed.ctx());
    assert!(!sheet(&flow, &closed), "the sheet went with the answer");
    assert!(!live(&flow, &closed));
    let refused = seen(route::<Restore>(&mut flow, FlowMsg::Forward, &closed.ctx()));
    assert!(refused.changes.is_empty());
}
