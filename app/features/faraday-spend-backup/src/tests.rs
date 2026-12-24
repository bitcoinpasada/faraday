//! Spend from a backup's rules: what the intake takes and refuses, which wallet a seed or a file
//! opens, how the guess walks the kinds, what a press changes and what a lock leaves.

use faraday_app_test::{Seen, TestView, seen, test_compute, with_show};
use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{self, WaitingItem};
use faraday_kernel::session::{FileKind, WalletSource, WalletView};
use faraday_kernel::{Carried, Ctx, Feature, FileId, FlowMsg, KeyId, StepFlow, WalletId, route};
use faraday_keys::Keys;
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_present::{FlowPress, ShowFlow};
use faraday_strings::{EN, fill};
use faraday_testkit::{savings, test_seeds};
use faraday_text::Text;

use crate::guess::{Guess, GuessWay, Kind, Stepped};
use crate::intake::{
    AutoOpen, FileTaken, PartForm, PartRead, WalletFile, auto_open, file_taken, part_form,
    part_read,
};
use crate::slots::held_toward_quorum;
use crate::state::{Asked, SpendBackup, Standing};
use crate::tab::{Came, Page, Question, Route};
use crate::update::Refusal;
use crate::{Ask, Msg, Out, Own, Press, State, Step, Why};

mod accounts;
mod kept;
mod loaded;
mod opens;
mod payers;
mod pick;
mod several;
mod start_over;
mod vault;

const SLIP39: &str = "duckling enlarge academic academic agency result length solution fridge kidney coal piece deal husband erode duke ajar critical decision keyboard";
const CODEX32: &str = "ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw";

fn way(kind: Kind, passphrase: bool) -> GuessWay {
    GuessWay { kind, passphrase }
}

/// Invariant: A SLIP-39 share is a part of a key in any case, and a codex32 string only as given: one in mixed case, which BIP 93 refuses, is none.
/// Regression: One reading is given to both forms: a capitalised share is no part, or a mixed-case codex32 string is lowered and sent to Add a key.
/// Owner: app
#[test]
fn only_a_share_or_a_codex32_string_that_parses_is_a_part() {
    let shouted = format!("\n {} \n", SLIP39.to_uppercase());
    assert_eq!(part_form(shouted.as_bytes()), Some(PartForm::Slip39));
    assert_eq!(part_form(CODEX32.as_bytes()), Some(PartForm::Codex32));
    let mixed = format!("MS10{}", &CODEX32[4..]);
    assert_eq!(part_form(mixed.as_bytes()), None);
}

/// Invariant: A part is taken only while keys may load; with keys not loadable the scanner says so and takes none, and a code that is no part is none either way.
/// Regression: A share read with a stick attached is added to the key store anyway, or a code that is no part is answered with the stick's refusal.
/// Owner: app
#[test]
fn a_part_is_taken_only_while_keys_may_load() {
    assert_eq!(
        part_read(SLIP39.as_bytes(), true),
        PartRead::Take(PartForm::Slip39)
    );
    assert_eq!(
        part_read(CODEX32.as_bytes(), false),
        PartRead::KeysCannotLoad
    );
    assert_eq!(part_read(b"hello", false), PartRead::NotAPart);
}

fn wallet_of(keys: &Keys) -> (WalletView, [Fingerprint; 3]) {
    let c = test_compute();
    let seeds = test_seeds();
    let fps = seeds.map(|s| {
        let mut probe = Keys::on(Network::Mainnet, true);
        probe
            .add_words(c, s.words, s.name, None)
            .unwrap_or(Fingerprint([0; 4]))
    });
    let policy = WalletPolicy::parse_any(c, &savings());
    let policy = policy.unwrap_or_else(|e| panic!("{e:?}"));
    let _ = keys;
    (
        WalletView {
            id: WalletId::minted(0),
            name: Default::default(),
            policy,
            source: WalletSource::Made,
            checked: false,
            network: Network::Mainnet,
            ticks: Vec::new(),
        },
        fps,
    )
}

/// Invariant: The keys held toward a quorum are the held ones alone, at most the signatures needed; where the script states no quorum, one seed in two of its places counts once.
/// Regression: A wallet reads as able to sign with a key that is not here, or with one seed counted twice where every seed is needed.
/// Owner: app
#[test]
fn only_held_keys_count_toward_the_quorum() {
    let slot = |n: u8, held| crate::Slot {
        fingerprint: Some(Fingerprint([n; 4])),
        held,
    };
    let one = [slot(1, true), slot(2, false), slot(3, false)];
    assert_eq!(held_toward_quorum(&one, 2, true), 1);
    let all = [slot(1, true), slot(2, true), slot(3, true)];
    assert_eq!(held_toward_quorum(&all, 2, true), 2);
    let twice = [slot(1, true), slot(1, true), slot(2, false)];
    assert_eq!(held_toward_quorum(&twice, 2, false), 1);
    assert_eq!(held_toward_quorum(&twice, 2, true), 2);
}

/// Invariant: A wallet file that comes in is not taken while a described wallet is open, and is while the open one was worked out from seeds alone.
/// Regression: A second description replaces the wallet the first one opened, or a guess keeps the description out.
/// Owner: app
#[test]
fn a_second_description_is_not_taken_over_the_first() {
    assert_eq!(
        file_taken(FileKind::Wallet, true, true),
        FileTaken::DescriptionRead
    );
    assert_eq!(
        file_taken(FileKind::Wallet, true, false),
        FileTaken::UseWallet
    );
}

fn file(index: usize, same: u8, came: bool) -> WalletFile<u8> {
    WalletFile { index, same, came }
}

/// Invariant: With no wallet open the description opens by itself only when there is one: two files of one wallet count once, a file that did not come in here opens only where every open vault holds seeds alone, and a wallet open already leaves all of them.
/// Regression: Two forms of one wallet wait for a choice between them, or a vault that holds a wallet's keys but no seeds opens a wallet beside the person.
/// Owner: app
#[test]
fn the_description_opens_by_itself_only_when_there_is_one() {
    let paper = Some(Route::Paper);
    let vault = Some(Route::Vault);
    assert_eq!(
        auto_open(
            paper,
            false,
            false,
            vec![file(0, 7, true), file(1, 7, true)]
        ),
        AutoOpen::Use(0)
    );
    assert_eq!(
        auto_open(paper, true, false, vec![file(0, 1, true)]),
        AutoOpen::Nothing
    );
    assert_eq!(
        auto_open(vault, false, true, vec![file(5, 1, false)]),
        AutoOpen::Use(5)
    );
    assert_eq!(
        auto_open(vault, false, false, vec![file(5, 1, true)]),
        AutoOpen::Nothing
    );
}

/// Invariant: What do you have? asks nothing more of one seed once That's everything was pressed, nor of seeds while the wallets a vault brought wait for a choice.
/// Regression: That's everything leaves one seed asking again, or the description is asked for with the vault's wallets on the page.
/// Owner: app
#[test]
fn nothing_is_asked_after_that_s_everything_or_beside_a_vaults_wallets() {
    let with = |seeds_here, wallets| Asked {
        ready: false,
        described: false,
        wallets,
        seeds_here,
    };
    let mut s = SpendBackup::new();
    s.everything_pressed(None);
    assert_eq!(s.question(with(1, false)), Question::None);
    assert_eq!(s.question(with(2, false)), Question::Description);
    let mut s = SpendBackup::new();
    s.vault_unlocked();
    assert_eq!(s.question(with(2, true)), Question::None);
    assert_eq!(s.question(with(2, false)), Question::Description);
}

