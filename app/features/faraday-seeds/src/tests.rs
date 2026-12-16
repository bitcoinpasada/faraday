//! Seeds to a wallet and Sweep: the slots and the shape of the wallet the seeds make, what the
//! wallet lacks and in which order, how a seed read asks for its passphrase and what it loads,
//! what a private key sweeps and what a lock wipes.

use faraday_app_test::{TestView, seen, test_compute, work};
use faraday_bip::bitcoin::{self, NetworkKind};
use faraday_bip::keys::Network;
use faraday_kernel::{AtLock, Feature, Notice, ScanFor};
use faraday_keys::{Keys, Spec};
use faraday_pass_field as pass;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_present::Present;
use faraday_strings::EN;
use faraday_testkit::{test_seeds, test_words};
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::kind::NewKind;
use crate::msg::Scanned;
use crate::read::{ForSpendBackup, Opening, Problem as ReadProblem, Source};
use crate::shape::{BOX_MAX, Focus, Shape, cosigner_key, default_m};
use crate::state::Lacks;
use crate::sweep::Problem as SweepProblem;
use crate::update::{descriptor, sweep_sign};
use crate::{Msg, Out, Piece, Press, Refusal, Seeds, State};

fn ready() -> TestView {
    TestView::device().with_selftest_passed()
}

fn fp(n: u8) -> [u8; 4] {
    [n, n, n, n]
}

/// The key text of test seed `i` at `path` on `network`, as a cosigner's account key.
fn account_key(words: &str, network: Network, path: &str) -> Text {
    let mut keys = Keys::on(network, true);
    let _ = keys.add_words(test_compute(), words, "k", None);
    let spec = Spec::Path(path.parse().unwrap_or_default());
    keys.key_text(test_compute(), 0, &spec)
        .and_then(Result::ok)
        .unwrap_or_default()
}

fn opening(source: Source) -> Opening {
    Opening {
        source,
        wallet: None,
        spend: None,
        read_as: None,
        kef: None,
        code_id: None,
    }
}

fn open_words(state: &mut State, view: &TestView, words: &str) -> faraday_app_test::Seen<Msg, Out> {
    let cx = view.ctx();
    seen(Seeds::update(
        state,
        Msg::Open(opening(Source::Words(SecretText::of(words)))),
        &cx,
    ))
}

fn press(state: &mut State, view: &TestView, p: Press) -> faraday_app_test::Seen<Msg, Out> {
    let cx = view.ctx();
    seen(Seeds::update(state, Msg::Press(p), &cx))
}

fn type_into(state: &mut State, view: &TestView, text: &str) {
    let cx = view.ctx();
    for c in text.chars() {
        let _ = Seeds::update(state, Msg::Key(Key::Char(c)), &cx);
    }
}

/// Runs the one job a press started and feeds its answer back.
fn finish_job(
    state: &mut State,
    view: &TestView,
    mut fx: faraday_app_test::Seen<Msg, Out>,
) -> faraday_app_test::Seen<Msg, Out> {
    assert_eq!(fx.jobs.len(), 1, "one job");
    let (_, msg) = work(fx.jobs.remove(0));
    let cx = view.ctx();
    seen(Seeds::update(state, msg, &cx))
}

/// Invariant: With the kind fixed, a seed fills only an empty slot, a seed given twice changes nothing, and a seed with no empty slot left is refused.
/// Regression: A seed replaced a cosigner's typed key, took a slot twice, or was taken with every slot full.
/// Owner: app
#[test]
fn a_fixed_kind_fills_only_its_empty_slots() {
    let mut s = Shape::default();
    s.fix(NewKind::Multi);
    s.set_n(3);
    assert_eq!(s.cosigners().len(), 3);
    s.focus = Some(Focus::Cosigner(0));
    for c in "xpubTyped".chars() {
        assert!(s.typed(c));
    }
    assert!(s.take(fp(1)));
    // The typed box stays; the first empty one went.
    assert_eq!(s.cosigners().len(), 2);
    assert_eq!(s.cosigners()[0].as_str(), "xpubTyped");
    assert!(s.take(fp(1)));
    assert_eq!(s.keys().len(), 1);
    assert_eq!(s.cosigners().len(), 2);
    assert!(s.take(fp(2)));
    assert_eq!(s.cosigners().len(), 1);
    // Only the typed box is left: no empty slot.
    assert!(!s.take(fp(3)));
    assert_eq!(s.keys().len(), 2);
}

/// Invariant: A wallet has at most fifteen keys and never fewer than the seeds held, signatures needed stay from one to the number of keys and are a majority by default, and MuSig2 asks every key.
/// Regression: The number of keys passed fifteen or fell under the seeds held, or the signatures needed passed the keys.
/// Owner: app
#[test]
fn the_number_of_keys_and_the_quorum_stay_within_their_bounds() {
    let mut s = Shape::default();
    for n in 1..=3 {
        assert!(s.take(fp(n)));
    }
    s.start_shape();
    s.set_n(99);
    assert_eq!(s.n(), 15);
    assert_eq!(s.m(), default_m(15));
    s.set_n(1);
    assert_eq!(s.n(), 3);
    s.set_m(0);
    assert_eq!(s.m(), 1);
    s.set_m(99);
    assert_eq!(s.m(), 3);
    let mut musig = Shape::default();
    musig.fix(NewKind::MuSig);
    musig.set_n(5);
    musig.set_m(2);
    assert_eq!(musig.m(), 5);
    assert!(musig.slider_at(0).is_none());
}

/// Invariant: A wallet is never made from more than fifteen seeds: a sixteenth seed is refused, in the open piece and while the shape is open, and the shape opens at fifteen keys at most.
/// Regression: Sixteen seeds were taken, so Shape opened at sixteen keys and Make wrote a sixteen-key description, and a sixteenth seed taken while shaping panicked in the key count's clamp.
/// Owner: app
#[test]
fn a_sixteenth_seed_is_refused() {
    let mut s = Shape::default();
    for n in 1..=15 {
        assert!(s.take(fp(n)));
    }
    assert!(!s.take(fp(16)));
    assert_eq!(s.keys().len(), 15);
    s.start_shape();
    assert_eq!(s.n(), 15);
    // A seed taken again is no new key; a new one is still refused with the shape open.
    assert!(s.take(fp(3)));
    assert!(!s.take(fp(17)));
    assert_eq!(s.n(), 15);
}

/// Invariant: A cosigner's box takes no control character and at most four hundred characters.
/// Regression: A control character or a text longer than a box takes went into a cosigner's box.
/// Owner: app
#[test]
fn a_cosigner_box_takes_no_control_character_and_at_most_four_hundred() {
    let mut s = Shape::default();
    s.fix(NewKind::Multi);
    s.focus = Some(Focus::Cosigner(0));
    assert!(s.typed('a'));
    assert!(s.typed('\n'));
    assert!(s.typed('\u{7}'));
    for _ in 0..(BOX_MAX + 20) {
        let _ = s.typed('b');
    }
    assert_eq!(s.cosigners()[0].chars().count(), BOX_MAX);
    assert!(!s.cosigners()[0].contains(['\n', '\u{7}']));
}

/// Invariant: A cosigner's account key reads the same with or without white space and the tails `/<0;1>/*`, `/0/*` and `/*`.
/// Regression: A key pasted with its descriptor tail or with a line break was refused as no account key.
/// Owner: app
#[test]
fn a_cosigner_key_reads_through_its_tails() {
    let key = account_key(&test_words("zebra"), Network::Mainnet, "m/48'/0'/0'/2'");
    assert!(!key.is_empty());
    let plain = cosigner_key(key.as_str());
    assert!(plain.is_some());
    for tail in ["/<0;1>/*", "/0/*", "/*"] {
        let spaced = format!(" {}\n{}{tail} ", &key[..10], &key[10..]);
        assert_eq!(cosigner_key(&spaced), plain, "tail {tail}");
    }
    assert_eq!(cosigner_key("not a key"), None);
}

/// Invariant: What the wallet lacks is said in `main`'s order: the path, then no seed, then each cosigner's box in turn, then a key of the other network, then the count.
/// Regression: A wallet was made from the wrong number of keys, or one lack hid the first that the person could mend.
/// Owner: app
#[test]
fn what_the_wallet_lacks_is_said_in_order() {
    let seeds = test_seeds();
    let view = ready().with_key(seeds[0]);
    let cx = view.ctx();
    let mut state = State::new();
    // A path that is only `m` is the first lack, before any seed.
    state.shape_mut().custom = Some(Text::of("m"));
    assert_eq!(descriptor(&state, &cx), Err(Lacks::Derivation));
    state.shape_mut().custom = None;
    assert_eq!(descriptor(&state, &cx), Err(Lacks::NoSeedYet));
    let first = view
        .ctx()
        .view
        .session
        .keys()
        .first()
        .map(|k| k.fingerprint);
    let first = first.map(|f| f.0).unwrap_or_default();
    assert!(state.shape_mut().take(first));
    state.shape_mut().start_shape();
    state.shape_mut().set_n(2);
    assert_eq!(descriptor(&state, &cx), Err(Lacks::NoAccount(2)));
    state.shape_mut().cosigners[0] = Text::of("junk");
    assert_eq!(descriptor(&state, &cx), Err(Lacks::NotAccount(2)));
    let other = account_key(&test_words("zebra"), Network::Testnet, "m/48'/1'/0'/2'");
    state.shape_mut().cosigners[0] = other;
    assert!(matches!(
        descriptor(&state, &cx),
        Err(Lacks::OtherNetwork(2, Network::Testnet, Network::Mainnet))
    ));
    let key = account_key(&test_words("zebra"), Network::Mainnet, "m/48'/0'/0'/2'");
    state.shape_mut().cosigners[0] = key;
    match descriptor(&state, &cx) {
        Ok(d) => assert!(d.starts_with("wsh(sortedmulti(2,"), "{}", d.as_str()),
        Err(e) => panic!("{e:?}"),
    }
}

/// Invariant: Make with something lacking changes nothing in the session and says what is lacking.
/// Regression: Make added a wallet from seeds that did not make one.
/// Owner: app
#[test]
fn make_with_a_lack_asks_the_session_for_nothing() {
    let view = ready();
    let mut state = State::new();
    let fx = press(&mut state, &view, Press::Piece(Piece::Make));
    assert!(fx.changes.is_empty());
    assert_eq!(state.lacks(), Some(&Lacks::NoSeedYet));
}

