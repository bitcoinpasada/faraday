//! Seeds to a wallet and Sweep: the slots and the shape of the wallet the seeds make, what the
//! wallet lacks and in which order, how a seed read asks for its passphrase and what it loads,
//! what a private key sweeps and what a lock wipes.

use faraday_app_test::{TestView, seen, test_compute, work};
use faraday_bip::bitcoin::{self, NetworkKind};
use faraday_bip::keys::Network;
use faraday_kernel::{AtLock, Feature, Notice, ScanFor, route};
use faraday_keys::{Keys, Spec};
use faraday_pass_field as pass;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_present::Present;
use faraday_testkit::{test_seeds, test_words};
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::kind::{NewKind, normal_path};
use crate::msg::Scanned;
use crate::read::{ForSpendBackup, Opening, Problem as ReadProblem, Source};
use crate::shape::{Focus, Shape, cosigner_key, default_m};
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
    seen(route::<Seeds>(
        state,
        Msg::Open(opening(Source::Words(SecretText::of(words)))),
        &cx,
    ))
}

fn press(state: &mut State, view: &TestView, p: Press) -> faraday_app_test::Seen<Msg, Out> {
    let cx = view.ctx();
    seen(route::<Seeds>(state, Msg::Press(p), &cx))
}

/// Both passphrase fields of the open sheet filled with `text`.
fn fill(state: &mut State, view: &TestView, text: &str) {
    let sheet = state.read_mut().sheet.as_mut().expect("the sheet is open");
    let _ = pass::update(
        &mut sheet.pass,
        pass::Msg::Fill(SecretText::of(text)),
        &view.ctx(),
    );
}

