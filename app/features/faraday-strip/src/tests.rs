//! The strip and the Samples sheet: Load ticked puts the ticked samples into the session, Mainnet,
//! a stick in the way and a failed self-test refuse them, and the stick pills ask the adapter.

use faraday_app_test::{TestView, changed, seen, test_compute, work};
use faraday_kernel::shared::AnyChange;
use faraday_kernel::{Feature, KeyId, PracticeSamples, SampleAsk, WalletId, route, session};
use faraday_organisms::Offered;
use faraday_port::Text;
use faraday_port::storage::{StickId, StickInfo, StickMake};
use faraday_present::Present;
use faraday_samples::SAMPLES;

use crate::{LOAD, Menu, Msg, Out, Pick, Press, Refusal, State, Strip};

/// What Practice takes is the session's to check; the strip is given the set and nothing in it.
static TAKEN: PracticeSamples = PracticeSamples {
    handouts: &[],
    public: &[],
    nodes: &[],
    signer: None,
    texts: &[],
};

fn practice() -> TestView {
    TestView::demo().with_samples(&TAKEN).with_selftest_passed()
}

fn press(state: &mut State, view: &TestView, p: Press) -> faraday_app_test::Seen<Msg, Out> {
    seen(route::<Strip>(state, Msg::Press(p), &view.ctx()))
}

/// Invariant: On Mainnet, where a public sample is never kept, the Samples sheet does not open, Load ticked sends nothing and a sample a page asks for is refused.
/// Regression: A Mainnet session loads a published sample, whose coins anyone can take.
/// Owner: app
#[test]
fn a_sample_is_refused_on_mainnet() {
    let view = TestView::device_on(faraday_bip::keys::Network::Mainnet)
        .with_samples(&TAKEN)
        .with_selftest_passed();
    let mut state = State::new();
    let opened = press(&mut state, &view, Press::Menu(Menu::Samples));
    assert_eq!(state.menu(), None);
    assert_eq!(opened.refused.len(), 1);
    let loaded = press(&mut state, &view, Press::Load);
    assert!(loaded.jobs.is_empty() && loaded.changes.is_empty());
    assert_eq!(
        Strip::refuses(&state, &Msg::Press(Press::Load), &view.ctx().view),
        Some(Refusal::NotPractice)
    );
    assert_eq!(
        Strip::refuses(&state, &Msg::Ask(SampleAsk::Spend), &view.ctx().view),
        Some(Refusal::NotPractice)
    );
}

/// Invariant: Load ticked is refused before the self-test has passed, while a stick is in, while nothing is ticked and while it already runs, each with its own refusal and no job.
/// Regression: Load ticked starts with a stick attached or on a build that failed its own check, or a second load starts over the first.
/// Owner: app
#[test]
fn load_is_refused_with_a_stick_in_nothing_ticked_or_a_load_running() {
    let view = practice();
    let mut state = State::new();
    let _ = press(&mut state, &view, Press::Menu(Menu::Samples));
    assert!(!state.any_ticked());
    let refuse = |view: &TestView, state: &State| {
        Strip::refuses(state, &Msg::Press(Press::Load), &view.ctx().view)
    };
    assert_eq!(refuse(&view, &state), Some(Refusal::NoneTicked));
    let _ = press(&mut state, &view, Press::All);
    assert_eq!(refuse(&view, &state), None);
    let unchecked = TestView::demo().with_samples(&TAKEN);
    assert_eq!(refuse(&unchecked, &state), Some(Refusal::SelfTest));
    let stuck = practice().with_stick_attached();
    assert!(matches!(refuse(&stuck, &state), Some(Refusal::Stick(_))));
    let busy = practice().with_running(LOAD);
    assert_eq!(refuse(&busy, &state), Some(Refusal::Busy));
    assert!(press(&mut state, &stuck, Press::Load).jobs.is_empty());
}

/// A wallet of the samples that signs with at least two of them, by its row on the sheet.
fn shared_wallet() -> (u8, usize) {
    SAMPLES
        .wallets
        .iter()
        .enumerate()
        .find_map(|(i, w)| {
            let n = w
                .keys
                .iter()
                .filter(|fp| SAMPLES.keys.iter().any(|k| k.plain == Some(**fp)))
                .count();
            (n >= 2).then(|| (u8::try_from(i).expect("a short list"), n))
        })
        .expect("a sample wallet of two sample keys")
}

/// The sheet opened, `picks` ticked and Load ticked pressed, the job's reading routed back.
fn loaded(state: &mut State, view: &TestView, picks: &[Pick]) -> faraday_app_test::Seen<Msg, Out> {
    let _ = press(state, view, Press::Menu(Menu::Samples));
    for p in picks {
        let _ = press(state, view, Press::Tick(*p));
    }
    let mut jobs = press(state, view, Press::Load).jobs;
    assert_eq!(jobs.len(), 1);
    let (kind, read) = work(jobs.remove(0));
    assert_eq!(kind, LOAD);
    seen(route::<Strip>(state, read, &view.ctx()))
}

