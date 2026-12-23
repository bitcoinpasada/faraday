//! The shares of a split seed in the Inbox: a set is known by the shares it holds, whatever lies
//! beside it, and what is listed loads.

use faraday_app_test::TestView;
use faraday_bip::codex32::Codex32;
use faraday_bip::slip39::{Ems, GroupSpec, Share, split_ems};
use faraday_kernel::session::{self, FoundSeed, Read};
use faraday_kernel::{Ctx, FileId};
use faraday_strings::EN;
use faraday_text::Text;

use super::{add_shares, arrive, started};
use crate::State;

/// A SLIP-39 set of the seed `secret` encrypts to, its shares' words by group, then member. `fill`
/// stands for the randomness, so two fills are two splits of one seed.
fn slip(id: u16, secret: u8, need: u8, groups: &[(u8, u8)], fill: u8) -> Vec<String> {
    let ems = Ems::new(id, false, 0, &[secret; 16]).expect("an EMS");
    let specs: Vec<GroupSpec> = groups
        .iter()
        .map(|&(threshold, count)| GroupSpec { threshold, count })
        .collect();
    let n = groups.iter().map(|g| usize::from(g.1)).sum();
    let mut out: Vec<Share> = (0..n).map(|_| Share::default()).collect();
    let mut next = fill;
    let mut random = |bytes: &mut [u8]| {
        for b in bytes {
            next = next.wrapping_mul(29).wrapping_add(113);
            *b = next;
        }
    };
    let made = split_ems(&ems, need, &specs, &mut random, &mut out).expect("a split");
    assert_eq!(made, n);
    out.iter().map(words).collect()
}

fn words(share: &Share) -> String {
    let words: Vec<&str> = (0..share.word_count()).map(|i| share.word(i)).collect();
    words.join(" ")
}

/// A codex32 set, 2 of 3, of the seed `secret`.
#[expect(
    clippy::disallowed_methods,
    reason = "a test makes its own strings; nothing here is a person's key"
)]
fn codex(id: [u8; 4], secret: u8, fill: u8) -> Vec<String> {
    let whole = Codex32::from_seed(2, id, &[secret; 16]).expect("a secret");
    let set = whole.split(2, 3, &[fill; 64]).expect("a split");
    set.iter()
        .map(|s| s.encode().as_str().to_string())
        .collect()
}

/// The secret string of the set [`codex`] splits.
#[expect(
    clippy::disallowed_methods,
    reason = "a test makes its own strings; nothing here is a person's key"
)]
fn secret(id: [u8; 4], secret: u8) -> String {
    let whole = Codex32::from_seed(2, id, &[secret; 16]).expect("a secret");
    whole.encode().as_str().to_string()
}

/// An Inbox with one file for each of `texts`, and the files' handles.
fn inbox(cx: &Ctx<'_>, view: &TestView, texts: &[&String]) -> (State, Vec<FileId>) {
    let mut state = started(view);
    let mut ids = Vec::new();
    for (n, text) in (1u32..).zip(texts) {
        let name = format!("{n}.txt");
        ids.push(arrive(&mut state, cx, n, &name, text.as_bytes()).file);
    }
    (state, ids)
}

/// Each way to `seed` loads it: the files of the way alone, given as Load gives them.
fn every_way_loads(cx: &Ctx<'_>, view: &TestView, seed: &FoundSeed, texts: &[(FileId, &String)]) {
    for way in ways(seed) {
        let strings: Vec<&str> = way
            .iter()
            .map(|id| {
                let (_, text) = texts.iter().find(|(i, _)| i == id).expect("a file");
                text.as_str()
            })
            .collect();
        let mut fresh = started(view);
        let answer = add_shares(&mut fresh, cx, 1, &strings);
        assert!(
            matches!(answer, session::Done::AddKey(Ok(_))),
            "a listed set loads"
        );
        let made = fresh.keys().info(0).map(|k| k.fingerprint);
        assert_eq!(made, Some(seed.fingerprint));
    }
}

