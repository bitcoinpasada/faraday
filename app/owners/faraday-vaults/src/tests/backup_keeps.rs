//! What Back up's Save into takes out of a vault, and what it never does (`docs/BACKUP-FLOW.md`
//! §10.2, `docs/CODEX32.md` §9.5): a secret goes only while it is held elsewhere too, another
//! string under the name of the plan's only with the person's yes, and a vault that holds what
//! only another vault of the plan is to hold is not sealed for the backup.

use faraday_app_test::TestView;
use faraday_bip::keys::Fingerprint;
use faraday_kernel::vaults::{
    BackupLock, BackupRefusal, BackupSave, Bars, Gap, LockRefused, LockVault, Name, Need, Part,
    SaveFrom, SetName, ShareText, share_digest, stays, wallet_same,
};
use faraday_keys::fp_text;
use faraday_keys::vault::VaultId;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use super::{kept_open_for_tests, plan_save, plan_wallet, start};
use crate::State;
use crate::save_tests::asked;

/// Strings A and C of a set of threshold 2.
const SET: [&str; 2] = [
    "MS12NAMEA320ZYXWVUTSRQPNMLKJHGFEDCAXRPP870HKKQRM",
    "MS12NAMECACDEFGHJKLMNPQRSTUVWXYZ023FTR2GDZMPY6PN",
];

/// A Save into `vault` of `parts`, of which this backup wrote `wrote`, with `bars` kept out.
fn save(vault: VaultId, parts: Vec<(Need, SaveFrom)>, bars: Bars, wrote: Vec<Name>) -> BackupSave {
    BackupSave {
        vault,
        wallet: wallet_same(&plan_wallet().0),
        parts,
        bars,
        replace: false,
        wrote,
        without: Vec::new(),
        plan: None,
    }
}

fn need(part: Part, is: Name) -> Need {
    Need {
        part,
        is: Some(is),
        more: None,
    }
}

/// String A of another set of the same threshold and name.
#[expect(
    clippy::disallowed_methods,
    reason = "a mint: another set under the name of the test's"
)]
fn another_a() -> String {
    use faraday_bip::codex32::{Codex32, symbols_for};
    let secret = Codex32::from_seed(2, *b"name", &[0x5a; 16]).expect("a secret");
    let fresh = vec![9; symbols_for(16)];
    let made = secret.split(2, 3, &fresh).expect("a split");
    let strings = made.iter().map(|s| s.encode().as_str().to_lowercase());
    let named = |s: &String| s.starts_with("ms12namea");
    strings.into_iter().find(named).expect("string A")
}

fn count(state: &State, id: VaultId, kind: u8) -> usize {
    state.open.store.records(id).of(kind).count()
}

/// Codex32 share record `string` of key `fp`.
fn share(string: &str, fp: Fingerprint) -> Record {
    Record::new(kind::CODEX32_SHARE)
        .with(field::CODEX32_STRING, string.as_bytes())
        .with(field::CODEX32_KEY, &fp.0)
}

/// Invariant: A key this backup put in a vault, which the plan no longer puts there, is taken out while the key is loaded and stays once it is not.
/// Regression: The save took it out whether or not anything else held it: after Remove every key, moving the seed to another vault deleted its only copy.
/// Owner: app
#[test]
fn a_key_held_nowhere_else_is_not_taken_out() {
    let seed = faraday_testkit::test_seeds()[0];
    let loaded = TestView::device().with_selftest_passed().with_key(seed);
    let bare = TestView::device().with_selftest_passed();
    let mut state = start(&loaded);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let cx = loaded.ctx();
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let token = Name::key(&fp_text(fp), false);
    let key = SaveFrom::Key(faraday_kernel::KeyId::minted(0), fp, false);
    let parts = vec![(need(Part::Seed(0), token.clone()), key)];
    let saved = asked(
        &mut state,
        save(id, parts, Bars::default(), Vec::new()),
        &cx,
    );
    assert_eq!((saved.stopped, &saved.wrote), (None, &vec![token]));

    let moved = |wrote| save(id, Vec::new(), Bars::default(), wrote);
    let kept = asked(&mut state, moved(saved.wrote), &bare.ctx());
    assert_eq!(count(&state, id, kind::KEY), 1, "its only copy");
    let _ = asked(&mut state, moved(kept.wrote), &cx);
    assert_eq!(count(&state, id, kind::KEY), 0);
}

