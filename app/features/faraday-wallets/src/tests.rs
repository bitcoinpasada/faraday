//! The Wallets feature's rules: what vouches for each key of a wallet of several keys, the
//! person's ticks, a name typed, the chart's passphrase, and what a lock leaves.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::bitcoin::bip32::DerivationPath;
use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::Clock;
use faraday_kernel::shared::{Changed, session};
use faraday_kernel::{AtLock, Feature, KeyId, Notice, WalletId};
use faraday_pass_field as pass;
use faraday_plan::{At, KeyForm, Medium, Piece, What, Writing};
use faraday_port::event::Key;
use faraday_testkit::{savings, test_seeds};
use faraday_text::Text;

use crate::chart::{self, Field, NoteChange};
use crate::keycheck::{Count, KeyCheck, KeyChecks, Mark};

mod backup_row;
mod hand_tick;
mod receive;
mod vault_keys;

/// What each key of `k` is known by.
fn states_of(k: &KeyChecks) -> Vec<KeyCheck> {
    k.rows().iter().map(|r| r.mark.state()).collect()
}
use crate::{Msg, Out, Press, Refusal, State, Wallets};

fn policy(text: &str) -> WalletPolicy {
    let body = text.split('#').next().unwrap_or(text);
    WalletPolicy::parse_any(test_compute(), body).expect("a test wallet")
}

fn savings_policy() -> WalletPolicy {
    policy(&savings())
}

fn seed_fp(view: &TestView, n: usize) -> Fingerprint {
    view.ctx()
        .view
        .session
        .keys()
        .all()
        .nth(n)
        .expect("a loaded key")
        .fingerprint
}

fn demo_with(seeds: &[usize]) -> TestView {
    let mut view = TestView::demo();
    for n in seeds {
        view = view.with_key(test_seeds()[*n]);
    }
    view
}

fn checks_of(view: &TestView, p: &WalletPolicy) -> KeyChecks {
    KeyChecks::of(view.ctx().view.session.keys(), test_compute(), p)
}

/// Invariant: A key is Yours only where a loaded key gives that extended key at its path, and the count line says how many keys are not checked; the person's tick of an unchecked key makes it Checked, and the line is green only once none is unchecked.
/// Regression: The line reads "every key checked" with a key still unchecked, or a tick on a key a loaded key gives changes what it shows.
/// Owner: app
#[test]
fn a_loaded_key_is_yours_and_ticks_count_the_rest() {
    let view = demo_with(&[0]);
    let p = savings_policy();
    let mut k = checks_of(&view, &p);
    assert_eq!(
        states_of(&k),
        [KeyCheck::Yours, KeyCheck::Unchecked, KeyCheck::Unchecked]
    );
    assert_eq!(k.count(), Count::Unchecked(2));
    assert!(k.tick(1));
    assert_eq!(k.count(), Count::Unchecked(1));
    assert_eq!(states_of(&k)[1], KeyCheck::Checked);
    assert!(k.tick(2));
    assert_eq!(k.count(), Count::All);
    assert!(k.tick(1));
    assert_eq!(k.count(), Count::Unchecked(1));
    // A key a loaded key gives is not the person's to tick, and neither is a place there is not.
    assert!(!k.tick(0));
    assert!(!k.tick(7));
    assert_eq!(k.ticks(), [false, false, true]);
    assert_eq!(k.count(), Count::Unchecked(1));
}

/// Invariant: A key under a loaded key's fingerprint that is not what that key gives at its path is Wrong: it cannot be ticked and the line is not green.
/// Regression: A wallet naming this device's fingerprint with another seed's key at that path reads Yours or can be ticked into an "every key checked" line.
/// Owner: app
#[test]
fn a_key_that_is_not_what_the_loaded_key_gives_is_wrong() {
    let view = demo_with(&[0]);
    let c = test_compute();
    let p = savings_policy();
    let other: DerivationPath = "m/48'/1'/0'/1'".parse().expect("a path");
    let elsewhere = view
        .ctx()
        .view
        .session
        .keys()
        .xpub_at(c, 0, &other)
        .expect("a loaded key gives it");
    let text = savings()
        .split('#')
        .next()
        .unwrap_or_default()
        .replace(&p.keys()[0].xpub().to_string(), &elsewhere.to_string());
    let forged = policy(&text);
    let mut k = checks_of(&view, &forged);
    let Mark::Wrong { fingerprint, path } = &k.rows()[0].mark else {
        panic!("a key not the loaded key's reads Wrong");
    };
    assert_eq!(*fingerprint, seed_fp(&view, 0));
    assert_eq!(path.to_string(), "48'/1'/0'/2'");
    assert_eq!(states_of(&k)[0], KeyCheck::Wrong);
    assert!(!k.tick(0));
    assert!(k.tick(1));
    assert!(k.tick(2));
    // Every other key checked, and still no green line.
    assert_eq!(k.count(), Count::NoLine);
}

/// Invariant: A key whose public key is the loaded key's at its path but whose chain code is not is Wrong, never Yours.
/// Regression: A cosigner's key is judged by its public key alone, so a key with another chain code reads Yours and signs for addresses the device does not derive.
/// Owner: app
#[test]
fn a_key_with_only_another_chain_code_is_wrong() {
    let view = demo_with(&[0]);
    let c = test_compute();
    let p = savings_policy();
    let path = p.keys()[0].path().expect("an origin path").clone();
    let given = view
        .ctx()
        .view
        .session
        .keys()
        .xpub_at(c, 0, &path)
        .expect("a loaded key gives it");
    assert_eq!(
        checks_of(&view, &p).rows()[0].mark,
        Mark::Yours { single: false }
    );
    let other = faraday_bip::bitcoin::bip32::Xpub {
        chain_code: faraday_bip::bitcoin::bip32::ChainCode::from([7u8; 32]),
        ..given
    };
    assert_eq!(other.public_key, given.public_key);
    let text = savings()
        .split('#')
        .next()
        .unwrap_or_default()
        .replace(&given.to_string(), &other.to_string());
    let k = checks_of(&view, &policy(&text));
    assert_eq!(states_of(&k)[0], KeyCheck::Wrong);
}

/// Invariant: A key at a single-key account's path (three steps, the first hardened 44, 49, 84 or 86) is marked as the person's single-key account; a key at a multisig path is not.
/// Regression: A BIP-48 multisig key is worded as a single-key account, or the other way round.
/// Owner: app
#[test]
fn a_key_at_a_single_key_accounts_path_is_marked_so() {
    let view = demo_with(&[0, 1]);
    let c = test_compute();
    let keys = view.ctx().view.session.keys();
    let single: DerivationPath = "m/84'/1'/0'".parse().expect("a path");
    let x0 = keys.xpub_at(c, 0, &single).expect("a key");
    let x1 = keys.xpub_at(c, 1, &single).expect("a key");
    let line = |fp: Fingerprint, x: &faraday_bip::bitcoin::bip32::Xpub| {
        format!(
            "[{}/84'/1'/0']{x}/<0;1>/*",
            String::from_utf8_lossy(&fp.to_hex())
        )
    };
    let p = policy(&format!(
        "wsh(sortedmulti(1,{},{}))",
        line(seed_fp(&view, 0), &x0),
        line(seed_fp(&view, 1), &x1)
    ));
    let k = KeyChecks::of(keys, c, &p);
    assert_eq!(k.rows()[0].mark, Mark::Yours { single: true });
    let multi = checks_of(&view, &savings_policy());
    assert_eq!(multi.rows()[0].mark, Mark::Yours { single: false });
}

/// Invariant: A wallet of one key has no key checks.
/// Regression: A single-key wallet shows "1 key not checked" under its card.
/// Owner: app
#[test]
fn a_wallet_of_one_key_has_no_key_checks() {
    let view = demo_with(&[]);
    let one = faraday_testkit::kits()
        .into_iter()
        .find(|k| k.id == "spending")
        .expect("the test kit's single-key wallet");
    let k = checks_of(&view, &policy(&one.descriptor));
    assert!(k.rows().is_empty());
    assert_eq!(k.count(), Count::NoLine);
}

/// Invariant: A seed loaded later makes its key Yours and the ticks stay; a key removed puts it back to not checked with the ticks still there.
/// Regression: Loading a seed wipes the person's ticks, or a removed key still reads Yours.
/// Owner: app
#[test]
fn a_seed_loaded_later_makes_its_key_yours_and_the_ticks_stay() {
    let p = savings_policy();
    let none = demo_with(&[]);
    let mut k = checks_of(&none, &p);
    assert_eq!(states_of(&k), [KeyCheck::Unchecked; 3]);
    assert!(k.tick(1));
    let loaded = demo_with(&[0]);
    let fp = seed_fp(&loaded, 0);
    k.update(
        loaded.ctx().view.session.keys(),
        test_compute(),
        &p,
        (&[fp], &[fp]),
    );
    assert_eq!(
        states_of(&k),
        [KeyCheck::Yours, KeyCheck::Checked, KeyCheck::Unchecked]
    );
    assert_eq!(k.ticks(), [false, true, false]);
    // The key leaves: no fingerprint is loaded now.
    k.update(
        none.ctx().view.session.keys(),
        test_compute(),
        &p,
        (&[], &[]),
    );
    assert_eq!(
        states_of(&k),
        [KeyCheck::Unchecked, KeyCheck::Checked, KeyCheck::Unchecked]
    );
    assert_eq!(k.ticks(), [false, true, false]);
}

/// Invariant: A key made here whose backup is not done reads as signing after its backup, only while it is held and Yours.
/// Regression: A held key's row says it can sign now, or a key that is not Yours reads as waiting.
/// Owner: app
#[test]
fn a_yours_key_held_for_its_backup_waits() {
    let view = demo_with(&[0]);
    let k = checks_of(&view, &savings_policy());
    let fp = seed_fp(&view, 0);
    assert!(k.rows()[0].waits(&[fp]));
    assert!(!k.rows()[0].waits(&[]));
    assert!(!k.rows()[1].waits(&[fp]));
    // A key that is no loaded key's own does not wait, held fingerprint or not.
    let none = demo_with(&[]);
    let unchecked = checks_of(&none, &savings_policy());
    assert_eq!(unchecked.rows()[0].mark, Mark::Unchecked);
    assert!(!unchecked.rows()[0].waits(&[fp]));
}

/// The ticks the person made on wallet `id`'s keys, one per key.
fn ticks_of(state: &State, id: WalletId) -> Vec<bool> {
    state
        .rows(id)
        .iter()
        .map(|r| r.mark == Mark::Checked)
        .collect()
}

fn state_with(view: &TestView, id: WalletId) -> State {
    let mut state = State::new();
    state.came(
        id,
        (&savings_policy(), Network::Testnet),
        view.ctx().view.session.keys(),
        test_compute(),
    );
    state
}

/// Invariant: A tick is for a wallet by its id: a press for a wallet that left changes no wallet, and one drawn before the wallet was taken out is refused.
/// Regression: A tick drawn on a wallet's place before it was removed toggles a key of the wallet that took its place (main c239c5105, 68a0eff42, 6ccc7839b).
/// Owner: app
#[test]
fn a_tick_for_a_wallet_that_left_changes_no_wallet() {
    let view = demo_with(&[]);
    let (a, b) = (WalletId::minted(1), WalletId::minted(2));
    let mut state = state_with(&view, a);
    state.came(
        b,
        (&savings_policy(), Network::Testnet),
        view.ctx().view.session.keys(),
        test_compute(),
    );
    state.gone(a);
    assert!(!state.tick(a, 1));
    assert_eq!(ticks_of(&state, b), [false; 3]);
    assert!(state.tick(b, 1));
    assert_eq!(ticks_of(&state, b), [false, true, false]);
    // The press is refused before `update` sees it, with the wallet no longer held.
    let ctx = view.ctx();
    let press = Msg::Press(Press::Tick { wallet: a, key: 1 });
    assert!(matches!(
        Wallets::refuses(&state, &press, &ctx.view),
        Some(Refusal::Gone)
    ));
    // `update` itself changes nothing for it.
    let _ = Wallets::update(&mut state, press, &ctx);
    assert_eq!(ticks_of(&state, b), [false, true, false]);
}