/// Invariant: Words that are no BIP-39 seed go to Add a key as typed words, and no passphrase sheet opens for them.
/// Regression: A code that is no seed opened the passphrase sheet, or its words were dropped.
/// Owner: app
#[test]
fn words_that_are_no_seed_go_to_add_a_key() {
    let view = ready();
    let mut state = State::new();
    let fx = open_words(&mut state, &view, "not a seed at all");
    assert!(state.read().sheet().is_none());
    assert!(fx.outs.iter().any(|o| matches!(o, Out::Typed { .. })));
}

/// Invariant: The words of a seed read wait in the sheet, never drawn, until a choice loads them, and a lock drops them with every typed passphrase.
/// Regression: A lock left the words of a seed read, or a passphrase carried to the next seed, in the app's state (main 1450b6c00).
/// Owner: app
#[test]
fn the_words_wait_in_the_sheet_and_a_lock_drops_them() {
    let view = ready();
    let mut state = State::new();
    let cx = view.ctx();
    let _ = Seeds::update(&mut state, Msg::Carry(SecretText::of("carried")), &cx);
    assert!(state.holds().typed);
    let _ = open_words(&mut state, &view, &test_words("bacon"));
    let sheet = state.read().sheet();
    assert!(sheet.is_some_and(|s| s.adding() && s.plain().is_some()));
    assert!(state.holds().typed);
    state.at_lock();
    assert!(state.read().sheet().is_none());
    let h = state.holds();
    assert!(!h.typed && !h.kept && !h.session);
}

/// Invariant: Use without a passphrase loads the words as typed words with an empty passphrase, and closes the sheet.
/// Regression: A plain choice carried a passphrase, or left the sheet and its words open.
/// Owner: app
#[test]
fn a_plain_choice_loads_the_words_with_no_passphrase() {
    let view = ready();
    let mut state = State::new();
    let _ = open_words(&mut state, &view, &test_words("bacon"));
    let fx = press(&mut state, &view, Press::Plain);
    let fx = finish_job(&mut state, &view, fx);
    assert!(state.read().sheet().is_none());
    let typed = fx.outs.iter().find_map(|o| match o {
        Out::Typed { words, passphrase } => {
            Some((words.as_str().to_string(), passphrase.is_empty()))
        }
        _ => None,
    });
    assert_eq!(typed, Some((test_words("bacon"), true)));
}

/// Invariant: Use with a passphrase needs the two fields alike first and then not empty, and a seed with a passphrase loads under the passphrase typed.
/// Regression: A passphrase typed once, or an empty pair, loaded a key.
/// Owner: app
#[test]
fn a_passphrase_needs_two_alike_and_not_empty() {
    let view = ready();
    let mut state = State::new();
    let _ = open_words(&mut state, &view, &test_words("bacon"));
    let _ = press(&mut state, &view, Press::AddPass);
    let fx = press(&mut state, &view, Press::WithPass);
    assert!(fx.jobs.is_empty());
    assert_eq!(
        state.read().sheet().and_then(|s| s.problem()),
        Some(&ReadProblem::TypePassphrase)
    );
    // Typed once only: the two differ.
    type_into(&mut state, &view, "ab");
    let fx = press(&mut state, &view, Press::WithPass);
    assert!(fx.jobs.is_empty());
    assert_eq!(
        state.read().sheet().and_then(|s| s.problem()),
        Some(&ReadProblem::Differ)
    );
    let cx = view.ctx();
    let _ = pass::update(
        state
            .read_mut()
            .sheet
            .as_mut()
            .map(|s| &mut s.pass)
            .unwrap_or_else(|| unreachable!()),
        pass::Msg::Fill(SecretText::of("ab")),
        &cx,
    );
    let fx = press(&mut state, &view, Press::WithPass);
    let fx = finish_job(&mut state, &view, fx);
    let typed = fx.outs.iter().find_map(|o| match o {
        Out::Typed { passphrase, .. } => Some(passphrase.as_str().to_string()),
        _ => None,
    });
    assert_eq!(typed.as_deref(), Some("ab"));
}

/// Invariant: A key worked out for one passphrase is never loaded under another: typing while the job runs drops its answer, and nothing loads for the old pair.
/// Regression: The job's answer loaded the seed under whatever the fields held when it came back.
/// Owner: app
#[test]
fn typing_while_the_job_runs_drops_its_answer() {
    let view = ready();
    let cx = view.ctx();
    let mut state = State::new();
    let _ = open_words(&mut state, &view, &test_words("bacon"));
    let _ = press(&mut state, &view, Press::AddPass);
    let _ = pass::update(
        state
            .read_mut()
            .sheet
            .as_mut()
            .map(|s| &mut s.pass)
            .unwrap_or_else(|| unreachable!()),
        pass::Msg::Fill(SecretText::of("a")),
        &cx,
    );
    let fx = press(&mut state, &view, Press::WithPass);
    let (_, msg) = work(fx.jobs.into_iter().next().unwrap_or_else(|| unreachable!()));
    type_into(&mut state, &view, "b");
    let out = seen(Seeds::update(&mut state, msg, &cx));
    assert!(
        out.outs.is_empty(),
        "nothing loads for the pair that was hashed"
    );
    assert!(state.read().sheet().is_some_and(|s| s.with().is_none()));
}

/// Invariant: A character outside printable ASCII is refused in the passphrase and said on the sheet, and the passphrase keeps what was typed.
/// Regression: A passphrase took a character BIP-39 passphrases are not typed with.
/// Owner: app
#[test]
fn a_passphrase_takes_printable_ascii_only() {
    let view = ready();
    let mut state = State::new();
    let _ = open_words(&mut state, &view, &test_words("bacon"));
    let _ = press(&mut state, &view, Press::AddPass);
    type_into(&mut state, &view, "a\u{e9}");
    assert_eq!(
        state.read().sheet().and_then(|s| s.problem()),
        Some(&ReadProblem::Typing(pass::Refused::Ascii))
    );
    assert_eq!(state.read().sheet().map(|s| s.pass().bytes()), Some(1));
}

/// Invariant: The answer of a job that is not the sheet's own, for a sheet that was closed and opened again, loads nothing.
/// Regression: A stale key worked out for a closed sheet loaded a seed.
/// Owner: app
#[test]
fn a_stale_answer_loads_nothing() {
    let view = ready();
    let mut state = State::new();
    let _ = open_words(&mut state, &view, &test_words("bacon"));
    let fx = press(&mut state, &view, Press::Plain);
    let (_, msg) = work(fx.jobs.into_iter().next().unwrap_or_else(|| unreachable!()));
    let _ = press(&mut state, &view, Press::Cancel);
    let _ = open_words(&mut state, &view, &test_words("zebra"));
    let cx = view.ctx();
    let out = seen(Seeds::update(&mut state, msg, &cx));
    assert!(out.outs.is_empty());
    assert!(state.read().sheet().is_some());
}

/// Invariant: Seed XOR is offered only on a plain sheet of 12, 18 or 24 words read as words.
/// Regression: Seed XOR was offered on a wallet's key scanner or the Spend tab's sheet, or for words that are no part.
/// Owner: app
#[test]
fn seed_xor_is_offered_on_plain_sheets_of_a_part_s_length() {
    let view = ready();
    let mut state = State::new();
    let _ = open_words(&mut state, &view, &test_words("bacon"));
    assert_eq!(state.read().sheet().map(|s| s.xor()), Some(true));
    let _ = press(&mut state, &view, Press::Cancel);
    let cx = view.ctx();
    let mut o = opening(Source::Words(SecretText::of(&test_words("bacon"))));
    o.spend = Some(ForSpendBackup::Intake);
    let _ = Seeds::update(&mut state, Msg::Open(o), &cx);
    assert_eq!(state.read().sheet().map(|s| s.xor()), Some(false));
}

/// Invariant: A passphrase field takes no press and no key while a stick is in the way, and the stick arriving empties what was typed.
/// Regression: A passphrase was typed or kept while a stick was attached.
/// Owner: app
#[test]
fn a_stick_in_the_way_refuses_the_field_and_empties_it() {
    let stick = faraday_port::storage::StickInfo {
        id: faraday_port::storage::StickId(Text::of("s")),
        label: Text::of("s"),
        boot: false,
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: Default::default(),
    };
    let with = ready().with_sticks(vec![stick]);
    let mut state = State::new();
    let _ = open_words(&mut state, &ready(), &test_words("bacon"));
    let _ = press(&mut state, &ready(), Press::AddPass);
    type_into(&mut state, &ready(), "abc");
    // With the stick in, a press on the field and a key typed change nothing: the field refuses
    // them itself.
    let _ = press(
        &mut state,
        &with,
        Press::Pass(pass::Press::Box(pass::Which::First)),
    );
    type_into(&mut state, &with, "d");
    assert_eq!(state.read().sheet().map(|s| s.pass().bytes()), Some(3));
    let cx = with.ctx();
    faraday_kernel::AtLock::stick_arrived(&mut state);
    let _ = Seeds::notice(
        &mut state,
        &Notice::Facts(faraday_kernel::FactsChanged::Sticks),
        &cx,
    );
    assert_eq!(state.read().sheet().map(|s| s.pass().bytes()), Some(0));
}

/// A compressed WIF of the test key `[n; 32]` on `kind`.
fn wif(n: u8, kind: NetworkKind) -> String {
    let mut data = vec![if kind == NetworkKind::Main {
        0x80
    } else {
        0xef
    }];
    data.extend_from_slice(&[n; 32]);
    data.push(1);
    bitcoin::base58::encode_check(&data)
}

fn sweep_with(state: &mut State, view: &TestView, text: &str) {
    let _ = press(state, view, Press::SweepOpen);
    type_into(state, view, text);
    let _ = press(state, view, Press::SweepUse);
}

/// Invariant: Practice takes no private key: it is an online computer.
/// Regression: The Sweep sheet opened in Practice.
/// Owner: app
#[test]
fn practice_refuses_to_open_sweep() {
    let state = State::new();
    assert!(matches!(
        Seeds::refuses(
            &state,
            &Msg::Press(Press::SweepOpen),
            &TestView::demo().ctx().view
        ),
        Some(Refusal::Practice)
    ));
    assert!(Seeds::refuses(&state, &Msg::Press(Press::SweepOpen), &ready().ctx().view).is_none());
}

