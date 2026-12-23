//! The strings of a held key's codex32 set: kept with the key once typed back
//! (`docs/CODEX32.md` §9.5), and what is known of one a vault has.

use faraday_app_test::{TestView, test_compute};
use faraday_kernel::Done as Shared;
use faraday_kernel::session::{Change, Done, KeepStrings, StringsKept};
use faraday_keys::vault::SecretIs;
use faraday_text::secret::SecretText;

use super::{codex_facts, codex_set, give, started, vault_of_strings};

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
