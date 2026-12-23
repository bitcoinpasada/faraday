//! What a vault of the plan was sealed as (`main`'s `flow_sealed`): recorded only for a vault that
//! holds the key, and kept over a later lock.

use faraday_app_test::TestView;
use faraday_kernel::shared::Changed;
use faraday_kernel::vaults::{self, Known, KnownRecord, Name, Part, SealedCopy, Unread};
use faraday_kernel::{Carried, Notice, StepFlow};
use faraday_keys::vault::OpenVaults;
use faraday_plan::text::plan_digest;
use faraday_plan::{At, What};
use faraday_text::Text;

use crate::kind::{Kind, Step};
use crate::sticks::{Lack, Problem, Subject};
use crate::tests::plan_after_lock::{
    Holds, SEEDS, answers, at_lock, change, past_the_lock, vault_holding, written,
};
use crate::{BackupFlow, Own};

/// The vault owner with `open` open, after a lock that sealed `sealed`.
pub(super) struct Owner {
    pub(super) open: OpenVaults,
    pub(super) sealed: Vec<SealedCopy>,
}

impl vaults::Read for Owner {
    fn open(&self) -> &OpenVaults {
        &self.open
    }

    fn current(&self) -> Option<faraday_keys::vault::VaultId> {
        None
    }

    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }

    fn sealed_at_lock(&self) -> Vec<SealedCopy> {
        self.sealed.clone()
    }

    fn sealed_now(&self, _id: faraday_keys::vault::VaultId) -> Option<SealedCopy> {
        self.sealed.first().cloned()
    }
}

/// A GPG key made in Vault 1, known by its identifier `salt`, at the Lock card.
fn made_in(salt: [u8; 32]) -> BackupFlow {
    let mut f = BackupFlow::new(Kind::Gpg);
    f.made = true;
    f.made_in = vec![0];
    f.subject = Some(Subject {
        id: Text::of("AB12"),
        name: Text::of("Test"),
    });
    f.plan.vaults[0].salt = Some(salt);
    f.step = Step::Lock;
    f
}

/// The next start after `f` was carried over a lock that sealed the vault `salt`, or nothing.
fn after_a_lock(f: BackupFlow, salt: Option<[u8; 32]>) -> BackupFlow {
    after_a_lock_of(f, salt.map(|salt| copy(salt, None)))
}

/// A file of vault `salt` a lock wrote, holding `holds`.
fn copy(salt: [u8; 32], holds: Option<Vec<Name>>) -> SealedCopy {
    let plans = |n| KnownRecord::of(n, Known::Plans);
    let holds = holds.map(|all| all.into_iter().map(plans).collect());
    SealedCopy {
        name: Text::of("a.kdbx"),
        sha: [3; 32],
        vault: Some(salt),
        holds,
    }
}

/// The next start after `f` was carried over a lock that wrote `sealed`.
fn after_a_lock_of(mut f: BackupFlow, sealed: Option<SealedCopy>) -> BackupFlow {
    let view = TestView::device().with_vaults(Box::new(Owner {
        open: OpenVaults::default(),
        sealed: sealed.into_iter().collect(),
    }));
    let mut carried = Carried::empty();
    f.carry(&mut carried);
    BackupFlow::start(&mut carried, &view.ctx()).0
}

/// Invariant: A flow whose key's vault the lock sealed opens on Write at the next start, and on Write again after a second lock that sealed nothing.
/// Regression: What the lock sealed was not kept with the flow, so a start found the vault not sealed and went back to Vaults to add the key again.
/// Owner: app
#[test]
fn write_is_kept_over_a_second_lock() {
    let f = after_a_lock(made_in([9; 32]), Some([9; 32]));
    assert_eq!(f.step, Step::Write);
    let f = after_a_lock(f, None);
    assert_eq!(f.step, Step::Write);
}