fn ways(seed: &FoundSeed) -> Vec<Vec<FileId>> {
    seed.sets.clone()
}

/// The one seed `texts` give, loaded each way it is listed; no line says anything is missing.
fn one_seed(texts: &[&String], sets: usize, each: usize) {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let (state, ids) = inbox(&cx, &view, texts);
    let [seed] = state.found().seeds.as_slice() else {
        panic!("one seed is listed");
    };
    let by_id: Vec<(FileId, &String)> = ids.iter().copied().zip(texts.iter().copied()).collect();
    every_way_loads(&cx, &view, seed, &by_id);
    let ways = ways(seed);
    assert_eq!(ways.len(), sets);
    assert!(ways.iter().all(|w| w.len() == each));
    // Every file of the set, a spare one too, is one of a set that is whole.
    assert!(ids.iter().all(|id| state.found().shares_enough(*id)));
    assert!(state.found().waiting.is_empty());
}

/// `texts` give no seed, and the one line said of them is `line` of `counts`.
fn no_seed(texts: &[&String], line: &str, counts: &[u64]) {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let (state, _) = inbox(&cx, &view, texts);
    assert!(state.found().seeds.is_empty());
    let counts: Vec<_> = counts.iter().map(|n| Text::num(*n)).collect();
    let counts: Vec<&str> = counts.iter().map(|n| &**n).collect();
    assert_eq!(state.found().waiting, vec![Text::fill(line, &counts)]);
}

/// Invariant: A set with more shares than it needs is one seed, loaded by as many as it needs, for SLIP-39, for its groups and for codex32 alike.
/// Regression: All three shares of a two of three set were handed on together, which the recovery refuses, so a person with every share they made was told "3 of 2" and could load nothing.
/// Owner: app
/// Slow (over 0.1 s): each seed found and loaded is a SLIP-39 stretch.
#[test]
fn a_set_with_spare_shares_is_listed_and_loads() {
    let s = slip(7, 1, 1, &[(2, 3)], 1);
    one_seed(&[&s[0], &s[1], &s[2]], 1, 2);
    let c = codex(*b"cash", 1, 1);
    one_seed(&[&c[0], &c[1], &c[2]], 1, 2);
    one_seed(&[&c[0], &secret(*b"cash", 1), &c[1]], 1, 2);
    // Two of three groups are needed: all three are here, one of them with a spare share.
    let g = slip(7, 1, 2, &[(2, 3), (1, 1), (2, 2)], 1);
    one_seed(&[&g[0], &g[1], &g[2], &g[3], &g[4], &g[5]], 1, 3);
}

/// Invariant: Two sets of one seed are two ways to it, each whole by itself, also where a new split kept the old identifier and only the shares' digest tells the two apart.
/// Regression: The files of both sets were given together as one key, which is refused, so a person who kept their old shares beside their new ones could load neither.
/// Owner: app
/// Slow (over 0.1 s): each set found and loaded is a SLIP-39 stretch.
#[test]
fn two_sets_of_one_seed_each_load() {
    let old = slip(7, 1, 1, &[(2, 3)], 1);
    let new = slip(7, 1, 1, &[(2, 3)], 2);
    assert_ne!(old[0], new[0]);
    one_seed(&[&old[0], &new[1], &new[0], &old[2]], 2, 2);
    let (a, b) = (codex(*b"cash", 1, 1), codex(*b"seed", 1, 2));
    one_seed(&[&a[0], &b[0], &a[1], &b[1]], 2, 2);
}