/// Invariant: A key removed from the session puts what it vouched for back to not checked in every wallet held, through the session's notice.
/// Regression: A removed key's wallet still reads Yours and signs for a key that is gone.
/// Owner: app
#[test]
fn a_key_that_goes_makes_its_wallets_keys_unchecked() {
    let with = demo_with(&[0]);
    let id = WalletId::minted(1);
    let mut state = state_with(&with, id);
    assert_eq!(state.rows(id)[0].mark, Mark::Yours { single: false });
    assert_eq!(state.count(id), Count::Unchecked(2));
    let without = demo_with(&[]);
    let gone = Changed::Session(session::Changed::KeyGone(KeyId::minted(0)));
    let _ = Wallets::notice(&mut state, &Notice::Shared(&gone), &without.ctx());
    assert_eq!(state.rows(id)[0].mark, Mark::Unchecked);
    assert_eq!(state.count(id), Count::Unchecked(3));
    let left = Changed::Session(session::Changed::WalletGone(id));
    let _ = Wallets::notice(&mut state, &Notice::Shared(&left), &without.ctx());
    assert!(state.rows(id).is_empty());
}

/// Invariant: A new name takes at most 40 characters, starts from the name the wallet has, ends at Escape or when the page is left, and goes with its wallet.
/// Regression: A name typed past 40 characters, or one left half typed on the next visit.
/// Owner: app
#[test]
fn a_new_name_takes_forty_characters_and_ends_with_its_wallet() {
    let id = WalletId::minted(1);
    let mut state = State::new();
    state.rename_begin(id, &"n".repeat(60));
    assert_eq!(state.renaming().map(|(_, n)| n.chars().count()), Some(40));
    state.rename_type('x');
    assert_eq!(state.renaming().map(|(_, n)| n.chars().count()), Some(40));
    state.rename_backspace();
    state.rename_type('é');
    assert!(
        state
            .renaming()
            .is_some_and(|(w, n)| w == id && n.ends_with('é'))
    );
    state.rename_cancel();
    assert!(state.renaming().is_none());
    state.rename_begin(id, "Savings");
    state.gone(id);
    assert!(state.renaming().is_none());
    state.rename_begin(id, "Savings");
    let view = demo_with(&[]);
    let _ = Wallets::notice(&mut state, &Notice::Left, &view.ctx());
    assert!(state.renaming().is_none());
}

/// Invariant: A rename is refused for a wallet the session does not hold.
/// Regression: A Rename press drawn before its wallet was removed opens a name for a wallet that is gone.
/// Owner: app
#[test]
fn a_rename_for_a_wallet_not_held_is_refused() {
    let view = demo_with(&[]);
    let state = State::new();
    let press = Msg::Press(Press::Rename(WalletId::minted(9)));
    assert!(matches!(
        Wallets::refuses(&state, &press, &view.ctx().view),
        Some(Refusal::Gone)
    ));
}

/// Invariant: A lock leaves nothing: the key states, the ticks, a name half typed are gone, and the state holds nothing a lock would lose. It holds no secret.
/// Regression: A tick or a name made before a lock is still there for the next person.
/// Owner: app
#[test]
fn a_lock_leaves_nothing_held() {
    let view = demo_with(&[]);
    let id = WalletId::minted(1);
    let mut state = state_with(&view, id);
    assert!(!state.holds().any());
    assert!(state.tick(id, 1));
    state.rename_begin(id, "Savings");
    let held = state.holds();
    assert!(held.session && !held.kept && !held.typed);
    state.at_lock();
    assert!(!state.holds().any());
    assert!(state.rows(id).is_empty());
    assert!(!state.holds_wallet(id));
    assert!(state.renaming().is_none());
}

/// Invariant: A name half typed is something a lock loses and no secret, and nothing of it is held after a lock, with no tick taken.
/// Regression: A rename under way is not counted as held, so a lock goes unasked and the name is left for the next person.
/// Owner: app
#[test]
fn a_name_half_typed_is_held_until_a_lock() {
    let view = demo_with(&[]);
    let id = WalletId::minted(1);
    let mut state = state_with(&view, id);
    assert!(!state.holds().any());
    state.rename_begin(id, "Sav");
    let held = state.holds();
    assert!(held.session && !held.typed && !held.kept);
    state.at_lock();
    assert!(!state.holds().any());
    assert!(state.renaming().is_none());
}

/// Invariant: A chart's field open on a wallet is something a lock loses and no secret until a passphrase is typed, and nothing of it is held after a lock, with no tick taken.
/// Regression: An open chart field is not counted as held, so a lock goes unasked and the field stays open for the next person.
/// Owner: app
#[test]
fn an_open_chart_field_is_held_until_a_lock() {
    let view = demo_with(&[]);
    let id = WalletId::minted(1);
    let mut state = state_with(&view, id);
    state.chart_open(id, Field::Holder([1, 2, 3, 4]));
    assert!(state.chart().is_some());
    let held = state.holds();
    assert!(held.session && !held.typed && !held.kept);
    state.at_lock();
    assert!(!state.holds().any());
    assert!(state.chart().is_none());
}

fn xor_part(seed: usize, part: usize) -> What {
    What::Written(faraday_plan::Written {
        form: KeyForm::Xor,
        seed,
        piece: Piece::Part(part),
        writing: Writing::PartWords,
        medium: Medium::Paper,
    })
}

fn words(seed: usize) -> What {
    What::Written(faraday_plan::Written {
        form: KeyForm::Words,
        seed,
        piece: Piece::Whole,
        writing: Writing::Words,
        medium: Medium::Paper,
    })
}

const FP: [u8; 4] = [1, 2, 3, 4];

/// Invariant: A date the chart keeps is today's local day and only with the clock checked: with the time unset it is empty, and the person's offset moves the day.
/// Regression: A check is dated from a clock the person never set, or by the UTC day where the person's own day is the day before.
/// Owner: app
#[test]
fn a_date_is_kept_only_with_the_clock_checked_and_is_the_local_day() {
    // 2026-01-10 01:00 UTC.
    let unix_secs = 1_767_225_600 + 9 * 86_400 + 3_600;
    let clock = |set: bool, offset_secs: i64| Clock {
        now_ms: 0,
        unix_secs,
        offset_secs,
        set,
        last_input_ms: 0,
        prev_key_ms: 0,
    };
    assert_eq!(chart::today(&clock(true, 0)).as_str(), "2026-01-10");
    assert_eq!(chart::today(&clock(true, -7_200)).as_str(), "2026-01-09");
    assert_eq!(chart::today(&clock(false, 0)).as_str(), "");
}

/// Invariant: A part or share of a set (Seed XOR, SLIP-39), written or kept, is never among the things the chart's check marks Checked; the other things of the node are.
/// Regression: Checking a node dated a Seed XOR part that nothing compared (F276), so the chart read a part as checked that may be wrong.
/// Owner: app
#[test]
fn a_sets_parts_and_shares_are_never_marked_checked() {
    let at = At::Place(0);
    let share = What::Written(faraday_plan::Written {
        form: KeyForm::Slip39,
        seed: 0,
        piece: Piece::Member(0, 1),
        writing: Writing::ShareWords,
        medium: Medium::Paper,
    });
    let things = [
        (at, share),
        (at, xor_part(0, 1)),
        (at, What::XorKept(0, FP)),
        (at, What::Slip39Kept(0, 7, 0, 1)),
        (at, words(0)),
        (at, What::Sheet),
    ];
    assert_eq!(
        chart::checkable(&things),
        vec![(at, words(0)), (at, What::Sheet)]
    );
}

/// What the session holds for the passphrase tests: one key, loaded with the passphrase "faraday".
struct Held {
    keys: faraday_keys::Keys,
    wallets: Vec<session::WalletView>,
    /// What the session lists as waiting: a key held for its backup, for the card's held list.
    waiting: Vec<session::WaitingItem>,
    name: Text,
}

impl session::Read for Held {
    fn keys(&self) -> &faraday_keys::Keys {
        &self.keys
    }
    fn key(&self, _id: KeyId) -> Option<session::KeyView<'_>> {
        // Only a session that lists a key as waiting has that key's view, held for its backup.
        let fingerprint = self.keys.all().next()?.fingerprint;
        self.waiting.first()?;
        Some(session::KeyView {
            fingerprint,
            name: &self.name,
            held: true,
            sample: false,
            made_online: false,
        })
    }
    fn wallets(&self) -> &[session::WalletView] {
        &self.wallets
    }
    fn wallet(&self, id: WalletId) -> Option<&session::WalletView> {
        self.wallets.iter().find(|w| w.id == id)
    }
    fn waiting(&self) -> &[session::WaitingItem] {
        &self.waiting
    }
    fn inbox(&self) -> &[session::FileView] {
        &[]
    }
    fn outbox(&self) -> &[session::FileView] {
        &[]
    }
    fn seeded(&self) -> bool {
        false
    }
    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }
}

/// A key loaded with a passphrase, the state of a wallet held, and the key's fingerprint, which
/// is the one the words make with that passphrase.
fn pass_check() -> (Held, State, WalletId, [u8; 4]) {
    let c = test_compute();
    let mut keys = faraday_keys::Keys::on(faraday_bip::keys::Network::Testnet, true);
    let seed = test_seeds()[0];
    let fp = keys
        .add_words_with(c, seed.words, "faraday", seed.name, None)
        .expect("a key")
        .0;
    let id = WalletId::minted(1);
    let mut state = State::new();
    state.came(id, (&savings_policy(), Network::Testnet), &keys, c);
    let wallets = vec![session::WalletView {
        id,
        name: Text::of("Savings"),
        policy: savings_policy(),
        source: session::WalletSource::Made,
        checked: true,
        network: faraday_bip::keys::Network::Testnet,
        ticks: Vec::new(),
    }];
    (
        Held {
            keys,
            wallets,
            waiting: Vec::new(),
            name: Text::of("Key"),
        },
        state,
        id,
        fp,
    )
}

fn keys(held: &Held, state: &mut State, typed: &str) -> Vec<Out> {
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = held;
    let mut outs = Vec::new();
    for c in typed.chars() {
        outs.extend(seen(Wallets::update(state, Msg::Key(Key::Char(c)), &cx)).outs);
    }
    outs
}

fn key_seen(held: &Held, state: &mut State, key: Key) -> faraday_app_test::Seen<Msg, Out> {
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = held;
    seen(Wallets::update(state, Msg::Key(key), &cx))
}

/// A key, with the session's answer to the check it asks given back at once: what the person
/// sees. The stand-in session says a match for the passphrase `faraday` on a key other than
/// `[0; 4]` (the session's own check is tested in `faraday-session`).
fn key(held: &Held, state: &mut State, key: Key) -> Vec<Out> {
    let mut fx = key_seen(held, state, key);
    let mut outs = std::mem::take(&mut fx.outs);
    for change in fx.changes {
        let (request, reply) = faraday_app_test::changed(change);
        let faraday_kernel::shared::AnyChange::Session(session::Change::CheckPassphrase(check)) =
            request
        else {
            continue;
        };
        let matched = check.passphrase.as_str() == "faraday" && check.key != [0; 4];
        let (answer, _) = reply(faraday_kernel::shared::Done::Session(
            session::Done::CheckPassphrase(found_of(matched)),
        ));
        outs.extend(answered(held, state, answer).outs);
    }
    outs
}

fn answered(held: &Held, state: &mut State, answer: Msg) -> faraday_app_test::Seen<Msg, Out> {
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = held;
    seen(Wallets::update(state, answer, &cx))
}

