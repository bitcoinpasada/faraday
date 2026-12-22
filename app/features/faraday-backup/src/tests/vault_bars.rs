//! A vault of the plan and what the plan keeps out of it (`docs/BACKUP-FLOW.md` §10.2): one that
//! holds another vault's seed is not saved into, and what a vault holds beside the plan is named on
//! its item.

use faraday_app_test::{TestView, test_compute};
use faraday_kernel::StepFlow;
use faraday_kernel::vaults::{
    BackupSaved, Bars, Known, KnownRecord, Name, Part, Stays, Unread, goes, stays,
};
use faraday_keys::vault::IntoRecord;
use faraday_keys::{Part as Kept, Reveal};
use faraday_plan::{Answers, At, Item, Spot, Tag, What};
use faraday_vault::Record;

use super::handover::{in_vaults, planned_as, with_a_passphrase};
use super::on;
use crate::tests_plan::shelf_with;
use crate::{Own, Refusal};

/// The plan of two vaults, a stick each, that hold `first` and `second`, each with the description.
fn in_two(first: Option<What>, second: What) -> Answers {
    let mut answers = in_vaults(2);
    let holds = |w: Option<What>| {
        let seed = w.map(|w| (w, Tag::Secret));
        seed.into_iter().chain([(What::Wallet, Tag::Public)])
    };
    let vaults = [holds(first).collect(), holds(Some(second)).collect()];
    let sticks = answers.map.take().into_iter().flatten().skip(2);
    let vaults = vaults.into_iter().enumerate().map(|(v, holds)| Spot {
        at: At::Vault(v),
        holds,
    });
    answers.map = Some(vaults.chain(sticks).collect());
    answers
}

/// Invariant: Save into for one vault of the plan is refused while the open vault holds a seed only another vault of the plan is to hold, and the item stays to do.
/// Regression: Only what the vault lacked was asked, so a vault that held another's seed was taken and its one stick held enough to spend.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the vault of the test is given the key's record as a vault holds it"
)]
fn a_vault_that_holds_anothers_seed_is_not_saved_into() {
    let held = with_a_passphrase();
    let keys = held.keys_ref();
    let why = Reveal::VaultEntry(Kept::Words);
    let key = keys.key_record(test_compute(), 0, None, true, &[], why);
    let key: Record = key.expect("the key's record").into_record();
    let answers = in_two(None, What::SeedPassphrase(0));
    for (records, refused) in [(vec![key], true), (Vec::new(), false)] {
        let view = TestView::device()
            .with_selftest_passed()
            .with_vaults(Box::new(shelf_with(records)));
        let cx = on(&view, &held);
        let mut flow = planned_as(&held, &answers);
        let _ = flow.own(Own::Open(Item::Vault(0)), &cx);
        let pressed = flow.forward(&cx);
        let is = matches!(pressed, Err(Refusal::VaultHoldsAnothers(_)));
        assert_eq!(is, refused);
    }
}

/// Invariant: A vault that keeps a seed's passphrase with the words the plan wants there alone names it on its item.
/// Regression: The record counted as the words and nothing said the passphrase was in the vault too.
/// Owner: app
#[test]
fn a_passphrase_beside_words_wanted_alone_is_named() {
    let held = with_a_passphrase();
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf_with(Vec::new())));
    let cx = on(&view, &held);
    let answers = in_two(Some(What::Seed(0)), What::SeedPassphrase(0));
    let mut flow = planned_as(&held, &answers);
    let _ = flow.own(Own::Open(Item::Vault(0)), &cx);
    assert!(flow.forward(&cx).is_ok());
    let needs = flow.want(0).iter();
    let holds = needs
        .filter_map(|n| n.more.clone().or(n.is.clone()))
        .map(|n| KnownRecord::of(n, Known::Plans))
        .collect();
    let done = BackupSaved {
        holds,
        wrote: Vec::new(),
        stopped: None,
    };
    let _ = flow.own(Own::VaultSaved(done), &cx);
    let named: Vec<Part> = flow.staying_needs(0).iter().map(|n| n.part).collect();
    assert_eq!(named, [Part::Passphrase(0)]);
}

/// Invariant: A codex32 string this backup wrote into a vault, which the plan no longer keeps anywhere, is still named there once its key is gone, and goes at a save while another vault holds it too.
/// Regression: Read with its key gone the string counted as another, so the backup forgot it had written it: it was neither named nor taken out.
/// Owner: app
#[test]
fn a_string_written_here_is_remembered_without_its_key() {
    let name = Name::string("73c5da0a", 2, *b"cash", b'c');
    let wrote = [name.clone()];
    let mut held = KnownRecord::of(name.clone(), Known::Unknown(Unread::NoKey));
    let bars = Bars::default();
    let named = stays(&[], &bars, std::slice::from_ref(&held), &wrote);
    assert!(named == [Stays::Record(name)]);
    held.beside = true;
    assert!(goes(&[], &bars, &wrote, &held));
}