/// Invariant: Shares that do not agree make no seed, and their line never says there are as many as are needed.
/// Regression: Strings of two sets were combined into a seed that is neither's, or two different shares at one place read "2 of 2" with no seed and nothing to say why.
/// Owner: app
#[test]
fn shares_that_do_not_agree_are_no_seed() {
    let (old, new) = (slip(7, 1, 1, &[(2, 3)], 1), slip(7, 1, 1, &[(2, 3)], 2));
    // One share of each split: together they are two, and make nothing.
    no_seed(&[&old[0], &new[1]], EN.inbox_slip_39_apart, &[2]);
    // Two different shares at one place are one of the two needed.
    no_seed(&[&old[0], &new[0]], EN.inbox_slip_39_shares, &[1, 2]);
    // A share that is a whole set has no digest: another beside it leaves no way to tell.
    let (one, other) = (slip(7, 1, 1, &[(1, 1)], 1), slip(7, 2, 1, &[(1, 1)], 1));
    no_seed(&[&one[0], &other[0]], EN.inbox_slip_39_apart, &[2]);
    // codex32 has no digest: a third string that is not of the set, or two at one place.
    let (a, b) = (codex(*b"cash", 1, 1), codex(*b"cash", 1, 2));
    no_seed(&[&a[0], &a[1], &b[2]], EN.inbox_codex32_apart, &[3]);
    no_seed(&[&a[0], &b[0], &a[1]], EN.inbox_codex32_apart, &[3]);
    // Nor is the secret string itself offered beside strings that do not give it.
    let s = secret(*b"cash", 1);
    no_seed(&[&s, &a[0], &b[2]], EN.inbox_codex32_apart, &[3]);
}

/// Invariant: A share of another split beside a whole set keeps the set from nothing: its seed is listed and loads, and the share is counted for the set it is of.
/// Regression: Any two shares were taken in the order they came, so one old share among the new ones hid a seed the person had enough shares of.
/// Owner: app
/// Slow (over 0.1 s): each set found and loaded is a SLIP-39 stretch.
#[test]
fn a_share_of_another_split_does_not_hide_a_whole_set() {
    let (old, new) = (slip(7, 1, 1, &[(2, 3)], 1), slip(7, 1, 1, &[(2, 3)], 2));
    let texts = [&old[0], &new[1], &new[2]];
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let (state, ids) = inbox(&cx, &view, &texts);
    let [seed] = state.found().seeds.as_slice() else {
        panic!("the new split's seed is listed");
    };
    assert_eq!(seed.sets, vec![vec![ids[1], ids[2]]]);
    let by_id: Vec<(FileId, &String)> = ids.iter().copied().zip(texts).collect();
    every_way_loads(&cx, &view, seed, &by_id);
    let short = Text::fill(EN.inbox_slip_39_shares, &[&Text::num(1), &Text::num(2)]);
    assert_eq!(state.found().waiting, vec![short]);
}

/// Invariant: A share that is a whole set by itself, beside a set of the same seed and header, is another way to that seed; one that gives another seed is said to make none.
/// Regression: The old single share was put aside once a digest spoke for the new set, so its file was said to make no seed and lost its Restore.
/// Owner: app
/// Slow (over 0.1 s): each set found and loaded is a SLIP-39 stretch.
#[test]
fn a_single_share_beside_a_set_of_its_seed_loads_too() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let new = slip(7, 1, 1, &[(2, 3)], 2);
    for (secret, ways) in [(1, 2), (9, 1)] {
        let alone = slip(7, secret, 1, &[(1, 1)], 1).remove(0);
        let texts = [&alone, &new[0], &new[1]];
        let (state, ids) = inbox(&cx, &view, &texts);
        let [seed] = state.found().seeds.as_slice() else {
            panic!("the set's seed is listed");
        };
        let by_id: Vec<(FileId, &String)> = ids.iter().copied().zip(texts).collect();
        every_way_loads(&cx, &view, seed, &by_id);
        assert_eq!(seed.sets.len(), ways);
        assert_eq!(state.found().shares_enough(ids[0]), ways == 2);
        assert_eq!(state.found().waiting.is_empty(), ways == 2);
    }
}

/// Invariant: Where the shares of two splits are too many to try, the line says so, and with the other split's shares gone the set they hid is listed.
/// Regression: The line said that shares which make a seed do not make one, so a person would take a good backup for a bad one.
/// Owner: app
#[test]
fn shares_too_many_to_try_are_not_said_to_make_no_seed() {
    // One old share at the first place: 1716 choices of 7 of 14 begin with it.
    let old = slip(7, 1, 1, &[(7, 14)], 1);
    let new = slip(7, 1, 1, &[(7, 14)], 2);
    let mut texts: Vec<&String> = vec![&old[0]];
    texts.extend(&new[1..]);
    no_seed(&texts, EN.inbox_slip_39_untried, &[14]);
    one_seed(&texts[1..], 1, 7);
}