fn enter(held: &Held, state: &mut State) -> Vec<Out> {
    key(held, state, Key::Enter)
}

fn open(held: &Held, state: &mut State, id: WalletId, field: Field) {
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = held;
    let _ = Wallets::update(state, Msg::Press(Press::Chart { wallet: id, field }), &cx);
}

fn open_pass(held: &Held, state: &mut State, id: WalletId, fp: [u8; 4]) {
    let field = Field::Passphrase {
        key: fp,
        things: vec![(At::Place(0), What::Passphrase(0))],
    };
    open(held, state, id, field);
}

/// Invariant: A passphrase that makes the key's fingerprint from the loaded words marks its things Checked on today's date, and the typed passphrase is wiped at the comparison.
/// Regression: A passphrase check marks Checked on a wrong passphrase, or leaves the typed passphrase held after it was compared.
/// Owner: app
#[test]
fn a_passphrase_that_makes_the_key_marks_its_things_checked_and_is_wiped() {
    let (held, mut state, id, fp) = pass_check();
    open_pass(&held, &mut state, id, fp);
    assert!(keys(&held, &mut state, "faraday").is_empty());
    assert!(state.holds().typed);
    let outs = enter(&held, &mut state);
    assert!(matches!(
        outs.as_slice(),
        [Out::Notes(w, NoteChange::Check { things, .. })]
            if *w == id && things == &[(At::Place(0), What::Passphrase(0))]
    ));
    assert!(!state.holds().typed);
}

/// Invariant: A passphrase that does not make the fingerprint marks nothing and is wiped; so does one for a key that is not loaded.
/// Regression: A wrong passphrase marked the line Checked, or stayed typed in the field after the check.
/// Owner: app
#[test]
fn a_passphrase_that_does_not_make_the_key_marks_nothing_and_is_wiped() {
    let (held, mut state, id, fp) = pass_check();
    open_pass(&held, &mut state, id, fp);
    keys(&held, &mut state, "wrong");
    assert!(enter(&held, &mut state).is_empty());
    assert!(!state.holds().typed);
    // The right passphrase for a key no loaded key has.
    open_pass(&held, &mut state, id, [0, 0, 0, 0]);
    keys(&held, &mut state, "faraday");
    assert!(enter(&held, &mut state).is_empty());
    assert!(!state.holds().typed);
}

/// Invariant: Escape closes the chart's field and the passphrase typed goes with it; with nothing open a key is the new name's.
/// Regression: Escape left the typed passphrase in the field for the next sheet.
/// Owner: app
#[test]
fn escape_closes_the_field_and_wipes_the_passphrase() {
    let (held, mut state, id, fp) = pass_check();
    open_pass(&held, &mut state, id, fp);
    keys(&held, &mut state, "faraday");
    assert!(state.holds().typed);
    key(&held, &mut state, Key::Escape);
    assert!(state.chart().is_none());
    assert!(!state.holds().typed);
}

/// Invariant: Hiding the screen closes the passphrase's eye and keeps what was typed; a lock, Escape, leaving the page and any other press wipe it.
/// Regression: Hiding the window dropped a passphrase half typed, or a lock left it.
/// Owner: app
#[test]
fn hiding_the_screen_keeps_the_passphrase_typed() {
    let (held, mut state, id, fp) = pass_check();
    open_pass(&held, &mut state, id, fp);
    keys(&held, &mut state, "faraday");
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = &held;
    let eye = pass::Msg::Press(pass::Press::Eye);
    if let Some(c) = state.chart_mut() {
        let _ = pass::update(&mut c.pass, eye, &cx);
    }
    assert!(state.chart_mut().is_some_and(|c| c.pass.shown()));
    state.hide();
    assert!(state.chart_mut().is_some_and(|c| !c.pass.shown()));
    assert!(state.holds().typed);
    assert!(enter(&held, &mut state).len() == 1);
}

/// Invariant: A lock wipes a passphrase typed into the chart's field: the state holds nothing a lock would lose, the field is closed, and a key after it goes nowhere.
/// Regression: The chart's passphrase survived a lock, readable at the next unlock.
/// Owner: app
#[test]
fn a_lock_wipes_the_passphrase_typed_into_the_chart() {
    let (held, mut state, id, fp) = pass_check();
    open_pass(&held, &mut state, id, fp);
    keys(&held, &mut state, "faraday");
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.holds().any());
    assert!(state.chart().is_none());
    assert!(keys(&held, &mut state, "x").is_empty());
}

/// Invariant: A holder's name takes 48 characters and no control character, and Enter hands the name on for its key and closes the field; an empty name is handed on to take the note away.
/// Regression: A name typed past the limit, or Enter that leaves the field open so the next key edits a name already saved.
/// Owner: app
#[test]
fn a_holders_name_is_handed_on_at_enter_and_the_field_closes() {
    let (held, mut state, id, fp) = pass_check();
    open(&held, &mut state, id, Field::Holder(fp));
    keys(&held, &mut state, "\u{7}");
    keys(&held, &mut state, &"a".repeat(60));
    let outs = enter(&held, &mut state);
    let Some(Out::Notes(w, NoteChange::Holder(f, name))) = outs.first() else {
        panic!("a holder's name");
    };
    assert_eq!((*w, *f, name.as_str().len()), (id, fp, 48));
    assert!(state.chart().is_none());
    open(&held, &mut state, id, Field::Holder(fp));
    let outs = enter(&held, &mut state);
    assert!(
        matches!(outs.as_slice(), [Out::Notes(_, NoteChange::Holder(_, n))] if n.as_str().is_empty())
    );
}

/// Invariant: A chart field for a wallet that is not held opens nothing and is refused; a wallet that leaves closes its open field.
/// Regression: A field opened for a wallet that left would write notes for a wallet no longer there.
/// Owner: app
#[test]
fn a_chart_field_for_a_wallet_that_left_is_refused_and_closes() {
    let (held, mut state, id, fp) = pass_check();
    let gone = WalletId::minted(9);
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = &held;
    let press = Msg::Press(Press::Chart {
        wallet: gone,
        field: Field::Holder(fp),
    });
    assert!(matches!(
        Wallets::refuses(&state, &press, &cx.view),
        Some(Refusal::Gone)
    ));
    open(&held, &mut state, gone, Field::Holder(fp));
    assert!(state.chart().is_none());
    open(&held, &mut state, id, Field::Holder(fp));
    assert!(state.chart().is_some());
    state.gone(id);
    assert!(state.chart().is_none());
}

/// The name the session was asked to keep.
fn renamed_to(fx: faraday_app_test::Seen<Msg, Out>) -> Vec<Text> {
    use faraday_kernel::shared::AnyChange;
    fx.changes
        .into_iter()
        .filter_map(|c| match faraday_app_test::changed(c).0 {
            AnyChange::Session(session::Change::RenameWallet(r)) => Some(r.name),
            _ => None,
        })
        .collect()
}

fn rename_press(held: &Held, state: &mut State, id: WalletId) {
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = held;
    let _ = Wallets::update(state, Msg::Press(Press::Rename(id)), &cx);
}

fn rename_key(held: &Held, state: &mut State, k: Key) -> faraday_app_test::Seen<Msg, Out> {
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = held;
    seen(Wallets::update(state, Msg::Key(k), &cx))
}

/// Invariant: Enter in the new name sends the name, its first line and trimmed, to the session to be kept, and ends the typing; an empty name sends nothing; the session's answer asks nothing more.
/// Regression: Enter did nothing, so a typed name was never kept, or an empty name replaced a wallet's name.
/// Owner: app
#[test]
fn enter_in_the_new_name_renames_the_wallet_and_ends_the_typing() {
    let (held, mut state, id, _) = pass_check();
    rename_press(&held, &mut state, id);
    assert_eq!(state.renaming(), Some((id, "Savings")));
    for _ in 0..7 {
        rename_key(&held, &mut state, Key::Backspace);
    }
    for c in "  Bob \nmore ".chars() {
        rename_key(&held, &mut state, Key::Char(c));
    }
    let fx = rename_key(&held, &mut state, Key::Enter);
    assert_eq!(renamed_to(fx), vec![Text::of("Bob")]);
    assert!(state.renaming().is_none());
    // An empty name, or only spaces, sends nothing.
    rename_press(&held, &mut state, id);
    for _ in 0..7 {
        rename_key(&held, &mut state, Key::Backspace);
    }
    rename_key(&held, &mut state, Key::Char(' '));
    let fx = rename_key(&held, &mut state, Key::Enter);
    assert!(renamed_to(fx).is_empty() && state.renaming().is_none());
    // The session's answer to a kept name needs nothing more of the feature; a refusal, for a
    // wallet that left before Enter, is told.
    let view = TestView::demo();
    let fx = seen(Wallets::update(
        &mut state,
        Msg::Renamed(Ok(())),
        &view.ctx(),
    ));
    assert!(fx.notes.is_empty() && fx.outs.is_empty());
    let fx = seen(Wallets::update(
        &mut state,
        Msg::Renamed(Err(faraday_keys::Refusal::NoSuchFile)),
        &view.ctx(),
    ));
    assert_eq!(fx.notes.len(), 1);
}

/// Invariant: Pressing the name again keeps what is typed; pressing another wallet's name starts that one.
/// Regression: A second press on the name field emptied what was typed so far.
/// Owner: app
#[test]
fn pressing_the_name_again_keeps_what_is_typed() {
    let (mut held, mut state, id, _) = pass_check();
    let other = WalletId::minted(2);
    held.wallets.push(session::WalletView {
        id: other,
        name: Text::of("Joint"),
        policy: savings_policy(),
        source: session::WalletSource::Made,
        checked: true,
        network: faraday_bip::keys::Network::Testnet,
        ticks: Vec::new(),
    });
    rename_press(&held, &mut state, id);
    rename_key(&held, &mut state, Key::Char('x'));
    rename_press(&held, &mut state, id);
    assert_eq!(state.renaming(), Some((id, "Savingsx")));
    rename_press(&held, &mut state, other);
    assert_eq!(state.renaming(), Some((other, "Joint")));
}

/// Invariant: The Wallets pages list the wallets held and offer a way in only where the child it opens is built: an unbuilt one is not drawn; a press on a built one asks the parent for its flow.
/// Regression: A way in was drawn and pressed and opened a page nothing could draw, or a held wallet was left off the page.
/// Owner: app
#[test]
fn the_page_offers_the_ways_in_and_each_asks_for_its_flow() {
    use faraday_organisms::Offered;
    use faraday_organisms::content::Block;
    use faraday_strings::EN;
    use faraday_templates::menu_page::Body;
    let view = demo_with(&[]);
    let state = State::new();
    let built = crate::Ways {
        create: false,
        restore: true,
        spend_backup: false,
        add_key: false,
        new_key: false,
        ..crate::Ways::default()
    };
    faraday_app_test::with_show(|show| {
        let model = crate::page(
            &state,
            crate::Page::WalletsStart,
            built,
            &view.ctx().view,
            show,
        );
        // No wallet held: the empty state's line, then the ways.
        assert_eq!(model.page.sections().len(), 2);
        let Body::Block(none) = &model.page.sections()[0].body else {
            panic!("the empty state is a block");
        };
        assert!(matches!(none.0.as_slice(), [Block::Empty(e)]
            if e.line.as_str() == EN.wallets_none_loaded));
        let Body::Tiles(ways) = &model.page.sections()[1].body else {
            panic!("the ways are tiles");
        };
        assert_eq!(ways.len(), 1);
        assert!(matches!(ways[0].offered, Offered::Yes(Press::Restore)));
    });
    let (held, state, _, _) = pass_check();
    let mut cx = view.ctx();
    cx.view.session = &held;
    faraday_app_test::with_show(|show| {
        let model = <Wallets as faraday_present::Present>::present(&state, &cx.view, show);
        // A wallet held: its section first, then the ways.
        assert_eq!(model.page.sections().len(), 2);
        assert!(model.page.sections()[0].label.is_some());
    });
    for (press, want) in [
        (Press::Make, 0),
        (Press::Restore, 1),
        (Press::SpendBackup, 2),
        (Press::AddKey, 3),
        (Press::NewKey, 4),
    ] {
        let mut state = State::new();
        let outs = seen(Wallets::update(&mut state, Msg::Press(press), &view.ctx())).outs;
        let got = match outs.as_slice() {
            [Out::CreateWallet] => 0,
            [Out::RestoreWallet] => 1,
            [Out::SpendBackup] => 2,
            [Out::AddKey] => 3,
            [Out::NewKey] => 4,
            _ => 9,
        };
        assert_eq!(got, want);
    }
}

