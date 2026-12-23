//! A wallet's plan changed after its lock, by the answers the board sends (`docs/BACKUP-FLOW.md`
//! §15.8): what goes into a vault and where its sticks are kept change, and nothing else.

use faraday_app_test::{TestView, seen, with_show};
use faraday_bip::policy::WalletId;
use faraday_board::{BoardPress, Thing, Zone};
use faraday_kernel::vaults::Name;
use faraday_kernel::{Carried, Line, Show, StepFlow, Worded};
use faraday_plan::{Answers, At, Seed, Shape, Spot, Tag, What};
use faraday_strings::EN;
use faraday_text::Text;

use crate::kind::{Kind, Step};
use crate::sticks::Written;
use crate::{BackupFlow, Handed, HandedVault, Marked, Out, Own, Said, Stays};

pub(super) const SEEDS: [&str; 2] = ["b2e35a7d", "9a6a2580"];

pub(super) type Holds = (At, Vec<What>);

/// The plan at the lock: seed 1 and the description in Vault 1 on a stick at Place 1, seed 2 on
/// paper at Place 2.
pub(super) fn at_lock() -> Vec<Holds> {
    vec![
        (At::Place(0), Vec::new()),
        (At::Stick(0, 0), vec![What::VaultStick(0)]),
        (At::Place(1), vec![What::words(1)]),
        (At::Vault(0), vec![What::Seed(0), What::Wallet]),
    ]
}

/// A 2 of 2 of [`SEEDS`].
fn shape() -> Shape {
    let seed = |name| Seed {
        name: Text::of(name),
        here: true,
        shares: false,
        passphrase: false,
        electrum: false,
    };
    Shape {
        m: 2,
        paths: Vec::new(),
        keys: 2,
        splits: false,
        seeds: SEEDS.map(seed).into(),
        vaults: 0,
        seed_alone_fails: true,
        text_files: false,
        silent: false,
        said: false,
    }
}

pub(super) fn answers(map: Vec<Holds>) -> Answers {
    let spots = map.into_iter().map(|(at, holds)| Spot {
        at,
        holds: holds.into_iter().map(|w| (w, Tag::Sealed)).collect(),
    });
    let mut answers = Answers::defaults(&shape());
    assert_eq!(answers.places, 2);
    answers.map = Some(spots.collect());
    answers
}

/// The flow after the lock its Lock and write asked, with what `with` changes of the handover.
pub(super) fn past_the_lock(with: impl FnOnce(&mut Handed)) -> BackupFlow {
    let mut handed = handed();
    with(&mut handed);
    let view = TestView::device();
    let mut f = BackupFlow::new(Kind::Wallet);
    let _ = f.own(Own::Wallet(Box::new(handed)), &view.ctx());
    let mut carried = Carried::empty();
    f.carry(&mut carried);
    let (f, _) = <BackupFlow as StepFlow>::start(&mut carried, &view.ctx());
    assert_eq!(f.step, Step::Write);
    f
}

/// What Lock and write hands over.
fn handed() -> Handed {
    Handed {
        shape: shape(),
        answers: answers(at_lock()),
        checksum: Text::of("qwer1234"),
        id: WalletId::from_hex(&"ab".repeat(32)).expect("hex"),
        same: Text::of(&"ab".repeat(16)),
        name: Text::of("Savings"),
        held: Vec::new(),
        base: SEEDS.map(Text::of).into(),
        shares: Vec::new(),
        opens: vec![HandedVault {
            number: 0,
            id: [9; 32],
            file: Text::of("home.kdbx"),
            before: Vec::new(),
            others: Vec::new(),
        }],
        public: Vec::new(),
        seed_files: Vec::new(),
        stick_files: Vec::new(),
        marks: Marked::default(),
    }
}

/// Invariant: A second Lock and write of a wallet whose backup is past its lock asks for no lock, says so, and leaves the plan and the sticks written as they are.
/// Regression: The new checklist took the place of the one being written, with every stick still counted as written.
/// Owner: app
#[test]
fn a_backup_past_its_lock_takes_no_second_one() {
    let mut f = written(past_the_lock(|_| {}));
    let plan = f.wallet.as_ref().map(|w| w.answers.clone());
    // Its keys written in another order, which is another checksum.
    let mut other = handed();
    other.checksum = Text::of("zxcv5678");
    other.answers = answers(vault_holding(vec![What::Seed(0), What::Seed(1)]));
    let view = TestView::device();
    let fx = seen(f.own(Own::Wallet(Box::new(other)), &view.ctx()));
    assert!(fx.outs.is_empty());
    let said: Vec<String> = fx.notes.iter().map(|n| line(|s| n.words(s))).collect();
    assert_eq!(said, [EN.backup_flow_past_lock]);
    assert_eq!(f.step, Step::Write);
    assert!(f.slots[0].written.is_some());
    assert!(f.wallet.as_ref().map(|w| w.answers.clone()) == plan);
}