/// Invariant: A vault the key was deleted from before the lock is no copy of the key: the flow comes back on Vaults, where the key is put in again, and not on Write.
/// Regression: Every vault the key was once put in would count as holding it when it was sealed, and be written as the key's backup.
/// Owner: app
#[test]
fn a_vault_the_key_was_deleted_from_is_not_written() {
    let (open, id) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
    let salt = open.vault_id(id).expect("its identifier");
    let view = TestView::device().with_vaults(Box::new(Owner {
        open,
        sealed: Vec::new(),
    }));
    let mut f = made_in(salt);
    let edited = Changed::Vaults(vaults::Changed::Edited(id));
    let _ = f.notice(&Notice::Shared(&edited), &view.ctx());
    let f = after_a_lock(f, Some(salt));
    assert_eq!(f.step, Step::Vaults);
}

/// A key's flow at its Lock card with a vault added to its plan, Continue pressed, and the vault
/// taken off again.
fn added_and_taken_off() -> BackupFlow {
    let view = TestView::device();
    let mut f = made_in([9; 32]);
    let mut vaults = |more| {
        f.live.open = Some(Step::Where);
        let _ = f.own(Own::Vaults(more), &view.ctx());
        if more {
            assert!(f.forward(&view.ctx()).is_ok());
            assert_eq!((f.step, f.adding), (Step::Vaults, true));
        }
    };
    vaults(true);
    vaults(false);
    f
}

/// Invariant: A vault added to a made key's plan and taken off again leaves no round: Continue leads to the lock, and a lock with no Continue leads to the writes once it sealed the key's vault; with that vault not sealed the flow stays where it is unlocked.
/// Regression: The round went on with no vault to fill, so every lock led back to Vaults and the key's sticks were never written.
/// Owner: app
#[test]
fn a_vault_taken_off_again_ends_a_keys_round() {
    let mut f = added_and_taken_off();
    assert!(f.forward(&TestView::device().ctx()).is_ok());
    assert_eq!((f.step, f.adding), (Step::Lock, false));

    let f = after_a_lock(added_and_taken_off(), Some([9; 32]));
    assert_eq!((f.step, f.adding), (Step::Write, false));
    let f = after_a_lock(added_and_taken_off(), None);
    assert_eq!((f.step, f.adding), (Step::Vaults, true));
}

/// What the first stick of `f` cannot be written for: the vault, and what it lacks where known.
fn refused(f: &BackupFlow) -> Option<(usize, Option<Part>)> {
    match f.sends(0, &TestView::device().ctx().view) {
        Ok(_) => None,
        Err(Problem::NotWhole(v, lack)) => Some((
            v,
            lack.map(|l| match l {
                Lack::Need(n) | Lack::Unknown(n) => n.part,
                Lack::Holds(part) => part,
            }),
        )),
        Err(other) => panic!("another refusal: {other:?}"),
    }
}

/// Invariant: A wallet's vault locked without a key the plan puts in it is written to no stick, one written before counts as not written, and the flow goes back to its Vaults card to fill it; once a lock seals it whole it is written again.
/// Regression: The stick took the vault by its name alone and counted as written, and the held key was released with no backup holding it.
/// Owner: app
#[test]
fn a_wallets_vault_sealed_without_a_key_is_not_written() {
    let same = "ab".repeat(16);
    let plan = plan_digest(&answers(at_lock()).to_text(), &SEEDS.map(Text::of));
    let public = || vec![Name::wallet(&same), Name::plan(&same, &plan)];
    let whole = || {
        let mut holds = public();
        holds.push(Name::key(SEEDS[0], false));
        copy([9; 32], Some(holds))
    };
    let bare = copy([9; 32], Some(public()));

    let f = written(after_a_lock_of(past_the_lock(|_| {}), Some(whole())));
    assert_eq!(refused(&f), None);

    let f = after_a_lock_of(f, Some(bare));
    assert_eq!((f.step, f.round_vaults()), (Step::Vaults, vec![0]));
    assert!(f.slots[0].written.is_none());
    assert_eq!(refused(&f), Some((0, Some(Part::Seed(0)))));

    // The next lock seals nothing: the vault is no more whole for it.
    let f = after_a_lock_of(f, None);
    assert_eq!(refused(&f), Some((0, None)));

    let f = after_a_lock_of(f, Some(whole()));
    assert_eq!((f.step, f.adding), (Step::Write, false));
    assert_eq!(refused(&f), None);
}

