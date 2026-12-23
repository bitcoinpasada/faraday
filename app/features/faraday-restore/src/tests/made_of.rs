//! What a wallet is made of: what a change of kind, account or answer drops, the counts, the
//! account sheet of a Coldcard export, and what Check marks.

use faraday_app_test::{Seen, TestView, changed, seen};
use faraday_kernel::shared::{AnyChange, Done as Reply};
use faraday_kernel::{FileId, FlowMsg, StepFlow, WalletId, route, session};
use faraday_port::bytes::Bytes;
use faraday_present::account::Account;
use faraday_testkit::test_seeds;

use super::{
    KEY, at_seeds, drawn, noted, opened, press, refusals, row_heads, say, scanned, share, started,
    without_description,
};
use crate::{Answer, Count, Kind, Msg, Out, Own, Restore, State, Step, Then};

fn forward(flow: &mut State, tv: &TestView) -> Seen<Msg, Out> {
    seen(route::<Restore>(flow, FlowMsg::Forward, &tv.ctx()))
}

fn open(flow: &mut State, tv: &TestView, step: Step) {
    let _ = seen(route::<Restore>(flow, FlowMsg::Open(step), &tv.ctx()));
    assert_eq!(flow.inner().at, step);
}

/// Gives the session's answer to the first change of `fx`, and what the flow did with it.
#[track_caller]
fn reply(
    flow: &mut State,
    tv: &TestView,
    fx: &mut Seen<Msg, Out>,
    given: session::Done,
) -> (AnyChange, Seen<Msg, Out>) {
    let (change, reply) = changed(fx.changes.remove(0));
    let (msg, _) = reply(Reply::Session(given));
    (change, seen(route::<Restore>(flow, msg, &tv.ctx())))
}

/// Invariant: A cosigner's key stands only at the kind, the path and the account it was taken for, and only while the wallet is made of the seeds alone as they are chosen: another kind, another account, or "I do not have it" pressed again empties its slot.
/// Regression: A key taken for one script or account stays in a wallet of another, so the wallet made is not the one that was backed up.
/// Owner: app
#[test]
fn a_cosigners_key_goes_with_what_it_was_taken_for() {
    let tv = TestView::device();
    let nested = |flow: &mut State| {
        open(flow, &tv, Step::Kind);
        let _ = say(flow, &tv, Own::Kind(5));
    };
    let account = |flow: &mut State| {
        open(flow, &tv, Step::Quorum);
        let _ = say(flow, &tv, Own::Account(Some(Count::More)));
    };
    let again = |flow: &mut State| {
        open(flow, &tv, Step::Description);
        let _ = say(flow, &tv, Own::Seeds);
    };
    let changes: [&dyn Fn(&mut State); 3] = [&nested, &account, &again];
    for change in changes {
        let mut flow = without_description(&tv, Kind::Multi);
        let _ = scanned(&mut flow, &tv, &format!("[9a6a2580/48h/0h/0h/2h]{KEY}"));
        assert_eq!(row_heads(&flow, &tv).len(), 1);
        change(&mut flow);
        assert!(row_heads(&flow, &tv).is_empty());
    }
}

/// Invariant: A kind chosen starts from its own path with no description: the custom path of the kind before and the pieces of a description in hand go.
/// Regression: The wallet of one kind is made at the path typed for another, or Description still counts the keys of a wallet given up.
/// Owner: app
#[test]
fn another_kind_drops_the_custom_path_and_the_pieces() {
    let tv = TestView::device();
    let mut flow = at_seeds(&tv);
    let _ = say(&mut flow, &tv, Own::CustomPath);
    let _ = press(&mut flow, &tv, "Use this path", 0);
    let fill = faraday_text::secret::SecretText::of("m/1'/2'/7'");
    let _ = say(&mut flow, &tv, Own::CustomPath);
    let _ = say(
        &mut flow,
        &tv,
        Own::Field(faraday_text_field::Msg::Fill(fill)),
    );
    let _ = press(&mut flow, &tv, "Use this path", 0);
    let account = |flow: &State| match StepFlow::answer(flow.inner(), Step::Seeds) {
        Some(Answer::FilledAt { account, .. }) => account,
        _ => panic!("Keys says the account"),
    };
    assert_eq!(account(&flow), Some(7));
    open(&mut flow, &tv, Step::Kind);
    let _ = say(&mut flow, &tv, Own::Kind(1));
    let _ = say(&mut flow, &tv, Own::Seeds);
    assert_eq!(account(&flow), Some(0));
    let mut flow = started(&tv);
    let _ = scanned(&mut flow, &tv, &share(&[0, 1]));
    assert!(flow.begun());
    open(&mut flow, &tv, Step::Kind);
    let _ = say(&mut flow, &tv, Own::Kind(4));
    assert!(flow.inner().pieces.keys().is_empty());
}

