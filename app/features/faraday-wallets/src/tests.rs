//! The Wallets feature's rules: how old a copy's check is and when it is due, what vouches for
//! each key of a wallet of several keys, the person's ticks, a name typed, and what a lock
//! leaves.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::bitcoin::bip32::DerivationPath;
use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::Clock;
use faraday_kernel::shared::{Changed, session};
use faraday_kernel::{AtLock, Feature, KeyId, Notice, WalletId};
use faraday_plan::{Answers, At, KeyForm, Mark as Marked, Medium, Note, Piece, What, Writing};
use faraday_port::event::Key;
use faraday_testkit::{savings, test_seeds};
use faraday_text::Text;

use crate::age::{Age, Interval, Length, Line, NodeAge, age_of, is_due};
use crate::chart::{self, Field, Found, NoteChange};
use crate::keycheck::{Count, KeyCheck, KeyChecks, Mark, all_keys_loaded};

/// What each key of `k` is known by.
fn states_of(k: &KeyChecks) -> Vec<KeyCheck> {
    k.rows().iter().map(|r| r.mark.state()).collect()
}
use crate::{Msg, Out, Press, Refusal, State, Wallets};

const T: &str = "2026-10-23";

/// Invariant: A date reads as an age at each boundary: today, yesterday, days under 60, one month, months under 24, then years; a month-end day is whole on the last day of a shorter month.
/// Regression: A copy checked 59 days ago reads "2 months", or one checked on 29 February reads 11 months on the last day of February, so a place shows younger or older than it is.
/// Owner: app
#[test]
fn a_date_reads_as_an_age_at_each_boundary() {
    let age = |d: &str| age_of(d, T);
    assert_eq!(age("2026-10-23"), Some(Age::Today));
    assert_eq!(age("2026-10-22"), Some(Age::Yesterday));
    assert_eq!(age("2026-10-20"), Some(Age::Days(3)));
    assert_eq!(age("2026-08-25"), Some(Age::Days(59)));
    assert_eq!(age("2026-08-24"), Some(Age::Month));
    assert_eq!(age("2024-11-23"), Some(Age::Months(23)));
    assert_eq!(age("2024-10-23"), Some(Age::Years(2)));
    assert_eq!(age_of("2024-02-29", "2025-02-28"), Some(Age::Months(12)));
    assert_eq!(age_of("2025-08-31", "2026-08-30"), Some(Age::Months(11)));
    assert_eq!(age_of("2025-08-31", "2026-09-30"), Some(Age::Months(13)));
}

/// Invariant: A copy is due once its check is 12 months old, or a wallet's margin in days where that is shorter, or it has no date, or its date is later than today; never with the clock not checked.
/// Regression: A copy 14 months old shows no due mark, or one with the clock unset shows "to check" on a time that is not known.
/// Owner: app
#[test]
fn a_copy_is_due_after_twelve_months_or_with_no_date_once_the_clock_is_checked() {
    let none = Interval::default();
    assert_eq!(age_of("2025-08-14", T), Some(Age::Months(14)));
    assert!(is_due("2025-08-14", T, none));
    assert!(!is_due("2026-01-10", T, none));
    // The day a check is 12 whole months old it is due; the day before it is not.
    assert!(is_due("2025-10-23", T, none));
    assert!(!is_due("2025-10-24", T, none));
    assert!(is_due("", T, none));
    assert!(!is_due("2025-08-14", "", none));
    assert!(!is_due("", "", none));
    // A date later than today shows no age and is due.
    assert_eq!(age_of("2026-11-01", T), None);
    assert!(is_due("2026-11-01", T, none));
    assert!(is_due("2036-01-01", T, Interval::of(Some(30))));
    // A margin of 30 days makes 31 days old due; 400 days is no shorter than a year.
    assert!(is_due("2026-09-22", T, Interval::of(Some(30))));
    assert!(!is_due("2026-09-24", T, Interval::of(Some(30))));
    assert_eq!(Interval::of(Some(400)).length(), Length::Months(12));
    assert_eq!(Interval::of(Some(0)).length(), Length::Days(1));
}