/// Invariant: On the small panel, Wallets start lists the keys no held wallet uses under Keys with no wallet, each offering Make a wallet from this key, whose press asks the parent for Create on that key; a wider window, which has the session pane, draws no such list, and a key not held is refused.
/// Regression: The small panel, which has no session pane, gives no way to make a wallet from a key just added; or the list is drawn twice beside the pane; or a press for a key since forgotten opens Create.
/// Owner: app
#[test]
fn the_small_panel_lists_keys_with_no_wallet_and_each_makes_one() {
    use faraday_templates::menu_page::Body;
    let built = crate::Ways {
        create: true,
        ..crate::Ways::default()
    };
    let small = demo_with(&[0]).with_display(500, 400).with_dpi(160);
    let fp = seed_fp(&small, 0);
    let state = State::new();
    faraday_app_test::with_show(|show| {
        let model = crate::page(
            &state,
            crate::Page::WalletsStart,
            built,
            &small.ctx().view,
            show,
        );
        let listed = model
            .page
            .sections()
            .iter()
            .find(|sec| {
                sec.label.as_ref().map(|l| l.as_str().to_owned())
                    == Some(show.strings().inbox_loose_keys.to_owned())
            })
            .expect("the keys with no wallet");
        let Body::Tiles(faces) = &listed.body else {
            panic!("the keys are tiles");
        };
        assert_eq!(faces.len(), 1);
        assert!(matches!(
            &faces[0].offered,
            faraday_organisms::Offered::Yes(Press::FromKey(f)) if *f == fp
        ));
    });
    let wide = demo_with(&[0]).with_display(1280, 800).with_dpi(160);
    faraday_app_test::with_show(|show| {
        let model = crate::page(
            &state,
            crate::Page::WalletsStart,
            built,
            &wide.ctx().view,
            show,
        );
        assert!(model.page.sections().iter().all(|sec| {
            sec.label.as_ref().map(|l| l.as_str().to_owned())
                != Some(show.strings().inbox_loose_keys.to_owned())
        }));
    });
    let mut state = State::new();
    let outs = seen(Wallets::update(
        &mut state,
        Msg::Press(Press::FromKey(fp)),
        &small.ctx(),
    ))
    .outs;
    assert!(matches!(outs.as_slice(), [Out::CreateFromKey(f)] if *f == fp));
    let other = seed_fp(&demo_with(&[1]), 0);
    assert!(matches!(
        <Wallets as faraday_kernel::Feature>::refuses(
            &state,
            &Msg::Press(Press::FromKey(other)),
            &small.ctx().view
        ),
        Some(crate::Refusal::KeyGone)
    ));
}

/// Invariant: Wallets start offers the five ways in, Add a key and Make a new key among them, and its pair's tile lists the wallets held alone under no heading of its own (the top bar names the page), with the four neutral ways in (no Make a new key) at its foot.
/// Regression: The keys' ways in left off Wallets start, or the tile's ways listed among the wallets where they scroll away with them, or the tile headed its wallets "Wallets" under the top bar that names the page (main ffdcf6e1c).
/// Owner: app
#[test]
fn wallets_start_offers_five_ways_and_its_tile_keeps_four_at_its_foot() {
    use faraday_templates::menu_page::Body;
    let view = demo_with(&[]);
    let built = crate::Ways {
        create: true,
        restore: true,
        spend_backup: true,
        add_key: true,
        new_key: true,
        ..crate::Ways::default()
    };
    let presses = |body: &Body<'_, Press>| -> Vec<Press> {
        let Body::Tiles(faces) = body else {
            panic!("tiles");
        };
        faces
            .iter()
            .filter_map(|f| match &f.offered {
                faraday_organisms::Offered::Yes(p) => Some(p.clone()),
                _ => None,
            })
            .collect()
    };
    let (held, state, id, _) = pass_check();
    let mut cx = view.ctx();
    cx.view.session = &held;
    faraday_app_test::with_show(|show| {
        let model = crate::page(&state, crate::Page::WalletsStart, built, &cx.view, show);
        let ways = model.page.sections().last().expect("the ways");
        assert!(
            presses(&ways.body)
                == vec![
                    Press::Make,
                    Press::Restore,
                    Press::SpendBackup,
                    Press::AddKey,
                    Press::NewKey
                ]
        );
        let tile = model.page.tile().expect("the pair's tile");
        assert_eq!(tile.sections.len(), 1);
        // The top bar names the page Wallets: the tile's list does not name it again.
        assert!(tile.sections[0].label.is_none());
        assert!(presses(&tile.sections[0].body) == vec![Press::Open(id)]);
        let foot = tile.foot.as_ref().expect("the ways at the tile's foot");
        assert!(
            presses(&foot.body)
                == vec![
                    Press::Make,
                    Press::Restore,
                    Press::SpendBackup,
                    Press::AddKey
                ]
        );
    });
}

/// Invariant: A wallet's row on Wallets start is offered and opens its card: the press shows that wallet on the Wallets page, which draws its card (its name and, for each key not checked, a node a person can tick, and with no vault open a dimmed Open a vault to keep this where Name its holder would be), Rename offered; a press that does nothing yet (Scan a key) is drawn dimmed.
/// Regression: A wallet row that opens nothing, a key with nothing to press to tick it, or a press drawn live that does nothing.
/// Owner: app
#[test]
fn a_wallet_row_opens_its_card_with_a_tick_for_each_key_to_check() {
    use faraday_organisms::Offered;
    use faraday_organisms::content::{Block, Organism};
    use faraday_templates::menu_page::Body;
    let view = demo_with(&[]);
    let (held, mut state, id, _) = pass_check();
    let mut cx = view.ctx();
    cx.view.session = &held;
    faraday_app_test::with_show(|show| {
        let start = crate::page(
            &state,
            crate::Page::WalletsStart,
            crate::Ways::default(),
            &cx.view,
            show,
        );
        let Body::Tiles(rows) = &start.page.sections()[0].body else {
            panic!("the wallets are tiles");
        };
        assert!(matches!(
            rows[0].offered,
            Offered::Yes(Press::Open(w)) if w == id
        ));
    });
    let outs = seen(Wallets::update(
        &mut state,
        Msg::Press(Press::Open(id)),
        &cx,
    ))
    .outs;
    assert!(matches!(outs.as_slice(), [Out::Open(crate::Page::Wallets)]));
    let mut pressed = None;
    faraday_app_test::with_show(|show| {
        let page = crate::page(
            &state,
            crate::Page::Wallets,
            crate::Ways::default(),
            &cx.view,
            show,
        );
        let Body::Block(content) = &page.page.sections()[0].body else {
            panic!("the card is a block");
        };
        let [
            Block::Part(Organism::WalletCard(card)),
            Block::Part(Organism::Chart(chart)),
            ..,
        ] = content.0.as_slice()
        else {
            panic!("a card, then its chart");
        };
        // Scan a key is drawn dimmed.
        assert!(matches!(
            card.signatures.as_ref().map(|g| &g.signing),
            Some(faraday_organisms::chart::Signing::Short {
                offered: Offered::No,
                ..
            })
        ));
        assert!(matches!(
            &card.name,
            faraday_organisms::chart::CardName::Shown {
                rename: Offered::Yes(Press::Rename(w)),
                ..
            } if *w == id
        ));
        // Keys of savings not loaded here: each unchecked key draws a tick box, not a chevron, and
        // a press anywhere on the drawn node is the key's tick, the box its sign.
        for (i, node) in chart.rows[1].iter().enumerate() {
            assert!(node.press.is_none(), "key {i} chooses, it does not open");
            assert!(
                matches!(
                    node.tick,
                    Some((false, Offered::Yes(Press::Tick { wallet, key }))) if wallet == id && usize::from(key) == i
                ),
                "key {i} can be ticked"
            );
            // No vault is open to keep a holder's name: the line says so, dimmed.
            assert!(
                node.lines
                    .iter()
                    .any(|l| matches!(l.press, Some(Offered::No))
                        && l.text.as_str() == show.strings().glance_sheet_open_vault_to_keep)
            );
        }
        let hits = faraday_app_test::hits_of((640, 480), |ui| {
            faraday_organisms::chart::draw(chart, ui, (0.0, 0.0, 480.0));
        });
        // The dimmed lines take no press.
        let (holders, hits): (Vec<_>, Vec<_>) = hits
            .into_iter()
            .partition(|h| matches!(h.press, Press::Chart { .. }));
        assert!(holders.is_empty());
        // The wallet's own node holds its Public files button; the keys' nodes follow it.
        assert_eq!(hits.len(), 4);
        assert!(matches!(&hits[0].press, Press::PublicFiles(w) if *w == id));
        for (i, h) in hits[1..].iter().enumerate() {
            assert!(
                matches!(&h.press, Press::Tick { wallet, key } if *wallet == id && usize::from(*key) == i),
                "the node {i} ticks key {i}"
            );
            assert!(h.rect.w > h.rect.h, "the whole node is the target");
        }
        pressed = Some(hits[2].press.clone());
        assert_eq!(chart.rows[1].len(), 3);
    });
    // Pressing the drawn node ticks the key, and the box is drawn checked after.
    let Some(press) = pressed else {
        panic!("a drawn hit");
    };
    assert_eq!(ticks_of(&state, id), [false; 3]);
    let _ = Wallets::update(&mut state, Msg::Press(press), &cx);
    assert_eq!(ticks_of(&state, id), [false, true, false]);
    faraday_app_test::with_show(|show| {
        let page = crate::page(
            &state,
            crate::Page::Wallets,
            crate::Ways::default(),
            &cx.view,
            show,
        );
        let Body::Block(content) = &page.page.sections()[0].body else {
            panic!("the card is a block");
        };
        let [_, Block::Part(Organism::Chart(chart)), ..] = content.0.as_slice() else {
            panic!("a card, then its chart");
        };
        assert!(matches!(chart.rows[1][1].tick, Some((true, _))));
        assert!(matches!(chart.rows[1][0].tick, Some((false, _))));
    });
}

/// A session holding the test seed 0 with no passphrase, its backup done, and the savings wallet.
fn savings_held() -> (Held, State, WalletId) {
    let c = test_compute();
    let mut keys = faraday_keys::Keys::on(faraday_bip::keys::Network::Testnet, true);
    let seed = test_seeds()[0];
    assert!(keys.add_words(c, seed.words, seed.name, None).is_ok());
    let id = WalletId::minted(1);
    let mut state = State::new();
    state.came(id, (&savings_policy(), Network::Testnet), &keys, c);
    let wallets = vec![session::WalletView {
        id,
        name: Text::of("Savings"),
        policy: savings_policy(),
        source: session::WalletSource::Made,
        checked: true,
        network: faraday_bip::keys::Network::Testnet,
        ticks: Vec::new(),
    }];
    (
        Held {
            keys,
            wallets,
            waiting: Vec::new(),
            name: Text::of("Key"),
        },
        state,
        id,
    )
}

