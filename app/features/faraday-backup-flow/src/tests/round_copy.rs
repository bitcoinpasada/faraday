//! A wallet's **Copy the key** on the round after its lock (`docs/BACKUP-FLOW.md` §15.8): what the
//! vault owner is asked, and what the flow keeps of its answer.

use faraday_app_test::{TestView, changed, seen};
use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{self, Done as SessionDone, FileKind};
use faraday_kernel::shared::{AnyChange, Done};
use faraday_kernel::vaults::{self, CopyAsk, CopyStop, Name, Part, WalletCopied, WalletCopy};
use faraday_kernel::{ChangeReply, FlowMsg, StepFlow};
use faraday_plan::What;
use faraday_port::bytes::Bytes;
use faraday_text::Text;

use crate::kind::Step;
use crate::make::MakeWhy;
use crate::tests::plan_after_lock::{
    answers, change, past_the_lock, plan_of, vault_holding, with_a_second_vault,
};
use crate::{BackupFlow, KeepPress, Own};

type Reply = ChangeReply<FlowMsg<Step, Own>>;

/// The round past the lock whose Vault 1 is to take seed 2 as well, open and at the Make card.
fn at_the_copy() -> (BackupFlow, TestView) {
    let mut f = past_the_lock(|_| ());
    let (_, id) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
    let view = TestView::device()
        .with_selftest_passed()
        .with_key(faraday_testkit::test_seeds()[0])
        .with_inbox_file("wallet.txt", FileKind::Wallet);
    let holds = vec![What::Seed(0), What::Seed(1), What::Wallet];
    let to = answers(vault_holding(holds));
    let _ = f.own(plan_of(to), &view.ctx());
    f.live.opened.push(([9; 32], id));
    assert_eq!(f.step, Step::Vaults);
    assert!(f.forward(&view.ctx()).is_ok(), "every vault is open");
    assert_eq!(f.step, Step::Make);
    (f, view)
}

/// The one change `fx` asks for.
fn asked(fx: faraday_kernel::FlowFx<BackupFlow>) -> (AnyChange, Reply) {
    changed(seen(fx).changes.remove(0))
}

fn copy_of(change: AnyChange) -> Box<WalletCopy> {
    match change {
        AnyChange::Vaults(vaults::Change::WalletCopy(ask)) => ask,
        _ => panic!("a wallet's copy is asked"),
    }
}

fn answer(
    f: &mut BackupFlow,
    view: &TestView,
    reply: Reply,
    done: Result<WalletCopied, CopyStop>,
) -> faraday_kernel::FlowFx<BackupFlow> {
    let done = Done::Vaults(vaults::Done::WalletCopy(done));
    let FlowMsg::Own(m) = reply(done).0 else {
        panic!("the flow's own answer")
    };
    f.own(m, &view.ctx())
}

/// Invariant: Copy the key asks for every vault the round fills, and once they are filled the flow goes on to its lock with what each held before the backup first wrote there.
/// Regression: The Make card of a wallet's round only waited, so a vault added after the lock could never be filled.
/// Owner: app
#[test]
fn a_wallets_copy_fills_the_round_and_goes_on_to_the_lock() {
    let (mut f, view) = at_the_copy();
    let part = f.wallet.as_mut().expect("a wallet's flow");
    part.marks.phrased = vec![1];
    let (change, reply) = asked(f.forward(&view.ctx()).expect("Copy the key goes"));
    let ask = copy_of(change);
    assert_eq!(
        ask.phrased,
        [1],
        "the passphrase checked on paper before the lock"
    );
    assert_eq!(ask.vaults.len(), 1);
    assert!(ask.vaults[0].added && ask.vaults[0].id == [9; 32]);
    let first = Name::key("9a6a2580", false).to_text();
    let copied = WalletCopied {
        before: vec![([9; 32], vec![first])],
        others: vec![([9; 32], vec![Text::of("*")])],
        shares: Vec::new(),
    };
    let _ = answer(&mut f, &view, reply, Ok(copied));
    assert_eq!((f.step, f.adding), (Step::Lock, false));
    assert_eq!(f.made_in, vec![0]);
    let part = f.wallet.as_ref().expect("a wallet's flow");
    // The handover said it held nothing: what the backup put there since is not the person's.
    assert_eq!(part.before, vec![([9; 32], Vec::new())]);
    assert_eq!(part.others, vec![([9; 32], vec![Text::of("*")])]);
    let marks = part.sealed.iter().find(|(v, _)| *v == 0);
    assert!(marks.is_some_and(|(_, m)| m.contains(&0) && m.contains(&1)));
}

