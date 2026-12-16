//! Spend from a backup's rules: what the intake takes and refuses, which wallet a seed or a file
//! opens, how the guess walks the kinds, what a press changes and what a lock leaves.

use faraday_app_test::{Seen, TestView, seen, test_compute, with_show};
use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{self, WaitingItem};
use faraday_kernel::session::{FileKind, WalletSource, WalletView};
use faraday_kernel::{
    Carried, Ctx, Ending, Feature, FileId, FlowMsg, KeyId, ScanFor, StepFlow, WalletId, route,
};
use faraday_keys::Keys;
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_present::{FlowPress, ShowFlow};
use faraday_strings::EN;
use faraday_testkit::{savings, test_seeds};
use faraday_text::Text;

use crate::guess::{Guess, GuessWay, Kind, Stepped};
use crate::intake::{
    Arrived, AutoOpen, FileTaken, PartForm, PartRead, PsbtArrival, SeedRead, UnderWay, WalletFile,
    arrived, auto_open, file_taken, may_rebuild, part_form, part_read, psbt_arrival,
    seed_fingerprint, seed_read,
};
use crate::slots::{Found, found, held_toward_quorum, slots};
use crate::state::{Asked, SpendBackup, Standing};
use crate::tab::{Came, Open, Page, Question, Route};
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

fn asked() -> Asked {
    Asked {
        ready: false,
        described: false,
        wallets: false,
        seeds_here: 0,
    }
}

fn way(kind: Kind, passphrase: bool) -> GuessWay {
    GuessWay { kind, passphrase }
}