/// Invariant: The key typed is taken out of the field before it is read, so a refusal loses it, and a WIF of the other kind of network is refused by name.
/// Regression: A refused private key stayed typed in the field, or a test network's key was taken on Mainnet.
/// Owner: app
#[test]
fn the_typed_key_is_lost_on_a_refusal_and_the_other_network_is_refused() {
    let view = ready();
    let mut state = State::new();
    sweep_with(&mut state, &view, "notAKey123");
    let sheet = state.sweep().sheet();
    assert!(sheet.is_some_and(|s| s.typed_count() == 0 && !s.has_key()));
    assert_eq!(
        sheet.and_then(|s| s.problem()),
        Some(&SweepProblem::NotAKey)
    );
    sweep_with(&mut state, &view, &wif(1, NetworkKind::Test));
    assert_eq!(
        state.sweep().sheet().and_then(|s| s.problem()),
        Some(&SweepProblem::TestKey)
    );
    sweep_with(&mut state, &view, &wif(1, NetworkKind::Main));
    assert!(state.sweep().sheet().is_some_and(|s| s.has_key()));
}

/// Invariant: Before the self-test has passed, a private key typed into the sweep is refused and none is held.
/// Regression: The sweep sheet's key store was told of the stick alone, so a WIF was taken before the self-test passed.
/// Owner: app
#[test]
fn the_sweep_takes_no_key_before_the_self_test_has_passed() {
    let view = TestView::device();
    let mut state = State::new();
    sweep_with(&mut state, &view, &wif(1, NetworkKind::Main));
    let sheet = state.sweep().sheet();
    assert!(sheet.is_some_and(|s| !s.has_key()));
    assert_eq!(
        sheet.and_then(|s| s.problem()),
        Some(&SweepProblem::SelfTest)
    );
    sweep_with(&mut state, &ready(), &wif(1, NetworkKind::Main));
    assert!(state.sweep().sheet().is_some_and(|s| s.has_key()));
}

/// Invariant: The field takes the characters a WIF is written in and no others.
/// Regression: A space or a symbol was typed into the private key's field.
/// Owner: app
#[test]
fn the_private_key_field_takes_letters_and_digits_only() {
    let view = ready();
    let mut state = State::new();
    let _ = press(&mut state, &view, Press::SweepOpen);
    type_into(&mut state, &view, "a b-c_1");
    assert_eq!(state.sweep().sheet().map(|s| s.typed_count()), Some(4));
}

/// The Sweep sheet's private key field as drawn: its text, the press its own route makes of
/// `typed`, and whether it is a secret field.
fn sweep_field(
    state: &State,
    view: &TestView,
    typed: Typed,
) -> Option<(String, Option<Press>, bool)> {
    let cx = view.ctx();
    faraday_app_test::with_show(|show| {
        let model = <Seeds as Present>::present(state, &cx.view, show);
        model.sheet?.sheet.body.0.into_iter().find_map(|b| match b {
            faraday_organisms::content::Block::Field(f) => Some((
                f.text.as_str().to_owned(),
                f.keys.press(typed),
                f.keys.secret(),
            )),
            _ => None,
        })
    })
}

/// Invariant: Sweep's sheet, which takes a private key, carries the caution against a real one once on an online product, and not on the device.
/// Regression: The line was drawn under no field that takes a secret (main 24a4901f7).
/// Owner: app
#[test]
fn the_sweep_field_cautions_on_an_online_product_alone() {
    let mut state = State::new();
    let _ = press(&mut state, &ready(), Press::SweepOpen);
    let cautions = |view: &TestView| {
        let cx = view.ctx();
        faraday_app_test::with_show(|show| {
            let model = <Seeds as Present>::present(&state, &cx.view, show);
            let sheet = model.sheet.expect("Sweep's sheet").sheet;
            let says = |b: &faraday_organisms::content::Block<'_, Press>| {
                matches!(b, faraday_organisms::content::Block::Caution(c)
                    if c.text.as_str() == EN.never_real_seed)
            };
            sheet.body.0.iter().filter(|b| says(b)).count()
        })
    };
    assert_eq!(cautions(&TestView::demo()), 1);
    assert_eq!(cautions(&ready()), 0);
}

/// Invariant: The seed sheet over a loaded key's words is titled Passphrase, which is what it asks for, and over words that were read by how they were read.
/// Regression: A loaded key's sheet said words were read, though the person scanned and typed none (main 9e43e0584).
/// Owner: app
#[test]
fn a_loaded_keys_sheet_is_titled_by_what_it_asks() {
    let (view, loaded, ..) = scanner_view();
    let cx = view.ctx();
    for (source, title) in [
        (Source::Loaded(loaded), EN.seed_read_passphrase_label),
        (
            Source::Words(SecretText::of(&test_words("zebra"))),
            EN.seed_read_words_read,
        ),
    ] {
        let mut state = State::new();
        let _ = seen(Seeds::update(&mut state, Msg::Open(opening(source)), &cx));
        let drawn = faraday_app_test::with_show(|show| {
            let model = <Seeds as Present>::present(&state, &cx.view, show);
            model.sheet.and_then(|d| {
                d.sheet.body.0.into_iter().find_map(|b| match b {
                    faraday_organisms::content::Block::Headline(t) => Some(t.as_str().to_owned()),
                    _ => None,
                })
            })
        });
        assert_eq!(drawn.as_deref(), Some(title));
    }
}

/// Invariant: The Sweep sheet's private key field, opened with nothing read, takes the characters typed on it through its own route, one dot drawn for each, and it is a secret field, which the runtime sends no key while a stick is in.
/// Regression: The field's keys went to the root, which sends them to the page under the sheet and never to the sheet, so nothing typed reached the field even with no stick in.
/// Owner: app
#[test]
fn the_sweep_field_takes_typing_through_its_own_route() {
    let view = ready();
    let mut state = State::new();
    let _ = press(&mut state, &view, Press::SweepOpen);
    let _ = press(&mut state, &view, Press::SweepField);
    for c in "Kw1".chars() {
        let typed = Typed {
            key: Key::Char(c),
            by: KeyBy::Hardware,
        };
        let (_, routed, secret) = sweep_field(&state, &view, typed).expect("the field is drawn");
        assert!(secret, "a secret field");
        let _ = press(
            &mut state,
            &view,
            routed.expect("the field routes its keys"),
        );
    }
    let (text, ..) = sweep_field(
        &state,
        &view,
        Typed {
            key: Key::Enter,
            by: KeyBy::Hardware,
        },
    )
    .expect("the field is drawn");
    assert_eq!(text, "•••");
}

/// Invariant: A private key scanned where no sweep takes it is refused with a note, and a code on the sweep scanner that is no key is no key.
/// Regression: A private key scanned on another scanner was taken or filed.
/// Owner: app
#[test]
fn a_private_key_is_swept_only_from_home_or_the_sweep_scanner() {
    let view = ready();
    let mut state = State::new();
    let w = wif(1, NetworkKind::Main);
    let cx = view.ctx();
    let fx = seen(Seeds::update(
        &mut state,
        Msg::Code(Scanned::Other, Bytes::new(w.clone().into_bytes())),
        &cx,
    ));
    assert_eq!(fx.notes.len(), 1);
    assert!(state.sweep().sheet().is_none());
    let _ = seen(Seeds::update(
        &mut state,
        Msg::Code(Scanned::Home, Bytes::new(w.into_bytes())),
        &cx,
    ));
    assert!(state.sweep().sheet().is_some_and(|s| s.has_key()));
}

/// A PSBT that spends 100,000 sat of the swept key's native SegWit address and pays 99,000 to `to`.
fn sweep_psbt(state: &State, to: &str) -> Vec<u8> {
    let native = state
        .sweep()
        .sheet()
        .and_then(|s| s.addresses().get(1).map(|(_, a, _)| a.clone()))
        .unwrap_or_default();
    let script = native
        .parse::<bitcoin::Address<bitcoin::address::NetworkUnchecked>>()
        .map(|a| a.assume_checked().script_pubkey())
        .unwrap_or_default();
    let dest = to
        .parse::<bitcoin::Address<bitcoin::address::NetworkUnchecked>>()
        .map(|a| a.assume_checked().script_pubkey())
        .unwrap_or_default();
    let tx = bitcoin::Transaction {
        version: bitcoin::transaction::Version::TWO,
        lock_time: bitcoin::absolute::LockTime::ZERO,
        input: vec![bitcoin::TxIn {
            previous_output: bitcoin::OutPoint {
                txid: bitcoin::Txid::from_raw_hash(bitcoin::hashes::Hash::all_zeros()),
                vout: 0,
            },
            script_sig: bitcoin::ScriptBuf::new(),
            sequence: bitcoin::Sequence::MAX,
            witness: bitcoin::Witness::new(),
        }],
        output: vec![bitcoin::TxOut {
            value: bitcoin::Amount::from_sat(99_000),
            script_pubkey: dest,
        }],
    };
    let mut psbt = bitcoin::Psbt::from_unsigned_tx(tx).unwrap_or_else(|_| unreachable!());
    psbt.inputs[0].witness_utxo = Some(bitcoin::TxOut {
        value: bitcoin::Amount::from_sat(100_000),
        script_pubkey: script,
    });
    psbt.serialize()
}