/// Invariant: A guess of one key walks native SegWit, asks about a passphrase, then Taproot, nested SegWit and legacy, each way listed once as having no money, and ends with none left after the last.
/// Regression: The walk skips the passphrase question, lists a way twice when its answer comes again after a cancelled hold, or ends before legacy (main fa6f2f592).
/// Owner: app
#[test]
fn no_money_walks_the_single_ways_and_lists_each_once() {
    let mut g = Guess::single(Some(Fingerprint([4; 4])));
    assert_eq!(g.no_money(), Stepped::Asking);
    assert!(g.asking());
    // Answered again: listed once.
    assert_eq!(g.no_money(), Stepped::Asking);
    assert_eq!(g.tried(), [way(Kind::NativeSegwit, false)]);
    // No passphrase: on to way 2.
    assert_eq!(g.step(2), Stepped::Way(way(Kind::Taproot, false)));
    assert!(!g.asking());
    assert_eq!(g.no_money(), Stepped::Way(way(Kind::NestedSegwit, false)));
    assert_eq!(g.no_money(), Stepped::Way(way(Kind::Legacy, false)));
    assert!(!g.none());
    assert_eq!(g.no_money(), Stepped::Done);
    assert!(g.none());
    assert_eq!(
        g.tried(),
        [
            way(Kind::NativeSegwit, false),
            way(Kind::Taproot, false),
            way(Kind::NestedSegwit, false),
            way(Kind::Legacy, false),
        ]
    );
}

/// Invariant: Once a passphrase was typed for the seed, native SegWit is tried with it, and each kind after it is told as made with it.
/// Regression: The kinds after native SegWit are said to have no passphrase though the key they are made from has one.
/// Owner: app
#[test]
fn every_kind_after_a_typed_passphrase_is_made_with_it() {
    let mut g = Guess::single(Some(Fingerprint([4; 4])));
    assert_eq!(g.no_money(), Stepped::Asking);
    let first = g.with_passphrase(Fingerprint([5; 4]));
    assert_eq!(first, Stepped::Way(way(Kind::NativeSegwit, true)));
    assert_eq!(g.no_money(), Stepped::Way(way(Kind::Taproot, true)));
    assert_eq!(g.key(), Some(Fingerprint([5; 4])));
}

/// Invariant: A guess of several keys tries the kind the seeds were shaped as first and then the others in the order native, Taproot, nested, legacy, each kind once, without a passphrase question.
/// Regression: A guess shaped as nested multisig tries native twice or never tries legacy, or asks a passphrase question of several keys (main 5ccb6626b, 1da1e56aa).
/// Owner: app
#[test]
fn a_guess_of_several_keys_tries_its_own_shape_first_then_each_kind_once() {
    for shaped in [
        Kind::Multi,
        Kind::TapMulti,
        Kind::MultiNested,
        Kind::MultiLegacy,
    ] {
        let g = Guess::several(shaped);
        let ways: Vec<Kind> = (0..4).map(|at| g.way(at).kind).collect();
        assert_eq!(ways[0], shaped, "{shaped:?}");
        let mut sorted = ways.clone();
        sorted.sort_by_key(|k| *k as u8);
        sorted.dedup();
        assert_eq!(sorted.len(), 4, "{ways:?}");
        let others: Vec<Kind> = ways[1..].to_vec();
        let order = [
            Kind::Multi,
            Kind::TapMulti,
            Kind::MultiNested,
            Kind::MultiLegacy,
        ];
        let expected: Vec<Kind> = order.into_iter().filter(|k| *k != shaped).collect();
        assert_eq!(others, expected, "{shaped:?}");
    }
    let mut g = Guess::several(Kind::MultiNested);
    assert_eq!(g.no_money(), Stepped::Way(way(Kind::Multi, false)));
    assert_eq!(g.no_money(), Stepped::Way(way(Kind::TapMulti, false)));
    assert_eq!(g.no_money(), Stepped::Way(way(Kind::MultiLegacy, false)));
    assert_eq!(g.no_money(), Stepped::Done);
}

/// A stray seed of the savings wallet: loaded in the session, none of the wallet's keys, and
/// among what came in, with the savings wallet chosen.
fn with_a_stray() -> (Held, SpendBackup, Fingerprint) {
    let (mut held, _) = held_session();
    let words = ["abandon"; 11].join(" ") + " about";
    let stray = held
        .keys
        .add_words(test_compute(), &words, "stray", None)
        .unwrap_or(Fingerprint([0; 4]));
    let mut s = SpendBackup::new();
    s.came_in(Came::Seed(stray));
    s.choose(savings_id());
    (held, s, stray)
}

/// Invariant: Add its passphrase for a stray seed of the described wallet is refused while keys may not load (self-test not passed), asks the passphrase sheet once they may, and does nothing for a seed that is not a stray of the wallet.
/// Regression: Add its passphrase reached the key store before the self-test passed, or a stale press opened a passphrase sheet for a seed that is no stray.
/// Owner: app
#[test]
fn add_its_passphrase_waits_for_keys_to_load_and_asks_only_for_a_stray() {
    let (held, mut s, stray) = with_a_stray();
    let blocked = TestView::device();
    let mut cx = blocked.ctx();
    cx.view.session = &held;
    assert_eq!(
        StepFlow::refuses(&s, &Own::StrayPass(stray), &cx.view),
        Some(Refusal::KeysMayNotLoad)
    );

    let free = TestView::device().with_selftest_passed();
    let mut cx = free.ctx();
    cx.view.session = &held;
    assert!(StepFlow::refuses(&s, &Own::StrayPass(stray), &cx.view).is_none());
    let fx = seen(StepFlow::own(&mut s, Own::StrayPass(stray), &cx));
    assert!(matches!(fx.outs.as_slice(), [Out::Ask(Ask::Passphrase(f))] if *f == stray));
    let fx = seen(StepFlow::own(
        &mut s,
        Own::StrayPass(Fingerprint([5; 4])),
        &cx,
    ));
    assert!(fx.outs.is_empty());
}