/// Invariant: A place's line says an older copy or a copy never checked as a warning, a copy checked with no date as checked, and otherwise the age of its oldest dated copy, due or not.
/// Regression: A place with one copy never checked reads as checked because its other copy has a date, or its due mark follows the newest copy.
/// Owner: app
#[test]
fn a_place_says_its_oldest_copy_and_warns_for_one_never_checked() {
    let some = |d: &str| Some(d.to_string());
    let iv = Interval::default();
    assert_eq!(NodeAge::of(&[], false, T, iv), None);
    let both = NodeAge::of(&[some("2025-08-14"), some("2026-10-01")], false, T, iv).unwrap();
    assert_eq!(
        both.line(),
        (
            Line::LastChecked(Some(Age::Months(14)), "2025-08-14".into()),
            true
        )
    );
    let never = NodeAge::of(&[some("2026-10-01"), None], false, T, iv).unwrap();
    assert_eq!(never.line(), (Line::Never, true));
    let undated = NodeAge::of(&[some("")], false, T, iv).unwrap();
    assert_eq!(undated.line(), (Line::CheckedNoDate, true));
    let older = NodeAge::of(&[some("2026-10-01")], true, T, iv).unwrap();
    assert_eq!(older.line(), (Line::Older, true));
    // With the clock not checked nothing is due and no age is told.
    let unset = NodeAge::of(&[some("2025-08-14")], false, "", iv).unwrap();
    assert_eq!(
        unset.line(),
        (Line::LastChecked(None, "2025-08-14".into()), false)
    );
    let unset_never = NodeAge::of(&[None], true, "", iv).unwrap();
    assert!(!unset_never.due && !unset_never.clock);
}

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
    assert_eq!(k.unchecked(), 2);
    assert!(k.tick(1));
    assert_eq!(k.count(), Count::Unchecked(1));
    assert_eq!(states_of(&k)[1], KeyCheck::Checked);
    assert!(k.tick(2));
    assert_eq!(k.count(), Count::All);
    assert_eq!(k.unchecked(), 0);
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
    assert_eq!(k.unchecked(), 0);
    assert_eq!(k.count(), Count::NoLine);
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
    assert!(all_keys_loaded(keys, &p));
    assert!(!all_keys_loaded(keys, &savings_policy()));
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
    assert_eq!(k.unchecked(), 0);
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

/// The wallet of `savings()` with its keys listed in the other order.
fn reversed(p: &WalletPolicy) -> WalletPolicy {
    let text = savings();
    let body = text.split('#').next().unwrap_or_default();
    let inner = body
        .strip_prefix("wsh(sortedmulti(2,")
        .and_then(|b| b.strip_suffix("))"))
        .expect("the savings shape");
    let mut keys: Vec<&str> = inner.split(',').collect();
    keys.reverse();
    let other = policy(&format!("wsh(sortedmulti(2,{}))", keys.join(",")));
    assert_ne!(other.keys()[0], p.keys()[0]);
    other
}

/// Invariant: A sheet's ticks carry to the wallet by key, never by place: the same wallet with its keys in another order gets each tick on the same key.
/// Regression: A tick on the sheet of a wallet in another key order lands on another cosigner's key (the ticks were carried by place).
/// Owner: app
#[test]
fn a_tick_on_a_sheet_in_another_key_order_lands_on_the_same_key() {
    let view = demo_with(&[]);
    let held = savings_policy();
    let sheet = reversed(&held);
    let mut k = checks_of(&view, &held);
    // The sheet's second key is the wallet's second key; its first is the wallet's third.
    k.merge_ticks(&held, &sheet, &[true, false, false]);
    assert_eq!(k.ticks(), [false, false, true]);
    // A tick the wallet has stays, and a sheet that is not for this many keys ticks nothing.
    k.merge_ticks(&held, &sheet, &[false, false, true]);
    assert_eq!(k.ticks(), [true, false, true]);
    k.merge_ticks(&held, &sheet, &[true]);
    assert_eq!(k.ticks(), [true, false, true]);
}

fn state_with(view: &TestView, id: WalletId) -> State {
    let mut state = State::new();
    state.came(
        id,
        &savings_policy(),
        view.ctx().view.session.keys(),
        test_compute(),
    );
    state
}