/// Back up's change of the wallet's plan to `to`.
pub(super) fn plan_of(to: Answers) -> Own {
    Own::Plan {
        checksum: Text::of("qwer1234"),
        to: Box::new(to),
    }
}

/// The stick of Vault 1 written.
pub(super) fn written(mut f: BackupFlow) -> BackupFlow {
    f.slots[0].written = Some(Written {
        label: Text::of("STICK"),
        serial: Some(7),
        stick: Text::of("id"),
        time: None,
        files: Vec::new(),
    });
    f
}

fn line(words: impl FnOnce(&Show<'_>) -> Line) -> String {
    with_show(|show| match words(show) {
        Line::Fixed(t) => t.to_owned(),
        Line::Filled(t) => t.as_str().to_owned(),
    })
}

/// The board's change to `map`, and what the flow says of it.
pub(super) fn change(f: &mut BackupFlow, map: Vec<Holds>) -> Vec<String> {
    let view = TestView::device();
    let fx = seen(f.own(plan_of(answers(map)), &view.ctx()));
    fx.notes.iter().map(|n| line(|s| n.words(s))).collect()
}

/// The change is refused as `why`, and the plan stays as it was.
fn stays(mut f: BackupFlow, map: Vec<Holds>, why: Stays) {
    let kept = f.wallet.as_ref().map(|w| w.answers.clone());
    let (plan, slots) = (f.plan.clone(), f.slots.clone());
    assert_eq!(
        change(&mut f, map),
        vec![line(|s| Said::Stays(why).words(s))]
    );
    assert_eq!(f.wallet.as_ref().map(|w| w.answers.clone()), kept);
    assert!(f.plan == plan && f.slots == slots);
    assert_eq!(f.step, Step::Write);
}

/// The plan at the lock with Vault 1 holding `holds`.
pub(super) fn vault_holding(holds: Vec<What>) -> Vec<Holds> {
    let mut map = at_lock();
    map[3].1 = holds;
    map
}

/// Invariant: A vault added to the plan after the lock sends the flow to its Vaults card to fill it, and the vault written before it stays written.
/// Regression: The plan was read-only after the lock, so a vault could never be added to a backup whose sticks were being written.
/// Owner: app
#[test]
fn a_vault_added_after_the_lock_starts_the_round() {
    let mut f = written(past_the_lock(|_| ()));
    let mut map = at_lock();
    map.push((At::Stick(1, 0), vec![What::VaultStick(1)]));
    map.push((At::Vault(1), vec![What::Seed(0)]));
    assert!(change(&mut f, map).is_empty());
    assert_eq!(f.live.open, Some(Step::Vaults), "its card is open");
    assert!(f.step == Step::Vaults && f.adding);
    assert_eq!(f.made_in, vec![0]);
    let sticks: Vec<bool> = f.slots.iter().map(|s| s.written.is_some()).collect();
    assert_eq!(sticks, vec![true, false]);
}

/// Invariant: In the round after the lock, I do not have its passphrase on a vault that is sealed and on its stick offers no new vault beside it and no other stick: pressed all the same, the plan, its sticks and the step stay as they are.
/// Regression: Use another stick in the round made the plan forget the vault it had sealed and written, and sent a locked backup back to its sticks.
/// Owner: app
#[test]
fn a_sealed_vault_without_its_passphrase_stays_in_the_plan() {
    let mut f = written(past_the_lock(|_| ()));
    let mut map = at_lock();
    map.push((At::Stick(1, 0), vec![What::VaultStick(1)]));
    map.push((At::Vault(1), vec![What::Seed(0)]));
    assert!(change(&mut f, map).is_empty());
    let kept = (f.plan.clone(), f.slots.clone());
    f.no_passphrase(0);
    assert!(!f.without_passphrase(0));
    f.another_stick(0);
    f.new_beside(0);
    assert!(f.plan == kept.0 && f.slots == kept.1);
    assert!(f.step == Step::Vaults && f.adding);
}

/// Invariant: A vault given another seed after the lock is to be filled again, and its stick already written counts as not written.
/// Regression: The stick stayed written with the vault as it was, so the backup ended without the seed the plan shows in it.
/// Owner: app
#[test]
fn a_vault_whose_contents_change_is_written_again() {
    let mut f = written(past_the_lock(|_| ()));
    let map = vault_holding(vec![What::Seed(0), What::Seed(1), What::Wallet]);
    assert!(change(&mut f, map).is_empty());
    assert_eq!(f.step, Step::Vaults);
    assert!(f.slots[0].written.is_none() && !f.vault_sealed(0));
}

/// Invariant: After the lock a seed is not taken off the last place that keeps it, whether or not its key is still held or was here at the lock: the change is refused in words and the plan stays; moved to another vault it is taken.
/// Regression: Only a key still held was asked about, so the last copy of any other could be taken off the plan and the backup ended as done with the seed nowhere.
/// Owner: app
#[test]
fn the_last_copy_of_a_seed_stays_in_the_plan() {
    let gone = || vault_holding(vec![What::Wallet]);
    // Its key here at the lock, or removed before it.
    for here in [true, false] {
        let flow = past_the_lock(|h| h.shape.seeds[0].here = here);
        stays(flow, gone(), Stays::Nowhere);
    }
    let mut moved = gone();
    moved.push((At::Stick(1, 0), vec![What::VaultStick(1)]));
    moved.push((At::Vault(1), vec![What::Seed(0)]));
    assert!(change(&mut past_the_lock(|_| ()), moved).is_empty());
}

/// Invariant: A change of what is on paper is refused after the lock.
/// Regression: The plan said paper the person never made, or no longer said the paper they had.
/// Owner: app
#[test]
fn paper_stays_as_made_after_the_lock() {
    let mut map = at_lock();
    map[2].1.push(What::words(0));
    stays(past_the_lock(|_| ()), map, Stays::Files);
}

/// Invariant: A stick already written is not taken off the plan.
/// Regression: The stick went from the plan while the person still had it, a copy of the keys nothing shows.
/// Owner: app
#[test]
fn a_written_stick_stays_on_the_plan() {
    let mut map = at_lock();
    map[1].0 = At::Stick(1, 0);
    stays(written(past_the_lock(|_| ())), map, Stays::Written);
}

/// Invariant: A key made here whose sticks are not all written is not taken off its last stick.
/// Regression: The key was left in no backup while it still waited for one, and the lock had wiped it.
/// Owner: app
#[test]
fn a_key_not_yet_written_stays_on_a_stick() {
    let f = past_the_lock(|h| h.held = vec!["b2e35a7d".parse().expect("a fingerprint")]);
    stays(f, vault_holding(vec![What::Wallet]), Stays::KeyWaits);
}

/// Invariant: A key its vault held before the backup is not taken out by a change of the plan.
/// Regression: The round took out a key the person had put there themselves.
/// Owner: app
#[test]
fn a_key_held_before_the_backup_stays_in_its_vault() {
    let f = past_the_lock(|h| h.opens[0].before = vec![Text::of("kb2e35a7d")]);
    stays(f, vault_holding(vec![What::Wallet]), Stays::WasThere(0));
}

/// Invariant: The wallet's description, or a share of it, that its vault held before the backup is not taken out by a change of the plan.
/// Regression: What the vault held was looked for by the wallet's checksum and by a share's number alone, neither of which is how the handover tells it, so the round took them out.
/// Owner: app
#[test]
fn a_description_held_before_the_backup_stays_in_its_vault() {
    let same = "ab".repeat(16);
    let f = past_the_lock(|h| h.opens[0].before = vec![Name::wallet(&same).to_text()]);
    stays(f, vault_holding(vec![What::Seed(0)]), Stays::WasThere(0));
    let f = past_the_lock(|h| {
        h.answers = answers(vault_holding(vec![What::Seed(0), What::Share(0)]));
        h.opens[0].before = vec![Name::share(&same, 1, "0011223344556677").to_text()];
    });
    stays(f, vault_holding(vec![What::Seed(0)]), Stays::WasThere(0));
}

/// Invariant: A key is not taken out of a vault that keeps a record of another wallet.
/// Regression: The round took out a key the other wallet signs with.
/// Owner: app
#[test]
fn a_key_stays_in_a_vault_another_wallet_uses() {
    let f = past_the_lock(|h| h.opens[0].others = vec![Text::of("*")]);
    stays(f, vault_holding(vec![What::Wallet]), Stays::OtherWallet(0));
}

/// Invariant: A seed put past the lock in a vault that keeps a record of another wallet, and not copied there yet, may be taken off it again, at once or after another change and another lock, and other changes go on after it.
/// Regression: What a plan put in a vault still to fill was read as what the vault was sealed with, so the seed could not be taken off again, or every later change was refused.
/// Owner: app
#[test]
fn a_seed_put_in_and_never_copied_is_taken_off_a_shared_vault() {
    let one = vault_holding(vec![What::Seed(0), What::Wallet]);
    let two = vault_holding(vec![What::Seed(0), What::Seed(1), What::Wallet]);
    let with_another = |map: &[Holds]| {
        let mut map = map.to_vec();
        map.push((At::Stick(1, 0), vec![What::VaultStick(1)]));
        map.push((At::Vault(1), vec![What::Seed(0)]));
        map
    };
    for changes in [
        [two.clone(), with_another(&two), with_another(&one)],
        [two.clone(), one.clone(), with_another(&one)],
    ] {
        for locked in [false, true] {
            let mut f = past_the_lock(|h| h.opens[0].others = vec![Text::of("*")]);
            for to in changes.clone() {
                assert_eq!(change(&mut f, to), Vec::<String>::new());
                if locked {
                    let mut carried = Carried::empty();
                    f.carry(&mut carried);
                    f = BackupFlow::start(&mut carried, &TestView::device().ctx()).0;
                }
            }
        }
    }
}

/// The flow past its lock, [`SEEDS`]' first with a passphrase, Vault 1 holding `holds` and having
/// held `before`.
fn with_a_passphrase(holds: Vec<What>, before: Vec<Text>) -> BackupFlow {
    past_the_lock(|h| {
        h.shape.seeds[0].passphrase = true;
        h.base[0] = Text::of("11223344");
        h.answers = answers(vault_holding(holds));
        h.opens[0].before = before;
    })
}

/// Invariant: A passphrase its vault held before the backup, with its seed or alone, is not taken out by a change of the plan.
/// Regression: Only a seed the vault held was looked for, so the round took out a passphrase the person had put there themselves.
/// Owner: app
#[test]
fn a_passphrase_held_before_the_backup_stays_in_its_vault() {
    let f = with_a_passphrase(
        vec![What::SeedPassphrase(0), What::Wallet],
        vec![Name::key(SEEDS[0], true).to_text()],
    );
    let alone = vault_holding(vec![What::Seed(0), What::Wallet]);
    stays(f, alone, Stays::WasThere(0));
    let f = with_a_passphrase(
        vec![What::PassphraseSealed(0), What::Wallet],
        vec![Name::passphrase(SEEDS[0]).to_text()],
    );
    stays(f, vault_holding(vec![What::Wallet]), Stays::WasThere(0));
}

/// Invariant: Another number of keys left off the description's shares is refused after the lock while a share is on paper.
/// Regression: The shares in a vault and those on paper were of two splits, and together gave no wallet back.
/// Owner: app
#[test]
fn the_split_stays_while_a_share_is_on_paper() {
    let mut map = at_lock();
    map[2].1.push(What::Share(0));
    let mut f = past_the_lock(|h| h.answers = answers(map.clone()));
    let mut to = answers(map);
    to.omit += 1;
    let view = TestView::device();
    let fx = seen(f.own(plan_of(to), &view.ctx()));
    let said: Vec<_> = fx.notes.iter().map(|n| line(|s| n.words(s))).collect();
    assert_eq!(said, vec![line(|s| Said::Stays(Stays::Files).words(s))]);
}

/// Invariant: Nothing of the plan changes while a stick is written.
/// Regression: The plan let go of the stick a file was going to, and the write went on without it.
/// Owner: app
#[test]
fn the_plan_does_not_change_under_a_write() {
    let mut f = past_the_lock(|_| ());
    f.live.writing = Some(crate::flow_tests::writing(Vec::new()));
    let kept = f.wallet.as_ref().map(|w| w.answers.clone());
    let map = vault_holding(vec![What::Seed(0), What::Seed(1), What::Wallet]);
    let _ = change(&mut f, map);
    assert_eq!(f.wallet.as_ref().map(|w| w.answers.clone()), kept);
}

/// Invariant: A change of a wallet's plan reaches that wallet's flow though another wallet's is on show, whose plan stays as it was, and is answered with the plan as it is now; for a wallet no flow is past its lock with, nothing happens.
/// Regression: The change was taken by the flow on show, whichever wallet it was of, and Back up went on showing the plan from before.
/// Owner: app
#[test]
fn a_change_goes_to_the_flow_of_its_wallet() {
    let mut f = past_the_lock(|h| {
        h.checksum = Text::of("zxcv5678");
        h.same = Text::of(&"cd".repeat(16));
    });
    f.beside.push(written(past_the_lock(|_| ())));
    let shown = f.wallet.as_ref().map(|w| w.answers.clone());
    let to = answers(vault_holding(vec![
        What::Seed(0),
        What::Seed(1),
        What::Wallet,
    ]));
    let view = TestView::device();
    let outs = seen(f.own(plan_of(to.clone()), &view.ctx())).outs;
    assert!(matches!(
        outs.as_slice(),
        [Out::PlanNow(now)]
            if now.answers.to_text() == to.to_text() && now.checksum.as_str() == "qwer1234"
    ));
    assert!(f.wallet.as_ref().map(|w| w.answers.clone()) == shown && f.step == Step::Write);
    assert_eq!(f.beside[0].step, Step::Vaults);
    let other = Own::Plan {
        checksum: Text::of("aaaa1111"),
        to: Box::new(to),
    };
    let fx = seen(f.own(other, &view.ctx()));
    assert!(fx.outs.is_empty() && fx.notes.is_empty());
}

/// The plan at the lock with Vault 2, which holds seed 2, on a stick at Place 2.
pub(super) fn with_a_second_vault() -> Vec<Holds> {
    let mut map = at_lock();
    map.push((At::Stick(1, 0), vec![What::VaultStick(1)]));
    map.push((At::Vault(1), vec![What::Seed(1)]));
    map
}

/// Invariant: The round for a vault added after the lock asks to unlock that vault and the one that holds what it takes, and not a vault it takes nothing from; once those are open the flow goes on.
/// Regression: The Vaults card asked for every vault of the plan again, one put away at another place included, or went on without the vault the seed is copied from.
/// Owner: app
#[test]
fn the_round_asks_for_the_vaults_it_needs_alone() {
    let mut f = past_the_lock(|h| {
        h.answers = answers(with_a_second_vault());
        h.opens.push(HandedVault {
            number: 1,
            id: [8; 32],
            file: Text::of("away.kdbx"),
            before: Vec::new(),
            others: Vec::new(),
        });
    });
    let mut map = with_a_second_vault();
    map.push((At::Stick(0, 1), vec![What::VaultStick(2)]));
    map.push((At::Vault(2), vec![What::Seed(1)]));
    assert!(change(&mut f, map).is_empty());
    assert_eq!(f.step, Step::Vaults);
    let mut needed = f.needed_vaults();
    needed.sort_unstable();
    assert_eq!(needed, vec![1, 2]);
    // The card names those and no other.
    let vault = |v: u64| Text::fill(EN.backup_flow_vault_n, &[&Text::num(v)]).to_string();
    assert_eq!(crate::screen_tests::fact_labels(&f), [vault(2), vault(3)]);
    f.plan.vaults[2].salt = Some([7; 32]);
    let (_, id) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
    f.live.opened.push(([7; 32], id));
    assert!(!f.vaults_open(), "the vault that holds the seed is locked");
    f.live.opened.push(([8; 32], id));
    assert!(f.vaults_open());
}

/// Invariant: A seed taken off one vault past the lock asks for the other vault of the plan that has it too, though the first takes nothing from it: the seed leaves the first only where it is seen held elsewhere.
/// Regression: The round asked for the first vault alone, and its copy could then only stop at the seed that stayed.
/// Owner: app
#[test]
fn a_seed_taken_off_asks_for_the_vault_that_has_it() {
    let map = |first: &[What]| {
        let mut map = vault_holding(first.to_vec());
        map.push((At::Stick(1, 0), vec![What::VaultStick(1)]));
        map.push((At::Vault(1), vec![What::Seed(1)]));
        map
    };
    let whole = map(&[What::Seed(0), What::Seed(1), What::Wallet]);
    let mut f = past_the_lock(|h| {
        h.answers = answers(whole);
        h.opens.push(HandedVault {
            number: 1,
            id: [8; 32],
            file: Text::of("away.kdbx"),
            before: Vec::new(),
            others: Vec::new(),
        });
    });
    assert!(change(&mut f, map(&[What::Seed(0), What::Wallet])).is_empty());
    assert_eq!(f.needed_vaults(), vec![0, 1]);
}

/// Invariant: A vault added after the lock and taken off the plan again before it was filled ends the round: the flow is at its writes, and the stick written before stays written.
/// Regression: The flow stayed at its Vaults card with no vault to unlock and none to fill.
/// Owner: app
#[test]
fn a_vault_taken_off_again_ends_the_round() {
    let mut f = written(past_the_lock(|_| ()));
    assert!(change(&mut f, with_a_second_vault()).is_empty());
    assert_eq!((f.step, f.adding), (Step::Vaults, true));
    assert!(change(&mut f, at_lock()).is_empty());
    assert_eq!((f.step, f.adding), (Step::Write, false));
    assert!(f.slots[0].written.is_some());
}

/// A press on the flow's own board, and what the flow says and sends of it.
fn on_the_board(f: &mut BackupFlow, p: BoardPress) -> (Vec<String>, bool) {
    f.live.open = Some(Step::Where);
    let view = TestView::device();
    let fx = seen(f.own(Own::Board(Box::new(p)), &view.ctx()));
    let said = fx.notes.iter().map(|n| line(|s| n.words(s))).collect();
    let told = fx.outs.iter().any(|o| matches!(o, Out::PlanNow(_)));
    (said, told)
}

/// Invariant: On the flow's own plan card, past the lock, a thing taken off a vault changes the plan, tells Back up and opens the round's card; paper is refused in words, and so is every press once the backup is finished, with the plan as it was.
/// Regression: A press on the board of a finished backup was dropped without a word, though the board offered it.
/// Owner: app
#[test]
fn the_flows_own_board_changes_what_goes_into_a_vault() {
    let customized = |h: &mut Handed| h.answers.custom = true;
    let plan = |f: &BackupFlow| f.wallet.as_ref().map(|w| w.answers.clone());
    let whole = BoardPress::Off(Zone::Vault(0, 0, 0), Thing::Whole);
    let mut f = written(past_the_lock(customized));
    let was = plan(&f);
    let paper = BoardPress::Off(Zone::Paper(1), Thing::Seed(1));
    let files = EN.backup_flow_files_after_lock.to_owned();
    assert_eq!(on_the_board(&mut f, paper), (vec![files], false));
    assert!(plan(&f) == was);
    assert_eq!(on_the_board(&mut f, whole), (Vec::new(), true));
    assert!(plan(&f) != was);
    assert_eq!((f.step, f.live.open), (Step::Vaults, Some(Step::Vaults)));
    let mut f = written(past_the_lock(customized));
    f.step = Step::Done;
    let done = EN.backup_flow_done_stays.to_owned();
    assert_eq!(on_the_board(&mut f, whole), (vec![done.clone()], false));
    assert!(plan(&f) == was);
    assert_eq!(change(&mut f, vault_holding(vec![What::Seed(0)])), [done]);
}

/// Invariant: Make {vault} asks for a vault under the plan's name, and the vault made is the one of the plan that asked and no other; one given up leaves it to be made, and a vault the plan already has is not made again.
/// Regression: The vault made was bound to none of the plan's, so the round waited for a vault that was open.
/// Owner: app
#[test]
fn a_vault_made_is_the_one_that_asked() {
    use faraday_kernel::shared::{AnyChange, Done};
    use faraday_kernel::vaults::{self, FlowCreated};
    let mut f = written(past_the_lock(|_| ()));
    assert!(change(&mut f, with_a_second_vault()).is_empty());
    let view = TestView::device();
    assert!(seen(f.own(Own::Create(0), &view.ctx())).changes.is_empty());
    for made in [None, Some([5; 32])] {
        let mut changes = seen(f.own(Own::Create(1), &view.ctx())).changes;
        let (change, reply) = faraday_app_test::changed(changes.remove(0));
        let name = Text::fill(EN.backup_flow_vault_n, &[&Text::num(2)]);
        assert!(matches!(
            change,
            AnyChange::Vaults(vaults::Change::FlowCreate(ask)) if ask.name == name
        ));
        let made_it = made.map(|id| FlowCreated {
            id,
            file: Text::of("made.kdbx"),
        });
        let faraday_kernel::FlowMsg::Own(told) =
            reply(Done::Vaults(vaults::Done::FlowCreate(made_it))).0
        else {
            panic!("the flow's own answer")
        };
        let _ = f.own(told, &view.ctx());
        let salts: Vec<_> = f.plan.vaults.iter().map(|v| v.salt).collect();
        assert_eq!(salts, [Some([9; 32]), made]);
    }
}