/// Invariant: A key this backup put in a vault stays there while anything the plan puts in the vault is still lacking.
/// Regression: What could not be written was passed over and the rest taken out, so a save that failed still deleted.
/// Owner: app
#[test]
fn nothing_goes_out_while_something_is_lacking() {
    let seed = faraday_testkit::test_seeds()[0];
    let view = TestView::device().with_selftest_passed().with_key(seed);
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let token = Name::key(&fp_text(fp), false);
    let key = SaveFrom::Key(faraday_kernel::KeyId::minted(0), fp, false);
    let parts = vec![(need(Part::Seed(0), token), key)];
    let saved = asked(
        &mut state,
        save(id, parts, Bars::default(), Vec::new()),
        &cx,
    );
    let other = need(Part::Seed(1), Name::key("01020304", false));
    let parts = vec![(other, SaveFrom::Nowhere)];
    let answer = asked(
        &mut state,
        save(id, parts, Bars::default(), saved.wrote),
        &cx,
    );
    let why = answer.stopped.map(|r| r.why);
    assert_eq!(why, Some(BackupRefusal::Lacks(Gap::Missing(Part::Seed(1)))));
    assert_eq!(count(&state, id, kind::KEY), 1);
}

/// Invariant: A vault that holds a codex32 string of the same header as the plan's and another text lacks the plan's: the save asks first, and replaces it with the person's yes.
/// Regression: A string was told by its header alone, so an old set's string passed for the new one and the new one was in no backup.
/// Owner: app
#[test]
fn an_old_string_under_the_same_name_is_replaced_only_with_a_yes() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_codex32_key(&SET);
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let old = another_a();
    let store = &mut state.open.store;
    store.insert(id, share(&old, fp)).expect("room");
    let token = Name::string(&fp_text(fp), 2, *b"name", b'a');
    let ask = |replace| BackupSave {
        replace,
        ..save(
            id,
            vec![(
                need(Part::String(0, 29), token.clone()),
                SaveFrom::String(fp, b'a'),
            )],
            Bars::default(),
            Vec::new(),
        )
    };
    let holds = |state: &State, text: &str| {
        let shares = state.open.store.records(id).of(kind::CODEX32_SHARE);
        let as_it_is = share(text, fp);
        shares.filter(|(_, r)| r.same_fields(&as_it_is)).count()
    };
    let why = asked(&mut state, ask(false), &cx).stopped.map(|r| r.why);
    assert!(matches!(why, Some(BackupRefusal::Put(put)) if put.asks()));
    assert_eq!(holds(&state, &old), 1);
    assert_eq!(asked(&mut state, ask(true), &cx).stopped, None);
    assert_eq!(holds(&state, &old), 0);
    assert_eq!(count(&state, id, kind::CODEX32_SHARE), 1);
}

/// Invariant: A codex32 string the plan keeps in another vault is taken out by a save while this session holds it, and stays where nothing else does.
/// Regression: Only what this visit to Back up had written was taken out, so a vault with strings of an earlier backup held enough of them to give the seed.
/// Owner: app
#[test]
fn a_string_of_another_vault_is_taken_out_where_it_is_held_elsewhere() {
    let loaded = TestView::device()
        .with_selftest_passed()
        .with_codex32_key(&SET);
    let bare = TestView::device().with_selftest_passed();
    let mut state = start(&loaded);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let cx = loaded.ctx();
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let store = &mut state.open.store;
    store.insert(id, share(SET[1], fp)).expect("room");
    let token = Name::string(&fp_text(fp), 2, *b"name", b'c');
    let ask = || {
        let bars = Bars {
            strings: vec![(Part::String(0, 24), token.clone())],
            ..Bars::default()
        };
        save(id, Vec::new(), bars, Vec::new())
    };
    let _ = asked(&mut state, ask(), &bare.ctx());
    assert_eq!(count(&state, id, kind::CODEX32_SHARE), 1);
    let _ = asked(&mut state, ask(), &cx);
    assert_eq!(count(&state, id, kind::CODEX32_SHARE), 0);
}