/// The place in the keys' list of the sheet's row for the sample key `fp`.
fn key_row(state: &State, fp: [u8; 4]) -> u8 {
    let at = state
        .keys()
        .iter()
        .position(|r| SAMPLES.keys[r.sample].plain == Some(fp))
        .expect("the key has a row");
    u8::try_from(at).expect("a short list")
}

/// Invariant: Load ticked sends each ticked wallet read to the session as a kept wallet, and each sample key it signs with once, also when that key is ticked too.
/// Regression: Load ticked sends a wallet without its keys, or sends a key ticked itself and needed by a wallet twice, or sends what was not picked.
/// Owner: app
#[test]
fn load_ticked_sends_each_wallet_and_each_of_its_keys_once() {
    let view = practice();
    let mut state = State::new();
    let (wallet, signers) = shared_wallet();
    let _ = press(&mut state, &view, Press::Menu(Menu::Samples));
    let own = key_row(&state, SAMPLES.wallets[usize::from(wallet)].keys[0]);
    let _ = press(&mut state, &view, Press::Menu(Menu::Samples));
    let sent = loaded(&mut state, &view, &[Pick::Wallet(wallet), Pick::Key(own)]);
    let (mut kept, mut keys) = (0, 0);
    for change in sent.changes {
        match changed(change).0 {
            AnyChange::Session(session::Change::AddKept(_)) => kept += 1,
            AnyChange::Session(session::Change::AddKey(_)) => keys += 1,
            _ => unreachable!("Load sends only wallets and keys"),
        }
    }
    assert_eq!((kept, keys), (1, signers));
}

/// Invariant: A load says what it added once, after the last answer: nothing is said for what the session refused, the first wallet added is shown, and a second load waits until then.
/// Regression: A refused key is counted as loaded, the note comes with the first answer, or Load ticked starts over a load still waiting.
/// Owner: app
#[test]
fn a_load_ends_once_the_last_answer_is_in() {
    let view = practice();
    let (wallet, signers) = shared_wallet();
    for taken in [false, true] {
        let mut state = State::new();
        let sent = loaded(&mut state, &view, &[Pick::Wallet(wallet)]);
        assert_eq!(sent.changes.len(), signers + 1);
        assert_eq!(
            Strip::refuses(&state, &Msg::Press(Press::Load), &view.ctx().view),
            Some(Refusal::Busy)
        );
        let added = taken.then(|| WalletId::minted(7));
        let mut ends = seen(route::<Strip>(
            &mut state,
            Msg::WalletAdded(added),
            &view.ctx(),
        ));
        for _ in 0..signers {
            assert!(ends.notes.is_empty(), "said before the last answer");
            ends = seen(route::<Strip>(&mut state, Msg::KeyAdded(None), &view.ctx()));
        }
        assert_eq!(ends.notes.len(), usize::from(taken));
        assert_eq!(
            matches!(ends.outs.as_slice(), [Out::Show(id)] if Some(*id) == added),
            taken
        );
        assert!(!state.loading());
    }
    // A key the session took counts, though its wallet was refused.
    let mut state = State::new();
    let _ = loaded(&mut state, &view, &[Pick::Wallet(wallet)]);
    let mut ends = seen(route::<Strip>(
        &mut state,
        Msg::WalletAdded(None),
        &view.ctx(),
    ));
    for i in 0..signers {
        let added = (i == 0).then(|| KeyId::minted(1));
        ends = seen(route::<Strip>(
            &mut state,
            Msg::KeyAdded(added),
            &view.ctx(),
        ));
    }
    assert_eq!(ends.notes.len(), 1);
}

/// Invariant: A sample key the session already holds stands as loaded on the sheet and takes no tick, by its row or by Select all.
/// Regression: A held key can be ticked and is sent a second time.
/// Owner: app
#[test]
fn a_held_sample_takes_no_tick() {
    let k = SAMPLES
        .keys
        .iter()
        .find(|k| k.name == "sample_codex32_shares")
        .expect("the codex32 shares sample");
    let fp = k.plain.expect("it loads");
    let view = practice().with_codex32_key(k.parts);
    let mut state = State::new();
    let _ = press(&mut state, &view, Press::Menu(Menu::Samples));
    let row = key_row(&state, fp);
    assert!(state.keys()[usize::from(row)].loaded);
    let _ = press(&mut state, &view, Press::Tick(Pick::Key(row)));
    assert!(!state.any_ticked());
    let _ = press(&mut state, &view, Press::All);
    assert!(state.any_ticked());
    assert!(!state.keys()[usize::from(row)].ticked);
}