/// Invariant: What the person moves into a vault the backup keeps a list for joins what that vault held before the backup, once, and the copy is asked with it; a move into another vault changes nothing.
/// Regression: The list stood as it was at Lock and write, so the copy took a key the person had moved in for the backup's own and took it out.
/// Owner: app
#[test]
fn what_is_moved_into_a_vault_of_the_backup_is_the_persons() {
    let (mut f, view) = at_the_copy();
    let name = Name::key("9a6a2580", false).to_text();
    for (salt, held) in [([8; 32], 0), ([9; 32], 1), ([9; 32], 1)] {
        f.moved_in(salt, &name);
        let part = f.wallet.as_ref().expect("a wallet's flow");
        assert_eq!(part.before.len(), 1);
        assert_eq!(part.before[0].1.len(), held);
    }
    let (change, _) = asked(f.forward(&view.ctx()).expect("Copy the key goes"));
    assert_eq!(copy_of(change).before, vec![([9; 32], vec![name])]);
}

/// Invariant: A copy that stops changes nothing of the backup: the flow stays at Copy the key, says why, and the press may be made again.
/// Regression: The vault read as filled though nothing was written in it, or the press stayed refused as under way.
/// Owner: app
#[test]
fn a_copy_that_stops_may_be_pressed_again() {
    let (mut f, view) = at_the_copy();
    let (_, reply) = asked(f.forward(&view.ctx()).expect("Copy the key goes"));
    let _ = answer(&mut f, &view, reply, Err(CopyStop::OnPaper(1)));
    assert_eq!((f.step, f.adding), (Step::Make, true));
    assert!(f.made_in.is_empty());
    let why = f.live.make_why.as_ref();
    assert!(matches!(why, Some(MakeWhy::Copy(s)) if **s == CopyStop::OnPaper(1)));
    assert!(f.forward(&view.ctx()).is_ok());
}

/// Invariant: A description no vault holds is looked for in the wallet files of Files, and the copy is asked again with them; one that is there neither stops it, once.
/// Regression: A description the backup kept as a file alone could not be put into a vault after the lock, or the copy asked for it without end.
/// Owner: app
#[test]
fn a_description_kept_in_files_alone_goes_with_the_copy() {
    let (mut f, view) = at_the_copy();
    let (_, reply) = asked(f.forward(&view.ctx()).expect("Copy the key goes"));
    let fx = answer(&mut f, &view, reply, Err(CopyStop::NoDescription));
    let (change, reply) = asked(fx);
    let read = matches!(change, AnyChange::Session(session::Change::ReadFile(_)));
    assert!(read, "the wallet file is read");
    let bytes = Bytes::new(b"wsh(...)".to_vec());
    let done = Done::Session(SessionDone::ReadFile(Ok(bytes)));
    let FlowMsg::Own(m) = reply(done).0 else {
        panic!("the flow's own answer")
    };
    let (change, reply) = asked(f.own(m, &view.ctx()));
    assert_eq!(copy_of(change).descriptions, vec![Text::of("wsh(...)")]);
    let fx = answer(&mut f, &view, reply, Err(CopyStop::NoDescription));
    assert!(seen(fx).changes.is_empty());
    assert!(f.live.make_why.is_some() && f.live.asked.is_none());
}