/// Invariant: Of two strings of one name in a vault, a save takes out only the one another open vault holds too.
/// Regression: What may go was told by the name alone, so the old string held elsewhere took the new one, held nowhere else, out with it.
/// Owner: app
#[test]
fn only_the_string_held_elsewhere_goes_of_two_of_one_name() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let beside = kept_open_for_tests(&mut state, "b.kdbx", 8, 2);
    let fp = Fingerprint([1, 2, 3, 4]);
    let (old, new) = (another_a(), SET[0]);
    let store = &mut state.open.store;
    for (v, string) in [(id, &*old), (id, new), (beside, &*old)] {
        store.insert(v, share(string, fp)).expect("room");
    }
    let bars = Bars {
        strings: vec![(
            Part::String(0, 29),
            Name::string(&fp_text(fp), 2, *b"name", b'a'),
        )],
        ..Bars::default()
    };
    let _ = asked(&mut state, save(id, Vec::new(), bars, Vec::new()), &cx);
    let left = state.open.store.records(id).of(kind::CODEX32_SHARE);
    let new = share(new, fp);
    let left: Vec<bool> = left.map(|(_, r)| r.same_fields(&new)).collect();
    assert_eq!(left, [true]);
}

/// Invariant: Lock and write is refused while a vault of the plan holds a seed only another vault is to hold.
/// Regression: Only what a vault lacks was asked, so one stick was written with enough seeds to spend and nothing said so.
/// Owner: app
#[test]
fn a_vault_with_another_vaults_seed_is_not_locked_for_the_backup() {
    let seed = faraday_testkit::test_seeds()[0];
    let view = TestView::device().with_selftest_passed().with_key(seed);
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let token = Name::key(&fp_text(fp), false);
    let key = SaveFrom::Key(faraday_kernel::KeyId::minted(0), fp, false);
    let parts = vec![(need(Part::Seed(1), token.clone()), key)];
    let _ = asked(
        &mut state,
        save(id, parts, Bars::default(), Vec::new()),
        &cx,
    );
    let (policy, shape) = plan_wallet();
    let ask = |others| BackupLock {
        vaults: vec![LockVault {
            number: 0,
            id: state.open.store.vault_id(id).expect("open"),
            needs: Vec::new(),
            bars: Bars {
                others,
                ..Bars::default()
            },
            wrote: Vec::new(),
        }],
        plan: plan_save(&policy, &shape, Vec::new()),
    };
    let (barred, free) = (ask(vec![(Part::Seed(1), token)]), ask(Vec::new()));
    assert_eq!(asked(&mut state, barred, &cx), Err(LockRefused::Holds(0)));
    assert_eq!(asked(&mut state, free, &cx), Ok(()));
}

/// Invariant: A codex32 string that the plan of another wallet in the vault keeps in a vault is not taken out by a save for this wallet, and its item names it as staying.
/// Regression: One seed in two wallets, whose plans put its string in different vaults: the save for one took it out of the vault the other's plan names, and nothing said so.
/// Owner: app
#[test]
fn a_string_another_wallets_plan_keeps_there_stays() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_codex32_key(&SET);
    let cx = view.ctx();
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let name = Name::string(&fp_text(fp), 2, *b"name", b'c');
    let bars = || Bars {
        strings: vec![(Part::String(0, 24), name.clone())],
        ..Bars::default()
    };
    let left = |with_plan: bool| {
        let mut state = start(&view);
        let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
        let store = &mut state.open.store;
        store.insert(id, share(SET[1], fp)).expect("room");
        if with_plan {
            store.insert(id, other_wallets_plan(&cx, fp)).expect("room");
        }
        let saved = asked(&mut state, save(id, Vec::new(), bars(), Vec::new()), &cx);
        let bars = Bars {
            same: wallet_same(&plan_wallet().0),
            ..bars()
        };
        let named = stays(&[], &bars, &saved.holds, &[]).len();
        (count(&state, id, kind::CODEX32_SHARE), named)
    };
    assert_eq!(left(false), (0, 0));
    assert_eq!(left(true), (1, 1));
}