/// Invariant: The sweep's review shows the amount swept, the fee and where it goes before the hold signs, and the hold signs the key's input and puts the signed PSBT in the Outbox.
/// Regression: The sweep signed a transaction whose amount, fee or destination the review did not show, or signed nothing.
/// Owner: app
#[test]
fn the_review_shows_amount_fee_and_destination_and_the_hold_signs() {
    let view = ready();
    let mut state = State::new();
    sweep_with(&mut state, &view, &wif(1, NetworkKind::Main));
    let to = account_to_address();
    let bytes = sweep_psbt(&state, &to);
    let cx = view.ctx();
    let _ = press(&mut state, &view, Press::SweepScan);
    let _ = seen(Seeds::update(
        &mut state,
        Msg::Code(Scanned::Sweep, Bytes::new(bytes)),
        &cx,
    ));
    let review = state.sweep().sheet().and_then(|s| s.review());
    let review = review.unwrap_or_else(|| unreachable!());
    assert_eq!(review.from.0, 1);
    assert_eq!(review.from.1, 100_000);
    assert_eq!(review.outputs.len(), 1);
    assert_eq!(review.outputs[0].amount.as_str(), "0.00099000");
    assert_eq!(review.outputs[0].address.as_str(), to);
    assert!(review.outputs[0].wallet.is_none());
    assert_eq!(review.fee.as_ref().map(Text::as_str), Some("0.00001000"));
    let fx = press(&mut state, &view, Press::SweepHold);
    assert!(!fx.changes.is_empty(), "the signed PSBT goes to the Outbox");
    let signed = state.sweep().sheet().and_then(|s| s.signed());
    assert!(signed.is_some_and(|s| s.inputs == 1));
    let psbt = signed
        .and_then(|s| faraday_psbt::Psbt::parse_bytes(test_compute(), &s.psbt).ok())
        .unwrap_or_else(|| unreachable!());
    assert!(!psbt.inner().inputs[0].partial_sigs.is_empty());
}

/// A mainnet address to pay.
fn account_to_address() -> String {
    "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq".to_string()
}

/// Invariant: A PSBT that no input of spends the key is reviewed with nothing to sign, and signing it writes nothing.
/// Regression: The sweep signed a PSBT whose inputs were none of the key's.
/// Owner: app
#[test]
fn a_psbt_that_spends_nothing_of_the_key_is_not_signed() {
    let view = ready();
    let mut state = State::new();
    sweep_with(&mut state, &view, &wif(1, NetworkKind::Main));
    // Another key's PSBT: its input pays an address that is not the key's.
    let mut other = State::new();
    sweep_with(&mut other, &view, &wif(2, NetworkKind::Main));
    let bytes = sweep_psbt(&other, &account_to_address());
    let cx = view.ctx();
    let _ = press(&mut state, &view, Press::SweepScan);
    let _ = seen(Seeds::update(
        &mut state,
        Msg::Code(Scanned::Sweep, Bytes::new(bytes)),
        &cx,
    ));
    let stop = state
        .sweep()
        .sheet()
        .and_then(|s| s.review())
        .and_then(|r| r.stop);
    assert_eq!(stop, Some(crate::sweep::Stop::NoInputs));
    // Hold is not drawn while the review is stopped, so no press reaches it; the signing itself
    // still refuses.
    let fx = seen(sweep_sign(&mut state, &cx));
    assert!(fx.changes.is_empty());
    assert!(state.sweep().sheet().is_some_and(|s| s.signed().is_none()));
}

/// BIP-375's vector: a version 2 PSBT with silent payment fields.
const PSBT_SILENT: &str = "cHNidP8B+wQCAAAAAQIEAgAAAAEEAQEBBQEBAQYBAAABDiAYpxdmOwurFLEqGncTI/8eQHndUy5d0T4o6hCBxwCYSgEPBAAAAAABAQqghgEAAAAAAAFSIgICyBe7dSGvw16pbzv7Jw5utQ3f+lVgYnuWH+wA8pllCL9HMEQCIHLzeIUvuENyYHLyUHbw53Vg7UwuBHFm7mpibHW/2znWAiAhKq5fCVdONB9YhvX/8y9XFuq5AwpKU3nmAWtqTULcJAEBAwQBAAAAIgYCyBe7dSGvw16pbzv7Jw5utQ3f+lVgYnuWH+wA8pllCL8IAAAAgAAAAAABEAT+////Ih0Cekh/wZ+3aYd7h0LW6hgRjzxOcrHqjG3mAqetSkHb4GghA+yk/xG3KOLg9gzmIilDpv9VudlfYnv5qZ0IS8hy1QpbIh4Cekh/wZ+3aYd7h0LW6hgRjzxOcrHqjG3mAqetSkHb4GhAihOzmFVF9yvW6JcUrrkJs+NUqEKpu4tWzQ7e0h34oZlZizEiikngvX6VzhBT98WyistUOmhwdgDjzomCLuMgIQABAwgYcwEAAAAAAAEEIlEgMm31D+Cge3rLcgcL6ztjLrmtFbppXMHlqmqgB7YUb9gBCUICekh/wZ+3aYd7h0LW6hgRjzxOcrHqjG3mAqetSkHb4GgDYeGx6d5eQssgB/fKVLng1X7ROTj61W0/GeV1E6j84DkA";

/// Invariant: The sweep refuses a PSBT with a BIP-375 silent payment field, in version 0 and in version 2, opening no review, where it reviews and signs the same PSBT without the field.
/// Regression: The sweep read a PSBT its own way, with no silent payment check, and signed one that every other reader of what the device takes in refuses.
/// Owner: app
#[test]
fn the_sweep_refuses_a_psbt_with_a_silent_payment_field() {
    let view = ready();
    let cx = view.ctx();
    let reviewed = |bytes: Vec<u8>| {
        let mut state = State::new();
        sweep_with(&mut state, &view, &wif(1, NetworkKind::Main));
        let _ = press(&mut state, &view, Press::SweepScan);
        let _ = seen(Seeds::update(
            &mut state,
            Msg::Code(Scanned::Sweep, Bytes::new(bytes)),
            &cx,
        ));
        state.sweep().sheet().and_then(|s| s.review()).is_some()
    };
    let mut state = State::new();
    sweep_with(&mut state, &view, &wif(1, NetworkKind::Main));
    let plain = sweep_psbt(&state, &account_to_address());
    assert!(reviewed(plain.clone()));
    // Version 0 with one BIP-375 field type among its unknown fields.
    let mut with =
        faraday_psbt::Psbt::parse_bytes(test_compute(), &plain).unwrap_or_else(|_| unreachable!());
    with.inner_mut().unknown.insert(
        bitcoin::psbt::raw::Key {
            type_value: 0x07,
            key: vec![],
        },
        vec![0],
    );
    assert!(!reviewed(with.to_bytes()));
    assert!(!reviewed(with.to_base64().into_bytes()));
    // Version 2.
    assert!(!reviewed(PSBT_SILENT.as_bytes().to_vec()));
}

/// Invariant: Done and a lock erase the swept key and the sweep, with no message sent by hand; a page left keeps them for the page shown again, until a lock.
/// Regression: A swept private key stayed in the app's state after Done or a lock, because a flag for a scanner the wallets area never opens kept it; or a page left lost the sweep under way.
/// Owner: app
#[test]
fn done_and_a_lock_erase_the_swept_key_and_leaving_keeps_it() {
    let view = ready();
    let cx = view.ctx();
    let w = wif(1, NetworkKind::Main);
    let mut state = State::new();
    sweep_with(&mut state, &view, &w);
    assert!(state.holds().typed);
    let _ = press(&mut state, &view, Press::SweepDone);
    assert!(state.sweep().sheet().is_none());
    sweep_with(&mut state, &view, &w);
    state.at_lock();
    assert!(state.sweep().sheet().is_none());
    assert!(!state.holds().typed);
    sweep_with(&mut state, &view, &w);
    let _ = Seeds::notice(&mut state, &Notice::Left, &cx);
    assert!(state.sweep().sheet().is_some() && state.holds().typed);
    state.at_lock();
    assert!(state.sweep().sheet().is_none() && !state.holds().typed);
}

/// Invariant: The Krux read's timed run is out only until its answer, which also a stopped run's always clears, a rate is kept only for a run that finished with a nonzero time, and both stay across a lock.
/// Regression: A stopped timed run left the flag on, or a zero time was kept as the rate, or a lock lost the rate.
/// Owner: app
#[test]
fn the_timed_run_clears_on_its_answer_and_keeps_a_real_rate() {
    let view = ready();
    let cx = view.ctx();
    let mut state = State::new();
    let _ = Seeds::update(&mut state, Msg::Timing(true), &cx);
    assert!(state.timing().out());
    let _ = Seeds::update(&mut state, Msg::Timed(None), &cx);
    assert!(!state.timing().out() && state.timing().rate().is_none());
    let _ = Seeds::update(&mut state, Msg::Timing(true), &cx);
    let _ = Seeds::update(&mut state, Msg::Timed(Some(0)), &cx);
    assert!(state.timing().rate().is_none());
    let _ = Seeds::update(&mut state, Msg::Timing(true), &cx);
    let _ = Seeds::update(&mut state, Msg::Timed(Some(850)), &cx);
    state.at_lock();
    assert_eq!(state.timing().rate(), Some(850));
}

/// Invariant: A lock leaves nothing held by this feature: the sheet, the passphrase, a carried one, the typed key and the slots.
/// Regression: A secret or a slot of the seeds stayed after a lock (main 1450b6c00).
/// Owner: app
#[test]
fn a_lock_leaves_nothing_held() {
    let view = ready();
    let cx = view.ctx();
    let mut state = State::new();
    let _ = open_words(&mut state, &view, &test_words("bacon"));
    let _ = press(&mut state, &view, Press::AddPass);
    type_into(&mut state, &view, "pw");
    let _ = Seeds::update(&mut state, Msg::Carry(SecretText::of("c")), &cx);
    state.shape_mut().take(fp(1));
    assert!(state.holds().typed && state.holds().session);
    state.at_lock();
    let h = state.holds();
    assert!(!h.typed && !h.kept && !h.session);
    assert!(state.shape().keys().is_empty());
}

/// Invariant: Ticking a loaded key past the free slots of a fixed kind is refused with a note.
/// Regression: More loaded keys were ticked than the wallet has free slots.
/// Owner: app
#[test]
fn a_tick_past_the_free_slots_is_refused() {
    let view = ready();
    let mut state = State::new();
    state.shape_mut().fix(NewKind::Multi);
    let tick = |n| Msg::Press(Press::Piece(Piece::Tick(fp(n))));
    for n in 1..=2 {
        assert!(Seeds::refuses(&state, &tick(n), &view.ctx().view).is_none());
        let _ = press(&mut state, &view, Press::Piece(Piece::Tick(fp(n))));
    }
    assert!(matches!(
        Seeds::refuses(&state, &tick(3), &view.ctx().view),
        Some(Refusal::NoFreeSlot)
    ));
    // Unticking one stays allowed.
    assert!(Seeds::refuses(&state, &tick(1), &view.ctx().view).is_none());
}