/// Invariant: The signatures a person chose stay when the keys are stepped, never above them; the keys stop at fifteen; MuSig2 is signed by every key, whatever is stepped.
/// Regression: A quorum chosen is moved back to the majority, or a wallet is made of more signatures than keys, or MuSig2 reads as fewer than all.
/// Owner: app
#[test]
fn the_quorum_chosen_stays_within_the_keys() {
    let tv = TestView::device();
    let of = |flow: &State| (flow.inner().m, flow.inner().n);
    let mut flow = started(&tv);
    let _ = say(&mut flow, &tv, Own::Kind(4));
    let _ = say(&mut flow, &tv, Own::Signatures(Count::More));
    let _ = say(&mut flow, &tv, Own::Keys(Count::More));
    let _ = say(&mut flow, &tv, Own::Keys(Count::More));
    assert_eq!(of(&flow), (3, 5), "the majority of five");
    let _ = say(&mut flow, &tv, Own::Signatures(Count::More));
    let _ = say(&mut flow, &tv, Own::Keys(Count::More));
    assert_eq!(of(&flow), (4, 6), "the majority of six");
    for _ in 0..4 {
        let _ = say(&mut flow, &tv, Own::Signatures(Count::More));
    }
    assert_eq!(of(&flow), (6, 6), "no more than the keys");
    for _ in 0..2 {
        let _ = say(&mut flow, &tv, Own::Signatures(Count::Fewer));
    }
    let _ = say(&mut flow, &tv, Own::Signatures(Count::Fewer));
    let _ = say(&mut flow, &tv, Own::Signatures(Count::Fewer));
    for _ in 0..12 {
        let _ = say(&mut flow, &tv, Own::Keys(Count::More));
    }
    assert_eq!(of(&flow), (2, 15), "two were chosen");
    open(&mut flow, &tv, Step::Kind);
    let _ = say(&mut flow, &tv, Own::Kind(0));
    open(&mut flow, &tv, Step::Kind);
    let _ = say(&mut flow, &tv, Own::Kind(4));
    open(&mut flow, &tv, Step::Kind);
    let _ = say(&mut flow, &tv, Own::Kind(8));
    assert_eq!(of(&flow), (3, 3));
    let _ = say(&mut flow, &tv, Own::Signatures(Count::Fewer));
    assert_eq!(of(&flow), (3, 3));
    let _ = say(&mut flow, &tv, Own::Keys(Count::More));
    assert_eq!(of(&flow), (4, 4));
}