/// Invariant: Where Add its passphrase was pressed for a seed that is not one of the wallet's keys and its sheet went with nothing typed, a different seed that comes in leaves the first one named as not of the wallet. The key its own passphrase makes takes its place, and it is named no more.
/// Regression: The next seed of any kind was taken as made from the first one, so a seed that is none of the wallet's keys was no longer said.
/// Owner: app
#[test]
fn only_the_key_of_its_own_passphrase_takes_a_strays_place() {
    let (mut held, mut s, stray) = with_a_stray();
    SpendBackup::card(&mut s, Page::Holding);
    let c = test_compute();
    let other = held
        .keys
        .add_words(c, &(["zoo"; 11].join(" ") + " wrong"), "other", None)
        .unwrap_or_else(|e| panic!("the seed loads: {e:?}"));
    let seed = test_seeds()[0];
    let made = held
        .keys
        .add_words(c, seed.words, seed.name, None)
        .unwrap_or_else(|e| panic!("the seed loads: {e:?}"));
    held.held.push((KeyId::minted(7), made));
    let tv = TestView::device().with_selftest_passed();
    let mut cx = tv.ctx();
    cx.view.session = &held;
    let named = |s: &SpendBackup, fp: Fingerprint| {
        let hex: String = fp.0.iter().map(|b| format!("{b:02x}")).collect();
        let line = fill(
            EN.spend_backup_seed_not_wallets,
            &[&hex, EN.wallet_default_name],
        );
        said_in(s, &cx).contains(&line)
    };
    assert!(named(&s, stray));

    let _ = seen(StepFlow::own(&mut s, Own::StrayPass(stray), &cx));
    let came = Own::Came {
        seed: other,
        scanned: true,
    };
    let _ = seen(StepFlow::own(&mut s, came, &cx));
    SpendBackup::card(&mut s, Page::Holding);
    assert!(named(&s, stray), "the first seed is still said");
    assert!(named(&s, other));

    let _ = seen(StepFlow::own(&mut s, Own::StrayPass(stray), &cx));
    let made = Own::CameAs {
        key: KeyId::minted(7),
        from: Some(stray),
    };
    let _ = seen(StepFlow::own(&mut s, made, &cx));
    SpendBackup::card(&mut s, Page::Holding);
    assert!(!named(&s, stray), "its key is here");
    assert!(named(&s, other));
}

/// Invariant: The passphrase question's Yes opens the passphrase sheet only while a guess asks it.
/// Regression: A Yes pressed again after No, or with no guess, opens a sheet whose passphrase adds a key for no guess.
/// Owner: app
#[test]
fn a_yes_with_no_question_asks_no_passphrase() {
    let tv = TestView::device();
    let (mut held, fps) = held_session();
    let id = typed_wallet(3, &mut held);
    let mut cx = tv.ctx();
    cx.view.session = &held;
    let mut s = SpendBackup::new();
    let fx = seen(StepFlow::own(&mut s, Own::Passphrase(true), &cx));
    assert!(fx.outs.is_empty(), "no guess is asking");

    s.guess_start(Guess::single(Some(fps[0])));
    s.choose(id);
    assert_eq!(s.no_money(), Some(Stepped::Asking));
    let fx = seen(StepFlow::own(&mut s, Own::Passphrase(true), &cx));
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Ask(Ask::GuessPassphrase)]
    ));

    let _ = seen(StepFlow::own(&mut s, Own::Passphrase(false), &cx));
    let fx = seen(StepFlow::own(&mut s, Own::Passphrase(true), &cx));
    assert!(fx.outs.is_empty(), "the guess no longer asks");
}

/// Invariant: The key a passphrase typed on Again's replacing sheet makes is the seed from now on (what came in is renamed by it, the plain seed remembered) without a guess made; none typed sends nothing.
/// Regression: Replace kept the plain seed in what came in, or sent an empty passphrase to the session.
/// Owner: app
#[test]
fn a_replacing_passphrase_makes_its_key_the_seed_that_came_in() {
    use faraday_text::secret::SecretText;
    let tv = TestView::device();
    let cx = tv.ctx();
    let plain = Fingerprint([1; 4]);
    let made = Fingerprint([2; 4]);
    let mut s = SpendBackup::new();
    s.came_in(Came::Seed(plain));
    let typed = |pass: &str| Own::Typed {
        plain,
        passphrase: SecretText::of(pass),
        why: Why::Replace,
    };
    let fx = seen(StepFlow::own(&mut s, typed(""), &cx));
    assert!(fx.changes.is_empty() && fx.outs.is_empty());
    let fx = seen(StepFlow::own(
        &mut s,
        Own::Made {
            plain,
            why: Why::Replace,
            made: Some(made),
        },
        &cx,
    ));
    assert!(fx.outs.is_empty());
    assert_eq!(s.came(), [Came::Seed(made)]);
    assert_eq!(s.plain_of(), [(made, plain)]);
}

/// Invariant: A passphrase typed for a loaded seed goes to the session as one change that adds the key it makes beside the seed; the key the session answers is the seed from now on (what came in is renamed by it, the plain seed remembered) and the guess goes on with it, native SegWit with the passphrase first; no passphrase asks nothing and the guess goes on without one; a key the store refuses is said.
/// Regression: Check the money's passphrase question did nothing for a typed passphrase, kept the guess on the plain seed, or worked the key out here instead of in the session.
/// Owner: app
#[test]
fn a_passphrase_typed_for_a_loaded_seed_is_sent_to_the_session_and_its_key_is_the_seed() {
    use faraday_kernel::session::{Change, Done as SessionDone, PassphraseThen, PassphrasedKey};
    use faraday_kernel::shared::{AnyChange, Done};
    use faraday_text::secret::SecretText;

    let tv = TestView::device();
    let cx = tv.ctx();
    let plain = Fingerprint([1; 4]);
    let made = Fingerprint([2; 4]);
    let typed = |pass: &str| {
        FlowMsg::Own(Own::Typed {
            plain,
            passphrase: SecretText::of(pass),
            why: Why::Guess,
        })
    };
    let ask_session =
        |fx: &mut Seen<Msg, Out>, answer: Result<PassphrasedKey, faraday_keys::Refusal>| {
            assert_eq!(fx.changes.len(), 1, "one change is sent");
            let (request, reply) = faraday_app_test::changed(fx.changes.remove(0));
            let AnyChange::Session(Change::WithPassphrase(with)) = request else {
                panic!("the change is the session's WithPassphrase");
            };
            assert_eq!(with.key, plain.0);
            assert_eq!(with.passphrase.as_str(), "TREZOR");
            assert!(with.then == PassphraseThen::Add);
            reply(Done::Session(SessionDone::WithPassphrase(answer))).0
        };

    let mut flow = started(&tv);
    let _ = send_in(&mut flow, &cx, FlowMsg::Own(Own::Everything));
    let mut fx = send_in(&mut flow, &cx, typed("TREZOR"));
    let key = PassphrasedKey {
        fingerprint: made,
        key: None,
        new: false,
    };
    let answered = ask_session(&mut fx, Ok(key));
    let fx = send_in(&mut flow, &cx, answered);
    assert!(
        fx.thens
            .iter()
            .any(|o| matches!(o, FlowMsg::Own(Own::Remake(w, Some(k))) if *w == way(Kind::NativeSegwit, true) && *k == made)),
        "the guess goes on with the key the passphrase made"
    );
    assert_eq!(flow.inner().guess_key(), Some(made));
    assert_eq!(flow.inner().plain_of(), [(made, plain)]);

    // None typed: nothing is asked of the session, the guess goes on without one.
    let mut flow = started(&tv);
    let _ = send_in(&mut flow, &cx, FlowMsg::Own(Own::Everything));
    let fx = send_in(&mut flow, &cx, typed(""));
    assert!(fx.changes.is_empty());
    assert!(
        fx.thens.iter().any(
            |o| matches!(o, FlowMsg::Own(Own::Remake(w, _)) if *w == way(Kind::Taproot, false))
        )
    );

    // The store refused the key: said, and the guess stays.
    let mut flow = started(&tv);
    let _ = send_in(&mut flow, &cx, FlowMsg::Own(Own::Everything));
    let mut fx = send_in(&mut flow, &cx, typed("TREZOR"));
    let answered = ask_session(&mut fx, Err(faraday_keys::Refusal::Moving));
    let fx = send_in(&mut flow, &cx, answered);
    assert!(
        fx.thens
            .iter()
            .all(|o| !matches!(o, FlowMsg::Own(Own::Remake(..))))
    );
    assert_eq!(flow.inner().error(), Some(&Refusal::KeyNotTaken));
}