/// Invariant: A code is taken as a part of a key only if it parses as a SLIP-39 share (read in lower case, so a capitalised share counts) or as a codex32 string as given; a codex32 string in mixed case, a seed's words and any other text are no part.
/// Regression: A mixed-case codex32 string, which BIP 93 refuses, or the seed's own twelve words are sent to Add a key as a part, and the key built from them is wrong or the sheet breaks.
/// Owner: app
#[test]
fn only_a_share_or_a_codex32_string_that_parses_is_a_part() {
    assert_eq!(part_form(SLIP39.as_bytes()), Some(PartForm::Slip39));
    assert_eq!(
        part_form(SLIP39.to_uppercase().as_bytes()),
        Some(PartForm::Slip39)
    );
    assert_eq!(
        part_form(format!("\n {SLIP39} \n").as_bytes()),
        Some(PartForm::Slip39)
    );
    assert_eq!(part_form(CODEX32.as_bytes()), Some(PartForm::Codex32));
    assert_eq!(
        part_form(CODEX32.to_uppercase().as_bytes()),
        Some(PartForm::Codex32)
    );
    let mixed = format!("MS10{}", &CODEX32[4..]);
    assert_eq!(part_form(mixed.as_bytes()), None);
    let words = ["abandon"; 11].join(" ") + " about";
    assert_eq!(part_form(words.as_bytes()), None);
    assert_eq!(part_form(b"not a code"), None);
    assert_eq!(part_form(&[0xff, 0xfe]), None);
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

/// Invariant: A seed read by the intake scanner is told apart: words that are no seed are refused and the camera stays; with no description the sheet asks how it loads; with a description a missing key loads at once, a key already here is said so, and a seed that is none of its keys asks for its passphrase.
/// Regression: A seed of another wallet is loaded as one of this wallet's keys, or a key already loaded is loaded again, or words that are no seed open the passphrase sheet.
/// Owner: app
#[test]
fn a_seed_read_is_told_by_the_wallet_it_is_read_for() {
    let c = test_compute();
    let keys_of = |w: &str| seed_fingerprint(c, w);
    let abandon = ["abandon"; 11].join(" ") + " about";
    let plain = keys_of(&abandon);
    assert_eq!(plain, Some(Fingerprint([0x73, 0xc5, 0xda, 0x0a])));
    assert_eq!(keys_of("not a seed at all"), None);

    let fp = plain.unwrap_or(Fingerprint([0; 4]));
    let other = Fingerprint([1, 2, 3, 4]);
    let wallet = [
        crate::Slot {
            fingerprint: Some(other),
            held: true,
        },
        crate::Slot {
            fingerprint: Some(fp),
            held: false,
        },
    ];
    assert_eq!(seed_read(None, Some(&wallet)), SeedRead::NotASeed);
    assert_eq!(seed_read(None, None), SeedRead::NotASeed);
    assert_eq!(seed_read(Some(fp), None), SeedRead::Ask);
    assert_eq!(seed_read(Some(fp), Some(&wallet)), SeedRead::Load(1));
    assert_eq!(seed_read(Some(other), Some(&wallet)), SeedRead::Already(0));
    assert_eq!(
        seed_read(Some(Fingerprint([9; 4])), Some(&wallet)),
        SeedRead::NotKey
    );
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

/// Invariant: A wallet's keys are found by fingerprint in the wallet's own order; a key of the wallet that no loaded key gives is missing, one that is loaded is here, and the quorum counts only held slots, at most the signatures needed.
/// Regression: A seed already loaded is offered as missing, a seed of another wallet counts toward the quorum, or the wallet counts more keys held than it needs and reads ready too early.
/// Owner: app
#[test]
fn a_wallets_keys_are_found_and_counted_toward_its_quorum() {
    let c = test_compute();
    let seeds = test_seeds();
    let mut keys = Keys::on(Network::Mainnet, true);
    let (wallet, fps) = wallet_of(&keys);
    let none = slots(&wallet, &keys);
    assert_eq!(none.len(), 3);
    assert_eq!(held_toward_quorum(&none, 2, true), 0);

    keys.add_words(c, seeds[0].words, seeds[0].name, None).ok();
    let one = slots(&wallet, &keys);
    assert_eq!(found(&one, fps[0]), Found::Here(0));
    assert_eq!(found(&one, fps[1]), Found::Missing(1));
    assert_eq!(found(&one, Fingerprint([9; 4])), Found::None);
    assert_eq!(held_toward_quorum(&one, 2, true), 1);

    keys.add_words(c, seeds[1].words, seeds[1].name, None).ok();
    keys.add_words(c, seeds[2].words, seeds[2].name, None).ok();
    let all = slots(&wallet, &keys);
    assert_eq!(held_toward_quorum(&all, 2, true), 2);
    // Where no quorum is stated, one seed in two slots counts once.
    let twice = [all[0], all[0]];
    assert_eq!(held_toward_quorum(&twice, 2, false), 1);
    assert_eq!(held_toward_quorum(&twice, 2, true), 2);
}

/// Invariant: A wallet file is taken only while no described wallet is open; sheets are merged and rebuild the wallet only when no wallet is ready and they are whole; a key, a transaction and any other file are named for what they are.
/// Regression: A second description replaces the wallet already open, or the sheets rebuild over a ready wallet, or a transaction is read as a wallet.
/// Owner: app
#[test]
fn a_wallet_file_is_taken_only_with_no_description_open() {
    assert_eq!(
        file_taken(FileKind::Wallet, true, true),
        FileTaken::DescriptionRead
    );
    assert_eq!(
        file_taken(FileKind::Wallet, true, false),
        FileTaken::UseWallet
    );
    assert_eq!(
        file_taken(FileKind::Wallet, false, false),
        FileTaken::UseWallet
    );
    assert_eq!(
        file_taken(FileKind::Share, false, false),
        FileTaken::Sheet { rebuild: true }
    );
    assert_eq!(
        file_taken(FileKind::Share, true, true),
        FileTaken::Sheet { rebuild: false }
    );
    assert_eq!(
        file_taken(FileKind::Key, false, false),
        FileTaken::PublicKey
    );
    assert_eq!(
        file_taken(FileKind::KeyWithSecret, false, false),
        FileTaken::PublicKey
    );
    assert_eq!(
        file_taken(FileKind::Psbt, true, true),
        FileTaken::Transaction
    );
    assert_eq!(file_taken(FileKind::Pdf, false, false), FileTaken::InFiles);
    assert!(may_rebuild(false, true));
    assert!(!may_rebuild(true, true));
    assert!(!may_rebuild(false, false));
}

fn file(index: usize, same: u8, came: bool) -> WalletFile<u8> {
    WalletFile { index, same, came }
}

/// Invariant: With no wallet open the description opens by itself only when there is one: on the paper route of the files brought in here, on the vault route of every file once every open vault holds seeds, never on the words route; forms of one wallet count once, several wallets wait for the person, and no wallet file leaves the sheets to rebuild.
/// Regression: Two wallet files are opened as one, a file never brought in here opens on the paper route, or a vault that holds a wallet's keys but no seeds opens a wallet beside the person.
/// Owner: app
#[test]
fn the_description_opens_by_itself_only_when_there_is_one() {
    let paper = Some(Route::Paper);
    let vault = Some(Route::Vault);
    // One file brought in.
    assert_eq!(
        auto_open(
            paper,
            false,
            false,
            vec![file(3, 1, true), file(4, 2, false)]
        ),
        AutoOpen::Use(3)
    );
    // The same wallet in two forms counts once, the first.
    assert_eq!(
        auto_open(
            paper,
            false,
            false,
            vec![file(0, 7, true), file(1, 7, true)]
        ),
        AutoOpen::Use(0)
    );
    // Two wallets wait.
    assert_eq!(
        auto_open(
            paper,
            false,
            false,
            vec![file(0, 1, true), file(1, 2, true)]
        ),
        AutoOpen::Nothing
    );
    // None: the sheets.
    assert_eq!(
        auto_open::<u8>(paper, false, false, vec![file(0, 1, false)]),
        AutoOpen::Rebuild
    );
    // A wallet is open already.
    assert_eq!(
        auto_open(paper, true, false, vec![file(0, 1, true)]),
        AutoOpen::Nothing
    );
    // The vault route: every file, once the vaults hold only seeds.
    assert_eq!(
        auto_open(vault, false, true, vec![file(5, 1, false)]),
        AutoOpen::Use(5)
    );
    assert_eq!(
        auto_open(vault, false, false, vec![file(5, 1, true)]),
        AutoOpen::Nothing
    );
    // The words route, and no route.
    assert_eq!(
        auto_open(Some(Route::Words), false, true, vec![file(0, 1, true)]),
        AutoOpen::Nothing
    );
    assert_eq!(
        auto_open(None, false, true, vec![file(0, 1, true)]),
        AutoOpen::Nothing
    );
}

/// Invariant: A file that arrives while the tab is open opens the wallet or rebuilds it only when none is ready, and a PSBT is taken once a wallet is ready or a route is taken; a PSBT of the spend under way is collected into it, another is refused while that spend has an open step, a signature or collected parts and not before it is finished.
/// Regression: A second transaction replaces a spend that holds a signature, or the spend's own transaction scanned twice starts a second spend.
/// Owner: app
#[test]
fn a_psbt_during_a_spend_is_collected_or_refused() {
    assert_eq!(arrived(FileKind::Wallet, false, None), Arrived::UseWallet);
    assert_eq!(arrived(FileKind::Wallet, true, None), Arrived::NotTaken);
    assert_eq!(arrived(FileKind::Share, false, None), Arrived::Rebuild);
    assert_eq!(arrived(FileKind::Share, true, None), Arrived::NotTaken);
    assert_eq!(arrived(FileKind::Psbt, false, None), Arrived::NotTaken);
    assert_eq!(
        arrived(FileKind::Psbt, false, Some(Route::Words)),
        Arrived::Psbt
    );
    assert_eq!(arrived(FileKind::Psbt, true, None), Arrived::Psbt);

    let under = |finished, step_open, signed_here, collected| {
        Some(UnderWay {
            finished,
            step_open,
            signed_here,
            collected,
        })
    };
    assert_eq!(psbt_arrival(None, false), PsbtArrival::NewSpend);
    assert_eq!(psbt_arrival(None, true), PsbtArrival::NewSpend);
    assert_eq!(
        psbt_arrival(under(false, true, true, true), true),
        PsbtArrival::Collect
    );
    assert_eq!(
        psbt_arrival(under(false, true, false, false), false),
        PsbtArrival::Refused
    );
    assert_eq!(
        psbt_arrival(under(false, false, true, false), false),
        PsbtArrival::Refused
    );
    assert_eq!(
        psbt_arrival(under(false, false, false, true), false),
        PsbtArrival::Refused
    );
    assert_eq!(
        psbt_arrival(under(false, false, false, false), false),
        PsbtArrival::NewSpend
    );
    assert_eq!(
        psbt_arrival(under(true, true, true, true), false),
        PsbtArrival::NewSpend
    );
}

/// Invariant: What What do you have? asks next follows what came in: nothing once a wallet is ready or described or the vault's wallets wait for a choice; Anything for one seed until That's everything; the description for several seeds; the shape once no description can be found.
/// Regression: A second question is asked of a person whose wallet is open, or That's everything leaves one seed asking again.
/// Owner: app
#[test]
fn the_question_follows_what_came_in() {
    let mut s = SpendBackup::new();
    let with = |seeds_here| Asked {
        seeds_here,
        ..asked()
    };
    assert_eq!(s.question(with(0)), Question::None);
    assert_eq!(s.question(with(1)), Question::Anything);
    assert_eq!(s.question(with(2)), Question::Description);
    assert_eq!(
        s.question(Asked {
            ready: true,
            ..with(2)
        }),
        Question::None
    );
    assert_eq!(
        s.question(Asked {
            described: true,
            ..with(2)
        }),
        Question::None
    );
    s.no_description_pressed();
    assert_eq!(s.question(with(2)), Question::Shape);
    s.everything_pressed(None);
    assert_eq!(s.question(with(1)), Question::None);
    s.start_over();
    s.came_in(Came::Seed(Fingerprint([1; 4])));
    s.vault_unlocked();
    assert_eq!(
        s.question(Asked {
            wallets: true,
            ..with(2)
        }),
        Question::None
    );
    assert_eq!(s.question(with(2)), Question::Description);
}

/// Invariant: A guess of one key walks native SegWit, asks about a passphrase, then Taproot, nested SegWit and legacy, each way listed once as having no money, and ends with none left after the last; every way is of the key it began from.
/// Regression: The walk skips the passphrase question, lists a way twice when its answer comes again after a cancelled hold, or ends before legacy (main fa6f2f592).
/// Owner: app
#[test]
fn no_money_walks_the_single_ways_and_lists_each_once() {
    let mut g = Guess::single(Some(Fingerprint([4; 4])));
    assert_eq!(g.key(), Some(Fingerprint([4; 4])));
    assert_eq!(g.total(), 5);
    assert_eq!(g.way(0), way(Kind::NativeSegwit, false));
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
        assert_eq!(g.total(), 4);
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
    // A way held back for its sheet leaves the way before standing.
    let mut h = Guess::several(Kind::Multi);
    assert_eq!(h.step(1), Stepped::Way(way(Kind::TapMulti, false)));
    h.hold_at(0);
    assert_eq!(h.at(), 0);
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

/// Invariant: A seed that is not one of the described wallet's keys is named by its fingerprint in lower case, as every other screen shows one.
/// Regression: This page kept its own fingerprint spelling in upper case, so one key read two ways between screens.
/// Owner: app
#[test]
fn a_seed_not_in_the_wallet_is_named_by_its_fingerprint_in_lower_case() {
    let (held, mut s, stray) = with_a_stray();
    SpendBackup::card(&mut s, Page::Holding);
    let tv = TestView::device();
    let mut cx = tv.ctx();
    cx.view.session = &held;
    let said = said_in(&s, &cx);
    let hex: String = stray.0.iter().map(|b| format!("{b:02x}")).collect();
    let line = said
        .iter()
        .find(|t| t.contains("is not one of"))
        .unwrap_or_else(|| panic!("the stray seed is named: {said:?}"));
    assert!(line.contains(&hex), "{line} names {hex}");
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
        said_in(s, &cx)
            .iter()
            .any(|t| t.contains("is not one of") && t.contains(&hex))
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

/// Invariant: The passphrase question's Yes asks the passphrase sheet only while a guess is asking; with none it does nothing. No goes on to Taproot, and Again drops the guess and opens the camera (Scan more) or, with a seed held, the passphrase sheet that replaces it (Type a passphrase).
/// Regression: A stale Yes, with no guess or after No, opened a passphrase sheet that added a key for no guess, or Again left a wallet guessed from seeds chosen after its guess was dropped, or opened the wrong thing.
/// Owner: app
#[test]
fn the_question_asks_only_while_a_guess_asks_and_again_drops_the_guess() {
    let tv = TestView::device();
    let (mut held, fps) = held_session();
    held.keys = loaded_seeds_on(Network::Mainnet, 1);
    let mut cx = tv.ctx();
    cx.view.session = &held;

    let mut idle = SpendBackup::new();
    let fx = seen(StepFlow::own(&mut idle, Own::Passphrase(true), &cx));
    assert!(fx.outs.is_empty(), "no guess is asking");

    let mut s = SpendBackup::new();
    s.came_in(Came::Seed(fps[0]));
    s.everything_pressed(Some(fps[0]));
    let id = typed_wallet(3, &mut held);
    s.choose(id);
    assert_eq!(s.no_money(), Some(Stepped::Asking));
    assert!(s.guess(Standing::Guessed).is_some_and(|g| g.asking()));
    let mut cx = tv.ctx();
    cx.view.session = &held;
    let fx = seen(StepFlow::own(&mut s, Own::Passphrase(true), &cx));
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Ask(Ask::GuessPassphrase)]
    ));

    assert_eq!(
        s.passphrase_no(),
        Some(Stepped::Way(way(Kind::Taproot, false)))
    );
    assert_eq!(s.guess_way(), Some(way(Kind::Taproot, false)));
    // The question was answered: its Yes, pressed again after it left the screen, asks nothing.
    let fx = seen(StepFlow::own(&mut s, Own::Passphrase(true), &cx));
    assert!(fx.outs.is_empty(), "the guess no longer asks");

    for (scan, want_scan) in [(true, true), (false, false)] {
        let mut a = SpendBackup::new();
        a.came_in(Came::Seed(fps[0]));
        a.everything_pressed(Some(fps[0]));
        a.choose(id);
        // Again is drawn once every way was tried: walk the guess to its end first.
        for _ in 0..16 {
            if a.guess(Standing::Guessed).is_some_and(|g| g.none()) {
                break;
            }
            if a.guess(Standing::Guessed).is_some_and(|g| g.asking()) {
                let _ = a.passphrase_no();
            } else {
                let _ = a.no_money();
            }
        }
        assert!(a.guess(Standing::Guessed).is_some_and(|g| g.none()));
        let fx = seen(StepFlow::own(&mut a, Own::Again(scan), &cx));
        assert!(a.guess(Standing::Guessed).is_none());
        assert_eq!(a.wallet(), None);
        if want_scan {
            assert!(matches!(fx.outs.as_slice(), [Out::Scan(_)]));
        } else {
            assert!(matches!(
                fx.outs.as_slice(),
                [Out::Ask(Ask::ReplacePassphrase(f))] if *f == fps[0]
            ));
        }
    }
}

/// Invariant: A passphrase typed on Again's replacing sheet goes to the session as one change, and the key it answers is the seed from now on (what came in is renamed by it, the plain seed remembered) without a guess made; none typed sends nothing.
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
    let fx = seen(StepFlow::own(&mut s, typed("z"), &cx));
    assert_eq!(fx.changes.len(), 1);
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

/// Invariant: A guess is shown only while the wallet chosen is the one worked out from seeds; a description that comes in drops it, and a seed's key that goes takes its guess and what came in with it, while the plain seed a passphrase key replaced takes its place.
/// Regression: A guess made from a seed that was removed opens another key's wallet, or a description loaded after a guess still walks the kinds.
/// Owner: app
#[test]
fn a_guess_ends_with_its_wallet_or_its_key() {
    let a = Fingerprint([1; 4]);
    let b = Fingerprint([2; 4]);
    let mut s = SpendBackup::new();
    s.guess_start(Guess::single(Some(Fingerprint([1; 4]))));
    assert!(s.guess(Standing::Guessed).is_some());
    assert!(s.guess(Standing::Described).is_none());
    assert!(s.guess(Standing::None).is_none());
    s.described_in();
    assert_eq!(s.route(), Some(Route::Paper));
    assert!(s.walkthrough());
    assert!(s.guess(Standing::Guessed).is_none());

    // A vault route stays a vault route.
    let mut v = SpendBackup::new();
    v.vault_unlocked();
    v.described_in();
    assert_eq!(v.route(), Some(Route::Vault));

    let mut s = SpendBackup::new();
    s.came_in(Came::Seed(a));
    s.came_in(Came::Seed(a));
    assert_eq!(s.came(), [Came::Seed(a)]);
    s.guess_start(Guess::single(None));
    s.made_with(a, b);
    s.forget_key(a, false, true, true);
    assert!(s.guess(Standing::Guessed).is_none());
    assert_eq!(s.came(), [Came::Seed(b)]);
    assert!(s.plain_of().is_empty());

    // A passphrase key whose plain seed is gone too leaves nothing that came in.
    let mut u = SpendBackup::new();
    u.came_in(Came::Seed(a));
    u.made_with(a, b);
    u.forget_key(a, false, false, false);
    assert!(u.came().is_empty());

    // Another key gone leaves the guess.
    let mut t = SpendBackup::new();
    t.guess_start(Guess::single(None));
    t.came_in(Came::Seed(a));
    t.forget_key(b, false, false, false);
    assert!(t.guess(Standing::Guessed).is_some());
    assert_eq!(t.came(), [Came::Seed(a)]);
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
    // The wallet to spend from: the only one, or the one a PSBT spends from; never over one chosen.
    let mut s = SpendBackup::new();
    assert_eq!(s.only(&[one], None), Some(one));
    assert_eq!(s.only(&[one, two], Some(two)), Some(two));
    assert_eq!(s.only(&[one, two], None), None);
    assert_eq!(s.only(&[], None), None);
    s.choose(one);
    assert_eq!(s.only(&[one, two], Some(two)), None);
    // The chosen wallet is gone from the session: the PSBT's wallet is taken.
    assert_eq!(s.only(&[two], Some(two)), Some(two));
}

/// Invariant: No money shows on a way starts the next way's check and addresses again, as stepping the guess does.
/// Regression: A wallet just said to show no money keeps its Check done and its five more addresses.
/// Owner: app
#[test]
fn no_money_starts_the_next_ways_check_again() {
    let mut s = SpendBackup::new();
    s.guess_start(Guess::several(Kind::Multi));
    s.choose(WalletId::minted(1));
    s.close(Page::Check);
    s.more_addresses();
    assert!(matches!(s.no_money(), Some(Stepped::Way(_))));
    assert!(!s.closed(Page::Check));
    assert_eq!(s.addresses(), 0);
}

/// Invariant: Show more addresses adds five on each chain and stops at 47.
/// Regression: The list of addresses grows past what the page draws and the memo of receive addresses grows with it.
/// Owner: app
#[test]
fn more_addresses_stop_at_forty_seven() {
    let mut s = SpendBackup::new();
    for _ in 0..20 {
        s.more_addresses();
    }
    assert_eq!(s.addresses(), 47);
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

/// Invariant: The tab's pages are the map, What do you have?, the check, the write and the bring, from a wallet's card only the check and the write with the write bringing the transaction; a kept page code of the old Open the wallet reads as What do you have? and a code past the last names none.
/// Regression: A tab kept across a lock opens on a page that is no longer drawn, or panics on a code a later build never wrote.
/// Owner: app
#[test]
fn the_pages_listed_follow_how_the_tab_was_entered() {
    assert_eq!(
        Page::listed(false),
        [
            Page::Map,
            Page::Holding,
            Page::Check,
            Page::Write,
            Page::Bring
        ]
    );
    assert_eq!(Page::listed(true), [Page::Check, Page::Write]);
    assert_eq!(Page::bring(false), Page::Bring);
    assert_eq!(Page::bring(true), Page::Write);
    assert_eq!(Page::kept(3), Some(Page::Holding));
    assert_eq!(Page::kept(2), Some(Page::Holding));
    assert_eq!(Page::kept(7), Some(Page::Away));
    assert_eq!(Page::kept(8), None);
    assert_eq!(Page::kept(255), None);
}

/// Invariant: Start over keeps only the map and the stick closed and opens What do you have?; a wallet taken from a file that is not the one chosen starts the tab afresh with only that file and where it was opened from, and the same wallet changes nothing.
/// Regression: The files of the last wallet come into the next one's list, or the same wallet's file taken again wipes the pages the person closed.
/// Owner: app
#[test]
fn start_over_and_a_new_wallet_keep_only_what_belongs_to_the_tab() {
    let mut s = SpendBackup::new();
    s.close(Page::Map);
    s.close(Page::Safe);
    s.choose(WalletId::minted(1));
    s.close(Page::Check);
    s.opened_from(Some(crate::tab::From::Home));
    s.came_in(Came::File(FileId::minted(1)));
    s.described_in();

    s.fresh_for(WalletId::minted(1), FileId::minted(9));
    assert!(s.closed(Page::Check));
    assert_eq!(s.came(), [Came::File(FileId::minted(1))]);

    s.fresh_for(WalletId::minted(2), FileId::minted(9));
    assert!(s.closed(Page::Map) && s.closed(Page::Safe) && !s.closed(Page::Check));
    assert_eq!(s.came(), [Came::File(FileId::minted(9))]);
    assert_eq!(s.from(), Some(crate::tab::From::Home));
    assert_eq!(s.wallet(), None);
    assert_eq!(s.route(), None);
    assert_eq!(s.open(), Some(Open::Page(Page::Holding)));

    s.close(Page::Write);
    s.start_over();
    assert!(s.closed(Page::Map) && s.closed(Page::Safe) && !s.closed(Page::Write));
    assert!(s.came().is_empty());
    assert_eq!(s.from(), None);
    assert!(s.walkthrough());
    assert_eq!(s.open(), Some(Open::Page(Page::Holding)));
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

fn said(flow: &State, tv: &TestView) -> Vec<String> {
    said_in(flow.inner(), &tv.ctx())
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

/// Invariant: The map's Start moves to What do you have?, which draws the two ways in and Not sure; the map is where the flow begins.
/// Regression: The flow begins past the map, or Start leaves the person on the map with nothing drawn to press.
/// Owner: app
#[test]
fn the_map_starts_the_walk_and_what_do_you_have_draws_the_ways_in() {
    let tv = TestView::device();
    let mut flow = started(&tv);
    assert_eq!(flow.inner().at(), Step::Map);
    start_walk_in(&mut flow, &tv.ctx());
    assert_eq!(flow.inner().at(), Step::Holding);
    let labels: Vec<String> = drawn(&flow, &tv).into_iter().map(|d| d.0).collect();
    for want in [
        "Scan the QR codes you have",
        "Type the words you have",
        "Not sure what you have?",
    ] {
        assert!(labels.iter().any(|l| l == want), "{want}");
    }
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
        .find(|d| d.0 == "Type the words you have")
        .map(|d| d.2);
    assert_eq!(words, Some(false));
    let refused = press(&mut flow, &blocked, "Type the words you have");
    assert!(refused.outs.is_empty());
    assert_eq!(refused.refused.len(), 1);
    let free = TestView::device().with_selftest_passed();
    let mut flow = started(&free);
    start_walk_in(&mut flow, &free.ctx());
    let asked = press(&mut flow, &free, "Type the words you have");
    assert!(matches!(asked.outs.as_slice(), [Out::Ask(Ask::TypeWords)]));
}

/// Invariant: Scan the QR codes you have asks for a scan of anything, and Not sure shows the list of what each thing looks like and hides it again.
/// Regression: The scan asks for a PSBT only, so a seed or a description cannot be scanned, or Not sure does nothing.
/// Owner: app
#[test]
fn scan_asks_for_anything_and_not_sure_opens_the_list() {
    let tv = TestView::device();
    let mut flow = started(&tv);
    start_walk_in(&mut flow, &tv.ctx());
    let scan = press(&mut flow, &tv, "Scan the QR codes you have");
    assert!(matches!(scan.outs.as_slice(), [Out::Scan(ScanFor::Any)]));
    assert!(!flow.inner().help());
    let _ = press(&mut flow, &tv, "Not sure what you have?");
    assert!(flow.inner().help());
    let _ = press(&mut flow, &tv, "Not sure what you have?");
    assert!(!flow.inner().help());
}

/// Invariant: More about this shows a card's longer text and Less about this folds it; the card says nothing more until it is open.
/// Regression: The text is always shown, so the lead is lost in it, or the press swaps the label and shows no text.
/// Owner: app
#[test]
fn more_about_this_opens_and_folds_a_card() {
    let tv = TestView::device();
    let mut flow = started(&tv);
    let longer = EN.spend_backup_anyone_who_reads;
    assert!(!said(&flow, &tv).iter().any(|t| t == longer));
    let _ = press(&mut flow, &tv, "More about this");
    assert!(drawn(&flow, &tv).iter().any(|d| d.0 == "Less about this"));
    assert!(said(&flow, &tv).iter().any(|t| t == longer));
    let _ = press(&mut flow, &tv, "Less about this");
    assert!(drawn(&flow, &tv).iter().any(|d| d.0 == "More about this"));
    assert!(!said(&flow, &tv).iter().any(|t| t == longer));
}

/// Invariant: Your choices opens a page that needs a wallet only with one chosen, and the last page's Done ends the flow as finished.
/// Regression: A row of Your choices opens Check the money with no wallet, or Done on the last page leaves the flow open.
/// Owner: app
#[test]
fn a_page_past_what_you_have_waits_for_a_wallet_and_done_ends_the_flow() {
    let tv = TestView::device();
    let mut flow = started(&tv);
    let _ = send(&mut flow, &tv, FlowMsg::Open(Step::Check));
    assert_eq!(flow.inner().at(), Step::Map);
    let _ = send(&mut flow, &tv, FlowMsg::Open(Step::Away));
    assert_eq!(flow.inner().at(), Step::Away);
    let done = press(&mut flow, &tv, "Done");
    assert!(matches!(
        done.outs.as_slice(),
        [Out::Leave(Ending::Finished)]
    ));
}

/// Invariant: Lock and Power off on the last page ask the app and Start over starts the walk again from What do you have?.
/// Regression: Lock or Power off do nothing on the last page, or Start over leaves the pages closed.
/// Owner: app
#[test]
fn the_last_page_locks_powers_off_and_starts_over() {
    let tv = TestView::device();
    let mut flow = started(&tv);
    let _ = send(&mut flow, &tv, FlowMsg::Open(Step::Away));
    assert!(matches!(
        press(&mut flow, &tv, "Lock").outs.as_slice(),
        [Out::Ask(Ask::Lock)]
    ));
    assert!(matches!(
        press(&mut flow, &tv, "Power off").outs.as_slice(),
        [Out::Ask(Ask::PowerOff)]
    ));
    let _ = press(&mut flow, &tv, "Start over");
    assert_eq!(flow.inner().at(), Step::Holding);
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
    assert_eq!(said, ["More about this"]);
    let forward = send_in(&mut flow, &cx, FlowMsg::Forward);
    assert!(forward.outs.is_empty());
    assert_eq!(flow.inner().at(), Step::Check);
}

/// Invariant: Check the money draws the "Back up before you receive" line in place of the addresses of a wallet one of whose keys is held for its backup, and keeps "Yes, my money shows" beside it, which marks the wallet checked as for any wallet.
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
    let yes = press_in(&mut flow, &cx, EN.spend_backup_yes_my_money);
    assert_eq!(marked(yes), savings_id());

    // A key held that is none of the wallet's hides nothing.
    held.held = vec![(KeyId::minted(0), Fingerprint([9; 4]))];
    let mut cx = tv.ctx();
    cx.view.session = &held;
    let flow = at_check(&cx);
    assert!(
        said_in(flow.inner(), &cx)
            .iter()
            .any(|t| t == EN.spend_backup_yes_my_money)
    );
}

/// Invariant: "Yes, my money shows" on Check the money marks the wallet checked and moves on.
/// Regression: The forward press of the card sends nothing, so a wallet is never marked checked.
/// Owner: app
#[test]
fn yes_my_money_shows_marks_the_wallet_checked() {
    let tv = TestView::device();
    let (held, _) = held_session();
    let mut cx = tv.ctx();
    cx.view.session = &held;
    let mut flow = at_check(&cx);
    let yes = press_in(&mut flow, &cx, EN.spend_backup_yes_my_money);
    assert_eq!(marked(yes), savings_id());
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

const COPY_FILES: &str = "Copy files in from a stick";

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
        d.iter().find(|d| d.0 == COPY_FILES).map(|d| d.2),
        Some(false)
    );
    assert!(!d.iter().any(|d| d.0 == "Lock"));
    let refused = press(&mut flow, &none, COPY_FILES);
    assert!(refused.outs.is_empty() && refused.refused.len() == 1);

    let held = TestView::device()
        .with_sticks(vec![stick()])
        .with_key(test_seeds()[0]);
    let mut flow = started(&held);
    start_walk_in(&mut flow, &held.ctx());
    let d = drawn(&flow, &held);
    assert_eq!(
        d.iter().find(|d| d.0 == COPY_FILES).map(|d| d.2),
        Some(false)
    );
    assert!(d.iter().any(|d| d.0 == "Lock"));
    let refused = press(&mut flow, &held, COPY_FILES);
    assert!(refused.outs.is_empty() && refused.refused.len() == 1);
    let lock = press(&mut flow, &held, "Lock");
    assert!(matches!(lock.outs.as_slice(), [Out::Ask(Ask::Lock)]));

    let clear = TestView::device().with_sticks(vec![stick()]);
    let mut flow = started(&clear);
    start_walk_in(&mut flow, &clear.ctx());
    let asked = press(&mut flow, &clear, COPY_FILES);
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
        d.iter().find(|d| d.0 == COPY_FILES).map(|d| d.2),
        Some(false)
    );
    assert!(d.iter().any(|d| d.0 == "Lock"));
    let refused = press(&mut flow, &open, COPY_FILES);
    assert!(refused.outs.is_empty() && refused.refused.len() == 1);
}

/// Invariant: Storage the kernel shows attached but the disk process has not listed is no stick in: Copy files in from a stick is refused as with none, with no Lock beside it though a secret is held, and asks for nothing.
/// Regression: The refusal counted attached storage as a stick (`sticks.attached ||` in `stick_refusal`), so the button asked for a stick that was not there and, with a seed held, drew Lock-first where `main` said Plug the stick in.
/// Owner: app
#[test]
fn copy_files_from_a_stick_is_refused_as_none_while_it_is_attached_but_not_listed() {
    for held in [false, true] {
        let mut tv = TestView::device().with_stick_attached();
        if held {
            tv = tv.with_key(test_seeds()[0]);
        }
        let mut flow = started(&tv);
        start_walk_in(&mut flow, &tv.ctx());
        let d = drawn(&flow, &tv);
        assert_eq!(
            d.iter().find(|d| d.0 == COPY_FILES).map(|d| d.2),
            Some(false)
        );
        assert!(!d.iter().any(|d| d.0 == "Lock"));
        let refused = press(&mut flow, &tv, COPY_FILES);
        assert!(refused.outs.is_empty() && refused.refused.len() == 1);
    }
}

/// Invariant: Bring's copy from a stick is refused with no stick or with a secret held, with Lock beside it where a stick is in, and asks for the stick otherwise.
/// Regression: Bring offered the stick with a key held, as What do you have? did.
/// Owner: app
#[test]
fn bring_copies_from_a_stick_only_with_a_stick_in_and_nothing_held() {
    let at_bring = |tv: &TestView, keys: bool| {
        let (mut held, _) = held_session();
        if keys {
            held.keys = loaded_keys();
        }
        let mut cx = tv.ctx();
        cx.view.session = &held;
        let mut flow = at_check(&cx);
        let _ = send_in(&mut flow, &cx, FlowMsg::Open(Step::Bring));
        let d = drawn_in(flow.inner(), &cx);
        let copy = d.iter().find(|d| d.0 == COPY_FILES).map(|d| d.2);
        let lock = d.iter().any(|d| d.0 == "Lock");
        let pressed = press_in(&mut flow, &cx, COPY_FILES);
        (copy, lock, pressed.outs.len(), pressed.refused.len())
    };
    let with_stick = TestView::device().with_sticks(vec![stick()]);
    // No stick: refused with its words, no Lock.
    assert_eq!(
        at_bring(&TestView::device(), false),
        (Some(false), false, 0, 1)
    );
    // A stick and keys held: refused, Lock beside.
    assert_eq!(at_bring(&with_stick, true), (Some(false), true, 0, 1));
    // A stick and nothing held: the press asks for the stick.
    assert_eq!(at_bring(&with_stick, false), (Some(true), false, 1, 0));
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

/// Invariant: What do you have? asks for the wallet in Your choices: the wallets the session holds stand under its question, each with how many of its keys are here, and a press on one chooses it and opens Check the money.
/// Regression: The wallets of the session were not offered, or choosing one left the person on What do you have?.
/// Owner: app
#[test]
fn what_do_you_have_lists_the_wallets_and_choosing_one_opens_check_the_money() {
    let tv = TestView::device();
    let (mut held, _) = held_session();
    held.keys = loaded_keys();
    let mut cx = tv.ctx();
    cx.view.session = &held;
    let mut flow = <SpendBackup as Feature>::start(&mut Carried::empty(), &cx).0;
    start_walk_in(&mut flow, &cx);
    let rows = picked(flow.inner(), &cx);
    let [(_, supporting, Some(press))] = rows.as_slice() else {
        panic!("one wallet, offered");
    };
    assert!(supporting.contains("3 of 3 keys here"), "{supporting}");
    let _ = seen(route::<SpendBackup>(&mut flow, press.clone().into(), &cx));
    assert_eq!(flow.inner().wallet(), Some(savings_id()));
    assert_eq!(flow.inner().at(), Step::Check);
}

/// Invariant: Bring lists the PSBTs in Files, and only them, each to use, and a press on one asks to sign it.
/// Regression: A file of another kind was listed as a transaction, or the row's press asked for nothing.
/// Owner: app
#[test]
fn bring_lists_the_psbts_in_files_and_a_press_uses_one() {
    let tv = TestView::device();
    let (mut held, _) = held_session();
    for (n, (name, kind)) in [
        ("pay.psbt", session::FileKind::Psbt),
        ("notes", session::FileKind::Sheet),
    ]
    .into_iter()
    .enumerate()
    {
        held.inbox.push(session::FileView {
            id: FileId::minted(u32::try_from(n).unwrap_or(0)),
            name: Text::of(name),
            kind,
            secret: false,
        });
    }
    let mut cx = tv.ctx();
    cx.view.session = &held;
    let mut flow = at_check(&cx);
    let _ = send_in(&mut flow, &cx, FlowMsg::Open(Step::Bring));
    let rows = rows_in(flow.inner(), &cx);
    let [(name, supporting, Some(press))] = rows.as_slice() else {
        panic!("one PSBT, offered");
    };
    assert_eq!(
        (name.as_str(), supporting.as_str()),
        ("pay.psbt", EN.spend_backup_use_this_one)
    );
    let used = seen(route::<SpendBackup>(&mut flow, press.clone().into(), &cx));
    assert!(matches!(used.outs.as_slice(), [Out::UsePsbt(id)] if *id == FileId::minted(0)));
}

/// Invariant: While the guess tries its ways, the card draws the way being tried as a line "N of M" with Material's determinate bar under it, filled by N of M.
/// Regression: The ways tried are told only in words, or the bar's fill is not the share of the ways the line counts.
/// Owner: app
#[test]
fn the_ways_tried_draw_a_bar_filled_by_the_count_the_line_gives() {
    let tv = TestView::device();
    let (mut held, fps) = held_session();
    held.keys = loaded_seeds_on(Network::Testnet, 1);
    let mut s = SpendBackup::new();
    s.came_in(Came::Seed(fps[0]));
    s.everything_pressed(Some(fps[0]));
    let id = typed_wallet(3, &mut held);
    s.choose(id);
    assert_eq!(s.no_money(), Some(Stepped::Asking));
    let _ = s.passphrase_no();
    SpendBackup::card(&mut s, Page::Check);
    let mut cx = tv.ctx();
    cx.view.session = &held;
    let trying: Vec<(String, f32)> = with_show(|show| {
        ShowFlow::card(&s, &cx.view, show)
            .0
            .into_iter()
            .filter_map(|b| match b {
                Block::Progress(m) => Some((m.line.as_str().to_owned(), m.done)),
                _ => None,
            })
            .collect()
    });
    let [(line, done)] = trying.as_slice() else {
        panic!(
            "one bar, for the way tried now: {trying:?} {:?} {:?}",
            said_in(&s, &cx),
            s.open()
        )
    };
    let words: Vec<&str> = line.split(' ').collect();
    let [n, of] = [words[words.len() - 3], words[words.len() - 1]].map(|w| w.parse::<f32>());
    let (n, of) = (n.expect("the count"), of.expect("the total"));
    assert!(of == 5.0 && n >= 2.0, "{line}");
    assert!((done - n / of).abs() < 1e-6, "{line}: {done}");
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