/// Invariant: A loaded key whose backup is done reads "Yours, can sign" on the chart, not "signs after its backup".
/// Regression: Every loaded key was taken for one held for its backup, so each Yours key on the chart read "signs after its backup".
/// Owner: app
#[test]
fn a_loaded_key_with_its_backup_done_reads_yours_on_the_chart() {
    use faraday_organisms::content::{Block, Organism};
    use faraday_templates::menu_page::Body;
    let (held, state, id) = savings_held();
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = &held;
    faraday_app_test::with_show(|show| {
        let page = crate::page(
            &state,
            crate::Page::Wallets,
            crate::Ways::default(),
            &cx.view,
            show,
        );
        let Body::Block(content) = &page.page.sections()[0].body else {
            panic!("the card is a block");
        };
        let [_, Block::Part(Organism::Chart(chart)), ..] = content.0.as_slice() else {
            panic!("a card, then its chart");
        };
        let s = show.strings();
        assert_eq!(state.rows(id)[0].mark, Mark::Yours { single: false });
        assert_eq!(chart.rows[1][0].lines[0].text.as_str(), s.mscheck_yours);
    });
}

/// Invariant: A loaded key still held for its backup reads "signs after its backup" on the chart, not "Yours, can sign".
/// Regression: The card passed no held keys to its chart, so a key waiting on its backup read "Yours, can sign".
/// Owner: app
#[test]
fn a_loaded_key_held_for_its_backup_reads_that_it_signs_after_it() {
    use faraday_organisms::content::{Block, Organism};
    use faraday_templates::menu_page::Body;
    let (mut held, state, _) = savings_held();
    held.waiting = vec![session::WaitingItem::Held(KeyId::minted(0))];
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = &held;
    faraday_app_test::with_show(|show| {
        let page = crate::page(
            &state,
            crate::Page::Wallets,
            crate::Ways::default(),
            &cx.view,
            show,
        );
        let Body::Block(content) = &page.page.sections()[0].body else {
            panic!("the card is a block");
        };
        let [_, Block::Part(Organism::Chart(chart)), ..] = content.0.as_slice() else {
            panic!("a card, then its chart");
        };
        let s = show.strings();
        assert_eq!(
            chart.rows[1][0].lines[0].text.as_str(),
            s.mscheck_yours_waiting
        );
    });
}

/// Invariant: While a key of a wallet of several keys is not checked, the wallet's node on its chart says how many in the caution tone, and once every key is checked or yours it says nothing of them.
/// Regression: The node is drawn with its checksum alone, so a wallet with keys nobody compared reads the same on the chart as one whose keys are all checked.
/// Owner: app
#[test]
fn a_wallets_node_counts_its_keys_not_checked() {
    use faraday_organisms::content::{Block, Organism};
    use faraday_templates::menu_page::Body;
    let (held, mut state, id) = savings_held();
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = &held;
    let node = |state: &State| {
        faraday_app_test::with_show(|show| {
            let page = crate::page(
                state,
                crate::Page::Wallets,
                crate::Ways::default(),
                &cx.view,
                show,
            );
            let Body::Block(content) = &page.page.sections()[0].body else {
                panic!("the card is a block");
            };
            let [_, Block::Part(Organism::Chart(chart)), ..] = content.0.as_slice() else {
                panic!("a card, then its chart");
            };
            chart.rows[0][0]
                .lines
                .iter()
                .skip(1)
                .map(|l| (l.text.as_str().to_owned(), l.color))
                .collect::<Vec<_>>()
        })
    };
    let warning = faraday_organisms::Role::Warning.paint();
    let many = Text::fill(faraday_strings::EN.keycheck_node_many, &["2"]);
    assert_eq!(node(&state), [(many.as_str().to_owned(), warning)]);
    assert!(state.tick(id, 1));
    let one = faraday_strings::EN.keycheck_node_one;
    assert_eq!(node(&state), [(one.to_owned(), warning)]);
    assert!(state.tick(id, 2));
    assert_eq!(node(&state), []);
}

/// Invariant: A wallet that states no quorum (miniscript, MuSig2, a tree) needs every seed in it: with one of two seeds loaded it is neither "single key" nor able to spend.
/// Regression: A wallet with no stated quorum counted as one key needed, so one key of two read "Can spend" and "single key" (main 61fcca48d).
/// Owner: app
#[test]
fn a_wallet_with_no_stated_quorum_needs_every_seed() {
    use crate::present::{Ready, ready_of, shape};
    let text = savings();
    let body = text.split('#').next().unwrap_or_default();
    let inner = body
        .strip_prefix("wsh(sortedmulti(2,")
        .and_then(|b| b.strip_suffix("))"))
        .expect("the savings shape");
    let k: Vec<&str> = inner.split(',').collect();
    let both = policy(&format!("wsh(and_v(v:pk({}),pk({})))", k[0], k[1]));
    assert!(both.quorum().is_none());
    let view = demo_with(&[0]);
    let loaded = [seed_fp(&view, 0)];
    let (ready, here, need) = ready_of(&both, &loaded);
    assert_eq!((ready, here, need), (Ready::Some, 1, 2));
    assert_eq!(ready_of(&both, &[]).0, Ready::Watch);
    let both_loaded = demo_with(&[0, 1]);
    let fps = [seed_fp(&both_loaded, 0), seed_fp(&both_loaded, 1)];
    assert_eq!(ready_of(&both, &fps).0, Ready::Spend);
    faraday_app_test::with_show(|show| {
        assert_eq!(shape(&both, show.strings()).as_str(), "2 of 2");
    });
}

/// Invariant: Where the script states no quorum, what is here counts seeds, not keys: one seed at two of the wallet's keys is one of the two seeds it needs, so the wallet cannot spend with it alone.
/// Regression: One seed at two keys counted as two of what was needed, so a wallet that needs a second seed read "Can spend" (main c1c88d6e4).
/// Owner: app
#[test]
fn one_seed_at_two_keys_is_one_of_the_seeds_needed() {
    use crate::present::{Ready, ready_of};
    use faraday_bip::bitcoin::bip32::DerivationPath;
    let text = savings();
    let body = text.split('#').next().unwrap_or_default();
    let inner = body
        .strip_prefix("wsh(sortedmulti(2,")
        .and_then(|b| b.strip_suffix("))"))
        .expect("the savings shape");
    let k: Vec<&str> = inner.split(',').collect();
    let view = demo_with(&[0]);
    let fp = seed_fp(&view, 0);
    // The first seed's key at a second account: another key of the same seed.
    let path: DerivationPath = "m/48'/1'/1'/2'".parse().expect("a path");
    let second = view
        .ctx()
        .view
        .session
        .keys()
        .xpub_at(test_compute(), 0, &path)
        .expect("the second account");
    let wallet = policy(&format!(
        "wsh(and_v(v:pk({}),and_v(v:pk([{fp}/48'/1'/1'/2']{second}/<0;1>/*),pk({}))))",
        k[0], k[1]
    ));
    assert!(wallet.quorum().is_none());
    assert_eq!(wallet.keys().len(), 3);
    let (ready, here, need) = ready_of(&wallet, &[fp]);
    assert_eq!((ready, here, need), (Ready::Some, 1, 2));
}

/// Invariant: A press but a chart's own or a tick closes the open chart field and wipes what was typed in it, so the keys that follow are the rename's.
/// Regression: An open chart field kept taking keys after the person pressed Rename, so the new name went into a hidden field (main 278d951d8).
/// Owner: app
#[test]
fn another_press_closes_the_chart_field_and_the_keys_go_to_the_rename() {
    let (held, mut state, id, fp) = pass_check();
    open_pass(&held, &mut state, id, fp);
    keys(&held, &mut state, "far");
    assert!(state.holds().typed);
    // A tick leaves the field open.
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = &held;
    let _ = Wallets::update(
        &mut state,
        Msg::Press(Press::Tick { wallet: id, key: 1 }),
        &cx,
    );
    assert!(state.chart().is_some());
    rename_press(&held, &mut state, id);
    assert!(state.chart().is_none() && !state.holds().typed);
    for c in "Bo".chars() {
        rename_key(&held, &mut state, Key::Char(c));
    }
    let fx = rename_key(&held, &mut state, Key::Enter);
    assert!(fx.outs.is_empty());
    assert_eq!(renamed_to(fx).len(), 1);
}

/// Invariant: Pressing the chart sheet's own field, or a key of its keyboard, keeps the sheet open and the name typed in it; only another press closes it.
/// Regression: Putting the keyboard away, or pressing the chart holder's field, closed the Chart sheet (main f36ccb21d).
/// Owner: app
#[test]
fn a_press_in_the_chart_sheets_own_field_keeps_the_sheet_open() {
    use faraday_port::event::{KeyBy, Typed};
    let (held, mut state, id, _) = pass_check();
    open(&held, &mut state, id, Field::Holder([1, 2, 3, 4]));
    keys(&held, &mut state, "Al");
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = &held;
    let _ = Wallets::update(&mut state, Msg::Press(Press::ChartField), &cx);
    assert!(
        state.chart().is_some(),
        "the field's own press keeps the sheet"
    );
    let typed = Typed {
        key: Key::Char('i'),
        by: KeyBy::Screen,
    };
    let _ = Wallets::update(&mut state, Msg::Press(Press::ChartKey(typed)), &cx);
    assert!(
        state.chart().is_some(),
        "a key of the sheet's keyboard keeps it"
    );
    assert_eq!(state.chart_name(), Some("Ali"));
}

/// Invariant: A key typed while the chart's passphrase field is open is withheld from the log and a replay: the message never reads as public.
/// Regression: The characters of a passphrase travelled in a public message variant, open to a log or a replay.
/// Owner: app
#[test]
fn a_typed_key_is_never_public() {
    use faraday_kernel::Message;
    assert!(Msg::Key(Key::Char('x')).public().is_none());
    assert!(Msg::Press(Press::Make).public().is_some());
}

/// The reply that answers the change `fx` carries, with `matched`.
fn reply_of(fx: &mut faraday_app_test::Seen<Msg, Out>, matched: bool) -> Msg {
    let (_, reply) = faraday_app_test::changed(fx.changes.remove(0));
    reply(faraday_kernel::shared::Done::Session(
        session::Done::CheckPassphrase(found_of(matched)),
    ))
    .0
}

fn found_of(matched: bool) -> session::PassCheck {
    if matched {
        session::PassCheck::Matches
    } else {
        session::PassCheck::Differs
    }
}

/// Invariant: A check of the chart's passphrase that a stopped lock dropped is said and marks nothing; a passphrase that does not match is not said to be one the lock stopped.
/// Regression: The stopped check emptied the field and said nothing, just as a wrong passphrase does, so the person took a right passphrase for a wrong one.
/// Owner: app
#[test]
fn a_check_the_lock_stopped_is_not_a_wrong_passphrase() {
    for (found, notes) in [
        (session::PassCheck::Stopped, 1),
        (session::PassCheck::Differs, 0),
    ] {
        let (held, mut state, id, fp) = pass_check();
        open_pass(&held, &mut state, id, fp);
        keys(&held, &mut state, "faraday");
        let mut fx = key_seen(&held, &mut state, Key::Enter);
        let (_, reply) = faraday_app_test::changed(fx.changes.remove(0));
        let done = session::Done::CheckPassphrase(found);
        let msg = reply(faraday_kernel::shared::Done::Session(done)).0;
        let fx = answered(&held, &mut state, msg);
        assert!(fx.outs.is_empty(), "no line is marked");
        assert_eq!(fx.notes.len(), notes);
        assert!(!state.chart_checking());
    }
}