/// Invariant: Back goes no further than Check, which marks the wallet checked only by It matches, once the session has marked it: a refusal stays on Check with its reason, I have nothing to compare marks nothing and does not take a mark away; and a way on from Done ends the restore.
/// Regression: A wallet nobody compared is marked checked, or a mark the session refused reads as made.
/// Owner: app
#[test]
fn check_marks_the_wallet_only_when_it_matches() {
    let [a, ..] = test_seeds();
    let tv = TestView::device().with_key(a);
    let fp = tv
        .ctx()
        .view
        .session
        .keys()
        .all()
        .next()
        .expect("a key")
        .fingerprint;
    let id = WalletId::minted(3);
    let mut flow = at_seeds(&tv);
    let _ = say(&mut flow, &tv, Own::Took(fp));
    let mut asked = forward(&mut flow, &tv);
    let _ = reply(&mut flow, &tv, &mut asked, session::Done::AddWallet(Ok(id)));
    let said = |flow: &State| match StepFlow::answer(flow.inner(), Step::Check) {
        Some(Answer::Checked(matches)) => Some(matches),
        _ => None,
    };
    let back = seen(route::<Restore>(&mut flow, FlowMsg::Back, &tv.ctx()));
    assert_eq!((back.refused.len(), flow.inner().at), (1, Step::Check));
    let nothing = say(&mut flow, &tv, Own::NothingToCompare);
    assert!(nothing.changes.is_empty());
    assert_eq!((flow.inner().at, said(&flow)), (Step::Done, Some(false)));
    open(&mut flow, &tv, Step::Check);
    let no = faraday_keys::Refusal::Words(faraday_text::Text::of("x"));
    let mut asked = forward(&mut flow, &tv);
    let given = session::Done::MarkChecked(Err(no));
    let (change, _) = reply(&mut flow, &tv, &mut asked, given);
    assert!(matches!(
        change,
        AnyChange::Session(session::Change::MarkChecked(m)) if m.0 == id
    ));
    assert_eq!((flow.inner().at, said(&flow)), (Step::Check, Some(false)));
    assert_eq!(refusals(&flow, &tv).len(), 1);
    let mut asked = forward(&mut flow, &tv);
    let _ = reply(
        &mut flow,
        &tv,
        &mut asked,
        session::Done::MarkChecked(Ok(())),
    );
    assert_eq!((flow.inner().at, said(&flow)), (Step::Done, Some(true)));
    open(&mut flow, &tv, Step::Check);
    let _ = say(&mut flow, &tv, Own::NothingToCompare);
    assert_eq!(said(&flow), Some(true));
    let on = say(&mut flow, &tv, Own::Then(Then::Wallets));
    assert!(matches!(on.outs.as_slice(), [Out::Wallet(w)] if *w == id));
    assert!(!flow.begun());
}

/// Invariant: A Coldcard export of two accounts waits for the choice with every control under the sheet refused; the silent payments account is added as a wallet, and Restore begins anew with its page open, or says why the session refused it.
/// Regression: A press under the sheet changes the restore it stands over, or a silent payments wallet that was refused goes with no word.
/// Owner: app
#[test]
fn an_exports_silent_account_is_added_or_its_refusal_said() {
    let tv = TestView::device();
    let export = faraday_testkit::coldcard_export_on(faraday_bip::keys::Network::Mainnet, true);
    for taken in [true, false] {
        let mut flow = started(&tv);
        let mut asked = say(&mut flow, &tv, Own::File(FileId::minted(100)));
        let bytes = Bytes::new(export.as_bytes().to_vec());
        let _ = reply(
            &mut flow,
            &tv,
            &mut asked,
            session::Done::ReadFile(Ok(bytes)),
        );
        assert!(flow.inner().described.is_none(), "nothing is read yet");
        let refused = |own: Own| StepFlow::refuses(flow.inner(), &own, &tv.ctx().view).is_some();
        assert!(refused(Own::Kind(0)) && refused(Own::Scan));
        assert!(!refused(Own::Which(Account::Silent)));
        let mut asked = say(&mut flow, &tv, Own::Which(Account::Silent));
        let id = WalletId::minted(5);
        let given = if taken {
            Ok(id)
        } else {
            let no = faraday_keys::Refusal::Words(faraday_text::Text::of("x"));
            Err(session::AddRefusal::Refused(no))
        };
        let given = session::Done::AddWallet(given);
        let (change, after) = reply(&mut flow, &tv, &mut asked, given);
        assert!(matches!(
            change,
            AnyChange::Session(session::Change::AddWallet(add)) if add.policy.silent().is_some()
        ));
        assert_eq!(noted(&tv, &after).len(), usize::from(!taken));
        assert_eq!(
            matches!(after.outs.as_slice(), [Out::Wallet(w)] if *w == id),
            taken
        );
        assert_eq!(flow.inner().at == Step::Vault, taken, "over once added");
    }
}