/// Invariant: A key that goes from the session takes the guess of its wallet and what came in as it, and the plain seed its passphrase replaced takes its place where that is still held; another key that goes takes nothing.
/// Regression: A guess made from a seed that was removed opens another key's wallet, or the plain seed is no longer listed though it is still loaded.
/// Owner: app
#[test]
fn a_key_that_goes_takes_its_guess_and_the_plain_seed_takes_its_place() {
    let a = Fingerprint([1; 4]);
    let b = Fingerprint([2; 4]);
    let begun = || {
        let mut s = SpendBackup::new();
        s.came_in(Came::Seed(b));
        s.guess_start(Guess::single(None));
        s.made_with(a, b);
        s
    };
    let mut s = begun();
    s.forget_key(a, false, true, true);
    assert!(s.guess(Standing::Guessed).is_none());
    assert_eq!(s.came(), [Came::Seed(b)]);
    assert!(s.plain_of().is_empty());

    let mut s = begun();
    s.forget_key(a, true, false, false);
    assert!(s.guess(Standing::Guessed).is_none());
    assert!(s.came().is_empty(), "the plain seed is gone too");

    let mut s = begun();
    s.forget_key(b, false, false, false);
    assert!(s.guess(Standing::Guessed).is_some());
    assert_eq!(s.came(), [Came::Seed(a)]);
}

/// Invariant: Choosing another wallet opens the money check and the write page again and counts the addresses from the start; choosing the one already chosen changes nothing.
/// Regression: A check answered for one wallet is taken as answered for the next, and a payment is written for a wallet whose money was never checked (main 6d057e83b)
/// Owner: app
#[test]
fn choosing_another_wallet_asks_the_money_check_again() {
    let (one, two) = (WalletId::minted(1), WalletId::minted(2));
    let mut s = SpendBackup::new();
    s.choose(one);
    s.close(Page::Check);
    s.close(Page::Write);
    s.more_addresses();
    assert!(s.closed(Page::Check) && s.closed(Page::Write));
    assert_eq!(s.addresses(), 5);
    s.choose(one);
    assert!(s.closed(Page::Check) && s.closed(Page::Write));
    assert_eq!(s.addresses(), 5);
    s.choose(two);
    assert!(!s.closed(Page::Check) && !s.closed(Page::Write));
    assert_eq!(s.addresses(), 0);
    assert_eq!(s.wallet(), Some(two));
}

/// Invariant: A page past Holding is done only with a wallet ready, Check and Write when the person closed them and Bring with a spend, Away never; from a wallet's card Check is also done once the wallet is checked this power-on and Write once there is a spend.
/// Regression: A page the person closed stays done after the wallet went, or Away counts as done and the tab ends with the spend still open (main 956aa05dc).
/// Owner: app
#[test]
fn a_page_is_done_only_with_what_it_asks() {
    let mut s = SpendBackup::new();
    s.close(Page::Map);
    s.close(Page::Check);
    assert!(s.page_done(Page::Map, false, false, false));
    assert!(!s.page_done(Page::Safe, false, false, false));
    assert!(s.page_done(Page::Holding, true, false, false));
    assert!(!s.page_done(Page::Holding, false, false, false));
    assert!(s.page_done(Page::Check, true, false, false));
    assert!(!s.page_done(Page::Check, false, true, true));
    assert!(!s.page_done(Page::Write, true, true, false));
    assert!(s.page_done(Page::Bring, false, false, true));
    assert!(!s.page_done(Page::Away, true, true, true));

    let mut c = SpendBackup::new();
    c.spend_from(WalletId::minted(0), Route::Paper);
    assert!(c.page_done(Page::Check, true, true, false));
    assert!(!c.page_done(Page::Check, false, true, false));
    assert!(!c.page_done(Page::Check, true, false, false));
    assert!(c.page_done(Page::Write, false, false, true));
    assert!(!c.page_done(Page::Write, true, true, false));
}

/// Invariant: A wallet taken from a file starts the tab afresh with only that file, the map and the stick still closed; taken for the wallet already chosen it changes nothing.
/// Regression: The same wallet's file taken again wipes the money check the person answered, or another wallet's leads them through the map again.
/// Owner: app
#[test]
fn a_file_of_the_chosen_wallet_keeps_the_pages_and_anothers_starts_afresh() {
    let mut s = SpendBackup::new();
    s.close(Page::Map);
    s.close(Page::Safe);
    s.choose(WalletId::minted(1));
    s.close(Page::Check);
    s.came_in(Came::File(FileId::minted(1)));

    s.fresh_for(WalletId::minted(1), FileId::minted(9));
    assert!(s.closed(Page::Check));
    assert_eq!(s.came(), [Came::File(FileId::minted(1))]);

    s.fresh_for(WalletId::minted(2), FileId::minted(9));
    assert!(s.closed(Page::Map) && s.closed(Page::Safe) && !s.closed(Page::Check));
    assert_eq!(s.came(), [Came::File(FileId::minted(9))]);
}

// ---- the screens ----

fn started(tv: &TestView) -> State {
    <SpendBackup as Feature>::start(&mut Carried::empty(), &tv.ctx()).0
}

/// Every control the card draws by its label: the press it sends, or the refusal's words.
fn drawn(flow: &State, tv: &TestView) -> Vec<(String, FlowPress<Step, Press>, bool)> {
    drawn_in(flow.inner(), &tv.ctx())
}

fn drawn_in(flow: &SpendBackup, cx: &Ctx<'_>) -> Vec<(String, FlowPress<Step, Press>, bool)> {
    with_show(|show| {
        let mut out = Vec::new();
        for block in ShowFlow::card(flow, &cx.view, show).0 {
            if let Block::Buttons(buttons) = block {
                for b in buttons {
                    match b.offered {
                        Offered::Yes(p) => out.push((b.label.as_str().to_owned(), p, true)),
                        Offered::Refused(p, _) => {
                            out.push((b.label.as_str().to_owned(), p, false));
                        }
                        Offered::No => {}
                    }
                }
            }
        }
        // The container's Continue stands with the card's controls.
        if let Some(b) = faraday_present::onward_button(flow, &cx.view, show) {
            match b.offered {
                Offered::Yes(p) => out.push((b.label.as_str().to_owned(), p, true)),
                Offered::Refused(p, _) => out.push((b.label.as_str().to_owned(), p, false)),
                Offered::No => {}
            }
        }
        out
    })
}

/// Everything the card says: its headings, facts, cautions and button labels, in order.
fn said_in(flow: &SpendBackup, cx: &Ctx<'_>) -> Vec<String> {
    with_show(|show| {
        let mut out = Vec::new();
        for block in ShowFlow::card(flow, &cx.view, show).0 {
            match block {
                Block::Heading(t) => out.push(t.as_str().to_owned()),
                Block::Fact { value, .. } => out.push(value.as_str().to_owned()),
                Block::Caution(c) => out.push(c.text.as_str().to_owned()),
                Block::Buttons(buttons) => {
                    out.extend(buttons.iter().map(|b| b.label.as_str().to_owned()));
                }
                _ => {}
            }
        }
        if let Some(b) = faraday_present::onward_button(flow, &cx.view, show) {
            out.push(b.label.as_str().to_owned());
        }
        out
    })
}