/// Invariant: A tick is for a wallet by its id: a press for a wallet that left changes no wallet, and one drawn before the wallet was taken out is refused.
/// Regression: A tick drawn on a wallet's place before it was removed toggles a key of the wallet that took its place.
/// Owner: app
#[test]
fn a_tick_for_a_wallet_that_left_changes_no_wallet() {
    let view = demo_with(&[]);
    let (a, b) = (WalletId::minted(1), WalletId::minted(2));
    let mut state = state_with(&view, a);
    state.came(
        b,
        &savings_policy(),
        view.ctx().view.session.keys(),
        test_compute(),
    );
    state.gone(a);
    assert!(!state.tick(a, 1));
    assert_eq!(state.ticks(b), [false; 3]);
    assert!(state.tick(b, 1));
    assert_eq!(state.ticks(b), [false, true, false]);
    // The press is refused before `update` sees it, with the wallet no longer held.
    let ctx = view.ctx();
    let press = Msg::Press(Press::Tick { wallet: a, key: 1 });
    assert!(matches!(
        Wallets::refuses(&state, &press, &ctx.view),
        Some(Refusal::Gone)
    ));
    // `update` itself changes nothing for it.
    let _ = Wallets::update(&mut state, press, &ctx);
    assert_eq!(state.ticks(b), [false, true, false]);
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
    assert_eq!(state.unchecked(id), 3);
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

/// Invariant: The money of a wallet moves to the wallet Create made while a move is under way, and the move ends with either wallet.
/// Regression: A move that outlives its wallet sends money to a wallet that was taken back.
/// Owner: app
#[test]
fn a_move_follows_its_two_wallets() {
    let (from, to) = (WalletId::minted(1), WalletId::minted(2));
    let mut state = State::new();
    state.moved_to(to);
    assert_eq!(state.moving(), None);
    state.move_begin(from);
    state.moved_to(to);
    assert_eq!(state.moving(), Some((from, Some(to))));
    state.gone(to);
    assert_eq!(state.moving(), Some((from, None)));
    state.gone(from);
    assert_eq!(state.moving(), None);
}

/// Invariant: A lock leaves nothing: the key states, the ticks, a name half typed and a move are gone, and the state holds nothing a lock would lose. It holds no secret.
/// Regression: A tick, a name or a move made before a lock is still there for the next person.
/// Owner: app
#[test]
fn a_lock_leaves_nothing_held() {
    let view = demo_with(&[]);
    let id = WalletId::minted(1);
    let mut state = state_with(&view, id);
    assert!(!state.holds().any());
    assert!(state.tick(id, 1));
    state.rename_begin(id, "Savings");
    state.move_begin(id);
    let held = state.holds();
    assert!(held.session && !held.kept && !held.typed);
    state.at_lock();
    assert!(!state.holds().any());
    assert!(state.rows(id).is_empty());
    assert!(!state.holds_wallet(id));
    assert!(state.renaming().is_none());
    assert_eq!(state.moving(), None);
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
    };
    assert_eq!(chart::today(&clock(true, 0)).as_str(), "2026-01-10");
    assert_eq!(chart::today(&clock(true, -7_200)).as_str(), "2026-01-09");
    assert_eq!(chart::today(&clock(false, 0)).as_str(), "");
}

/// Invariant: A part or share of a set (Seed XOR, SLIP-39), written or kept, is never marked Checked by the chart's check; the other things of the node are.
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
    let mut notes = Vec::new();
    chart::checked(&mut notes, &things, &Text::of("2026-01-10"));
    assert_eq!(
        notes,
        vec![
            Note::Checked(at, words(0), Text::of("2026-01-10")),
            Note::Checked(at, What::Sheet, Text::of("2026-01-10")),
        ]
    );
}