/// Invariant: A SLIP-39 set of several groups that is short of one says how many groups are whole of how many are needed.
/// Regression: Every group's shares were counted against the first share's threshold, so a set short of a group read "3 of 2" or "1 of 1" and no seed was listed.
/// Owner: app
#[test]
fn a_set_short_of_a_group_counts_its_groups() {
    let g = slip(7, 1, 2, &[(1, 1), (2, 3)], 1);
    no_seed(&[&g[0]], EN.inbox_slip_39_groups, &[1, 2]);
    no_seed(&[&g[0], &g[1]], EN.inbox_slip_39_groups, &[1, 2]);
    no_seed(&[&g[1]], EN.inbox_slip_39_groups, &[0, 2]);
}

/// Invariant: The search for shares that agree ends soon whatever the files hold: many shares at fewer places than a set needs are given up at once, and no more choices are tried than allowed.
/// Regression: Files of one header with several shares at each of fifteen places, for a set that needs sixteen, were searched through every mix of them, so a stick could hang the Inbox.
/// Owner: app
#[test]
fn the_search_for_shares_that_agree_is_bounded() {
    let steps = core::cell::Cell::new(0u32);
    let place = |i: usize| {
        steps.set(steps.get() + 1);
        u8::try_from(i / 3).unwrap_or(u8::MAX)
    };
    let from: Vec<usize> = (0..45).collect();
    let mut tries = 1000;
    let found = crate::shares::choose(&from, 16, &place, &mut |_| false, &mut tries);
    assert!(found.is_none() && tries == 1000, "no choice is whole");
    assert!(steps.get() < 1000, "{} steps", steps.get());
    // Enough places, and nothing agrees: the tries are what ends it.
    steps.set(0);
    let mut asked = 0;
    let mut none = |_: &[usize]| {
        asked += 1;
        false
    };
    assert!(crate::shares::choose(&from, 8, &place, &mut none, &mut tries).is_none());
    assert_eq!((asked, tries), (1000, 0));
    assert!(steps.get() < 1_000_000, "{} steps", steps.get());
}

/// Invariant: A key taken in with what a corrected codex32 string leaves it carries that for the session, never weakened by a later load, and none does after a lock; a key refused leaves nothing.
/// Regression: A key loaded from a corrected string reads as one typed right, or the caution goes when the key is loaded again.
/// Owner: app
#[test]
fn a_corrected_strings_key_carries_its_mark_for_the_session() {
    use faraday_kernel::AtLock;
    use faraday_kernel::session::{AddKey, Change, KeyInput, Mark};
    use faraday_text::secret::SecretText;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let string = secret(*b"name", 9);
    let add = |state: &mut State, n: u32, mark| {
        let key = KeyInput::Shares(vec![SecretText::of(&string)]).marked(mark);
        let passphrase = None;
        let _ = super::give(state, &cx, n, Change::AddKey(AddKey { key, passphrase }));
        state.keys().first().map(|k| k.fingerprint)
    };
    let fp = add(&mut state, 1, Some(Mark::Repaired)).expect("the key is in");
    assert_eq!(state.key_mark(fp), Some(Mark::Repaired));
    // Loaded again, typed again from the paper: the stronger caution stays.
    let id = state.key_ids()[0];
    let gone = Change::RemoveKey(session::RemoveKey(id));
    let _ = super::give(&mut state, &cx, 2, gone);
    assert_eq!(state.keys().len(), 0);
    assert_eq!(add(&mut state, 3, Some(Mark::Corrected)), Some(fp));
    assert_eq!(state.key_mark(fp), Some(Mark::Repaired));
    state.at_lock();
    assert_eq!(state.key_mark(fp), None);
}