type DrawnRow = (String, String, Option<FlowPress<Step, Press>>);

/// The rows the card draws: headline, supporting line and the press where it is offered.
fn rows_in(flow: &SpendBackup, cx: &Ctx<'_>) -> Vec<DrawnRow> {
    with_show(|show| {
        let mut out = Vec::new();
        for block in ShowFlow::card(flow, &cx.view, show).0 {
            if let Block::Rows(rows) | Block::List { rows, .. } = block {
                for r in rows {
                    let press = match r.offered {
                        Offered::Yes(p) => Some(p),
                        Offered::Refused(..) | Offered::No => None,
                    };
                    out.push((
                        r.headline.as_str().to_owned(),
                        r.supporting.as_str().to_owned(),
                        press,
                    ));
                }
            }
        }
        out
    })
}

/// The rows of the open step's pick in Your choices: head, line and press where offered.
fn picked(flow: &SpendBackup, cx: &Ctx<'_>) -> Vec<DrawnRow> {
    with_show(|show| {
        let Some(pick) = faraday_present::pick_of(flow, flow.at(), &cx.view, show) else {
            return Vec::new();
        };
        pick.groups()
            .iter()
            .flat_map(|g| g.rows())
            .map(|r| {
                let press = match r.offered() {
                    Offered::Yes(p) => Some(p.clone()),
                    Offered::Refused(..) | Offered::No => None,
                };
                (
                    r.head().as_str().to_owned(),
                    r.line().as_str().to_owned(),
                    press,
                )
            })
            .collect()
    })
}

fn press(flow: &mut State, tv: &TestView, label: &str) -> Seen<Msg, Out> {
    press_in(flow, &tv.ctx(), label)
}

fn press_in(flow: &mut State, cx: &Ctx<'_>, label: &str) -> Seen<Msg, Out> {
    let found = drawn_in(flow.inner(), cx)
        .into_iter()
        .find(|(l, _, _)| l == label)
        .unwrap_or_else(|| panic!("the card draws no {label} to press"));
    seen(route::<SpendBackup>(flow, found.1.into(), cx))
}

/// The walk-through started: What do you have?, past what is loaded where something is.
fn start_walk_in(flow: &mut State, cx: &Ctx<'_>) {
    if flow.inner().overview() {
        let _ = press_in(flow, cx, EN.spend_backup_walk_through);
    }
    let _ = press_in(flow, cx, EN.spend_backup_start);
}

/// The wallet a press had the session mark checked: the one thing it asked for.
fn marked(mut fx: Seen<Msg, Out>) -> WalletId {
    assert!(fx.outs.is_empty());
    let (request, _) = faraday_app_test::changed(fx.changes.remove(0));
    let faraday_kernel::shared::AnyChange::Session(session::Change::MarkChecked(m)) = request
    else {
        panic!("the press marks the wallet checked");
    };
    m.0
}

fn send(flow: &mut State, tv: &TestView, msg: Msg) -> Seen<Msg, Out> {
    seen(route::<SpendBackup>(flow, msg, &tv.ctx()))
}

fn send_in(flow: &mut State, cx: &Ctx<'_>, msg: Msg) -> Seen<Msg, Out> {
    seen(route::<SpendBackup>(flow, msg, cx))
}

/// Invariant: Type the words is drawn refused while keys may not load, and a press of it asks nothing but says why; once they may load it asks the key store.
/// Regression: Type the words reaches the key store with a stick in the way or the self-test not passed, as `main` refused it.
/// Owner: app
#[test]
fn type_the_words_waits_until_keys_may_load() {
    let blocked = TestView::device();
    let mut flow = started(&blocked);
    start_walk_in(&mut flow, &blocked.ctx());
    let words = drawn(&flow, &blocked)
        .into_iter()
        .find(|d| d.0 == EN.spend_backup_type_the_words)
        .map(|d| d.2);
    assert_eq!(words, Some(false));
    let refused = press(&mut flow, &blocked, EN.spend_backup_type_the_words);
    assert!(refused.outs.is_empty());
    assert_eq!(refused.refused.len(), 1);
    let free = TestView::device().with_selftest_passed();
    let mut flow = started(&free);
    start_walk_in(&mut flow, &free.ctx());
    let asked = press(&mut flow, &free, EN.spend_backup_type_the_words);
    assert!(matches!(asked.outs.as_slice(), [Out::Ask(Ask::TypeWords)]));
}

/// Invariant: Your choices opens a page that needs a wallet only with one chosen.
/// Regression: A row of Your choices opens Check the money with no wallet.
/// Owner: app
#[test]
fn a_page_past_what_you_have_waits_for_a_wallet() {
    let tv = TestView::device();
    let mut flow = started(&tv);
    let _ = send(&mut flow, &tv, FlowMsg::Open(Step::Check));
    assert_eq!(flow.inner().at(), Step::Map);
}

// ---- cards drawn with what the session holds ----

/// What the session holds for these tests: three loaded keys and the savings wallet of the test
/// kit, with whatever a test adds to it.
struct Held {
    keys: Keys,
    wallets: Vec<WalletView>,
    waiting: Vec<WaitingItem>,
    held: Vec<(KeyId, Fingerprint)>,
    inbox: Vec<session::FileView>,
    /// What each PSBT of `inbox` says, as the session reads it when it comes in.
    psbts: Vec<(FileId, faraday_psbt::verify::PsbtSeen)>,
    name: Text,
    /// The wallets the files of `inbox` describe.
    found: session::Found,
}

impl session::Read for Held {
    fn keys(&self) -> &Keys {
        &self.keys
    }
    fn key(&self, id: KeyId) -> Option<session::KeyView<'_>> {
        self.held
            .iter()
            .find(|(k, _)| *k == id)
            .map(|(_, fingerprint)| session::KeyView {
                fingerprint: *fingerprint,
                name: &self.name,
                held: true,
                sample: false,
                made_online: false,
            })
    }
    fn key_ids(&self) -> Vec<KeyId> {
        self.held.iter().map(|(id, _)| *id).collect()
    }
    fn wallets(&self) -> &[WalletView] {
        &self.wallets
    }
    fn wallet(&self, id: WalletId) -> Option<&WalletView> {
        self.wallets.iter().find(|w| w.id == id)
    }
    fn waiting(&self) -> &[WaitingItem] {
        &self.waiting
    }
    fn inbox(&self) -> &[session::FileView] {
        &self.inbox
    }
    fn outbox(&self) -> &[session::FileView] {
        &[]
    }
    fn found(&self) -> &session::Found {
        &self.found
    }
    fn psbt_seen(&self, id: FileId) -> Option<&faraday_psbt::verify::PsbtSeen> {
        self.psbts
            .iter()
            .find(|(file, _)| *file == id)
            .map(|(_, seen)| seen)
    }
    fn seeded(&self) -> bool {
        false
    }
    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }
}

/// The three test seeds loaded on Mainnet. They are Faraday's published samples, so the session
/// warns of them and holds their wallets' addresses back until the person answers.
fn loaded_keys() -> Keys {
    loaded_keys_on(Network::Mainnet)
}

fn loaded_keys_on(network: Network) -> Keys {
    loaded_seeds_on(network, 3)
}