/// Invariant: A mark or a check replaces only the note on the same thing at the same place: a later date or mark on one thing leaves the notes on others, and a mark is not a check.
/// Regression: A new date wiped the dates of the other things of the node, or a second mark left two notes on one thing.
/// Owner: app
#[test]
fn a_mark_or_a_check_replaces_only_the_note_on_the_same_thing() {
    let (p0, p1) = (At::Place(0), At::Place(1));
    let mut notes = vec![
        Note::Checked(p0, words(0), Text::of("2025-01-01")),
        Note::Checked(p1, words(0), Text::of("2025-02-02")),
        Note::Checked(p0, What::Sheet, Text::of("2025-03-03")),
    ];
    chart::checked(&mut notes, &[(p0, words(0))], &Text::of("2026-01-10"));
    assert_eq!(
        notes,
        vec![
            Note::Checked(p1, words(0), Text::of("2025-02-02")),
            Note::Checked(p0, What::Sheet, Text::of("2025-03-03")),
            Note::Checked(p0, words(0), Text::of("2026-01-10")),
        ]
    );
    chart::marked(&mut notes, &[(p0, words(0))], Marked::Lost);
    chart::marked(&mut notes, &[(p0, words(0))], Marked::Exposed);
    let on_it: Vec<_> = notes
        .iter()
        .filter(|n| matches!(n, Note::Marked(a, w, _) if *a == p0 && *w == words(0)))
        .collect();
    assert_eq!(on_it, vec![&Note::Marked(p0, words(0), Marked::Exposed)]);
    assert_eq!(notes.len(), 4);
}

/// Invariant: Every coin moved is dated once a wallet and only with a date: with no date nothing is written, and a later date replaces the earlier.
/// Regression: Coins moved are dated with an empty date, or each press adds another date to the plan.
/// Owner: app
#[test]
fn a_move_needs_a_date_and_replaces_the_one_before() {
    let mut notes = Vec::new();
    assert!(!chart::moved(&mut notes, &Text::new()));
    assert!(notes.is_empty());
    assert!(chart::moved(&mut notes, &Text::of("2026-01-10")));
    assert!(chart::moved(&mut notes, &Text::of("2026-02-11")));
    assert_eq!(notes, vec![Note::Moved(Text::of("2026-02-11"))]);
}

/// Invariant: A holder's or a vault's name is kept trimmed and an empty name takes the note away; a name replaces the one before for the same key or vault only.
/// Regression: Saving an empty name left the old holder, or a name saved for one key took the name of another.
/// Owner: app
#[test]
fn an_empty_name_takes_a_holder_or_a_vault_name_away() {
    let other = [9, 9, 9, 9];
    let mut notes = vec![Note::Holder(other, Text::of("Bo"))];
    chart::holder(&mut notes, FP, "  Alice's Coldcard ");
    chart::holder(&mut notes, FP, "Alice");
    chart::vault_name(&mut notes, 0, "Safe");
    chart::vault_name(&mut notes, 1, "Deposit");
    chart::vault_name(&mut notes, 0, "  ");
    assert_eq!(
        notes,
        vec![
            Note::Holder(other, Text::of("Bo")),
            Note::Holder(FP, Text::of("Alice")),
            Note::VaultName(1, Text::of("Deposit")),
        ]
    );
    chart::holder(&mut notes, FP, "");
    assert!(
        !notes
            .iter()
            .any(|n| matches!(n, Note::Holder(f, _) if *f == FP))
    );
}

/// Invariant: Only an old Seed XOR part or SLIP-39 share kept on the map can be destroyed: it leaves the notes with its own, and a thing of any other kind is refused with nothing changed.
/// Regression: Destroying a seed's words copy took it off the plan and its notes with it.
/// Owner: app
#[test]
fn only_a_kept_old_part_or_share_is_destroyed() {
    let at = At::Place(0);
    let d = Text::of("2026-01-10");
    let notes = vec![
        Note::Checked(at, What::XorKept(0, FP), d.clone()),
        Note::Checked(at, What::XorKept(0, [5, 5, 5, 5]), d.clone()),
        Note::Checked(at, What::Slip39Kept(0, 7, 0, 1), d.clone()),
        Note::Checked(at, words(0), d.clone()),
    ];
    let after = chart::destroyed(&notes, What::XorKept(0, FP)).expect("a kept part");
    assert_eq!(after.len(), 3);
    assert!(!after.contains(&notes[0]));
    let after = chart::destroyed(&notes, What::Slip39Kept(0, 7, 0, 1)).expect("a kept share");
    assert_eq!(after.len(), 3);
    assert!(!after.contains(&notes[2]));
    assert_eq!(chart::destroyed(&notes, words(0)), None);
    assert_eq!(chart::destroyed(&notes, What::Sheet), None);
    let mut kept = notes.clone();
    assert!(!NoteChange::Destroyed(words(0)).apply(&mut kept));
    assert_eq!(kept, notes);
    assert!(NoteChange::Destroyed(What::XorKept(0, FP)).apply(&mut kept));
    assert_eq!(kept.len(), 3);
    let mut answers = Answers::default();
    assert!(!crate::destroy_in(&mut answers, words(0)));
    assert!(crate::destroy_in(&mut answers, What::XorKept(0, FP)));
}