/// Invariant: Files' Restore on a file of a seed opens Add a key on the file for the open slot, what the restore holds kept; over a wallet already made it begins again.
/// Regression: The seeds and the kind given before the file are lost, or the file's seed is asked for a wallet that is finished and takes none.
/// Owner: app
#[test]
fn a_seed_file_is_for_the_open_slot_of_the_restore_under_way() {
    let [a, ..] = test_seeds();
    let tv = TestView::device().with_key(a);
    let fp = tv
        .ctx()
        .view
        .session
        .keys()
        .all()
        .next()
        .expect("a key")
        .fingerprint;
    let file = FileId::minted(100);
    let mut flow = without_description(&tv, Kind::Multi);
    let _ = say(&mut flow, &tv, Own::Took(fp));
    open(&mut flow, &tv, Step::Kind);
    let asked = say(&mut flow, &tv, Own::SeedFile(file));
    assert!(matches!(asked.outs.as_slice(), [Out::Slot(s)] if s.file == Some(file)));
    assert_eq!(flow.inner().at, Step::Seeds);
    assert_eq!(flow.inner().filled(), (1, 3));
    let mut flow = at_seeds(&tv);
    let _ = say(&mut flow, &tv, Own::Took(fp));
    let mut asked = forward(&mut flow, &tv);
    let made = session::Done::AddWallet(Ok(WalletId::minted(0)));
    let _ = reply(&mut flow, &tv, &mut asked, made);
    let _ = say(&mut flow, &tv, Own::SeedFile(file));
    assert_eq!(flow.inner().at, Step::Seeds);
    assert_eq!(flow.inner().filled(), (0, 1));
}

/// Invariant: A Coldcard export read while pieces of a multisig are in hand is a cosigner's piece of that wallet, never the single-key wallet the export alone would be.
/// Regression: The export's own single-sig account takes the place of the multisig being put together.
/// Owner: app
#[test]
fn an_export_beside_pieces_is_a_cosigners_key() {
    let tv = TestView::device();
    let mut flow = opened(&tv);
    let _ = say(
        &mut flow,
        &tv,
        Own::Vault(faraday_present::vault_first::VaultPress::No),
    );
    let _ = scanned(&mut flow, &tv, &share(&[0, 1]));
    let export = faraday_testkit::coldcard_export_on(faraday_bip::keys::Network::Mainnet, true);
    let _ = scanned(&mut flow, &tv, &export);
    assert_eq!(flow.inner().at, Step::Description);
    assert!(flow.inner().account_ask.is_none());
    assert_eq!(flow.inner().pieces.keys().len(), 2);
    assert!(drawn(&flow, &tv).iter().any(|(l, _)| l == "Scan it"));
}

/// Invariant: Restore's end card names the wallet restored, says it came from its seeds, and says its backup is not recorded here where no open vault keeps its plan.
/// Regression: The card gave the wallet's name alone, so a person could not tell that Faraday knows of no backup of it.
/// Owner: app
#[test]
fn the_end_card_says_what_was_restored_and_that_no_backup_is_recorded() {
    let [a, ..] = test_seeds();
    let tv = TestView::device()
        .with_key(a)
        .with_loaded_wallet(faraday_testkit::kits()[1].clone());
    let fp = tv
        .ctx()
        .view
        .session
        .keys()
        .all()
        .next()
        .expect("a key")
        .fingerprint;
    let mut flow = at_seeds(&tv);
    let _ = say(&mut flow, &tv, Own::Took(fp));
    let mut asked = forward(&mut flow, &tv);
    let given = session::Done::AddWallet(Ok(WalletId::minted(0)));
    let _ = reply(&mut flow, &tv, &mut asked, given);
    let _ = say(&mut flow, &tv, Own::NothingToCompare);
    assert_eq!(flow.inner().at, Step::Done);
    let s = &faraday_strings::EN;
    let says: Vec<String> = tv.showing(|view, show| {
        faraday_present::ShowFlow::card(flow.inner(), view, show)
            .0
            .into_iter()
            .filter_map(|b| match b {
                faraday_organisms::content::Block::Good(c) => Some(c.text.as_str().to_owned()),
                faraday_organisms::content::Block::Fact { label, value, .. } => {
                    Some(format!("{}: {}", label.as_str(), value.as_str()))
                }
                _ => None,
            })
            .collect()
    });
    let name = tv.ctx().view.session.wallets()[0].name.clone();
    assert_eq!(
        says,
        [
            faraday_text::Text::fill(s.wallet_done_restored, &[name.as_str()]).to_string(),
            format!(
                "{}: {}",
                s.wallet_done_restored_from, s.wallet_done_from_seeds
            ),
            format!("{}: {}", s.create_backup, s.wallet_done_not_recorded),
        ]
    );
}