/// The first `n` test seeds loaded, in order.
fn loaded_seeds_on(network: Network, n: usize) -> Keys {
    let c = test_compute();
    let mut keys = Keys::on(network, true);
    for seed in test_seeds().into_iter().take(n) {
        assert!(keys.add_words(c, seed.words, seed.name, None).is_ok());
    }
    keys
}

fn held_session() -> (Held, [Fingerprint; 3]) {
    // No key is loaded: the wallet's keys are read from its own policy, and nothing is warned of.
    let keys = Keys::on(Network::Mainnet, true);
    let (wallet, fps) = wallet_of(&keys);
    (
        Held {
            keys,
            wallets: vec![wallet],
            waiting: Vec::new(),
            held: Vec::new(),
            inbox: Vec::new(),
            psbts: Vec::new(),
            name: Text::of("key"),
            found: session::Found::default(),
        },
        fps,
    )
}

fn savings_id() -> WalletId {
    WalletId::minted(0)
}

/// The flow opened on What do you have? with the savings wallet in the session, then that wallet
/// chosen: Check the money.
fn at_check(cx: &Ctx<'_>) -> State {
    let mut flow = <SpendBackup as Feature>::start(&mut Carried::empty(), cx).0;
    start_walk_in(&mut flow, cx);
    let _ = send_in(&mut flow, cx, FlowMsg::Own(Own::Choose(savings_id())));
    assert_eq!(flow.inner().at(), Step::Check);
    flow
}

/// The receive and change addresses of the savings wallet, as the card would draw them.
fn addresses_of(flow: &State) -> Vec<String> {
    let lines = flow.inner().lines();
    let lines = lines.unwrap_or_else(|| panic!("the wallet's addresses are listed"));
    lines
        .receive()
        .iter()
        .chain(lines.change())
        .map(|t| t.as_str().to_owned())
        .collect()
}

/// Invariant: Check the money lists a wallet's receive and change addresses and offers "Yes, my money shows" only for a wallet whose key does not wait on the published-words caution; for one that does, nothing is drawn and the forward press marks nothing checked.
/// Regression: A wallet of a published seed on Mainnet had its addresses listed, which anyone can spend from, and "Yes" marked it checked.
/// Owner: app
#[test]
fn check_the_money_draws_nothing_for_a_wallet_awaiting_the_published_words_caution() {
    let tv = TestView::device();
    let (mut held, _) = held_session();
    {
        let mut cx = tv.ctx();
        cx.view.session = &held;
        let flow = at_check(&cx);
        let said = said_in(flow.inner(), &cx);
        for a in addresses_of(&flow) {
            assert!(said.contains(&a), "the first addresses are drawn");
        }
        assert!(said.iter().any(|t| t == EN.spend_backup_yes_my_money));
    }
    held.keys = loaded_keys();
    assert!(held.keys.published_pending().is_some());
    let mut cx = tv.ctx();
    cx.view.session = &held;
    let mut flow = at_check(&cx);
    let said = said_in(flow.inner(), &cx);
    assert_eq!(said, [EN.spend_backup_more_about]);
    let forward = send_in(&mut flow, &cx, FlowMsg::Forward);
    assert!(forward.outs.is_empty() && forward.changes.is_empty());
    assert_eq!(flow.inner().at(), Step::Check);
}

/// Invariant: Check the money draws the "Back up before you receive" line in place of the addresses of a wallet one of whose keys is held for its backup, from the wallet's card too, and keeps "Yes, my money shows" beside it; a held key of no such wallet hides nothing.
/// Regression: A wallet with a key made here and not yet backed up had its receive addresses listed, or lost its Yes.
/// Owner: app
#[test]
fn check_the_money_hides_the_addresses_of_a_wallet_with_a_key_held_for_its_backup() {
    let tv = TestView::device();
    let (mut held, fps) = held_session();
    held.waiting = vec![WaitingItem::Held(KeyId::minted(0))];
    held.held = vec![(KeyId::minted(0), fps[1])];
    let mut cx = tv.ctx();
    cx.view.session = &held;
    let mut flow = at_check(&cx);
    let said = said_in(flow.inner(), &cx);
    let warning = said
        .iter()
        .filter(|t| *t == EN.glance_back_up_before)
        .count();
    assert_eq!(warning, 2, "the receive and the change list each say it");
    for a in addresses_of(&flow) {
        assert!(!said.contains(&a));
    }
    assert!(said.iter().any(|t| t == EN.spend_backup_yes_my_money));

    // From the wallet's card the first address alone is listed, and it waits too.
    let from = FlowMsg::Own(Own::Begin { from: savings_id() });
    let _ = send_in(&mut flow, &cx, from);
    assert!(flow.inner().from_card() && flow.inner().at() == Step::Check);
    let said = said_in(flow.inner(), &cx);
    assert!(said.iter().any(|t| t == EN.glance_back_up_before));
    assert!(!said.contains(&addresses_of(&flow)[0]));

    // A key held that is none of the wallet's hides nothing.
    held.held = vec![(KeyId::minted(0), Fingerprint([9; 4]))];
    let mut cx = tv.ctx();
    cx.view.session = &held;
    let flow = at_check(&cx);
    let said = said_in(flow.inner(), &cx);
    assert!(addresses_of(&flow).iter().all(|a| said.contains(a)));
}

/// Invariant: "Yes, my money shows" marks the wallet checked and moves on; "It is loaded", which the same page asks from a wallet's card, moves on and marks nothing.
/// Regression: The wallet is never marked checked, or loading it in the wallet app counts as having seen its money.
/// Owner: app
#[test]
fn only_yes_my_money_shows_marks_the_wallet_checked() {
    let tv = TestView::device();
    let (held, _) = held_session();
    let mut cx = tv.ctx();
    cx.view.session = &held;
    let mut flow = at_check(&cx);
    let yes = press_in(&mut flow, &cx, EN.spend_backup_yes_my_money);
    assert_eq!(marked(yes), savings_id());
    assert_eq!(flow.inner().at(), Step::Write);

    let mut flow = started(&tv);
    let from = FlowMsg::Own(Own::Begin { from: savings_id() });
    let _ = send_in(&mut flow, &cx, from);
    let loaded = press_in(&mut flow, &cx, EN.spend_backup_it_is_loaded);
    assert!(loaded.changes.is_empty());
    assert_eq!(flow.inner().at(), Step::Write);
}

fn stick() -> faraday_port::storage::StickInfo {
    faraday_port::storage::StickInfo {
        id: faraday_port::storage::StickId(Text::of("stick")),
        label: Text::of("STICK"),
        boot: false,
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: faraday_port::storage::StickMake::default(),
    }
}

/// The stick's button as the card names it.
fn copy_files() -> String {
    let medium = faraday_kernel::medium::Words::of(&EN, TestView::device().ctx().view.facts.medium);
    fill(EN.spend_backup_copy_files_button, &[medium.a_noun()])
}