/// Invariant: The chart's passphrase is checked by the session and not in update: Enter asks it and marks nothing; while it works the field takes no key and every press is refused but Escape; the answer marks the line Checked and nothing typed is held after.
/// Regression: The check ran inside update, stalling the screen for the key stretch, or a second Enter asked a second check, or a press during the wait closed the field under the check.
/// Owner: app
#[test]
fn the_passphrase_check_is_asked_of_the_session_and_the_field_waits_for_it() {
    let (held, mut state, id, fp) = pass_check();
    open_pass(&held, &mut state, id, fp);
    keys(&held, &mut state, "faraday");
    let mut fx = key_seen(&held, &mut state, Key::Enter);
    assert!(fx.outs.is_empty(), "nothing is marked before the answer");
    assert_eq!(fx.changes.len(), 1);
    assert!(state.chart_checking());
    // No key and no second Enter while it waits.
    assert!(
        key_seen(&held, &mut state, Key::Char('x'))
            .changes
            .is_empty()
    );
    assert!(key_seen(&held, &mut state, Key::Enter).changes.is_empty());
    // Every press is refused, the chart's own included, and the check goes on.
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = &held;
    let press = Msg::Press(Press::Chart {
        wallet: id,
        field: Field::Holder(fp),
    });
    assert!(matches!(
        Wallets::refuses(&state, &press, &cx.view),
        Some(crate::Refusal::Checking)
    ));
    assert!(state.chart_checking());
    let answer = reply_of(&mut fx, true);
    let outs = answered(&held, &mut state, answer).outs;
    assert!(matches!(
        outs.as_slice(),
        [Out::Notes(w, NoteChange::Check { .. })] if *w == id
    ));
    assert!(!state.chart_checking());
    assert!(
        !state.holds().typed,
        "nothing typed is held after the answer"
    );
    assert!(Wallets::refuses(&state, &press, &cx.view).is_none());
}

/// Invariant: Escape while the check waits closes the field, and the answer that comes after is dropped: no line is marked.
/// Regression: Escape left the check taking effect, marking a line Checked after the person closed the field (main f1a755273).
/// Owner: app
#[test]
fn escape_while_the_check_waits_drops_its_answer() {
    let (held, mut state, id, fp) = pass_check();
    open_pass(&held, &mut state, id, fp);
    keys(&held, &mut state, "faraday");
    let mut fx = key_seen(&held, &mut state, Key::Enter);
    assert!(key_seen(&held, &mut state, Key::Escape).outs.is_empty());
    assert!(state.chart().is_none());
    let answer = reply_of(&mut fx, true);
    assert!(answered(&held, &mut state, answer).outs.is_empty());
}

/// Invariant: An answer of the passphrase check that comes after the person left the page or the device locked is dropped: nothing is marked, and nothing typed is held (the check took the passphrase out of the field).
/// Regression: A late answer marked a line Checked for a chart that was gone after a leave or a lock.
/// Owner: app
#[test]
fn a_passphrase_answer_after_leaving_or_a_lock_is_dropped() {
    use faraday_kernel::Notice;
    let ends: [fn(&Held, &mut State); 2] = [
        |held, state| {
            let view = TestView::demo();
            let mut cx = view.ctx();
            cx.view.session = held;
            let _ = Wallets::notice(state, &Notice::Left, &cx);
        },
        |_, state| state.at_lock(),
    ];
    for end in ends {
        let (held, mut state, id, fp) = pass_check();
        open_pass(&held, &mut state, id, fp);
        keys(&held, &mut state, "faraday");
        let mut fx = key_seen(&held, &mut state, Key::Enter);
        end(&held, &mut state);
        let answer = reply_of(&mut fx, true);
        assert!(answered(&held, &mut state, answer).outs.is_empty());
        assert!(!state.holds().typed);
    }
}

/// Invariant: A check's answer belongs to the chart that asked: a chart opened after the first closed does not take the first's answer.
/// Regression: Ticket numbers restarted with each chart, so an old answer marked a new chart's line.
/// Owner: app
#[test]
fn an_answer_of_an_earlier_chart_is_not_taken_by_the_next() {
    let (held, mut state, id, fp) = pass_check();
    open_pass(&held, &mut state, id, fp);
    keys(&held, &mut state, "faraday");
    let mut first = key_seen(&held, &mut state, Key::Enter);
    let _ = key_seen(&held, &mut state, Key::Escape);
    open_pass(&held, &mut state, id, fp);
    keys(&held, &mut state, "faraday");
    let mut second = key_seen(&held, &mut state, Key::Enter);
    let old = reply_of(&mut first, true);
    assert!(answered(&held, &mut state, old).outs.is_empty());
    assert!(state.chart_checking());
    let new = reply_of(&mut second, true);
    assert_eq!(answered(&held, &mut state, new).outs.len(), 1);
}

/// The savings wallet's keys written in another order, as a register sheet that listed them so
/// would ask about them.
fn savings_reordered() -> WalletPolicy {
    let text = savings();
    let body = text.split('#').next().unwrap_or(&text);
    let inner = body
        .strip_prefix("wsh(sortedmulti(2,")
        .and_then(|b| b.strip_suffix("))"))
        .expect("the savings descriptor");
    let keys: Vec<&str> = inner.split(',').collect();
    policy(&format!(
        "wsh(sortedmulti(2,{},{},{}))",
        keys[2], keys[0], keys[1]
    ))
}

/// A wallet that has none of the savings wallet's keys.
fn other_policy() -> WalletPolicy {
    policy(&faraday_testkit::kits()[5].descriptor)
}

/// The messages the composite sends for a register sheet, run through the feature as its parent
/// would: refused ones are not updated.
fn ticked(
    held: &Held,
    state: &mut State,
    wallet: WalletId,
    from: WalletPolicy,
    ticks: &[bool],
) -> Option<Refusal> {
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = held;
    let msg = Msg::Ticked {
        wallet,
        from: Box::new(from),
        ticks: ticks.to_vec(),
    };
    if let Some(refusal) = Wallets::refuses(state, &msg, &cx.view) {
        return Some(refusal);
    }
    let _ = Wallets::update(state, msg, &cx);
    None
}

/// Invariant: The keys ticked on the register sheet mark the wallet's own keys as checked, each matched by the key itself and not by its place on the sheet, and a tick the wallet already had stays.
/// Regression: Ticks merged by position, so a sheet that listed the keys in another order checked the wrong key of the wallet and left the one the person ticked unchecked (main 68a0eff42).
/// Owner: app
#[test]
fn the_register_sheets_ticks_mark_the_wallets_keys_by_the_key_itself() {
    let (held, mut state, id, _) = pass_check();
    // The person's own earlier tick of the first key stays.
    assert!(state.tick(id, 0));
    assert_eq!(ticks_of(&state, id), [true, false, false]);
    // The sheet lists the third key first and ticks it.
    let refused = ticked(
        &held,
        &mut state,
        id,
        savings_reordered(),
        &[true, false, false],
    );
    assert!(refused.is_none());
    assert_eq!(ticks_of(&state, id), [true, false, true]);
    // The keys are what they were: none added, none changed.
    assert_eq!(state.rows(id).len(), 3);
}

/// Invariant: A tick for a key the wallet does not have is refused with nothing merged, and so are ticks that are not one per key of the sheet's policy and ticks for a wallet that is not held; a sheet that ticked nothing, whatever its keys, is no refusal.
/// Regression: A register sheet's tick for a key of another wallet marked a key of this one as checked, or added a key to it.
/// Owner: app
#[test]
fn a_tick_for_a_key_the_wallet_does_not_have_is_refused() {
    let (held, mut state, id, _) = pass_check();
    let refused = ticked(&held, &mut state, id, other_policy(), &[true, false, false]);
    assert!(matches!(refused, Some(Refusal::NotInWallet)));
    let refused = ticked(&held, &mut state, id, savings_policy(), &[true, true]);
    assert!(matches!(refused, Some(Refusal::NotInWallet)));
    let refused = ticked(
        &held,
        &mut state,
        WalletId::minted(9),
        savings_policy(),
        &[true, false, false],
    );
    assert!(matches!(refused, Some(Refusal::Gone)));
    assert_eq!(ticks_of(&state, id), [false; 3]);
    let nothing = ticked(&held, &mut state, id, other_policy(), &[false; 3]);
    assert!(nothing.is_none());
    assert_eq!(ticks_of(&state, id), [false; 3]);
    assert_eq!(state.rows(id).len(), 3);
}

/// Open vaults, with the key records the vault owner read from them.
pub(crate) struct Shelf(
    pub(crate) faraday_keys::vault::OpenVaults,
    pub(crate) Vec<faraday_kernel::vaults::VaultKeys>,
);

impl faraday_kernel::vaults::Read for Shelf {
    fn open(&self) -> &faraday_keys::vault::OpenVaults {
        &self.0
    }
    fn vault_keys(&self) -> &[faraday_kernel::vaults::VaultKeys] {
        &self.1
    }
    fn current(&self) -> Option<faraday_keys::vault::VaultId> {
        None
    }
    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }
}

/// An open vault holding `records`.
#[expect(
    clippy::disallowed_methods,
    reason = "the test makes and opens a vault file, which in the app only the vault owners do"
)]
fn shelf_of(records: Vec<faraday_vault::Record>) -> Shelf {
    use faraday_keys::job::StretchJob;
    use faraday_keys::vault::SEAL_RANDOM_LEN;
    use faraday_text::secret::SecretText;
    let mut store = faraday_keys::vault::OpenVaults::default();
    let file = StretchJob::make(
        [1; 16],
        Text::of("t"),
        faraday_vault::Cost {
            memory_kib: 64 * 1024,
            passes: 3,
            lanes: faraday_vault::file::LANES,
        },
        SecretText::of("abc"),
        faraday_crypto::Zeroizing::new([9; SEAL_RANDOM_LEN]),
        None,
    )
    .run(test_compute())
    .into_made()
    .unwrap_or_default();
    let stretched = StretchJob::open(file, SecretText::of("abc")).run(test_compute());
    let Ok((id, _)) = store.adopt(stretched) else {
        panic!("the vault file opens")
    };
    for record in records {
        assert!(store.insert(id, record).is_some());
    }
    Shelf(store, Vec::new())
}

/// An open vault holding a record of `p` with these places ticked, and one of another wallet
/// with its first key ticked.
fn shelf(p: &WalletPolicy, ticked: &[usize]) -> Shelf {
    use faraday_vault::Record;
    use faraday_vault::records::{self, field, kind};
    let mut list = Vec::new();
    for (policy, places) in [(p.clone(), ticked), (other_policy(), &[0][..])] {
        let mut record = Record::new(kind::WALLET)
            .with(field::WALLET, policy.to_descriptor_checksummed().as_bytes())
            .with(field::WALLET_NAME, b"Savings");
        records::set_keys_checked(&mut record, places);
        list.push(record);
    }
    shelf_of(list)
}

/// `held` with its one wallet from a vault.
fn from_vault(mut held: Held) -> Held {
    held.wallets[0].source = session::WalletSource::Vault(Text::of("a.kdbx"));
    held
}

fn came(state: &mut State, held: &Held, shelf: Shelf, id: WalletId) {
    let view = TestView::demo().with_vaults(Box::new(shelf));
    let mut cx = view.ctx();
    cx.view.session = held;
    let _ = Wallets::notice(
        state,
        &Notice::Shared(&Changed::Session(session::Changed::WalletCame(id))),
        &cx,
    );
}

/// Invariant: A wallet that comes from a vault takes the ticks the vault's record of it keeps, each on the key itself whatever order the record lists its keys in, and takes them again when the vault is opened again after a lock; a wallet that did not come from a vault takes none.
/// Regression: The ticks were lost at every lock, so each key the person had checked asked again after an unlock, or a record in another key order ticked the wrong key (main 7274c60b3).
/// Owner: app
#[test]
fn a_vaults_ticks_come_back_when_the_wallet_does() {
    let (held, _, id, _) = pass_check();
    let held = from_vault(held);
    // The record lists its keys as the savings wallet's third, first, second: it ticked its
    // first place, which is the wallet's third key.
    let mut state = State::new();
    came(&mut state, &held, shelf(&savings_reordered(), &[0]), id);
    assert_eq!(ticks_of(&state, id), [false, false, true]);
    // A lock loses them, and the wallet coming again from the opened vault brings them back.
    state.at_lock();
    assert!(!state.holds_wallet(id));
    came(&mut state, &held, shelf(&savings_reordered(), &[0]), id);
    assert_eq!(ticks_of(&state, id), [false, false, true]);
}