/// The plan of a single wallet of key `fp`, which keeps string C of its set in a vault.
fn other_wallets_plan(cx: &faraday_kernel::Ctx<'_>, fp: Fingerprint) -> Record {
    use faraday_plan::codex32::C32;
    use faraday_plan::{Answers, At, Spot, Tag, What};
    let path = "m/84'/0'/0'".parse().expect("a path");
    let keys = cx.view.session.keys();
    let xpub = keys.xpub_at(cx.compute, 0, &path).expect("an account");
    let wallet = format!("wpkh([{}/84h/0h/0h]{xpub}/<0;1>/*)", &*fp_text(fp));
    let spot = |at, what| Spot {
        at,
        holds: vec![(what, Tag::Secret)],
    };
    let answers = Answers {
        places: 1,
        codex32: vec![C32 {
            seed: 0,
            k: 2,
            length: 48,
            indices: vec![29, 24],
            identifier: *b"name",
            unknown: 0,
        }],
        map: Some(vec![
            spot(At::Vault(0), What::codex32_share(0, 24)),
            spot(At::Place(0), What::VaultStick(0)),
        ]),
        ..Answers::default()
    };
    Record::new(kind::PLAN)
        .with(field::PLAN_WALLET, wallet.as_bytes())
        .with(field::PLAN_ANSWERS, answers.to_text().as_bytes())
}

/// Invariant: A string of a set rotated away stays while its key is not loaded, though it was compared while it was, and goes once the key is loaded.
/// Regression: What was found of the string while its key was here counted as the key being here, so a save with the key removed deleted what cannot be told any more.
/// Owner: app
#[test]
fn a_rotated_string_compared_before_stays_without_its_key() {
    let loaded = TestView::device()
        .with_selftest_passed()
        .with_codex32_key(&SET);
    let bare = TestView::device().with_selftest_passed();
    let mut state = start(&loaded);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let cx = loaded.ctx();
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let store = &mut state.open.store;
    store.insert(id, share(SET[1], fp)).expect("room");
    let rotated = || Bars {
        rotated: vec![(0, SetName::of(&fp_text(fp), 2, *b"name"))],
        ..Bars::default()
    };
    // Read with its key here, for a plan that keeps nothing out.
    let _ = asked(
        &mut state,
        save(id, Vec::new(), Bars::default(), Vec::new()),
        &cx,
    );
    let kept = asked(
        &mut state,
        save(id, Vec::new(), rotated(), Vec::new()),
        &bare.ctx(),
    );
    assert_eq!(count(&state, id, kind::CODEX32_SHARE), 1);
    assert_eq!(stays(&[], &rotated(), &kept.holds, &[]).len(), 1);
    let _ = asked(&mut state, save(id, Vec::new(), rotated(), Vec::new()), &cx);
    assert_eq!(count(&state, id, kind::CODEX32_SHARE), 0);
}

/// Invariant: A string put in the place of an older set's of the same name counts as this backup's own.
/// Regression: Its name was in the vault already, so the backup did not know it had written it, and a plan that dropped it neither took it out nor named it.
/// Owner: app
#[test]
fn a_string_that_replaced_an_older_one_is_this_backups() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_codex32_key(&SET);
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let cx = view.ctx();
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let store = &mut state.open.store;
    store.insert(id, share(&another_a(), fp)).expect("room");
    let name = Name::string(&fp_text(fp), 2, *b"name", b'a');
    let parts = vec![(
        need(Part::String(0, 29), name.clone()),
        SaveFrom::String(fp, b'a'),
    )];
    let yes = BackupSave {
        replace: true,
        ..save(id, parts, Bars::default(), Vec::new())
    };
    let saved = asked(&mut state, yes, &cx);
    assert_eq!((saved.stopped, saved.wrote), (None, vec![name]));
}