/// Invariant: A wallet's vault locked by itself without a key the plan puts in it takes the flow from its writes to its Vaults card, which says what it lacks; put back by hand and locked again, the vault is written with no copy pressed.
/// Regression: The flow stayed at its writes with every stick refused, and what filled a vault again was asked of a checklist that is closed past the lock.
/// Owner: app
#[test]
fn a_vault_locked_alone_without_a_key_is_filled_again() {
    let same = "ab".repeat(16);
    let plan = plan_digest(&answers(at_lock()).to_text(), &SEEDS.map(Text::of));
    let holds = |more: Option<Name>| {
        let public = [Name::wallet(&same), Name::plan(&same, &plan)];
        copy([9; 32], Some(public.into_iter().chain(more).collect()))
    };
    let seed = || Some(Name::key(SEEDS[0], false));
    let mut f = after_a_lock_of(past_the_lock(|_| {}), Some(holds(seed())));
    assert_eq!(f.step, Step::Write);

    let mut locked_alone = |sealed| {
        let (open, id) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
        let view = TestView::device().with_vaults(Box::new(Owner {
            open,
            sealed: vec![sealed],
        }));
        let closed = Changed::Vaults(vaults::Changed::Closed(id));
        let _ = f.notice(&Notice::Shared(&closed), &view.ctx());
        let lack = f.wallet.as_ref().map(|w| w.lacks.len());
        (f.step, f.adding, f.live.open, lack)
    };
    let vaults = (Step::Vaults, true, Some(Step::Vaults), Some(1));
    assert_eq!(locked_alone(holds(None)), vaults);
    let write = (Step::Write, false, Some(Step::Write), Some(0));
    assert_eq!(locked_alone(holds(seed())), write);
    assert_eq!(refused(&f), None);
}

/// Invariant: A wallet's vault locked with a seed only another vault of the plan is to hold is written to no stick, and it can be written once a lock seals it without that seed.
/// Regression: Only what the file lacked was asked, so a seed put into the vault after Lock and write went onto its stick beside the first, enough to spend with, and the backup read done.
/// Owner: app
#[test]
fn a_wallets_vault_sealed_with_anothers_seed_is_not_written() {
    let same = "ab".repeat(16);
    let map = || {
        let mut map = at_lock();
        map.push((At::Vault(1), vec![What::Seed(1)]));
        map.push((At::Stick(1, 0), vec![What::VaultStick(1)]));
        map
    };
    let plan = plan_digest(&answers(map()).to_text(), &SEEDS.map(Text::of));
    let holds = |more: Option<Name>| {
        let own = Name::key(SEEDS[0], false);
        let all = [Name::wallet(&same), Name::plan(&same, &plan), own];
        copy([9; 32], Some(all.into_iter().chain(more).collect()))
    };
    let begun = || past_the_lock(|h| h.answers = answers(map()));
    let f = after_a_lock_of(begun(), Some(holds(Some(Name::key(SEEDS[1], false)))));
    assert_eq!(refused(&f), Some((0, Some(Part::Seed(1)))));
    let f = after_a_lock_of(f, Some(holds(None)));
    assert_eq!(refused(&f), None);
}

/// Invariant: A wallet's vault locked before it holds what the plan puts in it is unlocked for its round from the file that lock wrote.
/// Regression: The round offered the vault's older file, so what was put into the vault since was left out of the copy filled and written.
/// Owner: app
#[test]
fn the_round_unlocks_a_vaults_newest_file() {
    let same = "ab".repeat(16);
    let f = past_the_lock(|_| ());
    assert_eq!(f.vault_file(0).map(Text::as_str), Some("home.kdbx"));
    let f = after_a_lock_of(f, Some(copy([9; 32], Some(vec![Name::wallet(&same)]))));
    assert_eq!(f.step, Step::Vaults);
    assert_eq!(f.vault_file(0).map(Text::as_str), Some("a.kdbx"));
}