/// Invariant: A wallet that did not come from a vault takes no tick from an open vault that happens to keep it, and one that is already held keeps the ticks of this session.
/// Regression: Any wallet the session gained while a vault was open was ticked from the vault, marking keys the person had not checked in this session.
/// Owner: app
#[test]
fn only_a_wallet_from_a_vault_reads_the_vaults_ticks() {
    let (held, _, id, _) = pass_check();
    let mut state = State::new();
    came(&mut state, &held, shelf(&savings_policy(), &[0, 1]), id);
    assert_eq!(ticks_of(&state, id), [false; 3]);
    let held = from_vault(held);
    came(&mut state, &held, shelf(&savings_policy(), &[0, 1]), id);
    // Held already: the same wallet coming again changes nothing.
    assert_eq!(ticks_of(&state, id), [false; 3]);
}

/// Invariant: A register sheet's ticks, once merged, are handed to the vaults to keep, with the wallet as the session holds it, and set on the session's wallet for other screens to read; a sheet that is refused hands nothing.
/// Regression: The merged ticks stayed in the session, so the next lock lost them.
/// Owner: app
#[test]
fn a_merged_sheet_is_handed_to_the_vaults() {
    use faraday_kernel::AnyChange;
    use faraday_kernel::vaults::Change;
    let (held, mut state, id, _) = pass_check();
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = &held;
    let msg = Msg::Ticked {
        wallet: id,
        from: Box::new(savings_reordered()),
        ticks: vec![true, false, false],
    };
    let fx = seen(Wallets::update(&mut state, msg, &cx));
    let mut changes: Vec<AnyChange> = fx
        .changes
        .into_iter()
        .map(|c| faraday_app_test::changed(c).0)
        .collect();
    assert_eq!(changes.len(), 2, "the vaults and the session's wallet");
    // The session's wallet takes the merged tick, so another feature's screen reads it there.
    let AnyChange::Session(faraday_kernel::session::Change::TickKeys(set)) = changes.remove(1)
    else {
        panic!("the session's wallet takes the ticks")
    };
    assert_eq!(set.wallet, id);
    assert_eq!(set.ticks.iter().filter(|t| **t).count(), 1);
    let AnyChange::Vaults(Change::KeepTicks(keep)) = changes.remove(0) else {
        panic!("the vaults keep the ticks")
    };
    assert_eq!(keep.policy.same_text(), savings_policy().same_text());
    assert_eq!(keep.ticks, [true, false, false]);
    assert_eq!(keep.from.keys(), savings_reordered().keys());
    // The wallet the feature does not hold is refused before the update and hands nothing.
    let refused = ticked(
        &held,
        &mut state,
        WalletId::minted(9),
        savings_policy(),
        &[true; 3],
    );
    assert!(matches!(refused, Some(Refusal::Gone)));
}

/// Electrum's wallets for its seed words (`tools/vectors/electrum/wallets-generated.json`,
/// written by Electrum 4.5.8 itself): the words, the extension, the key's origin (its root
/// fingerprint and the path Electrum derives the account at), and the first receive and change
/// addresses. The first two are Electrum's own published `test_electrum_seed_standard` and
/// `test_electrum_seed_segwit` cases, which that run reproduced.
/// One case: the words, the extension, the root fingerprint, the account's path, and the first
/// receive and change addresses.
type ElectrumCase = (
    &'static str,
    &'static str,
    [u8; 4],
    &'static str,
    &'static str,
    &'static str,
);

const ELECTRUM_WALLETS: [ElectrumCase; 4] = [
    (
        "cycle rocket west magnet parrot shuffle foot correct salt library feed song",
        "",
        [0x48, 0xad, 0xc7, 0xa0],
        "m",
        "1NNkttn1YvVGdqBW4PR6zvc3Zx3H5owKRf",
        "1KSezYMhAJMWqFbVFB2JshYg69UpmEXR4D",
    ),
    (
        "bitter grass shiver impose acquire brush forget axis eager alone wine silver",
        "",
        [0xb2, 0xe3, 0x5a, 0x7d],
        "m/0h",
        "bc1q3g5tmkmlvxryhh843v4dz026avatc0zzr6h3af",
        "bc1qdy94n2q5qcp0kg7v9yzwe6wvfkhnvyzje7nx2p",
    ),
    (
        "cycle rocket west magnet parrot shuffle foot correct salt library feed song",
        "Did you ever hear the tragedy of Darth Plagueis the Wise?",
        [0x3d, 0x25, 0x43, 0xb5],
        "m",
        "1CG2LPrgcKNHeSQHtvfiUVBmz5BP5xgDuN",
        "1HaWRBu9rrHqt43FhPh3VsVNp4EKriN4sc",
    ),
    (
        "bitter grass shiver impose acquire brush forget axis eager alone wine silver",
        "Did you ever hear the tragedy of Darth Plagueis the Wise?",
        [0xf0, 0x7b, 0x25, 0xc7],
        "m/0h",
        "bc1qsjgprk2zju9pmm2shw086rzuwlvmp6j8nq78cq",
        "bc1qv9gpxvlsc09sgd709w8uweapr3t4sf6nxrmvu7",
    ),
];

/// A session holding the one key `add` loads, on mainnet.
fn held_one(add: impl FnOnce(&mut faraday_keys::Keys) -> Fingerprint) -> (Held, Fingerprint) {
    let mut keys = faraday_keys::Keys::on(faraday_bip::keys::Network::Mainnet, true);
    let fp = add(&mut keys);
    let held = Held {
        keys,
        wallets: Vec::new(),
        waiting: Vec::new(),
        name: Text::of("Key"),
    };
    (held, fp)
}

/// Invariant: Load its Electrum wallet on a key loaded from Electrum's standard or segwit seed words, with or without an extension, asks the session for the wallet whose first receive and change addresses are those Electrum itself gives for the words; the session's answer opens the wallet's card. A key of BIP-39 words is refused it.
/// Regression: The wallet loaded is at another path or script than Electrum's for the seed type (BIP-44 or BIP-84 accounts, `m/0'` for a standard seed), or drops the key's origin, so its addresses are not the Electrum wallet's and its coins are not seen.
/// Owner: app
#[test]
fn an_electrum_keys_wallet_is_the_one_electrum_makes() {
    let c = test_compute();
    let file = include_str!("../../../../tools/vectors/electrum/wallets-generated.json");
    for (words, extension, root, derivation, receive, change_at) in ELECTRUM_WALLETS {
        assert!(
            file.contains(receive) && file.contains(change_at),
            "{receive}"
        );
        let (held, fp) = held_one(|k| k.add_electrum(c, words, extension, "").expect("a key"));
        let view = TestView::demo();
        let mut cx = view.ctx();
        cx.view.session = &held;
        let mut state = State::new();
        let press = Msg::Press(Press::Electrum(fp));
        assert!(Wallets::refuses(&state, &press, &cx.view).is_none());
        let mut fx = seen(Wallets::update(&mut state, press, &cx));
        let asked = fx.changes.pop().expect("the wallet asked for");
        let (request, reply) = faraday_app_test::changed(asked);
        let faraday_kernel::shared::AnyChange::Session(session::Change::AddWallet(add)) = request
        else {
            panic!("an AddWallet");
        };
        let net = faraday_bip::keys::Network::Mainnet;
        let first = |change: bool| {
            add.policy
                .address_at(c, net, change, 0)
                .expect("an address")
                .to_string()
        };
        // The key carries Electrum's origin: its root fingerprint and the path to the account.
        let [key] = add.policy.keys() else {
            panic!("a single-key wallet");
        };
        assert_eq!(
            key.fingerprint(),
            Some(Fingerprint(root)),
            "{words} / {extension:?}"
        );
        let path: DerivationPath = derivation.parse().expect("a path");
        assert_eq!(key.path(), Some(&path), "{words} / {extension:?}");
        assert_eq!(first(false), receive, "{words} / {extension:?}");
        assert_eq!(first(true), change_at, "{words} / {extension:?}");
        let (answer, _) = reply(faraday_kernel::shared::Done::Session(
            session::Done::AddWallet(Ok(WalletId::minted(1))),
        ));
        let outs = seen(Wallets::update(&mut state, answer, &cx)).outs;
        assert!(matches!(outs.as_slice(), [Out::Open(crate::Page::Wallets)]));
    }
    // A key of BIP-39 words has no Electrum wallet.
    let seed = test_seeds()[0];
    let (held, fp) = held_one(|k| {
        k.add_words_with(c, seed.words, "", seed.name, None)
            .expect("a key")
    });
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = &held;
    let press = Msg::Press(Press::Electrum(fp));
    assert!(matches!(
        Wallets::refuses(&State::new(), &press, &cx.view),
        Some(Refusal::KeyGone)
    ));
}

/// Invariant: A wallet's card offers What you can do in `main`'s order, each only where it applies: a wallet none of whose keys is loaded offers Add a key first and no Spend, Sign a message or Explore its keys, and Remove from session stands last, alone in the error tone (F332 point 6).
/// Regression: Sign a message or Spend offered for a wallet with no key here, or Remove from session drawn among the others in the neutral tone.
/// Owner: app
#[test]
fn the_cards_actions_are_those_that_apply_and_remove_is_last_in_the_error_tone() {
    use crate::Act;
    use faraday_organisms::content::{Block, Organism};
    use faraday_templates::menu_page::Body;
    let view = demo_with(&[]);
    let (held, state, id, _) = pass_check();
    let mut cx = view.ctx();
    cx.view.session = &held;
    let all = crate::Ways {
        create: true,
        add_key: true,
        backup: true,
        check_address: true,
        sign_message: true,
        explore: true,
        spend: true,
        ..crate::Ways::default()
    };
    faraday_app_test::with_show(|show| {
        let page = crate::page(&state, crate::Page::Wallets, all, &cx.view, show);
        let Body::Block(content) = &page.page.sections()[0].body else {
            panic!("the card is a block");
        };
        let Some(Block::Part(Organism::WalletCard(card))) = content.0.first() else {
            panic!("the card first");
        };
        let (_, offers) = card.offers.as_ref().expect("What you can do");
        let acts: Vec<(Act, bool)> = offers
            .iter()
            .map(|o| match o.press {
                Press::Act { wallet, act } if wallet == id => (act, o.danger),
                _ => panic!("an act of this wallet"),
            })
            .collect();
        assert_eq!(
            acts,
            [
                (Act::AddKey, false),
                (Act::BackUp, false),
                (Act::CheckAddress, false),
                (Act::ShowWallet, false),
                (Act::NewFrom, false),
                (Act::Remove, true),
            ]
        );
    });
    // A press drawn before its wallet left is refused.
    let gone = Msg::Press(Press::Act {
        wallet: WalletId::minted(9),
        act: Act::Remove,
    });
    assert!(matches!(
        Wallets::refuses(&state, &gone, &cx.view),
        Some(Refusal::Gone)
    ));
}