/// What the session holds for the passphrase tests: one key, loaded with the passphrase "faraday".
struct Held {
    keys: faraday_keys::Keys,
    wallets: Vec<session::WalletView>,
}

impl session::Read for Held {
    fn keys(&self) -> &faraday_keys::Keys {
        &self.keys
    }
    fn key(&self, _id: KeyId) -> Option<session::KeyView<'_>> {
        None
    }
    fn wallets(&self) -> &[session::WalletView] {
        &self.wallets
    }
    fn wallet(&self, id: WalletId) -> Option<&session::WalletView> {
        self.wallets.iter().find(|w| w.id == id)
    }
    fn waiting(&self) -> &[session::WaitingItem] {
        &[]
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
    let mut keys = faraday_keys::Keys::on(faraday_bip::keys::Network::Testnet);
    let seed = test_seeds()[0];
    let fp = keys
        .add_words_with(c, seed.words, "faraday", seed.name, None)
        .expect("a key")
        .0;
    let id = WalletId::minted(1);
    let mut state = State::new();
    state.came(id, &savings_policy(), &keys, c);
    let wallets = vec![session::WalletView {
        id,
        name: Text::of("Savings"),
        policy: savings_policy(),
        source: session::WalletSource::Made,
        checked: true,
        network: faraday_bip::keys::Network::Testnet,
    }];
    (Held { keys, wallets }, state, id, fp)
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

fn key(held: &Held, state: &mut State, key: Key) -> Vec<Out> {
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = held;
    seen(Wallets::update(state, Msg::Key(key), &cx)).outs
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
    assert!(matches!(state.chart_found(), Some(Found::Matched { .. })));
    assert!(!state.holds().typed);
}

/// Invariant: A passphrase that does not make the fingerprint marks nothing, is wiped, and says so; so does one for a key that is not loaded; a key typed after the answer drops it.
/// Regression: A wrong passphrase marked the line Checked, or stayed typed in the field after the check.
/// Owner: app
#[test]
fn a_passphrase_that_does_not_make_the_key_marks_nothing_and_is_wiped() {
    let (held, mut state, id, fp) = pass_check();
    open_pass(&held, &mut state, id, fp);
    keys(&held, &mut state, "wrong");
    assert!(enter(&held, &mut state).is_empty());
    assert!(matches!(state.chart_found(), Some(Found::Different)));
    assert!(!state.holds().typed);
    // A key typed after the answer drops it.
    keys(&held, &mut state, "x");
    assert!(state.chart_found().is_none());
    // The right passphrase for a key no loaded key has.
    open_pass(&held, &mut state, id, [0, 0, 0, 0]);
    keys(&held, &mut state, "faraday");
    assert!(enter(&held, &mut state).is_empty());
    assert!(matches!(state.chart_found(), Some(Found::Different)));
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

/// Invariant: Hiding the screen closes the passphrase's eye and keeps what was typed; only a lock or Escape wipes it.
/// Regression: Hiding the window dropped a passphrase half typed, or a lock left it.
/// Owner: app
#[test]
fn hiding_the_screen_keeps_the_passphrase_typed() {
    let (held, mut state, id, fp) = pass_check();
    open_pass(&held, &mut state, id, fp);
    keys(&held, &mut state, "faraday");
    state.hide();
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

/// Invariant: A holder's name takes 48 characters, no control character, and Enter hands the name on for its key and closes the field; an empty name is handed on to take the note away.
/// Regression: A name typed past the limit, or Enter that leaves the field open so the next key edits a name already saved.
/// Owner: app
#[test]
fn a_holders_name_is_handed_on_at_enter_and_the_field_closes() {
    let (held, mut state, id, fp) = pass_check();
    open(&held, &mut state, id, Field::Holder(fp));
    keys(&held, &mut state, "\u{7}");
    assert_eq!(state.chart_name(), Some(""));
    keys(&held, &mut state, &"a".repeat(60));
    assert_eq!(state.chart_name().map(|n| n.chars().count()), Some(48));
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

/// Invariant: Enter in the new name sends the name, its first line and trimmed, to the session to be kept, and ends the typing; an empty name sends nothing; the session's refusal is told.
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
    // The wallet had left: its name is refused, and the person is told.
    let view = TestView::demo();
    let fx = seen(Wallets::update(
        &mut state,
        Msg::Renamed(false),
        &view.ctx(),
    ));
    assert_eq!(fx.notes.len(), 1);
    let fx = seen(Wallets::update(&mut state, Msg::Renamed(true), &view.ctx()));
    assert!(fx.notes.is_empty());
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
    });
    rename_press(&held, &mut state, id);
    rename_key(&held, &mut state, Key::Char('x'));
    rename_press(&held, &mut state, id);
    assert_eq!(state.renaming(), Some((id, "Savingsx")));
    rename_press(&held, &mut state, other);
    assert_eq!(state.renaming(), Some((other, "Joint")));
}

/// Invariant: The Wallets pages list the wallets held and offer the three ways in this feature opens; a press on one asks the parent for its flow.
/// Regression: A way in was drawn and pressed and went nowhere, or a held wallet was left off the page.
/// Owner: app
#[test]
fn the_page_offers_the_ways_in_and_each_asks_for_its_flow() {
    let view = demo_with(&[]);
    let state = State::new();
    faraday_app_test::with_show(|show| {
        let model = <Wallets as faraday_present::Present>::present(&state, &view.ctx().view, show);
        // No wallet held: the ways alone.
        assert_eq!(model.page.sections.len(), 1);
    });
    let (held, state, _, _) = pass_check();
    let mut cx = view.ctx();
    cx.view.session = &held;
    faraday_app_test::with_show(|show| {
        let model = <Wallets as faraday_present::Present>::present(&state, &cx.view, show);
        // A wallet held: its section first, then the ways.
        assert_eq!(model.page.sections.len(), 2);
        assert!(model.page.sections[0].label.is_some());
    });
    for (press, want) in [
        (Press::Make, 0),
        (Press::Restore, 1),
        (Press::SpendBackup, 2),
    ] {
        let mut state = State::new();
        let outs = seen(Wallets::update(&mut state, Msg::Press(press), &view.ctx())).outs;
        let got = match outs.as_slice() {
            [Out::CreateWallet] => 0,
            [Out::RestoreWallet] => 1,
            [Out::SpendBackup] => 2,
            _ => 9,
        };
        assert_eq!(got, want);
    }
}

/// Invariant: A wallet's row on Wallets start is offered and opens its card: the press shows that wallet on the Wallets page, which draws its card (Rename, and Scan a key where it is short of keys) and, for each key not checked, a node a person can tick.
/// Regression: A wallet row that opens nothing, a card that offers no Rename, or a key with nothing to press to tick it.
/// Owner: app
#[test]
fn a_wallet_row_opens_its_card_with_rename_and_a_tick_for_each_key_to_check() {
    use faraday_organisms::Offered;
    use faraday_organisms::content::{Block, Organism};
    use faraday_templates::menu_page::Body;
    let view = demo_with(&[]);
    let (held, mut state, id, _) = pass_check();
    let mut cx = view.ctx();
    cx.view.session = &held;
    faraday_app_test::with_show(|show| {
        let start = crate::page(&state, crate::Page::WalletsStart, &cx.view, show);
        let Body::Tiles(rows) = &start.page.sections[0].body else {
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
    faraday_app_test::with_show(|show| {
        let page = crate::page(&state, crate::Page::Wallets, &cx.view, show);
        let Body::Block(content) = &page.page.sections[0].body else {
            panic!("the card is a block");
        };
        let [
            Block::Part(Organism::WalletCard(card)),
            Block::Part(Organism::Chart(chart)),
        ] = content.0.as_slice()
        else {
            panic!("a card, then its chart");
        };
        assert!(matches!(
            &card.name,
            faraday_organisms::chart::CardName::Shown { rename: Offered::Yes(Press::Rename(w)), .. }
                if *w == id
        ));
        // Keys of savings not loaded here: each unchecked key can be ticked.
        let ticks = chart.rows[1]
            .iter()
            .filter(|n| matches!(n.press, Some(Offered::Yes(Press::Tick { .. }))))
            .count();
        assert!(ticks >= 1);
    });
}