/// Invariant: A seed with a codex32 set is asked about before the copy writes it, and the copy is sent again with what the person left out; Cancel copies nothing.
/// Regression: The copy stopped at the question with no way to answer it, or wrote the set into the vault unasked.
/// Owner: app
#[test]
fn a_seeds_set_is_asked_about_and_the_answer_goes_with_the_copy() {
    let fp = Fingerprint([0xb2, 0xe3, 0x5a, 0x7d]);
    let field = faraday_vault::records::field::KEY_CODEX32;
    let asks = || {
        Err(CopyStop::Asks(vec![CopyAsk {
            fingerprint: fp,
            label: Text::of("Savings"),
            fields: vec![field],
        }]))
    };
    let (mut f, view) = at_the_copy();
    let (_, reply) = asked(f.forward(&view.ctx()).expect("Copy the key goes"));
    let fx = answer(&mut f, &view, reply, asks());
    assert!(seen(fx).changes.is_empty() && f.live.keeping.len() == 1);
    let fx = f.own(Own::Keep(KeepPress::Cancel), &view.ctx());
    assert!(seen(fx).changes.is_empty() && f.live.keeping.is_empty());
    let (change, reply) = asked(f.forward(&view.ctx()).expect("it goes again"));
    assert!(copy_of(change).asked.is_empty());
    let _ = answer(&mut f, &view, reply, asks());
    let _ = f.own(Own::Keep(KeepPress::Tick(0, 0)), &view.ctx());
    let (change, _) = asked(f.own(Own::Keep(KeepPress::Save), &view.ctx()));
    assert_eq!(copy_of(change).asked, vec![(fp, vec![field])]);
}

/// Invariant: The copy that goes on by itself, its question answered or the string it lacked kept, is refused for a stick in, as its button is; pressed once the stick is out it takes the answer given.
/// Regression: Both went to the vault owner without asking what refuses the button, so secrets were copied with a stick in.
/// Owner: app
#[test]
fn a_copy_that_goes_on_by_itself_waits_for_the_stick_to_be_out() {
    let fp = Fingerprint([0xb2, 0xe3, 0x5a, 0x7d]);
    let field = faraday_vault::records::field::KEY_CODEX32;
    let (mut f, view) = at_the_copy();
    let stick_in = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let (_, reply) = asked(f.forward(&view.ctx()).expect("Copy the key goes"));
    let asks = CopyStop::Asks(vec![CopyAsk {
        fingerprint: fp,
        label: Text::of("Savings"),
        fields: vec![field],
    }]);
    let _ = answer(&mut f, &view, reply, Err(asks));
    let _ = f.own(Own::Keep(KeepPress::Tick(0, 0)), &view.ctx());
    for on in [Own::Keep(KeepPress::Save), Own::StringKept] {
        let fx = seen(f.own(on, &stick_in.ctx()));
        assert!(fx.changes.is_empty() && fx.notes.len() == 1);
        let string = CopyStop::NotHere(Part::String(0, 24));
        f.live.make_why = Some(MakeWhy::Copy(Box::new(string)));
    }
    let (change, _) = asked(f.forward(&view.ctx()).expect("the stick is out"));
    assert_eq!(copy_of(change).asked, vec![(fp, vec![field])]);
}

/// Where Add a key is opened from the card on which the copy stopped as `why`.
fn typed_back(f: &mut BackupFlow, view: &TestView, why: CopyStop) -> Option<crate::Out> {
    let (_, reply) = asked(f.forward(&view.ctx()).expect("Copy the key goes"));
    let _ = answer(f, view, reply, Err(why));
    let mut outs = seen(f.own(Own::FromCopy, &view.ctx())).outs;
    outs.pop()
}