/// The session's answer to the one change in `fx`, as the message it makes, not yet delivered: the
/// fingerprint asked for, then (for an add) the handle of the key added (the session's own job is
/// tested in `faraday-session`).
fn reply_passphrase(
    fx: &mut faraday_app_test::Seen<Msg, Out>,
    made: faraday_bip::keys::Fingerprint,
    refusal: Option<faraday_keys::Refusal>,
) -> (faraday_kernel::session::WithPassphrase, Msg) {
    use faraday_kernel::session::{Change, Done as SessionDone, PassphrasedKey};
    use faraday_kernel::shared::{AnyChange, Done};
    assert_eq!(fx.changes.len(), 1, "one change is sent");
    let (request, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let AnyChange::Session(Change::WithPassphrase(with)) = request else {
        panic!("the change is the session's WithPassphrase");
    };
    let answer = match refusal {
        Some(why) => Err(why),
        None => Ok(PassphrasedKey {
            fingerprint: made,
            key: (with.then == faraday_kernel::session::PassphraseThen::Add)
                .then(|| faraday_kernel::KeyId::minted(9)),
        }),
    };
    let (msg, _) = reply(Done::Session(SessionDone::WithPassphrase(answer)));
    (with, msg)
}

/// `reply_passphrase`, delivered at once.
fn answer_passphrase(
    state: &mut State,
    view: &TestView,
    fx: &mut faraday_app_test::Seen<Msg, Out>,
    made: faraday_bip::keys::Fingerprint,
    refusal: Option<faraday_keys::Refusal>,
) -> (
    faraday_kernel::session::WithPassphrase,
    faraday_app_test::Seen<Msg, Out>,
) {
    let (with, msg) = reply_passphrase(fx, made, refusal);
    let cx = view.ctx();
    (with, seen(Seeds::update(state, msg, &cx)))
}

/// Use loaded on `plain` with `pass` typed, the fingerprint answered: the add is in flight.
fn use_loaded_adding(
    state: &mut State,
    view: &TestView,
    plain: faraday_bip::keys::Fingerprint,
    made: faraday_bip::keys::Fingerprint,
    pass: &str,
) -> faraday_app_test::Seen<Msg, Out> {
    let _ = press(state, view, Press::Piece(Piece::UseLoaded(plain.0)));
    let _ = press(state, view, Press::AddPass);
    let _ = pass::update(
        state
            .read_mut()
            .sheet
            .as_mut()
            .map(|s| &mut s.pass)
            .unwrap_or_else(|| unreachable!()),
        pass::Msg::Fill(SecretText::of(pass)),
        &view.ctx(),
    );
    let mut fx = press(state, view, Press::WithPass);
    let (_, fx) = answer_passphrase(state, view, &mut fx, made, None);
    fx
}

/// Invariant: Use loaded keeps its sheet busy from the press until the key is added, and takes only the answer for the passphrase last asked for and for the sheet that asked: a press during the add starts nothing; a page left keeps the sheet and its add, whose answer takes the key; and a late answer of a sheet a lock closed closes no other sheet and takes no key.
/// Regression: Use loaded with "x" and then "y" put the key of "x" in the slot, or a page left lost the add under way, or a locked sheet's late answer closed the next key's sheet and took its made key.
/// Owner: app
#[test]
fn use_loaded_takes_only_the_answer_of_its_own_press() {
    let seeds = test_seeds();
    let view = ready().with_key(seeds[0]);
    let plain = view
        .ctx()
        .view
        .session
        .keys()
        .first()
        .map(|k| k.fingerprint)
        .unwrap_or(faraday_bip::keys::Fingerprint([0; 4]));
    let made_x = faraday_bip::keys::Fingerprint([1, 1, 1, 1]);
    let made_y = faraday_bip::keys::Fingerprint([2, 2, 2, 2]);

    // The add of "x" is out: the sheet is busy and a second press starts nothing.
    let mut state = State::new();
    state.shape_mut().ticked.push(plain.0);
    let mut x = use_loaded_adding(&mut state, &view, plain, made_x, "x");
    assert_eq!(x.changes.len(), 1, "the add of x is sent");
    assert!(state.read().sheet().is_some_and(|s| s.busy()));
    let again = press(&mut state, &view, Press::WithPass);
    assert!(again.changes.is_empty() && again.outs.is_empty());
    let (with, late_x) = reply_passphrase(&mut x, made_x, None);
    assert_eq!(with.passphrase.as_str(), "x");

    // The page is left and shown again: the sheet and its add are kept, and the answer of "x"
    // takes its key.
    let _ = Seeds::notice(&mut state, &Notice::Left, &view.ctx());
    assert!(state.read().sheet().is_some_and(|s| s.busy()));
    let fx = seen(Seeds::update(&mut state, late_x, &view.ctx()));
    assert!(
        fx.outs
            .iter()
            .any(|o| matches!(o, Out::Took(f) if *f == made_x))
    );

    // A lock closes the sheet with the add of "x" out, and Use loaded asks again with "y": the
    // late answer of "x" is dropped.
    let mut state = State::new();
    state.shape_mut().ticked.push(plain.0);
    let mut x = use_loaded_adding(&mut state, &view, plain, made_x, "x");
    let (_, late_x) = reply_passphrase(&mut x, made_x, None);
    state.at_lock();
    assert!(state.read().sheet().is_none());
    state.shape_mut().ticked.push(plain.0);
    let mut y = use_loaded_adding(&mut state, &view, plain, made_y, "y");
    let fx = seen(Seeds::update(&mut state, late_x, &view.ctx()));
    assert!(fx.outs.is_empty(), "the late answer takes nothing");
    assert!(state.read().sheet().is_some(), "and closes no sheet");
    assert!(state.shape().keys().is_empty());
    let (with, fx) = answer_passphrase(&mut state, &view, &mut y, made_y, None);
    assert_eq!(with.passphrase.as_str(), "y");
    assert!(
        fx.outs
            .iter()
            .any(|o| matches!(o, Out::Took(f) if *f == made_y))
    );
    assert_eq!(state.shape().keys(), [made_y.0]);
}

/// Invariant: Use loaded on a key with words and a passphrase typed twice asks the session for the key they make (its fingerprint first, then the key added beside the loaded one) and takes that key into the slot, unticking the loaded key; the words and the passphrase are never worked out here. A key the session refuses stays on the sheet, said.
/// Regression: Use loaded with a passphrase was refused with "This key was not taken", or the loaded key itself was taken in the passphrase key's place.
/// Owner: app
#[test]
fn use_loaded_with_a_passphrase_takes_the_key_the_session_makes() {
    use faraday_kernel::session::PassphraseThen;
    let seeds = test_seeds();
    let view = ready().with_key(seeds[0]);
    let plain = view
        .ctx()
        .view
        .session
        .keys()
        .first()
        .map(|k| k.fingerprint)
        .unwrap_or(faraday_bip::keys::Fingerprint([0; 4]));
    let made = faraday_bip::keys::Fingerprint([9, 9, 9, 9]);
    for refused in [false, true] {
        let mut state = State::new();
        state.shape_mut().ticked.push(plain.0);
        let _ = press(&mut state, &view, Press::Piece(Piece::UseLoaded(plain.0)));
        assert!(state.read().sheet().is_some(), "the sheet asks first");
        let _ = press(&mut state, &view, Press::AddPass);
        let cx = view.ctx();
        let _ = pass::update(
            state
                .read_mut()
                .sheet
                .as_mut()
                .map(|s| &mut s.pass)
                .unwrap_or_else(|| unreachable!()),
            pass::Msg::Fill(SecretText::of("ab")),
            &cx,
        );
        let mut fx = press(&mut state, &view, Press::WithPass);
        // The fingerprint first: nothing is added yet.
        let (with, mut fx) = answer_passphrase(&mut state, &view, &mut fx, made, None);
        assert_eq!(with.key, plain.0);
        assert_eq!(with.passphrase.as_str(), "ab");
        assert!(with.then == PassphraseThen::Fingerprint);
        assert!(fx.outs.is_empty());
        // Then the key is added beside the loaded one.
        let why = refused.then_some(faraday_keys::Refusal::Moving);
        let (with, fx) = answer_passphrase(&mut state, &view, &mut fx, made, why);
        assert!(with.then == PassphraseThen::Add);
        assert_eq!(with.passphrase.as_str(), "ab");
        if refused {
            assert!(
                state.read().sheet().is_some(),
                "the refusal stays on the sheet"
            );
            assert!(matches!(
                state.read().sheet().and_then(|s| s.problem()),
                Some(ReadProblem::Taken(_))
            ));
            assert!(
                !state.read().sheet().is_some_and(|s| s.busy()),
                "a refused add frees the sheet"
            );
            assert!(state.shape().keys().is_empty());
        } else {
            assert!(state.read().sheet().is_none());
            assert!(
                fx.outs
                    .iter()
                    .any(|o| matches!(o, Out::Took(f) if *f == made))
            );
            assert_eq!(state.shape().keys(), [made.0]);
            assert!(state.shape().ticked().is_empty());
        }
    }
}

/// A device with one key loaded and a wallet whose first key is the one a passphrase "x" makes
/// of it: the view, the loaded key, the wallet and the key the scanner may add.
fn scanner_view() -> (
    TestView,
    faraday_bip::keys::Fingerprint,
    faraday_kernel::WalletId,
    faraday_bip::keys::Fingerprint,
) {
    let seeds = test_seeds();
    let path = "m/48'/0'/0'/2'";
    let net = Network::Mainnet;
    let with_pass = {
        let mut keys = Keys::on(net, true);
        let _ = keys.add_words_with(test_compute(), seeds[0].words, "x", "k", None);
        let spec = Spec::Path(path.parse().unwrap_or_default());
        keys.key_text(test_compute(), 0, &spec)
            .and_then(Result::ok)
            .unwrap_or_default()
    };
    let other = account_key(seeds[1].words, net, path);
    let wanted = faraday_testkit::TestWallet {
        id: "scan",
        name: "Scan",
        descriptor: format!(
            "wsh(sortedmulti(1,{}/<0;1>/*,{}/<0;1>/*))",
            with_pass.as_str(),
            other.as_str()
        ),
        cosigner: None,
        fee: 1_000,
    };
    let view = TestView::device()
        .with_selftest_passed()
        .with_key(seeds[0])
        .with_loaded_wallet(wanted);
    let cx = view.ctx();
    let loaded = cx.view.session.keys().first().map(|k| k.fingerprint);
    let wallet = cx.view.session.wallets().first().map(|w| w.id);
    let (Some(loaded), Some(wallet)) = (loaded, wallet) else {
        panic!("a key and a wallet are loaded");
    };
    let wallet_key = cx
        .view
        .session
        .wallet(wallet)
        .and_then(|w| w.policy.keys().first().and_then(|k| k.fingerprint()))
        .unwrap_or(loaded);
    assert!(
        wallet_key != loaded,
        "the wallet's first key is the passphrase key"
    );
    (view, loaded, wallet, wallet_key)
}

/// Invariant: A wallet's key scanner on a loaded key's words asks the session for the key they and the typed passphrase make, adds nothing until it is one of that wallet's missing keys, and then has the session add it beside the loaded key; a key that is none of the wallet's is refused, and nothing is added.
/// Regression: The scanner refused every loaded key with a passphrase ("This key was not taken"), or added the key the passphrase made before it was known to be the wallet's.
/// Owner: app
#[test]
fn the_wallet_key_scanner_adds_the_loaded_keys_passphrase_key_only_when_it_is_the_wallets() {
    use faraday_kernel::session::PassphraseThen;
    let (view, loaded, wallet, wallet_key) = scanner_view();
    for (made, added) in [
        (wallet_key, true),
        (faraday_bip::keys::Fingerprint([7; 4]), false),
    ] {
        let mut state = State::new();
        let mut open = opening(Source::Loaded(loaded));
        open.wallet = Some(wallet);
        let _ = seen(Seeds::update(&mut state, Msg::Open(open), &view.ctx()));
        let _ = press(&mut state, &view, Press::AddPass);
        let _ = pass::update(
            state
                .read_mut()
                .sheet
                .as_mut()
                .map(|s| &mut s.pass)
                .unwrap_or_else(|| unreachable!()),
            pass::Msg::Fill(SecretText::of("x")),
            &view.ctx(),
        );
        let mut fx = press(&mut state, &view, Press::WithPass);
        let (with, mut fx) = answer_passphrase(&mut state, &view, &mut fx, made, None);
        assert!(with.then == PassphraseThen::Fingerprint);
        if added {
            assert!(state.read().sheet().is_some_and(|s| s.busy()));
            let (with, fx) = answer_passphrase(&mut state, &view, &mut fx, made, None);
            assert!(with.then == PassphraseThen::Add);
            assert_eq!(with.key, loaded.0);
            assert_eq!(with.passphrase.as_str(), "x");
            assert!(
                fx.outs
                    .iter()
                    .any(|o| matches!(o, Out::WalletKey { n: 0, .. }))
            );
        } else {
            assert!(fx.changes.is_empty(), "nothing is added for another key");
            assert!(matches!(
                state.read().sheet().and_then(|s| s.problem()),
                Some(ReadProblem::NotWalletKey(..))
            ));
        }
    }
}

/// The wallet key scanner on a loaded key with "x" typed, its fingerprint answered: the add of the
/// wallet's key is out, and its answer (the session's, as the message) not yet delivered.
fn scanner_add_out(
    state: &mut State,
    view: &TestView,
    loaded: faraday_bip::keys::Fingerprint,
    wallet: faraday_kernel::WalletId,
    wallet_key: faraday_bip::keys::Fingerprint,
) -> Msg {
    scanner_add_out_for(state, view, loaded, (wallet, wallet_key), None)
}

/// The same for the sheet `spend` opens.
fn scanner_add_out_for(
    state: &mut State,
    view: &TestView,
    loaded: faraday_bip::keys::Fingerprint,
    (wallet, wallet_key): (faraday_kernel::WalletId, faraday_bip::keys::Fingerprint),
    spend: Option<ForSpendBackup>,
) -> Msg {
    let mut open = opening(Source::Loaded(loaded));
    open.wallet = Some(wallet);
    open.spend = spend;
    let _ = seen(Seeds::update(state, Msg::Open(open), &view.ctx()));
    let _ = press(state, view, Press::AddPass);
    let _ = pass::update(
        state
            .read_mut()
            .sheet
            .as_mut()
            .map(|s| &mut s.pass)
            .unwrap_or_else(|| unreachable!()),
        pass::Msg::Fill(SecretText::of("x")),
        &view.ctx(),
    );
    let mut fx = press(state, view, Press::WithPass);
    let (_, mut fx) = answer_passphrase(state, view, &mut fx, wallet_key, None);
    assert!(
        state.read().sheet().is_some_and(|s| s.busy()),
        "the add is out"
    );
    reply_passphrase(&mut fx, wallet_key, None).1
}

/// Invariant: The key a seed not of the wallet makes with the passphrase typed on Spend from a backup's sheet goes back with the seed it was made from; a key the wallet's own scanner loads names none.
/// Regression: The tab was not told which seed the key came from, and took the next seed of any kind for it.
/// Owner: app
#[test]
fn a_key_made_for_the_spend_tab_names_the_seed_it_was_made_from() {
    for spend in [Some(ForSpendBackup::Stray), None] {
        let (view, loaded, wallet, wallet_key) = scanner_view();
        let mut state = State::new();
        let answer = scanner_add_out_for(&mut state, &view, loaded, (wallet, wallet_key), spend);
        let fx = seen(Seeds::update(&mut state, answer, &view.ctx()));
        let from: Vec<_> = fx
            .outs
            .iter()
            .filter_map(|o| match o {
                Out::WalletKey { stray, .. } => Some(*stray),
                _ => None,
            })
            .collect();
        assert_eq!(from, [spend.map(|_| loaded)]);
    }
}

/// Invariant: The key scanner's sheet is free again once its add is answered with a refusal or a duplicate, and stays on the sheet with the reason said.
/// Regression: A refused or duplicate answer left the sheet busy for good: Use with passphrase did nothing and the fields took no press.
/// Owner: app
#[test]
fn a_refused_or_duplicate_add_answer_frees_the_scanner_sheet() {
    use crate::msg::Added;
    let (view, loaded, wallet, wallet_key) = scanner_view();
    for done in [Added::Duplicate, Added::Refused(crate::state::Taken::Other)] {
        let mut state = State::new();
        let _ = scanner_add_out(&mut state, &view, loaded, wallet, wallet_key);
        let ticket = state.read().sheet().and_then(|s| s.job).unwrap_or(0);
        let fx = seen(Seeds::update(
            &mut state,
            Msg::Added {
                ticket,
                wallet,
                n: 0,
                done,
            },
            &view.ctx(),
        ));
        assert!(fx.outs.is_empty());
        let sheet = state.read().sheet();
        assert!(sheet.is_some_and(|s| !s.busy() && s.problem().is_some()));
    }
}

/// A stick that is in the way.
fn a_stick() -> faraday_port::storage::StickInfo {
    faraday_port::storage::StickInfo {
        id: faraday_port::storage::StickId(Text::of("s")),
        label: Text::of("s"),
        boot: false,
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: Default::default(),
    }
}

/// With the add of the sheet out (`answer` is the session's reply, not yet delivered): a typed
/// key, a stick arriving and Cancel change nothing about the add, the stick empties the fields,
/// and the answer is then delivered.
fn press_around_the_add(
    state: &mut State,
    view: TestView,
    answer: Msg,
) -> faraday_app_test::Seen<Msg, Out> {
    let _ = Seeds::update(state, Msg::Key(Key::Char('y')), &view.ctx());
    assert!(state.read().sheet().is_some_and(|s| s.busy()));
    let view = view.with_sticks(vec![a_stick()]);
    let cx = view.ctx();
    faraday_kernel::AtLock::stick_arrived(state);
    let _ = Seeds::notice(
        state,
        &Notice::Facts(faraday_kernel::FactsChanged::Sticks),
        &cx,
    );
    assert_eq!(state.read().sheet().map(|s| s.pass().bytes()), Some(0));
    let fx = press(state, &view, Press::Cancel);
    assert!(fx.outs.is_empty(), "Cancel waits for the answer");
    assert!(state.read().sheet().is_some_and(|s| s.busy()));
    seen(Seeds::update(state, answer, &cx))
}

/// Invariant: While the scanner's add of a loaded key's passphrase key is out, a typed key, a stick arriving and Cancel leave the add alone (the stick empties the fields), and the add's answer still takes the made key into the wallet's slot.
/// Regression: A key, a stick or Cancel in that window dropped the sheet's ticket, so the add's answer was dropped with the made key loaded in the session and not in the slot.
/// Owner: app
#[test]
fn the_scanner_add_holds_the_sheet_until_its_answer() {
    let (view, loaded, wallet, wallet_key) = scanner_view();
    let mut state = State::new();
    let answer = scanner_add_out(&mut state, &view, loaded, wallet, wallet_key);
    let fx = press_around_the_add(&mut state, view, answer);
    assert!(
        fx.outs
            .iter()
            .any(|o| matches!(o, Out::WalletKey { n: 0, .. })),
        "the made key reaches the slot"
    );
    assert!(state.read().sheet().is_none());
}

/// Invariant: While the scanner's add of the camera's words is out, a typed key, a stick arriving and Cancel leave the add alone, and its answer still takes the made key into the wallet's slot.
/// Regression: A key, a stick or Cancel during the add of read words dropped its answer with the key added and not in the slot.
/// Owner: app
#[test]
fn the_scanner_add_of_read_words_holds_the_sheet_until_its_answer() {
    use faraday_kernel::session::Done as SessionDone;
    use faraday_kernel::shared::Done;
    let (view, _, wallet, _) = scanner_view();
    let seeds = test_seeds();
    let mut state = State::new();
    let mut open = opening(Source::Words(SecretText::of(seeds[0].words)));
    open.wallet = Some(wallet);
    let _ = seen(Seeds::update(&mut state, Msg::Open(open), &view.ctx()));
    let _ = press(&mut state, &view, Press::AddPass);
    let _ = pass::update(
        state
            .read_mut()
            .sheet
            .as_mut()
            .map(|s| &mut s.pass)
            .unwrap_or_else(|| unreachable!()),
        pass::Msg::Fill(SecretText::of("x")),
        &view.ctx(),
    );
    let fx = press(&mut state, &view, Press::WithPass);
    let (_, msg) = work(fx.jobs.into_iter().next().unwrap_or_else(|| unreachable!()));
    let mut fx = seen(Seeds::update(&mut state, msg, &view.ctx()));
    assert_eq!(fx.changes.len(), 1, "the add is sent");
    let (_, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let (answer, _) = reply(Done::Session(SessionDone::AddKey(Ok(
        faraday_kernel::KeyId::minted(9),
    ))));
    let fx = press_around_the_add(&mut state, view, answer);
    assert!(
        fx.outs
            .iter()
            .any(|o| matches!(o, Out::WalletKey { n: 0, .. }))
    );
}

/// Invariant: While Use loaded's add is out, a typed key, a stick arriving and Cancel leave the add alone, and its answer still takes the made key into the slot.
/// Regression: A key, a stick or Cancel during Use loaded's add dropped its answer with the key added and not in the slot.
/// Owner: app
#[test]
fn use_loaded_add_holds_the_sheet_until_its_answer() {
    let seeds = test_seeds();
    let view = ready().with_key(seeds[0]);
    let plain = view
        .ctx()
        .view
        .session
        .keys()
        .first()
        .map(|k| k.fingerprint)
        .unwrap_or(faraday_bip::keys::Fingerprint([0; 4]));
    let made = faraday_bip::keys::Fingerprint([1, 1, 1, 1]);
    let mut state = State::new();
    state.shape_mut().ticked.push(plain.0);
    let mut fx = use_loaded_adding(&mut state, &view, plain, made, "x");
    let (_, answer) = reply_passphrase(&mut fx, made, None);
    let fx = press_around_the_add(&mut state, view, answer);
    assert!(
        fx.outs
            .iter()
            .any(|o| matches!(o, Out::Took(f) if *f == made))
    );
}

/// Invariant: A lock that stops at the seal keeps the sheet and its add, and the session's refusal for the add it dropped frees the sheet: Cancel then closes it.
/// Regression: A lock stopped at the seal left the sheet waiting for an add that never answered, with Cancel and every key ignored.
/// Owner: app
#[test]
fn a_stopped_lock_leaves_the_sheet_to_the_sessions_refusal() {
    use crate::msg::Added;
    let (view, loaded, wallet, wallet_key) = scanner_view();
    let mut state = State::new();
    let _ = scanner_add_out(&mut state, &view, loaded, wallet, wallet_key);
    let ticket = state.read().sheet().and_then(|s| s.job).unwrap_or(0);
    let cx = view.ctx();
    let _ = Seeds::notice(&mut state, &Notice::Hide, &cx);
    let _ = Seeds::notice(&mut state, &Notice::LockStopped, &cx);
    let fx = press(&mut state, &view, Press::Cancel);
    assert!(fx.outs.is_empty(), "the add is still owed an answer");
    let refused = Msg::Added {
        ticket,
        wallet,
        n: 0,
        done: Added::Refused(crate::state::Taken::Other),
    };
    let _ = seen(Seeds::update(&mut state, refused, &cx));
    let fx = press(&mut state, &view, Press::Cancel);
    assert!(fx.outs.iter().any(|o| matches!(o, Out::Closed)));
}

/// Invariant: The scanner's add answered after its sheet is gone takes nothing and closes no other sheet.
/// Regression: A late answer of the scanner's add closed the next sheet and put a key in the slot for a sheet that never asked.
/// Owner: app
#[test]
fn a_late_scanner_add_answer_is_dropped() {
    let (view, loaded, wallet, wallet_key) = scanner_view();
    let mut state = State::new();
    let late = scanner_add_out(&mut state, &view, loaded, wallet, wallet_key);
    // The page is left and the sheet opens again.
    let _ = Seeds::notice(&mut state, &Notice::Left, &view.ctx());
    let mut open = opening(Source::Loaded(loaded));
    open.wallet = Some(wallet);
    let _ = seen(Seeds::update(&mut state, Msg::Open(open), &view.ctx()));
    let fx = seen(Seeds::update(&mut state, late, &view.ctx()));
    assert!(fx.outs.is_empty(), "the late answer takes nothing");
    assert!(state.read().sheet().is_some(), "the new sheet stays open");
}

/// Invariant: A sheet's Skip, Cancel and Xor close it and tell the screen that asked; Xor hands over the words.
/// Regression: Not this one left the sheet and its words open, or Seed XOR lost the words.
/// Owner: app
#[test]
fn skip_cancel_and_xor_close_the_sheet() {
    let view = ready();
    let mut state = State::new();
    let _ = open_words(&mut state, &view, &test_words("bacon"));
    let fx = press(&mut state, &view, Press::Skip);
    assert!(state.read().sheet().is_none());
    assert!(fx.outs.iter().any(|o| matches!(o, Out::Skipped)));
    let _ = open_words(&mut state, &view, &test_words("bacon"));
    let fx = press(&mut state, &view, Press::Xor);
    assert!(state.read().sheet().is_none());
    assert!(
        fx.outs
            .iter()
            .any(|o| matches!(o, Out::Xor(w) if w.as_str() == test_words("bacon")))
    );
    let _ = open_words(&mut state, &view, &test_words("bacon"));
    let fx = press(&mut state, &view, Press::Cancel);
    assert!(fx.outs.iter().any(|o| matches!(o, Out::Closed)));
}

/// The sheet open with its Scan pressed, as a person starts the sweep's scanner.
fn scanning(view: &TestView) -> State {
    let mut state = State::new();
    let _ = press(&mut state, view, Press::SweepOpen);
    let fx = press(&mut state, view, Press::SweepScan);
    assert!(matches!(fx.outs.as_slice(), [Out::Scan(ScanFor::Sweep)]));
    state
}

fn code(state: &mut State, view: &TestView, text: &str) -> faraday_app_test::Seen<Msg, Out> {
    let cx = view.ctx();
    seen(Seeds::update(
        state,
        Msg::Code(Scanned::Sweep, Bytes::new(text.as_bytes().to_vec())),
        &cx,
    ))
}

/// Invariant: The Sweep sheet's Scan asks the scan for a private key to sweep, a WIF it reads is the sheet's key and ends the ask, and the key is gone after Done and after a lock.
/// Regression: Nothing sent the Sweep ask, so a WIF could not be scanned into the sweep, or the scanned key stayed after Done or a lock.
/// Owner: app
#[test]
fn a_scanned_wif_is_swept_and_gone_after_done_and_a_lock() {
    let view = ready();
    let w = wif(1, NetworkKind::Main);
    let mut state = scanning(&view);
    let fx = code(&mut state, &view, &w);
    // The seeds turn no camera: the scan that read the key turned its own off.
    assert!(fx.outs.is_empty());
    assert!(state.sweep().sheet().is_some_and(|s| s.has_key()));
    let _ = press(&mut state, &view, Press::SweepDone);
    assert!(state.sweep().sheet().is_none());
    let mut state = scanning(&view);
    let _ = code(&mut state, &view, &w);
    assert!(state.holds().typed);
    state.at_lock();
    assert!(state.sweep().sheet().is_none());
    assert!(!state.holds().typed);
}

/// Invariant: A scanned private key is refused as a pasted one is: a text that is no WIF, a mainnet key on a test network and a test network's key on Mainnet each name why, the sheet takes no key and its Scan asks again, and a stick in the way refuses a key.
/// Regression: The sweep's scanner took a key of the wrong network or a malformed text, or took one with a stick attached.
/// Owner: app
#[test]
fn a_scanned_key_is_refused_for_each_reason_and_scan_asks_again() {
    let view = ready();
    let mut state = scanning(&view);
    let fx = code(&mut state, &view, "notAKey123");
    assert_eq!(fx.notes.len(), 1);
    assert!(fx.outs.is_empty());
    let fx = code(&mut state, &view, &wif(1, NetworkKind::Test));
    assert_eq!(fx.notes.len(), 1);
    assert!(fx.outs.is_empty());
    assert!(
        state
            .sweep()
            .sheet()
            .is_some_and(|s| !s.has_key() && s.scanning())
    );
    let test = TestView::device_on(Network::Testnet);
    let mut on_test = scanning(&test);
    let fx = code(&mut on_test, &test, &wif(1, NetworkKind::Main));
    assert_eq!(fx.notes.len(), 1);
    assert!(on_test.sweep().sheet().is_some_and(|s| !s.has_key()));
    let with = ready().with_sticks(vec![a_stick()]);
    let mut stuck = scanning(&with);
    let fx = code(&mut stuck, &with, &wif(1, NetworkKind::Main));
    assert_eq!(fx.notes.len(), 1);
    assert!(stuck.sweep().sheet().is_some_and(|s| !s.has_key()));
}

/// Invariant: A code the sweep's scanner answers after its sheet closed or after the key it asked for was taken is dropped: no key is taken and nothing is said.
/// Regression: A late scan answer opened or fed the Sweep sheet that no longer asked for it.
/// Owner: app
#[test]
fn a_late_sweep_scan_answer_is_dropped() {
    let view = ready();
    let w = wif(1, NetworkKind::Main);
    let mut state = State::new();
    let fx = code(&mut state, &view, &w);
    assert!(fx.notes.is_empty() && fx.outs.is_empty());
    assert!(state.sweep().sheet().is_none());
    let mut state = scanning(&view);
    let _ = code(&mut state, &view, &w);
    let fx = code(&mut state, &view, &wif(2, NetworkKind::Main));
    assert!(fx.notes.is_empty() && fx.outs.is_empty());
}

/// Invariant: Practice takes no private key from Home's Scan either: a WIF scanned there opens no sheet and is named as refused.
/// Regression: Home's Scan opened the Sweep sheet on a key in Practice, an online computer.
/// Owner: app
#[test]
fn practice_takes_no_scanned_private_key() {
    let demo = TestView::demo();
    let mut state = State::new();
    let cx = demo.ctx();
    let fx = seen(Seeds::update(
        &mut state,
        Msg::Code(
            Scanned::Home,
            Bytes::new(wif(1, NetworkKind::Test).into_bytes()),
        ),
        &cx,
    ));
    assert_eq!(fx.notes.len(), 1);
    assert!(state.sweep().sheet().is_none());
}

/// Invariant: A code on the sweep's scanner that is no PSBT, once the key is in, is named, opens no review, and the sheet's Scan asks again.
/// Regression: The sweep took a code that is no PSBT for a review, or left the sheet unable to scan again.
/// Owner: app
#[test]
fn a_code_that_is_no_psbt_is_named_and_scan_asks_again() {
    let view = ready();
    let mut state = scanning(&view);
    let _ = code(&mut state, &view, &wif(1, NetworkKind::Main));
    let _ = press(&mut state, &view, Press::SweepScan);
    let fx = code(&mut state, &view, "hello");
    assert_eq!(fx.notes.len(), 1);
    assert!(fx.outs.is_empty());
    assert!(
        state
            .sweep()
            .sheet()
            .is_some_and(|s| s.review().is_none() && s.scanning())
    );
}

/// The message through `route`, as the area passes it to the sheet.
fn routed(state: &mut State, view: &TestView, msg: Msg) {
    let cx = view.ctx();
    let _ = seen(faraday_kernel::route::<Seeds>(state, msg, &cx));
}

/// Invariant: A key typed into the Sweep sheet before a scan is gone once the scanned key is taken: nothing a person can press brings it back, and Enter keeps the scanned key.
/// Regression: The sheet kept the typed key after a scanned one was taken, and Enter swapped it in for the scanned key.
/// Owner: app
#[test]
fn a_key_typed_before_a_scan_is_gone_once_the_scanned_key_is_taken() {
    let view = ready();
    let (typed, scanned) = (wif(1, NetworkKind::Main), wif(2, NetworkKind::Main));
    let mut only = State::new();
    sweep_with(&mut only, &view, &scanned);
    let want = only
        .sweep()
        .sheet()
        .and_then(|s| s.name().map(str::to_owned));
    assert!(want.is_some());
    let mut state = State::new();
    routed(&mut state, &view, Msg::Press(Press::SweepOpen));
    for c in typed.chars() {
        routed(&mut state, &view, Msg::Key(Key::Char(c)));
    }
    routed(&mut state, &view, Msg::Press(Press::SweepScan));
    routed(
        &mut state,
        &view,
        Msg::Code(Scanned::Sweep, Bytes::new(scanned.into_bytes())),
    );
    let sheet = || state_sheet(&state);
    assert_eq!(sheet().0, want);
    assert_eq!(sheet().1, 0);
    assert!(!sheet().2);
    routed(&mut state, &view, Msg::Key(Key::Enter));
    routed(&mut state, &view, Msg::Press(Press::SweepUse));
    assert_eq!(state_sheet(&state).0, want);
    assert_eq!(state_sheet(&state).1, 0);
}

/// The open sheet's key name, typed count and typing flag.
fn state_sheet(state: &State) -> (Option<String>, usize, bool) {
    state.sweep().sheet().map_or((None, 0, false), |s| {
        (s.name().map(str::to_owned), s.typed_count(), s.typing())
    })
}

/// What a seed Spend from a backup's scanner read comes to, its fingerprint worked out and every
/// key it asks for added: what went up.
fn spend_scan(state: &mut State, view: &TestView, msg: Msg) -> Vec<Out> {
    use faraday_kernel::session::{Change, Done as SessionDone};
    use faraday_kernel::shared::{AnyChange, Done};
    let mut outs = Vec::new();
    let mut left = std::collections::VecDeque::from([msg]);
    while let Some(msg) = left.pop_front() {
        let fx = seen(Seeds::update(state, msg, &view.ctx()));
        outs.extend(fx.outs);
        left.extend(fx.thens);
        left.extend(fx.jobs.into_iter().map(|job| work(job).1));
        for change in fx.changes {
            let (request, reply) = faraday_app_test::changed(change);
            let AnyChange::Session(Change::AddKey(_)) = request else {
                panic!("the seed read is added as a key");
            };
            let added = SessionDone::AddKey(Ok(faraday_kernel::KeyId::minted(9)));
            left.push_back(reply(Done::Session(added)).0);
        }
    }
    outs
}

/// Invariant: A seed Spend from a backup's scanner reads with no description open asks on the sheet how it loads, and its plain choice adds it and tells the tab; with the described wallet open, one of its missing keys loads at once, and a seed that is none of them waits on the sheet for its passphrase; what is no seed opens no sheet and is said to the tab.
/// Regression: The seed was added and Home was shown in place of the tab, or a seed of another wallet loaded with nothing said.
/// Owner: app
#[test]
fn a_seed_the_spend_tab_reads_loads_as_its_wallet_asks() {
    let seeds = test_seeds();
    let read = |wallet, words: &str| Msg::SpendSeed(wallet, Bytes::new(words.as_bytes().to_vec()));
    let tells = |outs: &[Out]| {
        outs.iter()
            .any(|o| matches!(o, Out::Came(_) | Out::WalletKey { .. }))
    };

    let view = ready();
    let mut state = State::new();
    let outs = spend_scan(&mut state, &view, read(None, seeds[0].words));
    assert!(!tells(&outs));
    assert!(state.read().sheet().is_some());
    let outs = spend_scan(&mut state, &view, Press::Plain.into());
    assert!(tells(&outs));
    assert!(state.read().sheet().is_none());

    let outs = spend_scan(&mut state, &view, read(None, "no seed at all"));
    assert!(matches!(outs.as_slice(), [Out::NotASeed]));
    assert!(state.read().sheet().is_none());

    let (view, _, wallet, _) = scanner_view();
    let mut state = State::new();
    let outs = spend_scan(&mut state, &view, read(Some(wallet), seeds[1].words));
    assert!(tells(&outs), "the wallet's missing key loads at once");
    assert!(state.read().sheet().is_none());
    let outs = spend_scan(&mut state, &view, read(Some(wallet), seeds[2].words));
    assert!(!tells(&outs));
    assert!(state.read().sheet().is_some(), "its passphrase is asked");
}

/// Invariant: A missing key of the wallet scanned with a passphrase carried from a Krux note opens the passphrase sheet, which does not say the seed is none of the wallet's keys; a seed that is none of them says so.
/// Regression: The sheet said "is not one of {wallet}'s keys" of the wallet's own missing key.
/// Owner: app
#[test]
fn a_carried_passphrase_does_not_deny_the_wallets_own_key() {
    let seeds = test_seeds();
    let view = TestView::demo()
        .with_selftest_passed()
        .with_loaded_wallet(faraday_testkit::kits()[0].clone());
    let cx = view.ctx();
    let wallet = &cx.view.session.wallets()[0];
    let other = "abandon ".repeat(11) + "about";
    for (words, denied) in [(seeds[1].words, false), (other.as_str(), true)] {
        let mut state = State::new();
        let _ = Seeds::update(&mut state, Msg::Carry(SecretText::of("note")), &cx);
        let code = Bytes::new(words.as_bytes().to_vec());
        let _ = Seeds::update(&mut state, Msg::Code(Scanned::Wallet(wallet.id), code), &cx);
        let plain = state
            .read()
            .sheet()
            .and_then(|s| s.plain())
            .expect("the sheet");
        let says = crate::words::not_a_key(plain, &wallet.name);
        let said = faraday_app_test::with_show(|show| {
            let model = <Seeds as Present>::present(&state, &cx.view, show);
            let sheet = model.sheet.expect("the sheet is drawn").sheet;
            sheet.body.0.iter().any(|b| match b {
                faraday_organisms::content::Block::Heading(h) => h.as_str() == says.as_str(),
                _ => false,
            })
        });
        assert_eq!(said, denied);
    }
}

/// Invariant: What a wallet's key scanner reads: a missing key goes to the session with no sheet, and the scanner goes on while a spend still wants another, and ends with the last; a key already here, and words that are no seed, are said and the scanner goes on; a seed of no key of the wallet opens the passphrase sheet and ends it.
/// Regression: The scanner closed after the first of two missing keys, asked a passphrase for a key of the wallet, or took any seed as one of them.
/// Owner: app
#[test]
fn a_wallets_key_scanner_loads_its_missing_keys_and_goes_on_while_one_is_wanted() {
    use faraday_kernel::session::{Change, Done as SessionDone};
    use faraday_kernel::shared::{AnyChange, Done};
    let seeds = test_seeds();
    let shared = || {
        let mut kits = faraday_testkit::kits_on(Network::Mainnet).into_iter();
        kits.find(|k| k.id == "vault-nested").expect("a 2 of 3")
    };
    let view = |held: usize| {
        let view = TestView::device().with_selftest_passed();
        let view = seeds[..held].iter().fold(view, |v, s| v.with_key(*s));
        view.with_loaded_wallet(shared())
    };
    let goes_on =
        |fx: &faraday_app_test::Seen<Msg, Out>| fx.outs.iter().any(|o| matches!(o, Out::ScanOn(_)));
    let read = |state: &mut State, view: &TestView, words: &str| {
        let wallet = view.ctx().view.session.wallets()[0].id;
        let code = Bytes::new(words.as_bytes().to_vec());
        seen(Seeds::update(
            state,
            Msg::Code(Scanned::Wallet(wallet), code),
            &view.ctx(),
        ))
    };
    for (held, on) in [(0, true), (1, false)] {
        let mut state = State::new();
        let mut fx = read(&mut state, &view(held), seeds[held].words);
        assert!(state.read().sheet().is_none(), "no passphrase is asked");
        let (request, reply) = faraday_app_test::changed(fx.changes.remove(0));
        assert!(matches!(
            request,
            AnyChange::Session(Change::AddKey(add)) if add.passphrase.is_none()
        ));
        let after = view(held + 1);
        let key = after.ctx().view.session.key_ids().last().copied();
        let key = key.expect("a key is loaded");
        let (answer, _) = reply(Done::Session(SessionDone::AddKey(Ok(key))));
        let fx = seen(Seeds::update(&mut state, answer, &after.ctx()));
        assert_eq!(goes_on(&fx), on, "{held} here before");
        assert_eq!(fx.notes.len(), 1, "it says which key came");
    }
    for words in [seeds[0].words, "these are no seed words at all"] {
        let mut state = State::new();
        let fx = read(&mut state, &view(1), words);
        assert!(fx.changes.is_empty() && state.read().sheet().is_none());
        assert!(goes_on(&fx) && fx.notes.len() == 1, "{words}");
    }
    let mut state = State::new();
    let fx = {
        let other = "abandon ".repeat(11) + "about";
        read(&mut state, &view(1), &other)
    };
    assert!(fx.changes.is_empty() && !goes_on(&fx));
    assert!(state.read().sheet().is_some_and(|s| s.wallet().is_some()));
}