fn type_into(state: &mut State, view: &TestView, text: &str) {
    let cx = view.ctx();
    for c in text.chars() {
        let _ = route::<Seeds>(state, Msg::Key(Key::Char(c)), &cx);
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
    seen(route::<Seeds>(state, msg, &cx))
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

/// Invariant: A wallet has at most fifteen keys and never fewer than the seeds held, signatures needed stay from one to the number of keys, are a majority until the person chooses and are then kept, and MuSig2 asks every key.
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
    // One chosen by the person is kept as keys are added.
    s.set_m(1);
    s.set_n(5);
    assert_eq!(s.m(), 1);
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

/// Invariant: Fewer keys in a wallet of a fixed kind lets go of empty slots before a cosigner's key that was typed.
/// Regression: The last box goes whatever it holds, so a slider moved down and up again loses a key typed.
/// Owner: app
#[test]
fn fewer_keys_drop_empty_slots_before_a_typed_key() {
    let mut s = Shape::default();
    s.fix(NewKind::Multi);
    s.set_n(4);
    s.focus = Some(Focus::Cosigner(3));
    assert!(s.typed('x'));
    s.set_n(2);
    let boxes: Vec<&str> = s.cosigners().iter().map(Text::as_str).collect();
    assert_eq!(boxes, ["", "x"]);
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

/// Invariant: A derivation path reads the same with any of the three marks of a hardened step, with or without `m/` and white space, and a step that is no number below 2^31 is refused.
/// Regression: A mark is read as an unhardened step, or a step past the range wraps to another, so keys are taken at a path the person did not type.
/// Owner: app
#[test]
fn a_typed_path_reads_in_each_form_and_refuses_what_is_no_step() {
    let want = Some(Text::of("m/48'/0'/0'/2"));
    for text in ["m/48'/0'/0'/2", "48h/0H/0'/2", " M / 48' / 0h/0'/2/ "] {
        assert!(normal_path(text) == want, "{text}");
    }
    for text in ["m/2147483648", "m/x", "m/-1", "m/1''", "m/'"] {
        assert!(normal_path(text).is_none(), "{text}");
    }
}

/// Invariant: What the wallet lacks is said in one order: the path, then no seed, then each cosigner's box in turn, then a key of the other network, then the count.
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
    fill(&mut state, &view, "ab");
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
    fill(&mut state, &view, "a");
    let fx = press(&mut state, &view, Press::WithPass);
    let (_, msg) = work(fx.jobs.into_iter().next().unwrap_or_else(|| unreachable!()));
    type_into(&mut state, &view, "b");
    let out = seen(route::<Seeds>(&mut state, msg, &cx));
    assert!(
        out.outs.is_empty(),
        "nothing loads for the pair that was hashed"
    );
    assert!(state.read().sheet().is_some_and(|s| s.with().is_none()));
}

/// Invariant: The answer of a job another sheet started loads nothing, and the open sheet still takes the answer of its own.
/// Regression: The sheet takes any answer while it waits, so the key worked out for a closed sheet's words loads as the open one's.
/// Owner: app
#[test]
fn a_stale_answer_loads_nothing() {
    let view = ready();
    let mut state = State::new();
    let _ = open_words(&mut state, &view, &test_words("bacon"));
    let mut fx = press(&mut state, &view, Press::Plain);
    let (_, stale) = work(fx.jobs.remove(0));
    let _ = press(&mut state, &view, Press::Cancel);
    let _ = open_words(&mut state, &view, &test_words("zebra"));
    let own = press(&mut state, &view, Press::Plain);
    let out = seen(route::<Seeds>(&mut state, stale, &view.ctx()));
    assert!(out.outs.is_empty());
    let out = finish_job(&mut state, &view, own);
    assert!(
        out.outs.iter().any(
            |o| matches!(o, Out::Typed { words, .. } if words.as_str() == test_words("zebra"))
        )
    );
}

/// The time told to the sheet at `now_ms`, as the runtime tells it once a second.
fn time_at(state: &mut State, now_ms: u64) -> faraday_app_test::Seen<Msg, Out> {
    let view = ready().with_now(now_ms);
    seen(Seeds::notice(
        state,
        &Notice::Facts(faraday_kernel::FactsChanged::Time),
        &view.ctx(),
    ))
}

/// Invariant: Once typing has paused, the key the passphrase typed twice alike makes is worked out and shown before the person chooses: not while typing goes on, not for a passphrase typed once, once for each pair, and a choice pressed meanwhile does not wait for it.
/// Regression: Nothing told the sheet that typing had paused, so a mistyped passphrase showed no fingerprint to check before its key was used.
/// Owner: app
#[test]
fn the_passphrases_key_is_shown_once_typing_pauses() {
    let at = |ms| ready().with_now(ms);
    let mut state = State::new();
    let _ = open_words(&mut state, &at(0), &test_words("bacon"));
    let _ = press(&mut state, &at(0), Press::AddPass);
    type_into(&mut state, &at(1_000), "ab");
    assert!(time_at(&mut state, 5_000).jobs.is_empty(), "typed once");
    let _ = route::<Seeds>(&mut state, Msg::Key(Key::Tab), &at(5_000).ctx());
    type_into(&mut state, &at(6_000), "ab");
    assert!(time_at(&mut state, 6_300).jobs.is_empty(), "still typing");
    let fx = time_at(&mut state, 7_000);
    let _ = finish_job(&mut state, &at(7_000), fx);
    let shown = state.read().sheet().and_then(|s| s.with());
    let words = test_words("bacon");
    let made = faraday_keys::identity::fingerprint_of_words(test_compute(), &words, "ab").ok();
    assert!(shown.is_some() && shown == made, "the pair's own key");
    assert!(
        time_at(&mut state, 8_000).jobs.is_empty(),
        "worked out once"
    );

    // Changed to another pair, then chosen while its key is being worked out.
    type_into(&mut state, &at(9_000), "c");
    assert!(state.read().sheet().is_some_and(|s| s.with().is_none()));
    let _ = route::<Seeds>(&mut state, Msg::Key(Key::Tab), &at(9_000).ctx());
    type_into(&mut state, &at(9_000), "c");
    let mut out = time_at(&mut state, 10_000);
    let (_, late) = work(out.jobs.remove(0));
    let fx = press(&mut state, &at(10_000), Press::WithPass);
    assert_eq!(fx.jobs.len(), 1, "the choice goes on");
    let _ = route::<Seeds>(&mut state, late, &at(10_000).ctx());
    let fx = finish_job(&mut state, &at(10_000), fx);
    assert!(fx.outs.iter().any(|o| matches!(
        o,
        Out::Typed { passphrase, .. } if passphrase.as_str() == "abc"
    )));
}

/// Invariant: A stick arriving drops the key being worked out for the passphrase typed, and a passphrase carried to the next seed read.
/// Regression: The key of a passphrase the stick emptied loads when its job answers, or a carried passphrase fills the next seed's fields after a stick came and went (main e867840c5).
/// Owner: app
#[test]
fn a_stick_arriving_drops_the_passphrases_work_and_a_carried_one() {
    let with = ready().with_sticks(vec![a_stick()]);
    let mut state = State::new();
    let _ = open_words(&mut state, &ready(), &test_words("bacon"));
    let _ = press(&mut state, &ready(), Press::AddPass);
    fill(&mut state, &ready(), "ab");
    let mut fx = press(&mut state, &ready(), Press::WithPass);
    let (_, answer) = work(fx.jobs.remove(0));
    let _ = Seeds::notice(
        &mut state,
        &Notice::Facts(faraday_kernel::FactsChanged::Sticks),
        &with.ctx(),
    );
    let fx = seen(route::<Seeds>(&mut state, answer, &with.ctx()));
    assert!(fx.outs.is_empty());
    assert!(state.read().sheet().is_some_and(|s| !s.busy()));

    let mut state = State::new();
    let carry = Msg::Carry(SecretText::of("carried"));
    let _ = route::<Seeds>(&mut state, carry, &ready().ctx());
    AtLock::stick_arrived(&mut state);
    let _ = open_words(&mut state, &ready(), &test_words("bacon"));
    assert!(state.read().sheet().is_some_and(|s| !s.adding()));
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

/// Invariant: A private key typed into the sweep is refused, saying why, when it is no WIF, of the other kind of network, typed before the self-test has passed or with a stick in; a refusal holds no key and leaves nothing typed.
/// Regression: A refused private key stays typed in the field, a key of the other network is taken, or the sheet's key store is told of the stick alone, so a key is taken before the self-test has passed.
/// Owner: app
#[test]
fn a_typed_key_refused_for_any_reason_is_lost_and_none_is_held() {
    let main = wif(1, NetworkKind::Main);
    let on_test = TestView::device_on(Network::Testnet).with_selftest_passed();
    let with_stick = ready().with_sticks(vec![a_stick()]);
    let stick = SweepProblem::Stick(with_stick.ctx().view.facts.medium);
    for (view, text, why) in [
        (ready(), "notAKey123".to_owned(), SweepProblem::NotAKey),
        (ready(), wif(1, NetworkKind::Test), SweepProblem::TestKey),
        (
            on_test,
            main.clone(),
            SweepProblem::MainnetKey(Network::Testnet),
        ),
        (TestView::device(), main.clone(), SweepProblem::SelfTest),
        (with_stick, main.clone(), stick),
    ] {
        let mut state = State::new();
        sweep_with(&mut state, &view, &text);
        let sheet = state.sweep().sheet().expect("the sheet stays");
        assert_eq!(sheet.problem(), Some(&why));
        assert!(sheet.typed_count() == 0 && !sheet.has_key());
    }
    let mut state = State::new();
    sweep_with(&mut state, &ready(), &main);
    assert!(state.sweep().sheet().is_some_and(|s| s.has_key()));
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

/// Invariant: A private key read on a scanner that takes a seed or a public code is refused with a note, and no sheet opens; Home's Scan opens Sweep on it.
/// Regression: A private key scanned for a key slot opens the seed sheet or the sweep, or is dropped with nothing said.
/// Owner: app
#[test]
fn a_private_key_is_swept_only_from_home_or_the_sweep_scanner() {
    let view = ready();
    let w = wif(1, NetworkKind::Main);
    let read = |on| {
        let mut state = State::new();
        let msg = Msg::Code(on, Bytes::new(w.clone().into_bytes()));
        let fx = seen(route::<Seeds>(&mut state, msg, &view.ctx()));
        assert!(state.read().sheet().is_none() && fx.outs.is_empty());
        (
            state.sweep().sheet().is_some_and(|s| s.has_key()),
            fx.notes.len(),
        )
    };
    for on in [Scanned::Slot(0), Scanned::AddKey, Scanned::Other] {
        assert_eq!(read(on), (false, 1));
    }
    assert_eq!(read(Scanned::Home), (true, 0));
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

/// The Sweep sheet with test key 1 in and `bytes` read on its scanner.
fn reviewing(view: &TestView, bytes: Vec<u8>) -> State {
    let mut state = State::new();
    sweep_with(&mut state, view, &wif(1, NetworkKind::Main));
    let _ = press(&mut state, view, Press::SweepScan);
    let msg = Msg::Code(Scanned::Sweep, Bytes::new(bytes));
    let _ = route::<Seeds>(&mut state, msg, &view.ctx());
    state
}

/// The PSBT that sweeps test key 1 to `to`.
fn psbt_of_key_1(view: &TestView, to: &str) -> Vec<u8> {
    let mut state = State::new();
    sweep_with(&mut state, view, &wif(1, NetworkKind::Main));
    sweep_psbt(&state, to)
}

/// The files `fx` puts in the Outbox.
fn outbox(fx: faraday_app_test::Seen<Msg, Out>) -> Vec<(String, Vec<u8>)> {
    use faraday_kernel::session::Change;
    use faraday_kernel::shared::AnyChange;
    let file = |change| match faraday_app_test::changed(change).0 {
        AnyChange::Session(Change::PutOutbox(p)) => {
            (p.name.as_str().to_owned(), p.bytes.expose().to_vec())
        }
        _ => panic!("the sweep changes nothing but the Outbox"),
    };
    fx.changes.into_iter().map(file).collect()
}

/// Invariant: The sweep's review shows the amount swept, the fee and where it goes before the hold signs, and the hold puts in the Outbox the signed PSBT and the finished transaction, which pays what the review showed.
/// Regression: The review reads the amounts from another place than the transaction signed, or the hold writes the PSBT as it was read.
/// Owner: app
#[test]
fn the_review_shows_amount_fee_and_destination_and_the_hold_signs() {
    let view = ready();
    let to = account_to_address();
    let mut state = reviewing(&view, psbt_of_key_1(&view, &to));
    let review = state.sweep().sheet().and_then(|s| s.review());
    let review = review.expect("the review");
    assert_eq!(review.from, (1, 100_000));
    assert_eq!(review.outputs.len(), 1);
    assert_eq!(review.outputs[0].amount.as_str(), "0.00099000");
    assert_eq!(review.outputs[0].address.as_str(), to);
    assert!(review.outputs[0].wallet.is_none());
    assert_eq!(review.fee.as_ref().map(Text::as_str), Some("0.00001000"));
    let files = outbox(press(&mut state, &view, Press::SweepHold));
    let [(_, psbt), (_, hex)] = files.as_slice() else {
        panic!("a PSBT and a transaction");
    };
    let psbt = faraday_psbt::Psbt::parse_bytes(test_compute(), psbt).expect("a PSBT");
    assert!(!psbt.inner().inputs[0].partial_sigs.is_empty());
    let hex = std::str::from_utf8(hex).expect("hex");
    let tx: bitcoin::Transaction =
        bitcoin::consensus::encode::deserialize_hex(hex).expect("a transaction");
    assert!(!tx.input[0].witness.is_empty());
    assert_eq!(tx.output, psbt.inner().unsigned_tx.output);
    assert_eq!(tx.output[0].value.to_sat(), 99_000);
}

/// Invariant: The review names the loaded wallet an output pays, with the address's place in it.
/// Regression: An output to the person's own wallet is flagged as none of theirs, or a stranger's as the wallet's.
/// Owner: app
#[test]
fn the_review_names_the_loaded_wallet_an_output_pays() {
    let kit = faraday_testkit::kits_on(Network::Mainnet).remove(0);
    let view = ready().with_loaded_wallet(kit);
    let (name, to) = {
        let cx = view.ctx();
        let wallet = &cx.view.session.wallets()[0];
        let to = wallet
            .policy
            .address_at(test_compute(), Network::Mainnet, true, 3)
            .expect("an address");
        (wallet.name.clone(), to.to_string())
    };
    for (to, whose) in [(to, Some((name, true, 3))), (account_to_address(), None)] {
        let state = reviewing(&view, psbt_of_key_1(&view, &to));
        let review = state.sweep().sheet().and_then(|s| s.review());
        assert!(review.expect("the review").outputs[0].wallet == whose);
    }
}

/// Invariant: A version 2 PSBT is answered with a version 2 PSBT that holds the signature.
/// Regression: The sweep writes the version 0 form it signed, which the wallet that sent version 2 does not read.
/// Owner: app
#[test]
fn a_version_2_psbt_is_answered_in_version_2() {
    let view = ready();
    let plain = psbt_of_key_1(&view, &account_to_address());
    let v0 = faraday_psbt::Psbt::parse_bytes(test_compute(), &plain).expect("a PSBT");
    let v2 = faraday_psbt::v2::PsbtV2::from_v0(test_compute(), &v0);
    let mut state = reviewing(&view, v2.to_bytes());
    let files = outbox(press(&mut state, &view, Press::SweepHold));
    let signed = faraday_psbt::v2::PsbtV2::parse_bytes(test_compute(), &files[0].1);
    let signed = signed.expect("version 2").to_v0(test_compute());
    let signed = signed.expect("a PSBT");
    assert!(!signed.inner().inputs[0].partial_sigs.is_empty());
}

/// Invariant: A PSBT with a danger no hold signs past is reviewed with the danger and signs nothing.
/// Regression: Only a block stops the hold, so a signature that lets anyone change where the coins go is made.
/// Owner: app
#[test]
fn a_danger_no_hold_signs_past_signs_nothing() {
    let view = ready();
    let plain = psbt_of_key_1(&view, &account_to_address());
    let mut psbt = faraday_psbt::Psbt::parse_bytes(test_compute(), &plain).expect("a PSBT");
    psbt.inner_mut().inputs[0].sighash_type = Some(bitcoin::EcdsaSighashType::None.into());
    let mut state = reviewing(&view, psbt.to_bytes());
    let stop = state
        .sweep()
        .sheet()
        .and_then(|s| s.review())
        .map(|r| r.stop);
    assert!(matches!(stop, Some(Some(crate::sweep::Stop::Warning(_)))));
    let fx = seen(sweep_sign(&mut state, &view.ctx()));
    assert!(fx.changes.is_empty());
    assert!(state.sweep().sheet().is_some_and(|s| s.signed().is_none()));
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
    let _ = seen(route::<Seeds>(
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
        let _ = seen(route::<Seeds>(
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
    // Version 2.
    assert!(!reviewed(PSBT_SILENT.as_bytes().to_vec()));
}

/// Invariant: A Sweep sheet whose page was left keeps its key and takes no press and no code its scan still owed; it is up again, as it was, with its page.
/// Regression: A press or a late scan acts on a sheet that is not on the screen, or a page left loses the sweep under way.
/// Owner: app
#[test]
fn a_sheet_left_takes_no_press_or_late_code_until_its_page_is_back() {
    let view = ready();
    let psbt = String::from_utf8(
        faraday_psbt::Psbt::parse_bytes(
            test_compute(),
            &psbt_of_key_1(&view, &account_to_address()),
        )
        .expect("a PSBT")
        .to_base64()
        .into_bytes(),
    )
    .expect("base64");
    let mut state = State::new();
    sweep_with(&mut state, &view, &wif(1, NetworkKind::Main));
    let _ = press(&mut state, &view, Press::SweepScan);
    let _ = route::<Seeds>(&mut state, Msg::SweepLeft, &view.ctx());
    assert!(state.sweep().up().is_none());
    let _ = code(&mut state, &view, &psbt);
    let fx = press(&mut state, &view, Press::SweepDone);
    assert!(fx.outs.is_empty());
    let _ = route::<Seeds>(&mut state, Msg::SweepBack, &view.ctx());
    let sheet = state.sweep().up().expect("the sheet is back");
    assert!(sheet.has_key() && sheet.review().is_none());
    // Its scan asks again as before.
    let _ = press(&mut state, &view, Press::SweepScan);
    let _ = code(&mut state, &view, &psbt);
    assert!(state.sweep().up().is_some_and(|s| s.review().is_some()));
}

/// Invariant: A lock leaves nothing held by this feature: the words of a seed read, the passphrase typed for it, a carried one, the key being swept and the slots.
/// Regression: The words of a seed read, a passphrase carried to the next seed, a swept private key or a slot stays in the app's state after a lock (main 1450b6c00).
/// Owner: app
#[test]
fn a_lock_leaves_nothing_held() {
    let view = ready();
    let mut state = State::new();
    sweep_with(&mut state, &view, &wif(1, NetworkKind::Main));
    let _ = open_words(&mut state, &view, &test_words("bacon"));
    let _ = press(&mut state, &view, Press::AddPass);
    type_into(&mut state, &view, "pw");
    let _ = route::<Seeds>(&mut state, Msg::Carry(SecretText::of("c")), &view.ctx());
    state.shape_mut().take(fp(1));
    assert!(state.holds().typed && state.holds().session);
    state.at_lock();
    let h = state.holds();
    assert!(!h.typed && !h.kept && !h.session);
    assert!(state.read().sheet().is_none() && state.read().carried.is_none());
    assert!(state.sweep().sheet().is_none());
    assert!(state.shape().keys().is_empty());
}

/// Invariant: Ticking a loaded key past the free slots of a fixed kind is refused; unticking one is not.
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

/// Invariant: Use ticked takes the ticked keys in order up to the first that asks for its passphrase, which waits on the sheet still ticked, with those after it.
/// Regression: A key is unticked before it is taken, or each key that asks opens its sheet over the last, so all but one are lost.
/// Owner: app
#[test]
fn use_ticked_stops_at_a_key_that_asks_and_keeps_its_tick() {
    let seeds = test_seeds();
    let view = ready()
        .with_key(seeds[0])
        .with_key(seeds[1])
        .with_passphrase_key(0, "x");
    let cx = view.ctx();
    let session = cx.view.session;
    let ids = session.key_ids();
    let keys: Vec<_> = ids
        .iter()
        .filter_map(|id| session.key(*id))
        .map(|k| k.fingerprint)
        .collect();
    let [first, second, with_pass] = keys.as_slice() else {
        panic!("three keys");
    };
    let mut state = State::new();
    for key in [with_pass, first, second] {
        let _ = press(&mut state, &view, Press::Piece(Piece::Tick(key.0)));
    }
    let fx = press(&mut state, &view, Press::Piece(Piece::UseTicked));
    assert!(matches!(fx.outs.as_slice(), [Out::Took(f)] if f == with_pass));
    assert_eq!(state.shape().keys(), [with_pass.0]);
    assert_eq!(state.shape().ticked(), [first.0, second.0]);
    let asked = state.read().sheet().and_then(|s| s.plain());
    assert_eq!(asked, Some(*first));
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
            new: with.then == faraday_kernel::session::PassphraseThen::Add,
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
    (with, seen(route::<Seeds>(state, msg, &cx)))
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
    fill(state, view, pass);
    let mut fx = press(state, view, Press::WithPass);
    let (_, fx) = answer_passphrase(state, view, &mut fx, made, None);
    fx
}

/// Invariant: Use loaded keeps its sheet busy from the press until the key is added, and takes only the answer for the passphrase last asked for and for the sheet that asked: a press during the add starts nothing, and a late answer of a sheet a lock closed closes no other sheet and takes no key.
/// Regression: Use loaded with "x" and then "y" put the key of "x" in the slot, or a locked sheet's late answer closed the next key's sheet and took its made key.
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
    let x = use_loaded_adding(&mut state, &view, plain, made_x, "x");
    assert_eq!(x.changes.len(), 1, "the add of x is sent");
    assert!(state.read().sheet().is_some_and(|s| s.busy()));
    let again = press(&mut state, &view, Press::WithPass);
    assert!(again.changes.is_empty() && again.outs.is_empty());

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
    let fx = seen(route::<Seeds>(&mut state, late_x, &view.ctx()));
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
        fill(&mut state, &view, "ab");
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
        let _ = seen(route::<Seeds>(&mut state, Msg::Open(open), &view.ctx()));
        let _ = press(&mut state, &view, Press::AddPass);
        fill(&mut state, &view, "x");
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
    let _ = seen(route::<Seeds>(state, Msg::Open(open), &view.ctx()));
    let _ = press(state, view, Press::AddPass);
    fill(state, view, "x");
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
        let fx = seen(route::<Seeds>(&mut state, answer, &view.ctx()));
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
        let fx = seen(route::<Seeds>(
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
    let _ = route::<Seeds>(state, Msg::Key(Key::Char('y')), &view.ctx());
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
    seen(route::<Seeds>(state, answer, &cx))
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
    let _ = seen(route::<Seeds>(&mut state, Msg::Open(open), &view.ctx()));
    let _ = press(&mut state, &view, Press::AddPass);
    fill(&mut state, &view, "x");
    let fx = press(&mut state, &view, Press::WithPass);
    let (_, msg) = work(fx.jobs.into_iter().next().unwrap_or_else(|| unreachable!()));
    let mut fx = seen(route::<Seeds>(&mut state, msg, &view.ctx()));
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

/// Invariant: The scanner's add answered after its sheet is gone takes nothing and closes no other sheet.
/// Regression: A late answer of the scanner's add closed the next sheet and put a key in the slot for a sheet that never asked.
/// Owner: app
#[test]
fn a_late_scanner_add_answer_is_dropped() {
    let (view, loaded, wallet, wallet_key) = scanner_view();
    let mut state = State::new();
    let late = scanner_add_out(&mut state, &view, loaded, wallet, wallet_key);
    // Another seed is read over it.
    let mut open = opening(Source::Loaded(loaded));
    open.wallet = Some(wallet);
    let _ = seen(route::<Seeds>(&mut state, Msg::Open(open), &view.ctx()));
    let fx = seen(route::<Seeds>(&mut state, late, &view.ctx()));
    assert!(fx.outs.is_empty(), "the late answer takes nothing");
    assert!(state.read().sheet().is_some(), "the new sheet stays open");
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
    seen(route::<Seeds>(
        state,
        Msg::Code(Scanned::Sweep, Bytes::new(text.as_bytes().to_vec())),
        &cx,
    ))
}

/// Invariant: A code the sweep's scanner does not take as the key is said, no key is held, and the scanner goes on.
/// Regression: A refused key ends the scan, so the person must press Scan again, or closes the sheet.
/// Owner: app
#[test]
fn a_scanned_key_refused_leaves_the_scanner_on() {
    let view = ready();
    let mut state = scanning(&view);
    for text in ["notAKey123", &wif(1, NetworkKind::Test)] {
        let fx = code(&mut state, &view, text);
        assert!(fx.notes.len() == 1 && fx.outs.is_empty());
        let sheet = state.sweep().sheet().expect("the sheet stays");
        assert!(!sheet.has_key() && sheet.scanning());
    }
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
    let name = |state: &State| state_sheet(state).0;
    let first = name(&state);
    let fx = code(&mut state, &view, &wif(2, NetworkKind::Main));
    assert!(fx.notes.is_empty() && fx.outs.is_empty());
    assert!(first.is_some() && name(&state) == first);
}

/// Invariant: Practice takes no private key from Home's Scan either: a WIF scanned there opens no sheet and is named as refused.
/// Regression: Home's Scan opened the Sweep sheet on a key in Practice, an online computer.
/// Owner: app
#[test]
fn practice_takes_no_scanned_private_key() {
    let demo = TestView::demo();
    let mut state = State::new();
    let cx = demo.ctx();
    let fx = seen(route::<Seeds>(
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
    let _ = seen(route::<Seeds>(state, msg, &cx));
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
        let fx = seen(route::<Seeds>(state, msg, &view.ctx()));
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
        let _ = route::<Seeds>(&mut state, Msg::Carry(SecretText::of("note")), &cx);
        let code = Bytes::new(words.as_bytes().to_vec());
        let _ = route::<Seeds>(&mut state, Msg::Code(Scanned::Wallet(wallet.id), code), &cx);
        let sheet = state.read().sheet().expect("the sheet");
        assert!(sheet.pass().ready(), "the note is in both fields");
        let plain = sheet.plain().expect("a seed");
        let says = crate::words::not_a_key(plain, wallet);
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
        seen(route::<Seeds>(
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
        let fx = seen(route::<Seeds>(&mut state, answer, &after.ctx()));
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

/// Invariant: Words that make the fingerprint of a wallet's missing key and not the key itself are none of the wallet's keys: nothing is added, and the sheet says so.
/// Regression: The wallet's key scanner goes by the four bytes of the fingerprint alone, which a hostile descriptor can carry before any key.
/// Owner: app
#[test]
fn words_of_a_wallet_keys_fingerprint_alone_are_not_added_for_it() {
    let seeds = test_seeds();
    let path = "m/48'/0'/0'/2'";
    let own = account_key(seeds[0].words, Network::Mainnet, path);
    let other = account_key(seeds[1].words, Network::Mainnet, path);
    let origin = own.split_once(']').expect("an origin").0;
    let xpub = other.split_once(']').expect("an origin").1;
    let third = account_key(seeds[2].words, Network::Mainnet, path);
    let view = ready().with_loaded_wallet(faraday_testkit::TestWallet {
        id: "other",
        name: "Other",
        descriptor: format!(
            "wsh(sortedmulti(2,{origin}]{xpub}/<0;1>/*,{}/<0;1>/*))",
            third.as_str()
        ),
        cosigner: None,
        fee: 1_000,
    });
    let wallet = view.ctx().view.session.wallets()[0].id;
    let mut state = State::new();
    let read = Bytes::new(seeds[0].words.as_bytes().to_vec());
    let msg = Msg::Code(Scanned::Wallet(wallet), read);
    let fx = seen(route::<Seeds>(&mut state, msg, &view.ctx()));
    assert!(fx.changes.is_empty(), "not added at once");
    let fx = press(&mut state, &view, Press::Plain);
    let fx = finish_job(&mut state, &view, fx);
    assert!(fx.changes.is_empty(), "nor by the plain choice");
    assert!(matches!(
        state.read().sheet().and_then(|s| s.problem()),
        Some(ReadProblem::NotWalletKey(..))
    ));
}

/// Invariant: A seed Home's Scan, or a key slot's, read is added from its sheet, which holds through a typed key, a stick and Cancel until the session answers: the key then goes where that scanner's does, and a refusal is said on the sheet, which is free again.
/// Regression: Cancel during the add drops its answer with the key loaded, a slot's key goes to Home, or a refusal closes the sheet and loses the words read.
/// Owner: app
#[test]
fn a_scanned_seeds_add_holds_its_sheet_and_goes_where_its_scanner_does() {
    use faraday_kernel::session::Done as SessionDone;
    use faraday_kernel::shared::Done;
    let words = test_words("bacon");
    for (on, refused) in [
        (Scanned::Home, false),
        (Scanned::Slot(2), false),
        (Scanned::Home, true),
    ] {
        let mut state = State::new();
        let msg = Msg::Code(on, Bytes::new(words.clone().into_bytes()));
        let _ = route::<Seeds>(&mut state, msg, &ready().ctx());
        let fx = press(&mut state, &ready(), Press::Plain);
        let mut fx = finish_job(&mut state, &ready(), fx);
        let (_, reply) = faraday_app_test::changed(fx.changes.remove(0));
        let answer = if refused {
            Err(faraday_keys::Refusal::SelfTest)
        } else {
            Ok(faraday_kernel::KeyId::minted(9))
        };
        let (answer, _) = reply(Done::Session(SessionDone::AddKey(answer)));
        let fx = press_around_the_add(&mut state, ready(), answer);
        match (on, fx.outs.as_slice()) {
            (_, []) if refused => {
                let sheet = state.read().sheet().expect("the sheet stays");
                let why = ReadProblem::Taken(crate::Taken::SelfTest);
                assert!(!sheet.busy() && sheet.problem() == Some(&why));
            }
            (Scanned::Home, [Out::Landed(_)]) | (Scanned::Slot(2), [Out::Slotted(2, _)]) => {
                assert!(state.read().sheet().is_none());
            }
            _ => panic!("the key goes elsewhere"),
        }
    }
}