/// Invariant: A copy that stops for a seed kept only on paper opens Add a key to type it back, one that stops for a codex32 string of a key not loaded opens it on the codex32 form, and one that stops for anything else offers no such way.
/// Regression: The card named what was missing and gave no way to it.
/// Owner: app
#[test]
fn what_the_copy_lacks_is_typed_back_from_its_copy() {
    use crate::Out;
    let codex32 = faraday_forms::Form::Codex32.code();
    let (mut f, view) = at_the_copy();
    let paper = typed_back(&mut f, &view, CopyStop::OnPaper(1));
    assert!(matches!(paper, Some(Out::AddKey(None))));
    let string = typed_back(&mut f, &view, CopyStop::NotHere(Part::String(0, 24)));
    assert!(matches!(string, Some(Out::AddKey(Some(form))) if form == codex32));
    assert!(typed_back(&mut f, &view, CopyStop::Locked(0)).is_none());
}

/// Invariant: Where the key of the codex32 string the copy lacks is loaded, Add a key is opened for that string alone, as the plan has its set, and once it is kept the copy is asked for again.
/// Regression: Add a key opened for a whole set, which it refused as a key loaded already, and the copy stopped for the same string for ever.
/// Owner: app
#[test]
fn a_string_of_a_key_loaded_is_asked_for_alone_and_the_copy_goes_on() {
    let (mut f, view) = at_the_copy();
    let key = view
        .ctx()
        .view
        .session
        .keys()
        .info(0)
        .map(|k| k.fingerprint);
    let key = key.expect("a key");
    let part = f.wallet.as_mut().expect("a wallet's flow");
    part.shape.seeds[0].name = faraday_keys::fp_text(key);
    let mut plan = part.answers().expect("a plan");
    plan.codex32 = vec![faraday_plan::codex32::C32 {
        seed: 0,
        k: 2,
        length: 48,
        indices: vec![29, 24, 13],
        identifier: *b"name",
        unknown: 0,
    }];
    part.answers = plan.to_text();
    let stop = CopyStop::NotHere(Part::String(0, 13));
    let Some(crate::Out::TypeString(w)) = typed_back(&mut f, &view, stop) else {
        panic!("the string is asked for alone")
    };
    let letter = |j: usize| faraday_plan::codex32::CHARSET[j];
    assert_eq!((w.key, w.threshold, w.length), (key, 2, 48));
    assert_eq!((w.identifier.as_str(), w.index), ("name", letter(13)));
    assert_eq!(w.indices, [29, 24, 13].map(letter));
    let (change, _) = asked(f.own(Own::StringKept, &view.ctx()));
    assert_eq!(copy_of(change).vaults.len(), 1);
}

/// Invariant: A string kept with its key sends on the copy that stopped for one, and no other flow's copy that stands at its Make card.
/// Regression: Another backup's round at its Make card had its Copy the key pressed by a string kept for this one.
/// Owner: app
#[test]
fn a_string_kept_sends_on_the_copy_that_waits_for_one() {
    let (mut f, view) = at_the_copy();
    let fx = seen(f.own(Own::StringKept, &view.ctx()));
    assert!(fx.changes.is_empty() && fx.notes.is_empty());
}

/// Invariant: A vault the copy filled is sealed by a lock and by nothing else: a vault added to the plan and taken off again leaves the flow at its lock.
/// Regression: The filled vault counted as sealed, so the flow went to its writes with nothing locked, and the stick was refused for a vault that lacked nothing.
/// Owner: app
#[test]
fn a_vault_filled_and_not_locked_leaves_the_flow_at_its_lock() {
    let (mut f, view) = at_the_copy();
    let (_, reply) = asked(f.forward(&view.ctx()).expect("Copy the key goes"));
    let copied = WalletCopied {
        before: Vec::new(),
        others: Vec::new(),
        shares: Vec::new(),
    };
    let _ = answer(&mut f, &view, reply, Ok(copied));
    assert_eq!(f.step, Step::Lock);
    let filled = vault_holding(vec![What::Seed(0), What::Seed(1), What::Wallet]);
    let mut two = filled.clone();
    two.extend(with_a_second_vault().split_off(filled.len()));
    assert!(change(&mut f, two).is_empty());
    assert_eq!((f.step, f.adding), (Step::Vaults, true));
    assert!(change(&mut f, filled).is_empty());
    assert_eq!((f.step, f.adding), (Step::Lock, false));
}
