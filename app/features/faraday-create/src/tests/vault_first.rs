//! Make a new wallet's first question, the Vault (F351 point 10): asked before Kind, loaded keys
//! or not, through the shared part `faraday_present::vault_first`. Every press is one the card
//! draws.

use super::run::{Run, send};
use super::vault_key::shelf;
use super::*;
use faraday_kernel::{Carried, Feature, Line, Notice};
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_organisms::{Drawn, Offered};
use faraday_present::vault_first::VaultPress;

/// What the step's card draws: its headings and caution lines in order, its rows (name, press),
/// and its buttons (label, how drawn, press).
struct Card {
    lines: Vec<String>,
    rows: Vec<(String, Press)>,
    buttons: Vec<(String, &'static str, Press)>,
}

fn card_of(f: &MakeWallet, tv: &TestView, s: &Session) -> Card {
    let c = cx(tv, s);
    faraday_app_test::with_show(|show| {
        let mut card = Card {
            lines: Vec::new(),
            rows: Vec::new(),
            buttons: Vec::new(),
        };
        for block in f.card(&c.view, show).0 {
            match block {
                Block::Heading(h) => card.lines.push(h.as_str().to_string()),
                Block::Caution(m) => card.lines.push(m.text.as_str().to_string()),
                Block::Choose(choice) => {
                    for row in choice.rows {
                        if let FlowPress::Own(p) = row.press {
                            card.rows.push((row.name.as_str().to_string(), p));
                        }
                    }
                }
                Block::Buttons(list) => {
                    for b in list {
                        let (how, p) = match b.offered {
                            Offered::Yes(FlowPress::Own(p)) => ("live", p),
                            Offered::Refused(FlowPress::Own(p), Drawn::Dimmed) => ("dimmed", p),
                            _ => continue,
                        };
                        card.buttons.push((b.label.as_str().to_string(), how, p));
                    }
                }
                _ => {}
            }
        }
        card
    })
}

/// The Vault row of Your choices as drawn, if it has an answer.
fn vault_row(f: &MakeWallet) -> Option<String> {
    let answer = StepFlow::answer(f, Step::Vault)?;
    Some(faraday_app_test::with_show(
        |show| match ShowFlow::choice(f, &answer, show).line {
            Line::Fixed(t) => t.to_string(),
            Line::Filled(t) => t.as_str().to_string(),
        },
    ))
}

/// A press the card draws live, sent through the runner.
#[track_caller]
fn tap(run: &mut Run, tv: &TestView, s: &Session, p: Press) {
    let card = card_of(run.inner(), tv, s);
    assert!(
        card.rows.iter().any(|(_, r)| *r == p)
            || card
                .buttons
                .iter()
                .any(|(_, how, b)| *b == p && *how == "live"),
        "the card draws the press live"
    );
    let _ = send(run, &cx(tv, s), FlowPress::Own(p));
}

/// The open vaults a test gives the view, each read by the vault owner under a name.
struct Named(super::vault_key::Shelf, Vec<Text>);

impl faraday_kernel::vaults::Read for Named {
    fn open(&self) -> &OpenVaults {
        faraday_kernel::vaults::Read::open(&self.0)
    }
    fn current(&self) -> Option<VaultId> {
        None
    }
    fn edits(&self) -> Edits {
        Edits::NONE
    }
    fn name_of(&self, vault: VaultId) -> Option<&Text> {
        let at = faraday_kernel::vaults::Read::open(self)
            .ids()
            .position(|v| v == vault)?;
        self.1.get(at)
    }
}

/// Invariant: Make a new wallet opens on the Vault question, "Use a vault you already have on a stick?", before Kind: with nothing loaded, Open a vault on a stick asks the parent for Vaults and keeps the question, No answers "Vault: None" and moves on to Kind; Back from Kind returns to the question.
/// Regression: The flow opens on Kind with the vault left to a switch on the Keys card, so a vault already on a stick is asked about only once keys exist, when its stick can no longer be opened (F351 point 10).
/// Owner: app
#[test]
fn make_a_new_wallet_asks_the_vault_first() {
    let e = &faraday_strings::EN;
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    let mut run = <MakeWallet as Feature>::start(&mut Carried::empty(), &c).0;
    let f = run.inner();
    assert_eq!(f.at, Step::Vault);
    assert_eq!(StepFlow::steps(f).list.first(), Some(&Step::Vault));
    assert!(vault_row(f).is_none(), "nothing is chosen yet");
    assert!(
        refused(f, &c, Press::Kind(NewKind::NativeSegwit.index())).is_some(),
        "Kind waits for the Vault question"
    );
    let card = card_of(f, &tv, &s);
    assert_eq!(
        card.lines.first().map(String::as_str),
        Some(e.vault_first_question)
    );
    assert!(card.rows.is_empty(), "no vault is open");
    assert!(
        card.buttons
            == vec![
                (
                    e.vault_first_on_stick.to_string(),
                    "live",
                    Press::Vault(VaultPress::Stick)
                ),
                (
                    e.vault_first_no.to_string(),
                    "live",
                    Press::Vault(VaultPress::No)
                ),
            ],
        "Open a vault on a stick and No live"
    );
    let stick = FlowPress::Own(Press::Vault(VaultPress::Stick));
    let fx = send(&mut run, &c, stick);
    assert!(matches!(fx.outs.as_slice(), [Out::Vaults]));
    assert_eq!(run.inner().at, Step::Vault, "the question stays");
    tap(&mut run, &tv, &s, Press::Vault(VaultPress::No));
    let f = run.inner();
    assert_eq!(f.at, Step::Kind);
    assert_eq!(vault_row(f).as_deref(), Some(e.vault_first_none));
    let mut f = MakeWallet::past_vault();
    assert!(matches!(
        StepFlow::back(&mut f),
        faraday_kernel::Back::Stepped
    ));
    assert_eq!(f.at, Step::Vault);
}

/// Invariant: With keys loaded, Open a vault on a stick keeps the Vault step and shows the warning that a vault already on a stick cannot be opened now; its answers are Continue without it, which answers "Vault: None" and moves on to Kind, and Lock and start again, drawn dimmed (the lock and the flow resumed after it are not built); Back from the warning returns to the question.
/// Regression: With a key in memory the flow offers to read a vault's stick, or the person is left with no way past the question but Cancel, or Back from the warning leaves the flow (F351 point 10).
/// Owner: app
#[test]
fn with_keys_loaded_a_vault_on_a_stick_brings_the_warning() {
    let e = &faraday_strings::EN;
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let mut run = <MakeWallet as Feature>::start(&mut Carried::empty(), &c).0;
    tap(&mut run, &tv, &s, Press::Vault(VaultPress::Stick));
    assert_eq!(run.inner().at, Step::Vault);
    let card = card_of(run.inner(), &tv, &s);
    assert_eq!(
        card.lines,
        vec![
            e.vault_first_warning_head.to_string(),
            e.vault_first_warning.to_string()
        ]
    );
    assert!(
        card.buttons
            == vec![
                (
                    e.vault_first_without.to_string(),
                    "live",
                    Press::Vault(VaultPress::Without)
                ),
                (
                    e.vault_first_lock_again.to_string(),
                    "dimmed",
                    Press::Vault(VaultPress::LockAgain)
                ),
            ],
        "Continue without it live, Lock and start again dimmed"
    );
    assert!(refused(run.inner(), &c, Press::Vault(VaultPress::No)).is_some());
    // Back from the warning: the question again, still on the Vault step.
    let _ = send(&mut run, &c, FlowPress::Back);
    assert_eq!(run.inner().at, Step::Vault);
    assert_eq!(
        card_of(run.inner(), &tv, &s)
            .lines
            .first()
            .map(String::as_str),
        Some(e.vault_first_question)
    );
    tap(&mut run, &tv, &s, Press::Vault(VaultPress::Stick));
    tap(&mut run, &tv, &s, Press::Vault(VaultPress::Without));
    assert_eq!(run.inner().at, Step::Kind);
    assert_eq!(vault_row(run.inner()).as_deref(), Some(e.vault_first_none));
}

/// Invariant: Each vault already open in Faraday is an answer to the Vault question, drawn by its name; pressed, the Vault row reads that name and the flow moves on to Kind; once that vault closes the answer is gone and the wallet is not made until the question is answered again.
/// Regression: A vault already open cannot back the new wallet up without going through a stick, or the flow keeps naming a vault that has closed and its backup plan saves into nothing.
/// Owner: app
#[test]
fn an_open_vault_answers_the_vault_question_by_name() {
    let shelf = shelf();
    let id = faraday_kernel::vaults::Read::open(&shelf)
        .ids()
        .next()
        .expect("a vault is open");
    let tv = view().with_vaults(Box::new(Named(shelf, vec![Text::of("Family")])));
    let s = Session::of(&[0, 1]);
    let c = cx(&tv, &s);
    let mut run = <MakeWallet as Feature>::start(&mut Carried::empty(), &c).0;
    let card = card_of(run.inner(), &tv, &s);
    assert!(
        card.rows == vec![("Family".to_string(), Press::Vault(VaultPress::Open(id)))],
        "the open vault is an answer, by its name"
    );
    tap(&mut run, &tv, &s, Press::Vault(VaultPress::Open(id)));
    assert_eq!(run.inner().at, Step::Kind);
    assert_eq!(vault_row(run.inner()).as_deref(), Some("Family"));
    assert_eq!(run.inner().draft.vault.vault(), Some(id));
    // The vault closes: the next notice settles the flow, and the answer is gone.
    let mut f = MakeWallet::past_vault();
    f.draft.vault = run.inner().draft.vault.clone();
    multi_keys(&mut f, &c);
    here(&mut f, &c, 0, s.fp(0));
    here(&mut f, &c, 1, s.fp(1));
    let closed = view();
    let cc = cx(&closed, &s);
    let _ = StepFlow::notice(&mut f, &Notice::Hide, &cc);
    assert!(StepFlow::answer(&f, Step::Vault).is_none());
    assert!(matches!(
        forward(&mut f, &cc),
        Err(Refusal::VaultUnanswered)
    ));
}