/// Invariant: Copy files in from a stick is drawn refused with no stick in; with a stick and a secret held it is refused and a Lock button stands beside it, and with a stick and nothing held it asks for the stick.
/// Regression: The stick's button was offered with no stick and with a key held, so the files of a stick were taken in with a secret in memory, which `main` refused until Lock.
/// Owner: app
#[test]
fn copy_files_from_a_stick_waits_for_a_stick_and_for_a_lock() {
    let none = TestView::device();
    let mut flow = started(&none);
    start_walk_in(&mut flow, &none.ctx());
    let d = drawn(&flow, &none);
    assert_eq!(
        d.iter().find(|d| d.0 == copy_files()).map(|d| d.2),
        Some(false)
    );
    assert!(!d.iter().any(|d| d.0 == EN.spend_backup_lock));
    let refused = press(&mut flow, &none, &copy_files());
    assert!(refused.outs.is_empty() && refused.refused.len() == 1);

    let held = TestView::device()
        .with_sticks(vec![stick()])
        .with_key(test_seeds()[0]);
    let mut flow = started(&held);
    start_walk_in(&mut flow, &held.ctx());
    let d = drawn(&flow, &held);
    assert_eq!(
        d.iter().find(|d| d.0 == copy_files()).map(|d| d.2),
        Some(false)
    );
    assert!(d.iter().any(|d| d.0 == EN.spend_backup_lock));
    let refused = press(&mut flow, &held, &copy_files());
    assert!(refused.outs.is_empty() && refused.refused.len() == 1);
    let lock = press(&mut flow, &held, EN.spend_backup_lock);
    assert!(matches!(lock.outs.as_slice(), [Out::Ask(Ask::Lock)]));

    let clear = TestView::device().with_sticks(vec![stick()]);
    let mut flow = started(&clear);
    start_walk_in(&mut flow, &clear.ctx());
    let asked = press(&mut flow, &clear, &copy_files());
    assert!(matches!(asked.outs.as_slice(), [Out::Ask(Ask::Stick)]));
}

/// The vaults with one open and nothing else changed.
struct Shelf(
    faraday_keys::vault::OpenVaults,
    faraday_keys::vault::VaultId,
);

impl faraday_kernel::vaults::Read for Shelf {
    fn open(&self) -> &faraday_keys::vault::OpenVaults {
        &self.0
    }
    fn current(&self) -> Option<faraday_keys::vault::VaultId> {
        Some(self.1)
    }
    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }
}

/// Invariant: With a stick in and a vault open but no secret held, Copy files in from a stick is refused with Lock beside it, and asks for nothing.
/// Regression: The refusal read only the held secrets, so with a vault open the stick's files were taken in before Lock, which `main` refused (the `|| view.vaults.current().is_some()` half of `stick_refusal`).
/// Owner: app
#[test]
fn copy_files_from_a_stick_waits_for_a_lock_with_a_vault_open() {
    let (store, id) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
    let open = TestView::device()
        .with_sticks(vec![stick()])
        .with_vaults(Box::new(Shelf(store, id)));
    let mut flow = started(&open);
    start_walk_in(&mut flow, &open.ctx());
    let d = drawn(&flow, &open);
    assert_eq!(
        d.iter().find(|d| d.0 == copy_files()).map(|d| d.2),
        Some(false)
    );
    assert!(d.iter().any(|d| d.0 == EN.spend_backup_lock));
    let refused = press(&mut flow, &open, &copy_files());
    assert!(refused.outs.is_empty() && refused.refused.len() == 1);
}

/// Invariant: Storage the kernel shows attached but the disk process has not listed is no stick in: Copy files in from a stick is refused as with none, with no Lock beside it though a secret is held, and asks for nothing.
/// Regression: The refusal counted attached storage as a stick (`sticks.attached ||` in `stick_refusal`), so the button asked for a stick that was not there and, with a seed held, drew Lock-first where `main` said Plug the stick in.
/// Owner: app
#[test]
fn copy_files_from_a_stick_is_refused_as_none_while_it_is_attached_but_not_listed() {
    let tv = TestView::device()
        .with_stick_attached()
        .with_key(test_seeds()[0]);
    let mut flow = started(&tv);
    start_walk_in(&mut flow, &tv.ctx());
    let d = drawn(&flow, &tv);
    assert_eq!(
        d.iter().find(|d| d.0 == copy_files()).map(|d| d.2),
        Some(false)
    );
    assert!(!d.iter().any(|d| d.0 == EN.spend_backup_lock));
    let refused = press(&mut flow, &tv, &copy_files());
    assert!(refused.outs.is_empty() && refused.refused.len() == 1);
}

/// Presses the button the bare state draws with this label: its effects, or `None` where the card
/// draws it refused.
fn press_state(s: &mut SpendBackup, cx: &Ctx<'_>, label: &str) -> Option<Seen<Msg, Out>> {
    let (_, press, offered) = drawn_in(s, cx)
        .into_iter()
        .find(|(l, _, _)| l == label)
        .unwrap_or_else(|| panic!("the card draws no {label} to press"));
    if !offered {
        return None;
    }
    let FlowPress::Own(press) = press else {
        panic!("{label} is a press of the card");
    };
    let own = Own::from(press);
    assert!(StepFlow::refuses(s, &own, &cx.view).is_none());
    Some(seen(StepFlow::own(s, own, cx)))
}

fn typed_wallet(id: u32, held: &mut Held) -> WalletId {
    let (mut wallet, _) = wallet_of(&held.keys);
    wallet.id = WalletId::minted(id);
    wallet.source = WalletSource::TypedSeeds;
    held.wallets.push(wallet);
    WalletId::minted(id)
}

/// Invariant: A transaction waiting in the session for the wallet is not a spend under way: opened from the wallet's card, the walk stops on Write, where the transaction is brought in, and does not go past it to Put everything away.
/// Regression: A waiting PSBT counted as a spend, so Bring and Write read as done and the card opened on the last page.
/// Owner: app
#[test]
fn a_psbt_waiting_for_the_wallet_is_not_a_spend_under_way() {
    let tv = TestView::device();
    let (mut held, _) = held_session();
    held.wallets[0].checked = true;
    held.waiting = vec![WaitingItem::Psbt(savings_id())];
    let mut cx = tv.ctx();
    cx.view.session = &held;
    let mut flow = <SpendBackup as Feature>::start(&mut Carried::empty(), &cx).0;
    let _ = send_in(
        &mut flow,
        &cx,
        FlowMsg::Own(Own::Begin { from: savings_id() }),
    );
    assert!(flow.inner().from_card());
    assert_eq!(flow.inner().at(), Step::Write);
}

/// Invariant: That's everything on one seed that came in makes the guess from that seed, and every later way is made from it, though other keys have come into the session since.
/// Regression: The guess recorded no key, so the next way was made from whichever key came last.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn that_s_everything_carries_the_seed_through_the_guess() {
    let tv = TestView::device();
    let (mut held, fps) = held_session();
    held.keys = loaded_seeds_on(Network::Testnet, 1);
    let mut s = SpendBackup::new();
    s.came_in(Came::Seed(fps[0]));
    SpendBackup::card(&mut s, Page::Holding);
    let mut cx = tv.ctx();
    cx.view.session = &held;
    let first = press_state(&mut s, &cx, EN.spend_backup_that_s_everything);
    let want = way(Kind::NativeSegwit, false);
    assert!(matches!(
        first.as_ref().map(|f| f.thens.as_slice()),
        Some([FlowMsg::Own(Own::Remake(w, Some(fp)))]) if *w == want && *fp == fps[0]
    ));
    assert_eq!(s.guess_key(), Some(fps[0]));

    // The made wallet is chosen, and two other seeds are loaded after it before No money shows.
    let id = typed_wallet(1, &mut held);
    s.choose(id);
    SpendBackup::card(&mut s, Page::Check);
    held.keys = loaded_keys_on(Network::Testnet);
    let mut cx = tv.ctx();
    cx.view.session = &held;
    assert!(
        press_state(&mut s, &cx, EN.spend_backup_no_money_shows).is_some_and(|f| f.outs.is_empty())
    );
    let next = press_state(&mut s, &cx, EN.spend_backup_no_button);
    assert!(matches!(
        next.as_ref().map(|f| f.thens.as_slice()),
        Some([FlowMsg::Own(Own::Remake(w, Some(fp)))]) if *w == way(Kind::Taproot, false) && *fp == fps[0]
    ));
}