/// Invariant: A file of a wallet's vault whose contents were not read is not written as the backup.
/// Regression: A vault nobody looked into counted as holding everything the plan puts in it.
/// Owner: app
#[test]
fn a_wallets_vault_that_was_not_read_is_not_written() {
    let f = after_a_lock_of(past_the_lock(|_| {}), Some(copy([9; 32], None)));
    assert_eq!(refused(&f), Some((0, None)));
}

/// The plan of [`at_lock`] with the first seed's string C in its vault, a set of that seed rotated
/// away, and what a file of that vault holds beside it.
fn with_strings(string: Known, more: Vec<KnownRecord>) -> BackupFlow {
    let same = "ab".repeat(16);
    let mut map = at_lock();
    map[3] = (At::Vault(0), vec![What::codex32_share(0, C), What::Wallet]);
    let mut plan = answers(map);
    plan.codex32 = vec![faraday_plan::codex32::C32 {
        seed: 0,
        k: 2,
        length: 48,
        indices: vec![C],
        identifier: *b"cash",
        unknown: 0,
    }];
    plan.rotated = vec![(0, 2, *b"past")];
    let digest = plan_digest(&plan.to_text(), &SEEDS.map(Text::of));
    let public = [Name::wallet(&same), Name::plan(&same, &digest)];
    let mut holds: Vec<KnownRecord> = public
        .into_iter()
        .map(|n| KnownRecord::of(n, Known::Plans))
        .collect();
    let name = Name::string(SEEDS[0], 2, *b"cash", b'c');
    holds.push(KnownRecord::of(name, string));
    holds.extend(more);
    let file = SealedCopy {
        holds: Some(holds),
        ..copy([9; 32], None)
    };
    after_a_lock_of(past_the_lock(|h| h.answers = plan), Some(file))
}

/// The number of string C.
const C: usize = 24;

/// Invariant: A vault file whose codex32 string was compared with nothing as it was locked is written to no stick, and one whose string was compared at Lock and write is, with no key loaded now.
/// Regression: After the lock a string was told by its name alone, so an older copy of the vault, with the old set's string, went onto the stick.
/// Owner: app
#[test]
fn a_string_not_known_as_it_was_locked_is_not_written() {
    assert_eq!(refused(&with_strings(Known::Plans, Vec::new())), None);
    let string = Some((0, Some(Part::String(0, C))));
    let unread = Known::Unknown(Unread::NoKey);
    assert_eq!(refused(&with_strings(unread, Vec::new())), string);
    assert_eq!(refused(&with_strings(Known::Another, Vec::new())), string);
}

/// Invariant: A vault locked again after Lock and write with a string of a set rotated away, its key loaded now, is refused by that string's name; read with no key it is the plan's vault.
/// Regression: The refusal named nothing and said to put back what the vault lacks, though it lacked nothing.
/// Owner: app
#[test]
fn a_rotated_string_in_a_file_is_named() {
    let old = |loaded| {
        let name = Name::string(SEEDS[0], 2, *b"past", b'c');
        let old = KnownRecord {
            loaded,
            ..KnownRecord::of(name, Known::Unknown(Unread::FewStrings))
        };
        with_strings(Known::Plans, vec![old])
    };
    let named = Some((0, Some(Part::OldString(0, C))));
    assert_eq!(refused(&old(true)), named);
    assert_eq!(refused(&old(false)), None);
}

/// The file of Vault 1 a lock wrote with `keys`, the description and the plan `map`.
fn file_of(map: &[Holds], keys: &[usize]) -> SealedCopy {
    let same = "ab".repeat(16);
    let plan = plan_digest(&answers(map.to_vec()).to_text(), &SEEDS.map(Text::of));
    let public = [Name::wallet(&same), Name::plan(&same, &plan)];
    let keys = keys.iter().map(|&n| Name::key(SEEDS[n], false));
    copy([9; 32], Some(public.into_iter().chain(keys).collect()))
}

