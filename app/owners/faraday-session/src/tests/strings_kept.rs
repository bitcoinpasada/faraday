//! The strings of a held key's codex32 set: kept with the key once typed back
//! (`docs/CODEX32.md` §9.5), and what is known of one a vault has.

use faraday_app_test::{TestView, test_compute};
use faraday_kernel::Done as Shared;
use faraday_kernel::session::{
    Change, Done, KeepStrings, StringTaken, StringsKept, TakeString, WantedString,
};
use faraday_keys::vault::SecretIs;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use super::{Vaults, codex_facts, codex_set, give, named_set, started, vault_of_strings};

/// Invariant: Strings typed back are kept with their key, though it was loaded from its seed alone and knew no set, and strings of another seed are not.
/// Regression: Nothing gave them to the session, so a vault that was to hold one could never take it: the way on it named led nowhere.
/// Owner: app
#[test]
fn strings_typed_back_are_kept_with_their_key() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let seed: Vec<u8> = (1..=16).collect();
    let other: Vec<u8> = (21..=36).collect();
    let keys = state.store.keys_mut();
    let key = keys.add_seed(cx.compute, &seed, "").expect("a key");
    let mut keep = |n, set: &[String]| {
        let keep = KeepStrings {
            key,
            set: codex_facts(set),
            strings: set[..2].iter().map(|s| SecretText::of(s)).collect(),
        };
        let fx = give(&mut state, &cx, n, Change::KeepStrings(keep));
        let kept = matches!(
            fx.dones.first(),
            Some((_, Shared::Session(Done::KeepStrings(StringsKept::Kept))))
        );
        (kept, state.store.keys().holds_codex32(0, b'a'))
    };
    assert_eq!(keep(1, &codex_set(&other, 1)), (false, false));
    assert_eq!(keep(2, &codex_set(&seed, 1)), (true, true));
}

/// Invariant: Strings of an older set of the same name take the place of none the key keeps, and none of them is kept, though they rebuild the key among themselves: given by a backup they are said to differ, and a vault's are left.
/// Regression: The strings given proved each other and replaced the key's, so an older set's string counted as the plan's after it.
/// Owner: app
#[test]
fn an_older_sets_strings_replace_none_of_the_keys() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let seed: Vec<u8> = (1..=16).collect();
    let (now, old) = (codex_set(&seed, 1), codex_set(&seed, 2));
    let keys = state.store.keys_mut();
    let key = keys.add_seed(cx.compute, &seed, "").expect("a key");
    assert!(keys.set_codex32(0, Some(codex_facts(&now))));
    let two = [now[0].as_str(), now[2].as_str()];
    assert_eq!(keys.keep_codex32(cx.compute, 0, &two), 2);
    let all: Vec<&str> = old.iter().map(String::as_str).collect();
    assert_eq!(keys.keep_codex32(cx.compute, 0, &all), 0);
    let mut given = |n, strings: &[&String]| {
        let keep = KeepStrings {
            key,
            set: codex_facts(&now),
            strings: strings.iter().map(|s| SecretText::of(s)).collect(),
        };
        let fx = give(&mut state, &cx, n, Change::KeepStrings(keep));
        let keys = state.store.keys();
        let is = |s: &String| keys.codex32_reads_as(0, s.as_bytes()[8], s.as_bytes());
        let has = [is(&now[0]), is(&now[1]), is(&now[2])];
        match fx.dones.into_iter().next() {
            Some((_, Shared::Session(Done::KeepStrings(kept)))) => (kept, has),
            _ => panic!("an answer"),
        }
    };
    let own = [Some(true), None, Some(true)];
    assert_eq!(given(1, &[&old[0], &old[1]]), (StringsKept::Differs, own));
    assert_eq!(given(2, &[&old[1]]), (StringsKept::Nothing, own));
    let whole = [Some(true); 3];
    assert_eq!(given(3, &[&now[1]]), (StringsKept::Kept, whole));
}