/// Invariant: Until something comes in, What do you have? says where Faraday runs (the desktop copy: that real money is spent from a computer started from the stick), and its More about this opens with how to start one and that a stick that is missing, or from an opened envelope, is not used; once a seed is in, both are gone.
/// Regression: The page said none of it, so a person on the desktop copy went on with the money's own words on an online computer.
/// Owner: app
#[test]
fn starting_from_the_stick_heads_what_do_you_have() {
    for (tv, lead) in [
        (TestView::device(), EN.spend_backup_lead_running_offline),
        (TestView::demo(), EN.spend_backup_lead_desktop_copy),
    ] {
        let cx = tv.ctx();
        let says = |s: &SpendBackup| -> Vec<String> {
            with_show(|show| {
                let blocks = ShowFlow::card(s, &cx.view, show).0;
                let said = |b| match b {
                    Block::Heading(h) => Some(h.as_str().to_owned()),
                    _ => None,
                };
                blocks.into_iter().filter_map(said).collect()
            })
        };
        // A line of the strings file up to its first medium.
        let has = |lines: &[String], line: &str| {
            let start = line.split("{}").next().unwrap_or("");
            lines.iter().any(|l| l.starts_with(start))
        };
        let steps = [
            EN.spend_backup_shut_the_computer,
            EN.spend_backup_plug_the_faraday,
            EN.spend_backup_more_pick_boot_device,
            EN.spend_backup_if_the_is_missing,
        ];
        let mut s = SpendBackup::new();
        SpendBackup::card(&mut s, Page::Holding);
        assert!(has(&says(&s), lead));
        assert!(press_state(&mut s, &cx, EN.spend_backup_more_about).is_some());
        let open = says(&s);
        assert!(steps.iter().all(|l| has(&open, l)), "{open:?}");
        s.came_in(Came::Seed(Fingerprint([1; 4])));
        let after = says(&s);
        assert!(!has(&after, lead), "{after:?}");
        assert!(!steps.iter().any(|l| has(&after, l)), "{after:?}");
        assert!(has(&after, EN.spend_backup_a_vault_unlocks));
    }
}

/// Invariant: Check the money lists a way tried with a passphrase as such, so the same kind tried with and without one reads as two ways.
/// Regression: Both were listed by the kind alone, two identical "no money" lines.
/// Owner: app
#[test]
fn a_way_tried_with_a_passphrase_says_so() {
    let tv = TestView::device();
    let (mut held, fps) = held_session();
    let id = typed_wallet(1, &mut held);
    let mut g = Guess::single(Some(fps[0]));
    let _ = g.no_money();
    let _ = g.with_passphrase(fps[0]);
    let _ = g.no_money();
    let mut s = SpendBackup::new();
    s.walk_through();
    s.guess_start(g);
    s.choose(id);
    SpendBackup::card(&mut s, Page::Check);
    let mut cx = tv.ctx();
    cx.view.session = &held;
    let kind = EN.spend_backup_native_segwit_kind;
    let with = format!("{kind} {}", EN.spend_backup_with_a_passphrase);
    let lines = said_in(&s, &cx);
    for way in [kind, with.as_str()] {
        let line = faraday_strings::fill(EN.spend_backup_no_money, &[way]);
        assert_eq!(lines.iter().filter(|l| **l == line).count(), 1, "{lines:?}");
    }
}

/// Invariant: No money on the same wallet takes the addresses back to the first three on each chain, though five more were asked for before.
/// Regression: The list was only ever extended, so the card kept every address shown after the count had been reset.
/// Owner: app
#[test]
fn no_money_takes_the_address_list_back_to_three() {
    let tv = TestView::device();
    let (mut held, _) = held_session();
    let id = typed_wallet(1, &mut held);
    let mut s = SpendBackup::new();
    s.walk_through();
    s.guess_start(Guess::several(Kind::Multi));
    s.choose(id);
    SpendBackup::card(&mut s, Page::Check);
    let mut cx = tv.ctx();
    cx.view.session = &held;
    let facts = |s: &SpendBackup| {
        with_show(|show| {
            ShowFlow::card(s, &cx.view, show)
                .0
                .iter()
                .filter(|b| matches!(b, Block::Fact { mono: true, .. }))
                .count()
        })
    };
    assert!(press_state(&mut s, &cx, EN.spend_backup_show_more_addresses).is_some());
    assert!(press_state(&mut s, &cx, EN.spend_backup_show_more_addresses).is_some());
    assert_eq!(facts(&s), 26);
    assert!(matches!(
        press_state(&mut s, &cx, EN.spend_backup_no_money_shows)
            .as_ref()
            .map(|f| f.thens.as_slice()),
        Some([FlowMsg::Own(Own::Remake(..))])
    ));
    assert_eq!(s.wallet(), Some(id));
    assert_eq!(facts(&s), 6);
}

/// Invariant: A press on a wallet of What do you have? chooses it and opens Check the money.
/// Regression: Choosing a wallet left the person on What do you have?.
/// Owner: app
#[test]
fn choosing_a_wallet_opens_check_the_money() {
    let tv = TestView::device();
    let (held, _) = held_session();
    let mut cx = tv.ctx();
    cx.view.session = &held;
    let mut flow = <SpendBackup as Feature>::start(&mut Carried::empty(), &cx).0;
    start_walk_in(&mut flow, &cx);
    let rows = picked(flow.inner(), &cx);
    let [(_, _, Some(press))] = rows.as_slice() else {
        panic!("one wallet, offered");
    };
    let _ = seen(route::<SpendBackup>(&mut flow, press.clone().into(), &cx));
    assert_eq!(flow.inner().wallet(), Some(savings_id()));
    assert_eq!(flow.inner().at(), Step::Check);
}

/// Invariant: In Practice, Spend from a backup at Bring hands Load sample PSBT to the frame as its page's aids, the same that its flow declares; out of Practice it hands none.
/// Regression: A step flow's declared aid stopped at its model, because its page answered no aids, so a composite that reads every page's found nothing to put in the strip.
/// Owner: app
#[test]
fn a_flows_declared_aid_is_its_pages_aid_in_practice_alone() {
    use faraday_present::Present;
    let handed = |practice: bool| {
        let tv = TestView::device();
        let (held, _) = held_session();
        let mut cx = tv.ctx();
        cx.view.session = &held;
        let mut flow = at_check(&cx);
        let _ = send_in(&mut flow, &cx, FlowMsg::Open(Step::Bring));
        cx.view.mode.practice = practice;
        with_show(|show| {
            let model = <SpendBackup as Present>::present(&flow, &cx.view, show);
            let aids = <SpendBackup as Present>::aids(&model, &cx.view, show);
            aids.buttons()
                .iter()
                .map(|b| b.label.as_str().to_owned())
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(handed(true), vec![EN.scan_sample_psbt.to_owned()]);
    assert!(handed(false).is_empty());
}