fn stick_in(folder: &str) -> StickInfo {
    StickInfo {
        id: StickId(Text::of(folder)),
        label: Text::of(folder),
        boot: folder == "BOOTSTICK",
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: StickMake::default(),
    }
}

/// The folder of each stick pill and whether it reads as in, in the strip's order.
fn pills_of(view: &TestView, state: &State) -> Vec<(String, bool)> {
    view.showing(|v, show| {
        Strip::present(state, v, show)
            .bar
            .sticks
            .iter()
            .map(|b| match &b.offered {
                Offered::Yes(Press::Stick(StickId(t))) => (t.as_str().to_string(), b.chosen),
                _ => unreachable!("a pill presses its own folder"),
            })
            .collect()
    })
}

fn folders(of: &[(&str, bool)]) -> Vec<(String, bool)> {
    of.iter().map(|(f, i)| ((*f).to_string(), *i)).collect()
}

/// Invariant: The boot stick and Stick 2 have a pill though out, each further folder attached gets its own, each presses its own folder and reads as in only while that folder is attached.
/// Regression: A folder not plugged in has no pill, so a stick can never be attached from the strip; or a pill presses another stick's folder.
/// Owner: app
#[test]
fn every_stick_folder_has_a_pill_that_presses_it() {
    let state = State::new();
    assert_eq!(
        pills_of(&practice(), &state),
        folders(&[("BOOTSTICK", false), ("STICK-2", false)])
    );
    let held = practice().with_sticks(vec![stick_in("BOOTSTICK"), stick_in("STICK-3")]);
    assert_eq!(
        pills_of(&held, &state),
        folders(&[("BOOTSTICK", true), ("STICK-2", false), ("STICK-3", true)])
    );
}

/// Invariant: Every sample the sheet offers can be loaded: each wallet's description reads, each key listed is one the session takes, and a hex seed goes as the bytes it spells.
/// Regression: A sample is added that the reader refuses, so its row is ticked and loads nothing without a word.
/// Owner: app
#[test]
fn every_sample_on_the_sheet_can_be_loaded() {
    for w in SAMPLES.wallets {
        assert!(
            faraday_intake::wallet::read_wallet(test_compute(), w.text).is_ok(),
            "{}",
            w.name
        );
    }
    for k in SAMPLES.keys.iter().filter(|k| crate::rows::tickable(k)) {
        assert!(crate::rows::key_input(k).is_some(), "{}", k.name);
    }
    // The first hex seed sample spells 64 bytes of 01, and those are what goes to the session.
    let hex = SAMPLES
        .keys
        .iter()
        .find(|k| k.form == faraday_samples::types::SampleForm::Form(faraday_forms::Form::HexSeed))
        .expect("a hex seed sample");
    let Some(faraday_kernel::session::KeyInput::Seed(seed)) = crate::rows::key_input(hex) else {
        panic!("a hex seed loads as a seed");
    };
    assert_eq!(seed.expose().as_slice(), [1; 64].as_slice());
}

/// Invariant: In Practice, a sample spend a page asks for is put in the Inbox under the sample's file name, once; nothing else is asked of the session.
/// Regression: The sample asked for is dropped on its way, or the strip loads nothing, so the button does nothing when pressed.
/// Owner: app
#[test]
fn in_practice_the_sample_spend_is_put_in_the_inbox() {
    let view = practice();
    let mut state = State::new();
    let mut fx = seen(route::<Strip>(
        &mut state,
        Msg::Ask(SampleAsk::Spend),
        &view.ctx(),
    ));
    assert!(fx.refused.is_empty());
    assert_eq!(fx.changes.len(), 1);
    let (any, _) = changed(fx.changes.remove(0));
    let AnyChange::Session(session::Change::PutInbox(put)) = any else {
        panic!("the Inbox was not asked");
    };
    let spend = SAMPLES
        .wallets
        .iter()
        .find(|w| !w.spend.is_empty())
        .map(|w| w.spend)
        .expect("a sample wallet has a spend");
    assert_eq!(put.name.as_str(), faraday_strings::EN.sample_spend_file);
    assert_eq!(put.bytes.expose().as_slice(), spend);
}

/// Invariant: Off Practice, on Testnet too, a sample a page asks for is refused and nothing is put in the Inbox.
/// Regression: The strip answers an ask by the network alone, so a public sample reaches a session that keeps real keys.
/// Owner: app
#[test]
fn a_sample_is_refused_off_practice() {
    let view = TestView::device_on(faraday_bip::keys::Network::Testnet)
        .with_samples(&TAKEN)
        .with_selftest_passed();
    let mut state = State::new();
    let fx = seen(route::<Strip>(
        &mut state,
        Msg::Ask(SampleAsk::Spend),
        &view.ctx(),
    ));
    assert!(fx.changes.is_empty());
    assert!(!fx.refused.is_empty());
}