/// Invariant: A vault made as the changed plan has it by hand and locked with Faraday is known by what it was sealed with: the plan changed back sends it to be filled, locked and written again, whether the change took a seed out of it or put one in.
/// Regression: The vault kept the marks of the plan before, so the change back read it as whole: the backup ended with a seed on no stick, or with a stick that held a seed the plan had taken out.
/// Owner: app
#[test]
fn a_vault_filled_by_hand_is_filled_again_when_the_plan_changes_back() {
    let one = at_lock();
    let two = vault_holding(vec![What::Seed(0), What::Seed(1), What::Wallet]);
    for (was, to, keys) in [(&two, &one, &[0][..]), (&one, &two, &[0, 1][..])] {
        let had = if keys.len() == 1 {
            &[0, 1][..]
        } else {
            &[0][..]
        };
        let f = past_the_lock(|h| h.answers = answers(was.clone()));
        let mut f = written(after_a_lock_of(f, Some(file_of(was, had))));
        assert!(change(&mut f, to.clone()).is_empty());
        assert_eq!(f.step, Step::Vaults);
        let mut f = written(after_a_lock_of(f, Some(file_of(to, keys))));
        assert_eq!((f.step, f.adding), (Step::Write, false));
        assert!(change(&mut f, was.clone()).is_empty());
        assert_eq!((f.step, f.adding), (Step::Vaults, true));
        assert!(f.slots[0].written.is_none());
    }
}

/// Invariant: A vault locked with a seed the changed plan took out of it is no copy of the plan's vault, though the plan has the seed on paper alone: its stick is refused and names it.
/// Regression: Only what another vault is to hold was looked for, so the vault locked by hand counted as filled and its stick was written with the seed.
/// Owner: app
#[test]
fn a_vault_locked_with_what_the_plan_took_out_is_not_written() {
    let one = at_lock();
    let two = vault_holding(vec![What::Seed(0), What::Seed(1), What::Wallet]);
    let f = past_the_lock(|h| h.answers = answers(two.clone()));
    let mut f = written(after_a_lock_of(f, Some(file_of(&two, &[0, 1]))));
    assert!(change(&mut f, one.clone()).is_empty());
    let f = after_a_lock_of(f, Some(file_of(&one, &[0, 1])));
    assert_eq!((f.step, f.adding), (Step::Vaults, true));
    assert_eq!(refused(&f), Some((0, Some(Part::Seed(1)))));
}

/// Invariant: What a plan put in a vault and a later one took out is looked for when the vault is locked, though no lock ever found the vault whole with it, after another lock too: the stick is refused and names it.
/// Regression: The person put the thing in by hand, the plan was changed back before the vault was whole, and the vault then counted as the plan's: its stick was written with what the plan keeps elsewhere.
/// Owner: app
#[test]
fn what_an_earlier_plan_put_in_by_hand_is_not_written() {
    let one = at_lock();
    let two = vault_holding(vec![What::Seed(0), What::Seed(1), What::Wallet]);
    let mut f = written(after_a_lock_of(
        past_the_lock(|_| ()),
        Some(file_of(&one, &[0])),
    ));
    assert!(change(&mut f, two).is_empty());
    // Put in by hand, the vault without the plan as it is now: not whole.
    let mut f = after_a_lock_of(f, Some(file_of(&one, &[0, 1])));
    assert_eq!(f.step, Step::Vaults);
    assert!(change(&mut f, one.clone()).is_empty());
    let f = after_a_lock_of(f, Some(file_of(&one, &[0, 1])));
    assert_eq!((f.step, f.adding), (Step::Vaults, true));
    assert_eq!(refused(&f), Some((0, Some(Part::Seed(1)))));
    let f = after_a_lock_of(f, Some(file_of(&one, &[0])));
    assert_eq!((f.step, f.adding), (Step::Write, false));
}