/// Invariant: While a key of the wallet waits for its backup its card leads with Finish the backup first, and a press on it asks for that backup; with no key waiting another row leads.
/// Regression: The card led with Spend for a wallet whose key signs nothing until its backup is done, and gave no way to finish it from there.
/// Owner: app
#[test]
fn a_card_whose_key_waits_for_its_backup_leads_with_finishing_it() {
    use crate::Act;
    use faraday_organisms::content::{Block, Organism};
    use faraday_templates::menu_page::Body;
    let c = test_compute();
    let mut keys = faraday_keys::Keys::on(faraday_bip::keys::Network::Testnet, true);
    let seed = test_seeds()[0];
    keys.add_words_with(c, seed.words, "", seed.name, None)
        .expect("a key");
    let id = WalletId::minted(1);
    let mut state = State::new();
    state.came(id, (&savings_policy(), Network::Testnet), &keys, c);
    let mut held = Held {
        keys,
        wallets: vec![session::WalletView {
            id,
            name: Text::of("Savings"),
            policy: savings_policy(),
            source: session::WalletSource::Made,
            checked: true,
            network: faraday_bip::keys::Network::Testnet,
            ticks: Vec::new(),
        }],
        waiting: Vec::new(),
        name: Text::of("Key"),
    };
    let all = crate::Ways {
        backup: true,
        spend: true,
        ..crate::Ways::default()
    };
    let first_act = |held: &Held| {
        let view = demo_with(&[]);
        let mut cx = view.ctx();
        cx.view.session = held;
        faraday_app_test::with_show(|show| {
            let page = crate::page(&state, crate::Page::Wallets, all, &cx.view, show);
            let Body::Block(content) = &page.page.sections()[0].body else {
                panic!("the card is a block");
            };
            let Some(Block::Part(Organism::WalletCard(card))) = content.0.first() else {
                panic!("the card first");
            };
            let (_, offers) = card.offers.as_ref().expect("What you can do");
            match offers[0].press {
                Press::Act { act, .. } => act,
                _ => panic!("an act"),
            }
        })
    };
    assert_ne!(first_act(&held), Act::FinishBackup);
    held.waiting
        .push(session::WaitingItem::Held(KeyId::minted(0)));
    assert_eq!(first_act(&held), Act::FinishBackup);
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = &held;
    let press = Msg::Press(Press::Act {
        wallet: id,
        act: Act::FinishBackup,
    });
    let outs = seen(Wallets::update(&mut state, press, &cx)).outs;
    assert!(matches!(outs.as_slice(), [Out::FinishBackup(w)] if *w == id));
}

/// Invariant: The chart's sheet's Save hands the holder's name typed up as a note, as Enter does, and Cancel closes it handing nothing up, as Escape does.
/// Regression: the sheet's buttons did nothing, or Save lost the name typed.
/// Owner: app
#[test]
fn the_charts_sheet_save_hands_the_name_up_and_cancel_nothing() {
    let (held, mut state, id, fp) = pass_check();
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = &held;
    for save in [true, false] {
        let _ = Wallets::update(
            &mut state,
            Msg::Press(Press::Chart {
                wallet: id,
                field: Field::Holder(fp),
            }),
            &cx,
        );
        for c in "Ada".chars() {
            let _ = Wallets::update(&mut state, Msg::Key(Key::Char(c)), &cx);
        }
        let press = if save {
            Press::ChartSave
        } else {
            Press::ChartCancel
        };
        let outs = seen(Wallets::update(&mut state, Msg::Press(press), &cx)).outs;
        assert!(state.chart().is_none(), "the sheet is put away");
        match outs.as_slice() {
            [Out::Notes(w, NoteChange::Holder(f, name))] => {
                assert!(save && *w == id && *f == fp && name.as_str() == "Ada");
            }
            [] => assert!(!save, "Save hands the name up"),
            _ => panic!("one note at most"),
        }
    }
}

/// Every flow the card's What you can do opens, as built.
fn every_way() -> crate::Ways {
    crate::Ways {
        create: true,
        add_key: true,
        backup: true,
        check_address: true,
        sign_message: true,
        explore: true,
        spend: true,
        ..crate::Ways::default()
    }
}

/// Seed 0 loaded, its backup done, and one wallet of `p` held.
fn held_with(p: WalletPolicy) -> (Held, State, WalletId) {
    let (mut held, _, id) = savings_held();
    held.wallets[0].policy = p.clone();
    let mut state = State::new();
    state.came(id, (&p, Network::Testnet), &held.keys, test_compute());
    (held, state, id)
}

/// The rows of the card's What you can do: each one's act, and whether it ends in a chevron.
fn card_acts(state: &State, held: &Held, view: &TestView) -> Vec<(crate::Act, bool)> {
    use faraday_organisms::content::{Block, Organism};
    use faraday_templates::menu_page::Body;
    let mut cx = view.ctx();
    cx.view.session = held;
    let mut acts = Vec::new();
    faraday_app_test::with_show(|show| {
        let page = crate::page(state, crate::Page::Wallets, every_way(), &cx.view, show);
        let Body::Block(content) = &page.page.sections()[0].body else {
            panic!("the card is a block");
        };
        let Some(Block::Part(Organism::WalletCard(card))) = content.0.first() else {
            panic!("the card first");
        };
        let (_, offers) = card.offers.as_ref().expect("What you can do");
        acts = offers
            .iter()
            .map(|o| match o.press {
                Press::Act { act, .. } => (act, o.opens),
                _ => panic!("an act of the wallet"),
            })
            .collect();
    });
    acts
}

/// Invariant: Sign a message is on a wallet's card only for a single key whose key is loaded: a 2-of-3 with one of its keys loaded does not offer it, the single-key wallet of that key does.
/// Regression: The card offered Sign a message on a multisig with a key loaded, which leads to Sign a message refusing that wallet.
/// Owner: app
#[test]
fn sign_a_message_is_on_the_card_of_a_single_key_alone() {
    use crate::Act;
    let view = TestView::demo();
    let (held, state, _) = held_with(savings_policy());
    let acts = card_acts(&state, &held, &view);
    assert!(
        acts.iter().any(|(a, _)| *a == Act::Explore),
        "a key is loaded"
    );
    assert!(!acts.iter().any(|(a, _)| *a == Act::SignMessage));
    let spending = &faraday_testkit::kits()[1];
    let (held, state, _) = held_with(policy(&spending.descriptor));
    let acts = card_acts(&state, &held, &view);
    assert!(acts.iter().any(|(a, _)| *a == Act::SignMessage));
}

/// Invariant: A silent payments wallet's card offers Show wallet QR and Remove from session and nothing else: none of New wallet from this one, Back up, Check an address, Spend, Sign a message or Explore its keys; Show wallet QR ends in a chevron, Remove from session alone acts at once.
/// Regression: The card offered a silent payments wallet the actions of an ordinary one, none of which `main` offers on it.
/// Owner: app
#[test]
fn a_silent_payments_card_offers_its_qr_and_remove_alone() {
    use crate::Act;
    let view = TestView::demo();
    let fp = Fingerprint([1, 2, 3, 4]);
    let point = |hex: &str| {
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0))
            .collect();
        faraday_bip::bitcoin::secp256k1::PublicKey::from_slice(&bytes).expect("a point")
    };
    // The points of the generator and its double: public keys, not any key's.
    let record = faraday_bip::silent_wallet::SilentWallet {
        network: faraday_bip::keys::Network::Testnet,
        fingerprint: fp,
        account: 0,
        scan: point("0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798"),
        spend: point("02c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5"),
        labels: 0,
    };
    let (held, state, _) = held_with(WalletPolicy::of_silent(record));
    assert_eq!(
        card_acts(&state, &held, &view),
        [(Act::ShowWallet, true), (Act::Remove, false)]
    );
}

/// Invariant: With a vault open, Name its holder is on each key of the chart not held here and none held here, and the field opens on the holder's name the vault keeps; with no vault open the same line reads Open a vault to keep this and takes no press.
/// Regression: Name its holder on a key held here or with no vault to keep the name, so Save kept it nowhere; or a name kept was not shown again.
/// Owner: app
#[test]
fn name_its_holder_is_on_keys_not_held_here_and_opens_on_the_kept_name() {
    use faraday_organisms::Offered;
    use faraday_organisms::content::{Block, Organism};
    use faraday_templates::menu_page::Body;
    use faraday_vault::Record;
    use faraday_vault::records::{field, kind};
    let (held, mut state, id) = savings_held();
    let p = savings_policy();
    let fps: Vec<[u8; 4]> = p
        .keys()
        .iter()
        .filter_map(|k| k.fingerprint())
        .map(|f| f.0)
        .collect();
    let mine = held.keys.all().next().expect("a key").fingerprint.0;
    let cosigner = *fps.iter().find(|f| **f != mine).expect("a cosigner");
    let plan = Record::new(kind::PLAN)
        .with(field::PLAN_WALLET, p.to_descriptor_checksummed().as_bytes())
        .with(
            field::PLAN_NOTE,
            faraday_plan::Note::Holder(cosigner, Text::of("Ada"))
                .to_text()
                .as_bytes(),
        );
    let open = TestView::demo().with_vaults(Box::new(shelf_of(vec![plan])));
    let shut = TestView::demo();
    for (view, keep) in [(&open, true), (&shut, false)] {
        let mut cx = view.ctx();
        cx.view.session = &held;
        faraday_app_test::with_show(|show| {
            let page = crate::page(&state, crate::Page::Wallets, every_way(), &cx.view, show);
            let Body::Block(content) = &page.page.sections()[0].body else {
                panic!("the card is a block");
            };
            let [_, Block::Part(Organism::Chart(chart)), ..] = content.0.as_slice() else {
                panic!("a card, then its chart");
            };
            for (node, fp) in chart.rows[1].iter().zip(&fps) {
                let holder = node.lines.iter().find(|l| l.press.is_some());
                match holder.map(|l| &l.press) {
                    None => assert_eq!(*fp, mine, "only the key held here has none"),
                    Some(Some(Offered::Yes(Press::Chart {
                        field: Field::Holder(f),
                        ..
                    }))) => assert!(keep && f == fp),
                    Some(Some(Offered::No)) => assert!(
                        !keep
                            && holder.is_some_and(|l| l.text.as_str()
                                == show.strings().glance_sheet_open_vault_to_keep)
                    ),
                    Some(_) => panic!("a holder's line opens the sheet or is dimmed"),
                }
            }
        });
    }
    let mut cx = open.ctx();
    cx.view.session = &held;
    let _ = Wallets::update(
        &mut state,
        Msg::Press(Press::Chart {
            wallet: id,
            field: Field::Holder(cosigner),
        }),
        &cx,
    );
    assert_eq!(state.chart_name(), Some("Ada"));
}

/// Invariant: Once Vaults' Save has put a wallet's record into a vault, the person's ticks of that wallet's keys are handed to the vaults to keep in it, with the wallet as the session holds it; a wallet with no tick hands nothing.
/// Regression: Save wrote the wallet's record with no key ticks, so the keys the person had checked asked again after the next unlock (`main`'s `vault_save_wallet` wrote `key_ticks`).
/// Owner: app
#[test]
fn a_saved_wallet_hands_the_persons_ticks_to_the_vaults() {
    use faraday_kernel::AnyChange;
    use faraday_kernel::shared::Changed;
    use faraday_kernel::vaults::{self, Change};
    let (held, mut state, id, _) = pass_check();
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = &held;
    let vault = faraday_testkit::open_vault_of(Vec::new())
        .expect("a vault")
        .1;
    let saved = Changed::Vaults(vaults::Changed::WalletSaved(vault, id));
    let fx = seen(Wallets::notice(&mut state, &Notice::Shared(&saved), &cx));
    assert!(fx.changes.is_empty(), "no tick, nothing to keep");
    let _ = seen(Wallets::update(
        &mut state,
        Msg::Press(Press::Tick { wallet: id, key: 1 }),
        &cx,
    ));
    let fx = seen(Wallets::notice(&mut state, &Notice::Shared(&saved), &cx));
    assert_eq!(fx.changes.len(), 1);
    let (change, _) = faraday_app_test::changed(fx.changes.into_iter().next().expect("a change"));
    let AnyChange::Vaults(Change::KeepTicks(keep)) = change else {
        panic!("the vaults keep the ticks")
    };
    assert_eq!(keep.policy.same_text(), savings_policy().same_text());
    assert_eq!(keep.from.keys(), savings_policy().keys());
    assert_eq!(
        keep.ticks,
        [false, true, false],
        "the key the person ticked"
    );
}