/// Invariant: A string a vault has is told from an older set's of the same name by comparing it with the session's or by proving it with the others the key holds, never with the vault's own; what was found of that record is known while its key is out, and not once the key is back with nothing to tell it by.
/// Regression: A string that could not be compared counted as the key's own; and one that had been, beside the same key loaded from another set, went on counting as the plan's.
/// Owner: app
#[test]
fn a_vaults_string_is_compared_proved_or_not_known() {
    let c = test_compute();
    let seed: Vec<u8> = (1..=16).collect();
    let (now, old) = (codex_set(&seed, 1), codex_set(&seed, 2));
    let network = faraday_bip::keys::Network::Mainnet;
    let with = |strings: &[&String]| {
        let mut keys = faraday_keys::Keys::on(network, true);
        keys.add_seed(c, &seed, "").expect("a key");
        assert!(keys.set_codex32(0, Some(codex_facts(&now))));
        let refs: Vec<&str> = strings.iter().map(|s| s.as_str()).collect();
        assert_eq!(keys.keep_codex32(c, 0, &refs), refs.len());
        keys
    };
    let (all, two, none) = (
        with(&[&now[0], &now[1], &now[2]]),
        with(&[&now[0], &now[2]]),
        with(&[]),
    );
    let gone = faraday_keys::Keys::on(network, true);
    let of = all.info(0).expect("a key").fingerprint.0;
    let vault = || {
        let store = vault_of_strings(of, &[&now[1], &old[1], &old[0]]);
        let id = store.ids().next().expect("open");
        let at: Vec<usize> = store
            .records(id)
            .of(faraday_vault::records::kind::CODEX32_SHARE)
            .map(|x| x.0)
            .collect();
        (store, id, at)
    };
    let (store, id, at) = vault();
    let is = |keys, n: usize| store.secret_is(c, keys, id, at[n]);
    assert_eq!(is(&gone, 0), Some(SecretIs::NoKey));
    assert_eq!(is(&none, 0), Some(SecretIs::FewStrings));
    assert_eq!(is(&none, 1), Some(SecretIs::FewStrings));
    assert_eq!(is(&two, 0), Some(SecretIs::TheKeys));
    assert_eq!(is(&two, 1), Some(SecretIs::Another));
    assert_eq!(is(&gone, 0), Some(SecretIs::TheKeys));
    assert_eq!(is(&none, 0), Some(SecretIs::FewStrings));
    assert_eq!(is(&gone, 0), Some(SecretIs::NoKey));
    let (store, id, at) = vault();
    let is = |keys, n: usize| store.secret_is(c, keys, id, at[n]);
    assert_eq!(is(&all, 0), Some(SecretIs::TheKeys));
    assert_eq!(is(&all, 1), Some(SecretIs::Another));
}

/// What the session makes of `typed`, the first of them asked for as one of `set`, with the strings
/// `in_vault` in an open vault, while the key of `held` is loaded from its seed alone; and whether
/// that key then keeps a string there and knows a set.
fn taken(
    held: &[u8],
    in_vault: &[&str],
    set: &[String],
    typed: &[&str],
) -> (StringTaken, bool, bool) {
    let mut keys = faraday_keys::Keys::on(faraday_bip::keys::Network::Mainnet, true);
    let key = keys.add_seed(test_compute(), &(1..=16).collect::<Vec<u8>>(), "");
    let key = key.expect("a key");
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(Vaults(vault_of_strings(key.0, in_vault))));
    let cx = view.ctx();
    let mut state = started(&view);
    let keys = state.store.keys_mut();
    keys.add_seed(cx.compute, held, "").expect("a key");
    let facts = codex_facts(set);
    let at = typed[0].as_bytes()[8];
    let take = TakeString {
        wanted: WantedString {
            key,
            threshold: facts.threshold,
            identifier: Text::from_utf8_lossy(&facts.identifier),
            length: facts.length,
            unknown: 0,
            indices: facts.strings.iter().map(|x| x.0).collect(),
            index: at,
        },
        strings: typed.iter().map(|s| SecretText::of(s)).collect(),
    };
    let fx = give(&mut state, &cx, 1, Change::TakeString(take));
    let Some((_, Shared::Session(Done::TakeString(taken)))) = fx.dones.first() else {
        panic!("the change is answered")
    };
    let keys = state.store.keys();
    let knows = keys.info(0).is_some_and(|k| k.codex32.is_some());
    (*taken, keys.holds_codex32(0, at), knows)
}

/// Invariant: One string typed from its copy is kept with its key, though the key was loaded from its seed alone and knew no set, where the open vaults have the others that prove it.
/// Regression: The key was refused as loaded already and none of the strings typed was kept, so a vault that was to hold one could never take it while its key was here.
/// Owner: app
#[test]
fn one_string_typed_from_its_copy_is_kept_with_the_key_loaded() {
    let seed: Vec<u8> = (1..=16).collect();
    let set = codex_set(&seed, 1);
    assert_eq!(
        taken(&seed, &[&set[0]], &set, &[&set[1]]),
        (StringTaken::Kept, true, true)
    );
}

/// Invariant: A string that no other here proves is proved by another of its set typed after it, and kept.
/// Regression: With the rest of the set on paper alone the string was refused for good while its key was loaded.
/// Owner: app
#[test]
fn a_string_is_proved_by_another_typed_after_it() {
    let seed: Vec<u8> = (1..=16).collect();
    let set = codex_set(&seed, 1);
    let both = [&*set[1], &*set[0]];
    assert_eq!(
        taken(&seed, &[], &set, &both),
        (StringTaken::Kept, true, true)
    );
}

