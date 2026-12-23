//! A vault of the plan and what the plan keeps out of it (`docs/BACKUP-FLOW.md` §10.2): one that
//! holds another vault's seed is not saved into, and what a vault holds beside the plan is named on
//! its item.

use faraday_app_test::test_compute;
use faraday_kernel::vaults::{BackupSaved, Known, KnownRecord, Part};
use faraday_keys::vault::IntoRecord;
use faraday_keys::{Part as Kept, Reveal};
use faraday_plan::{Answers, At, Item, Spot, Tag, What};
use faraday_vault::Record;

use super::handover::{in_vaults, planned_as, with, with_a_passphrase};
use super::{go_on, is_done, on, tell};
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
        let view = with(shelf_with(records));
        let cx = on(&view, &held);
        let mut state = planned_as(&held, &answers);
        let _ = tell(&mut state, &cx, Own::Open(Item::Vault(0)));
        let pressed = go_on(&mut state, &cx);
        assert_eq!(pressed.changes.is_empty(), refused);
        let why = state.refused();
        assert_eq!(matches!(why, Some(Refusal::VaultHoldsAnothers(_))), refused);
        assert!(!is_done(&state, Item::Vault(0)));
    }
}

/// Invariant: A vault that keeps a seed's passphrase with the words the plan wants there alone names it on its item.
/// Regression: The record counted as the words and nothing said the passphrase was in the vault too.
/// Owner: app
#[test]
fn a_passphrase_beside_words_wanted_alone_is_named() {
    let held = with_a_passphrase();
    let view = with(shelf_with(Vec::new()));
    let cx = on(&view, &held);
    let answers = in_two(Some(What::Seed(0)), What::SeedPassphrase(0));
    let mut state = planned_as(&held, &answers);
    let _ = tell(&mut state, &cx, Own::Open(Item::Vault(0)));
    assert_eq!(go_on(&mut state, &cx).changes.len(), 1);
    let needs = state.inner().want(0).iter();
    let holds = needs
        .filter_map(|n| n.more.clone().or(n.is.clone()))
        .map(|n| KnownRecord::of(n, Known::Plans))
        .collect();
    let done = BackupSaved {
        holds,
        wrote: Vec::new(),
        stopped: None,
    };
    let _ = tell(&mut state, &cx, Own::VaultSaved(done));
    let named: Vec<Part> = state
        .inner()
        .staying_needs(0)
        .iter()
        .map(|n| n.part)
        .collect();
    assert_eq!(named, [Part::Passphrase(0)]);
}