/// Invariant: A share of the wallet's description saved into a vault takes the place of the wallet's older share of that number, whatever name it was kept under, and of no other: another number's and another wallet's stay.
/// Regression: The old share stayed beside the new one, so whoever put the shares together had two of one number that do not fit; or another wallet's share, held nowhere else, went with it.
/// Owner: app
#[test]
fn a_new_share_takes_the_place_of_its_old_one_alone() {
    let view = TestView::device().with_selftest_passed();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let ours = plan_wallet().0.to_descriptor_checksummed();
    let theirs = faraday_testkit::kits()[1].descriptor.clone();
    let kept = |text: &str, number: u8, wallet: &str| {
        Record::new(kind::WALLET_SHARE)
            .with(field::SHARE, text.as_bytes())
            .with(field::SHARE_WALLET_NAME, b"Old name")
            .with(field::SHARE_NUMBER, &[number])
            .with(field::SHARE_OF, &[3])
            .with(field::SHARE_WALLET, wallet.as_bytes())
    };
    let store = &mut state.open.store;
    for (text, number, wallet) in [
        ("old 1", 1, &*ours),
        ("old 2", 2, &*ours),
        ("theirs 1", 1, &*theirs),
    ] {
        store.insert(id, kept(text, number, wallet)).expect("room");
    }
    let same = wallet_same(&plan_wallet().0);
    let new = ShareText {
        text: faraday_text::Text::of("new 1"),
        number: 1,
        of: 3,
        name: faraday_text::Text::of("Savings"),
        wallet: ours.clone(),
    };
    let is = Name::share(&same, 1, &share_digest("new 1"));
    let parts = vec![(need(Part::Share(1), is), SaveFrom::Share(Box::new(new)))];
    let save = save(id, parts, Bars::default(), Vec::new());
    assert_eq!(asked(&mut state, save, &view.ctx()).stopped, None);
    let shares = state.open.store.records(id).of(kind::WALLET_SHARE);
    let mut left: Vec<&str> = shares
        .filter_map(|(_, r)| r.public_text(field::SHARE))
        .collect();
    left.sort_unstable();
    assert_eq!(left, ["new 1", "old 2", "theirs 1"]);
}

/// Invariant: A seed this backup put in a vault with its passphrase, which the plan now keeps apart, is there as its words alone after the next save.
/// Regression: The record with the passphrase holds the words too, so the save found nothing lacking and the passphrase stayed in a vault the plan keeps it out of.
/// Owner: app
#[test]
fn a_passphrase_now_kept_apart_leaves_the_vault() {
    let seed = faraday_testkit::test_seeds()[0];
    let bare = TestView::device().with_selftest_passed().with_key(seed);
    let words = bare.ctx().view.session.keys().info(0).expect("a key");
    let words = Name::key(&fp_text(words.fingerprint), false);
    let view = TestView::device()
        .with_selftest_passed()
        .with_key_under(seed, "kept apart");
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let whole = Name::key(&fp_text(fp), true);
    let from = |with| SaveFrom::Key(faraday_kernel::KeyId::minted(0), fp, with);
    let parts = vec![(need(Part::Seed(0), whole.clone()), from(true))];
    let saved = asked(
        &mut state,
        save(id, parts, Bars::default(), Vec::new()),
        &cx,
    );
    assert_eq!((saved.stopped, &saved.wrote), (None, &vec![whole.clone()]));
    let apart = Need {
        more: Some(whole),
        ..need(Part::Seed(0), words)
    };
    let parts = vec![(apart, from(false))];
    let saved = asked(
        &mut state,
        save(id, parts, Bars::default(), saved.wrote),
        &cx,
    );
    assert_eq!(saved.stopped, None);
    let keys = state.open.store.records(id).of(kind::KEY);
    let passphrases: Vec<bool> = keys.map(|(_, r)| r.has(field::KEY_PASSPHRASE)).collect();
    assert_eq!(passphrases, [false]);
}