/// Invariant: A string of another seed's set of the same name, one that too few strings are here to prove and one whose key is not loaded are each refused as that, and the key keeps nothing and knows no set after it.
/// Regression: The plan's set became the key's before the string was proved, or a string of another seed was kept with it, so a vault was given a share that does not rebuild the wallet's seed.
/// Owner: app
#[test]
fn a_string_not_proved_of_its_key_changes_nothing() {
    let seed: Vec<u8> = (1..=16).collect();
    let other: Vec<u8> = (21..=36).collect();
    let (set, others) = (codex_set(&seed, 1), codex_set(&other, 1));
    for (held, in_vault, string, says) in [
        (&seed, vec![&*set[0]], &others[1], StringTaken::OtherSeed),
        (&seed, vec![], &set[1], StringTaken::Unproved),
        (&other, vec![&*set[0]], &set[1], StringTaken::NoKey),
    ] {
        assert_eq!(
            taken(held, &in_vault, &set, &[string]),
            (says, false, false)
        );
    }
}

/// What becomes of the key loaded with the strings of an older set, named otherwise, when the string
/// at C of the plan's is `typed` first, with `in_vault` in an open vault: the answer, whether the
/// key knows the plan's set, and how many of each set's strings it keeps.
fn taken_over_an_older_set(
    typed: [Option<usize>; 2],
    in_vault: &[usize],
) -> (StringTaken, bool, [usize; 2]) {
    let seed: Vec<u8> = (1..=16).collect();
    let (old, now) = (codex_set(&seed, 1), named_set(&seed, 2, 9));
    let mut keys = faraday_keys::Keys::on(faraday_bip::keys::Network::Mainnet, true);
    let key = keys.add_seed(test_compute(), &seed, "").expect("a key");
    let held: Vec<&str> = in_vault.iter().map(|&n| now[n].as_str()).collect();
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(Vaults(vault_of_strings(key.0, &held))));
    let cx = view.ctx();
    let mut state = started(&view);
    let keys = state.store.keys_mut();
    keys.add_seed(cx.compute, &seed, "").expect("a key");
    assert!(keys.set_codex32(0, Some(codex_facts(&old))));
    let both = [old[0].as_str(), old[2].as_str()];
    assert_eq!(keys.keep_codex32(cx.compute, 0, &both), 2);
    let facts = codex_facts(&now);
    let strings: Vec<SecretText> = typed
        .iter()
        .flatten()
        .map(|&n| SecretText::of(&now[n]))
        .collect();
    let take = TakeString {
        wanted: WantedString {
            key,
            threshold: facts.threshold,
            identifier: Text::from_utf8_lossy(&facts.identifier),
            length: facts.length,
            unknown: 0,
            indices: facts.strings.iter().map(|x| x.0).collect(),
            index: now[1].as_bytes()[8],
        },
        strings,
    };
    let fx = give(&mut state, &cx, 1, Change::TakeString(take));
    let Some((_, Shared::Session(Done::TakeString(taken)))) = fx.dones.first() else {
        panic!("the change is answered")
    };
    let keys = state.store.keys();
    let knows = keys.info(0).and_then(|k| k.codex32.as_ref());
    let is_now = knows.is_some_and(|f| f.identifier == facts.identifier);
    let count = |set: &[String]| {
        let own =
            |s: &&String| keys.codex32_reads_as(0, s.as_bytes()[8], s.as_bytes()) == Some(true);
        set.iter().filter(own).count()
    };
    (*taken, is_now, [count(&old), count(&now)])
}

/// Invariant: A string of the plan's set is taken with its key though the key was loaded from an older set of another name, proved by an open vault's string of that set or by one typed after it; the older set gives way. With too few strings to prove it nothing changes, and the key keeps the older set's strings.
/// Regression: Only strings of the set the key knew could prove one, so no string of the plan's set was ever taken, however many right ones were typed; and a refusal that came after the set was replaced had dropped the older one's strings.
/// Owner: app
#[test]
fn a_string_of_the_plans_set_is_proved_while_its_key_knows_an_older_one() {
    let kept = (StringTaken::Kept, true, [0, 2]);
    assert_eq!(taken_over_an_older_set([Some(1), None], &[0]), kept);
    assert_eq!(taken_over_an_older_set([Some(1), Some(0)], &[]), kept);
    let nothing = (StringTaken::Unproved, false, [2, 0]);
    assert_eq!(taken_over_an_older_set([Some(1), None], &[]), nothing);
}
