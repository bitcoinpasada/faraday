//! The session owner's rules for its keys, the keys held for their backup and its randomness.

use faraday_app_test::{TestView, seen};
use faraday_kernel::session::{
    self, AddKey, Admit, Change, Consent, Draw, KeyInput, NoRandomness, PublicFile, WaitingItem,
};
use faraday_kernel::shared::Changed;
use faraday_kernel::{
    AnyChange, AtLock, Carried, CarriedFiles, ChangeId, Ctx, Done, Feature, KeyId, Notice, Top,
    route, session::FilesOwner, session::Read,
};
use faraday_keys::Refusal;
use faraday_port::bytes::{Entropy, EntropyBytes, EntropySource};
use faraday_text::secret::SecretText;

use crate::random::{Mix, NO_SEED_MS, POOL, Random};
use crate::{Msg, Session, State};

/// BIP 39's first test vector.
const WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                     abandon abandon about";

fn id(n: u32) -> ChangeId {
    ChangeId { generation: 0, n }
}

fn entropy(byte: u8) -> Entropy {
    Entropy {
        bytes: EntropyBytes::new([byte; 32]),
        source: EntropySource::Os,
    }
}

/// Whether `fx` tells that a file or a wallet has another name.
fn tells_renamed(fx: &seen_type::Seen) -> bool {
    let renamed = |o: &_| matches!(o, Top::Shared(Changed::Session(session::Changed::Renamed)));
    fx.outs.iter().any(renamed)
}

fn give(state: &mut State, cx: &Ctx<'_>, n: u32, change: Change) -> seen_type::Seen {
    seen(route::<Session>(
        state,
        Msg::Given(id(n), AnyChange::Session(change)),
        cx,
    ))
}

mod backup_holds;
mod device_own;
mod empty_slot;
mod hostile;
mod key_offers;
mod node;
mod online;
mod passphrase_new;
mod shares;
mod strings_kept;
mod timestamp;

mod seen_type {
    pub(super) type Seen = faraday_app_test::Seen<crate::Msg, crate::Out>;
}

fn add_words(state: &mut State, cx: &Ctx<'_>, n: u32) -> KeyId {
    let fx = give(
        state,
        cx,
        n,
        Change::AddKey(AddKey {
            key: KeyInput::Words(SecretText::of(WORDS)),
            passphrase: None,
        }),
    );
    match fx.dones.into_iter().next() {
        Some((_, Done::Session(session::Done::AddKey(Ok(key))))) => key,
        _ => panic!("the key was refused"),
    }
}

/// Adds the key of the master seed of 32 bytes `byte`.
fn add_seed(state: &mut State, cx: &Ctx<'_>, n: u32, byte: u8) -> KeyId {
    let add = AddKey {
        key: KeyInput::Seed(faraday_crypto::Secret::new(vec![byte; 32])),
        passphrase: None,
    };
    let fx = give(state, cx, n, Change::AddKey(add));
    match fx.dones.into_iter().next() {
        Some((_, Done::Session(session::Done::AddKey(Ok(key))))) => key,
        _ => panic!("the seed was refused"),
    }
}

fn started(view: &TestView) -> State {
    start(&mut Lockbox::empty(), &view.ctx()).0
}

/// Invariant: After a lock the session holds no key, no hold, no seed and none of the person's own randomness.
/// Regression: A lock wipes the keys but leaves the seed, the pool or the person's accumulator in the state, or leaves a key held.
/// Owner: app
#[test]
fn a_lock_leaves_the_session_holding_nothing() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let key = add_words(&mut state, &cx, 1);
    let _ = give(&mut state, &cx, 2, Change::Hold(session::Hold(key)));
    let _ = give(&mut state, &cx, 3, Change::Seed(session::Seed(entropy(1))));
    let _ = give(
        &mut state,
        &cx,
        4,
        Change::AddOwn(session::AddOwn {
            source: session::OwnSource::Dice,
            n: 6,
            commitment: EntropyBytes::new([9; 32]),
        }),
    );
    let held = state.holds();
    assert!(held.kept && held.session && held.asks_first.is_empty());
    assert!(state.seeded() && !state.waiting().is_empty());

    state.at_lock();

    let after = state.holds();
    assert!(!after.kept && !after.typed && !after.session && after.asks_first.is_empty());
    assert!(state.keys().is_empty());
    assert!(state.key(key).is_none());
    assert!(state.waiting().is_empty());
    assert!(!state.seeded());
}

/// Invariant: The session counts what the person added by source, counts a batch of nothing as nothing, and loses the counts at a lock.
/// Regression: A batch of no entries is counted or mixed, the counts keep the last batch wrongly, or they survive a lock.
/// Owner: app
#[test]
fn the_persons_own_batches_are_counted_and_lost_at_a_lock() {
    use faraday_kernel::session::{OwnSource, Read};
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let batch = |source, n| {
        Change::AddOwn(session::AddOwn {
            source,
            n,
            commitment: EntropyBytes::new([5; 32]),
        })
    };
    let _ = give(&mut state, &cx, 1, batch(OwnSource::Dice, 0));
    assert!(!state.own_counts().any() && !state.holds().session);

    let _ = give(&mut state, &cx, 2, batch(OwnSource::Dice, 6));
    let _ = give(&mut state, &cx, 3, batch(OwnSource::Coins, 1));
    let _ = give(&mut state, &cx, 4, batch(OwnSource::Dice, 2));
    let counts = state.own_counts();
    assert_eq!(
        (counts.dice_rolls, counts.coin_flips, counts.times),
        (8, 1, 3)
    );
    assert_eq!(counts.last, Some((OwnSource::Dice, 2)));

    state.at_lock();
    assert!(!state.own_counts().any());
    assert_eq!(state.own_counts().last, None);
}

/// Invariant: A key put on hold reads as held until its own backup is released, whatever other key is, and the release is told to the other features.
/// Regression: A key made in the session reads as free to sign at once, its release is not told, or one key's backup frees every key held.
/// Owner: app
#[test]
fn a_held_key_is_free_only_after_its_release() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let key = add_words(&mut state, &cx, 1);
    assert!(!state.key(key).is_some_and(|k| k.held));

    let fx = give(&mut state, &cx, 2, Change::Hold(session::Hold(key)));
    assert_eq!(fx.dones.len(), 1);
    assert!(state.key(key).is_some_and(|k| k.held));
    assert!(matches!(state.waiting(), [WaitingItem::Held(held)] if *held == key));

    let fx = give(&mut state, &cx, 3, Change::Release(session::Release(key)));
    assert_eq!(fx.dones.len(), 1);
    assert!(matches!(
        fx.outs.as_slice(),
        [Top::Shared(Changed::Session(session::Changed::HeldReleased(released)))] if *released == key
    ));
    assert!(state.key(key).is_some_and(|k| !k.held));
    assert!(state.waiting().is_empty());

    // One key's backup frees that key alone.
    let other = add_seed(&mut state, &cx, 4, 7);
    for (n, k) in [(5, key), (6, other)] {
        let _ = give(&mut state, &cx, n, Change::Hold(session::Hold(k)));
    }
    let _ = give(&mut state, &cx, 7, Change::Release(session::Release(key)));
    assert!(state.key(key).is_some_and(|k| !k.held));
    assert!(state.key(other).is_some_and(|k| k.held));
}

/// Invariant: A key that begins to be held for its backup is told to the other features once, at the hold that begins it; a hold of a key already held tells nothing again.
/// Regression: A hold sent no shared change, so what waits on the key's backup (a signed message's file) was held back only at the next unrelated change.
/// Owner: app
#[test]
fn a_key_beginning_to_be_held_is_told_once() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let key = add_words(&mut state, &cx, 1);
    let held = |fx: &seen_type::Seen| {
        fx.outs
            .iter()
            .filter(|o| {
                matches!(o, Top::Shared(Changed::Session(session::Changed::Held(k))) if *k == key)
            })
            .count()
    };
    let fx = give(&mut state, &cx, 2, Change::Hold(session::Hold(key)));
    assert_eq!(held(&fx), 1);
    let fx = give(&mut state, &cx, 3, Change::Hold(session::Hold(key)));
    assert_eq!(held(&fx), 0);
}

/// Invariant: A key held for its backup stays held when it is removed and typed in again, under a new handle that is never an old one.
/// Regression: Removing a held key drops its hold, so the same key typed in again signs and receives with no backup.
/// Owner: app
#[test]
fn a_held_key_removed_and_added_again_is_still_held() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let first = add_words(&mut state, &cx, 1);
    let _ = give(&mut state, &cx, 2, Change::Hold(session::Hold(first)));

    let fx = give(
        &mut state,
        &cx,
        3,
        Change::RemoveKey(session::RemoveKey(first)),
    );
    assert!(matches!(
        fx.outs.as_slice(),
        [Top::Shared(Changed::Session(session::Changed::KeyGone(gone)))] if *gone == first
    ));
    assert!(state.waiting().is_empty());
    assert!(state.key(first).is_none());

    let second = add_words(&mut state, &cx, 4);
    assert_ne!(first, second);
    assert!(state.key(second).is_some_and(|k| k.held));
    assert!(matches!(state.waiting(), [WaitingItem::Held(held)] if *held == second));

    let _ = give(&mut state, &cx, 5, Change::RemoveAll(session::RemoveAll));
    let third = add_words(&mut state, &cx, 6);
    assert!(state.key(third).is_some_and(|k| k.held));

    let _ = give(&mut state, &cx, 7, Change::Release(session::Release(third)));
    assert!(state.key(third).is_some_and(|k| !k.held));
}

/// Invariant: No key comes in while a stick is attached, one in at the start included, and keys come in again once it is out; a key already here is refused.
/// Regression: The key store is not told of a stick that is in at the start or that comes later, so a key is typed in beside it; or the same key is held twice.
/// Owner: app
#[test]
fn a_key_is_refused_with_a_stick_in_and_when_it_is_already_here() {
    let out = TestView::device().with_selftest_passed();
    let stick = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let words = |state: &mut State, view: &TestView, n: u32| {
        let add = AddKey {
            key: KeyInput::Words(SecretText::of(WORDS)),
            passphrase: None,
        };
        match give(state, &view.ctx(), n, Change::AddKey(add))
            .dones
            .into_iter()
            .next()
        {
            Some((_, Done::Session(session::Done::AddKey(answer)))) => answer,
            _ => panic!("not answered"),
        }
    };
    let told = |state: &mut State, view: &TestView| {
        let sticks = Notice::Facts(faraday_kernel::FactsChanged::Sticks);
        let _ = seen(Session::notice(state, &sticks, &view.ctx()));
    };
    let mut state = started(&stick);
    assert!(matches!(
        words(&mut state, &stick, 1),
        Err(Refusal::StickAttached(_))
    ));
    told(&mut state, &out);
    assert!(words(&mut state, &out, 2).is_ok());
    assert!(matches!(
        words(&mut state, &out, 3),
        Err(Refusal::Duplicate(_))
    ));
    let _ = give(
        &mut state,
        &out.ctx(),
        4,
        Change::RemoveAll(session::RemoveAll),
    );
    told(&mut state, &stick);
    assert!(matches!(
        words(&mut state, &stick, 5),
        Err(Refusal::StickAttached(_))
    ));
    assert!(state.keys().is_empty());
}

/// Invariant: A passphrase is never dropped: a master seed, an extended private key and codex32 strings given with one are refused, not added without it, and an Electrum seed's extension makes its own key.
/// Regression: A key arrives with a passphrase and the key added is the one without it.
/// Owner: app
#[test]
fn a_passphrase_is_never_dropped() {
    const ELECTRUM: &str = "wild father tree among universe such mobile favorite target dynamic \
                            credit identify";
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let mut add = |key: KeyInput, passphrase: Option<&str>| {
        let add = AddKey {
            key,
            passphrase: passphrase.map(SecretText::of),
        };
        let fx = give(&mut state, &cx, 1, Change::AddKey(add));
        let ok = matches!(
            fx.dones.as_slice(),
            [(_, Done::Session(session::Done::AddKey(Ok(_))))]
        );
        ok.then(|| state.keys().all().last().map(|k| k.fingerprint))
    };
    let seed = KeyInput::Seed(faraday_crypto::Secret::new(vec![7; 32]));
    assert_eq!(add(seed, Some("a passphrase")), None);
    let xprv = || KeyInput::Xprv(SecretText::of(XPRV));
    assert_eq!(add(xprv(), Some("a passphrase")), None);
    let strings = || KeyInput::Shares(vec![SecretText::of(CODEX32)]);
    assert_eq!(add(strings(), Some("a passphrase")), None);
    // Each is taken without one: the passphrase is what was refused.
    assert!(add(xprv(), None).is_some() && add(strings(), None).is_some());
    let electrum = || KeyInput::Electrum(SecretText::of(ELECTRUM));
    let plain = add(electrum(), None);
    let extended = add(electrum(), Some("an extension"));
    assert!(plain.is_some() && extended.is_some() && plain != extended);
}

/// Invariant: A draw made before the seed is in gets no bytes until the system's answers are, and is then answered once with the bytes asked for.
/// Regression: A draw is answered from the pool before the seed, is dropped without an answer, or is answered twice.
/// Owner: app
#[test]
fn a_draw_before_the_seed_waits_and_is_answered_once() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);

    let fx = give(
        &mut state,
        &cx,
        1,
        Change::Draw(Draw {
            what: "a test",
            n: 40,
        }),
    );
    assert!(fx.dones.is_empty());
    assert!(!state.seeded());

    // The first answer is the seed, which draws nothing.
    let fx = seen(Session::update(
        &mut state,
        Msg::Entropy(Ok(entropy(1))),
        &cx,
    ));
    assert!(state.seeded());
    assert!(fx.dones.is_empty());

    // 40 bytes take two answers: one is not enough.
    let fx = seen(Session::update(
        &mut state,
        Msg::Entropy(Ok(entropy(2))),
        &cx,
    ));
    assert!(fx.dones.is_empty());
    let fx = seen(Session::update(
        &mut state,
        Msg::Entropy(Ok(entropy(3))),
        &cx,
    ));
    match fx.dones.as_slice() {
        [(waiting, Done::Session(session::Done::Draw(Ok(bytes))))] => {
            assert_eq!(*waiting, id(1));
            assert_eq!(bytes.expose().len(), 40);
        }
        _ => panic!("the draw was not answered once"),
    }
    // The two answers it took are asked for again.
    assert_eq!(fx.asks.len(), 2);

    let fx = seen(Session::update(
        &mut state,
        Msg::Entropy(Ok(entropy(4))),
        &cx,
    ));
    assert!(fx.dones.is_empty());
}

/// Invariant: The session asks the system for its seed and a pool of answers when it starts.
/// Regression: Nothing asks until a feature draws, so a feature that waits for the seed waits for ever.
/// Owner: app
#[test]
fn the_session_asks_for_its_seed_at_start() {
    let view = TestView::device().with_selftest_passed();
    let (_state, fx) = start(&mut Lockbox::empty(), &view.ctx());
    assert_eq!(seen(fx).asks.len(), POOL + 1);
}

/// Invariant: A draw is the answer hashed with what it is for, so no two purposes draw the same bytes, and the person's own randomness is mixed in.
/// Regression: Two purposes draw the same bytes from one answer, or what the person added is left out.
/// Owner: app
#[test]
fn a_draw_is_the_answer_hashed_with_its_purpose_and_the_persons_own() {
    let mut random = Random::default();
    assert!(random.arrived(&[1; 32]));
    assert!(!random.arrived(&[2; 32]));
    assert!(!random.arrived(&[3; 32]));
    let plain = random.take(Mix::Fresh("a"), 32).map(|b| b.expose().clone());
    let other = random.take(Mix::Fresh("b"), 32).map(|b| b.expose().clone());
    let mut expected = b"faraday fresh".to_vec();
    expected.extend_from_slice(b"a");
    expected.extend_from_slice(&[3; 32]);
    assert_eq!(plain, Some(faraday_crypto::sha256(&expected).to_vec()));
    assert_ne!(plain, other);

    let mut own = Random::default();
    let _ = own.own_add(faraday_kernel::session::OwnSource::Dice, 1, &[5; 32]);
    assert!(own.arrived(&[1; 32]));
    assert!(!own.arrived(&[3; 32]));
    let mixed = own.take(Mix::Fresh("a"), 32).map(|b| b.expose().clone());
    assert_ne!(mixed, plain);
}

/// Invariant: A draw that waits a minute for the system's answers is answered with no randomness, and not before.
/// Regression: A draw waits for ever when the system gives no randomness, or gives up sooner than a slow board needs.
/// Owner: app
#[test]
fn a_draw_gives_up_after_its_minute() {
    let mut random = Random::default();
    random.begin(0);
    assert!(random.arrived(&[1; 32]));
    random.wait(id(1), Mix::Fresh("a test"), 32, 1_000);
    assert!(random.expired(1_000 + NO_SEED_MS - 1).is_empty());
    assert_eq!(random.expired(1_000 + NO_SEED_MS), vec![id(1)]);
    assert!(!random.is_waiting());
}

/// Invariant: A draw of more bytes than the pool's most is refused as too long, not as the system giving no randomness.
/// Regression: A draw for 833 bytes is answered as if the system gave no randomness, or is cut and read as whole.
/// Owner: app
#[test]
fn a_draw_of_too_many_bytes_is_refused_as_too_long() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let fx = give(
        &mut state,
        &cx,
        1,
        Change::Draw(Draw {
            what: "a test",
            n: 833,
        }),
    );
    assert!(matches!(
        fx.dones.as_slice(),
        [(
            _,
            Done::Session(session::Done::Draw(Err(NoRandomness::TooLong)))
        )]
    ));
}

/// Invariant: A draw made a minute after the build with no seed is answered with no randomness in the same dispatch.
/// Regression: Every draw waits its own minute, so a board that gives no randomness answers a late draw a minute later.
/// Owner: app
#[test]
fn a_draw_after_the_late_seed_minute_is_refused_at_once() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_now(NO_SEED_MS);
    let cx = view.ctx();
    let mut state = started(&view);
    state.random.begin(0);
    let fx = give(
        &mut state,
        &cx,
        1,
        Change::Draw(Draw {
            what: "a test",
            n: 32,
        }),
    );
    assert!(matches!(
        fx.dones.as_slice(),
        [(
            _,
            Done::Session(session::Done::Draw(Err(NoRandomness::System)))
        )]
    ));
}

/// Invariant: Each answer of the system is drawn once: two draws in a row take two answers, and as many are asked for again as were taken.
/// Regression: A draw reads the pool without taking from it, so two keys, or a key and a nonce, are made of the same bytes; or the pool runs dry.
/// Owner: app
#[test]
fn an_answer_is_drawn_once_and_asked_for_again() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    for byte in 1..=4 {
        let _ = Session::update(&mut state, Msg::Entropy(Ok(entropy(byte))), &cx);
    }
    // Enough asks are out for the pool: they are let come back empty, so what a draw asks shows.
    while state.random.in_flight() > 0 {
        state.random.answered();
    }
    let mut drawn = Vec::new();
    for n in 1..=2 {
        let fx = give(&mut state, &cx, n, Change::DrawDevice(session::DrawDevice));
        assert_eq!(fx.asks.len(), 1, "the answer taken is asked for again");
        match only_done(fx) {
            session::Done::Draw(Ok(bytes)) => drawn.push(bytes.expose().clone()),
            _ => panic!("the draw was refused"),
        }
    }
    assert_ne!(drawn[0], drawn[1]);
}

/// Invariant: What the person adds is chained, batch after batch, and mixed into the session's seed, whether it was added before the seed came or after.
/// Regression: A batch replaces the one before it, or one added before (or after) the seed counts on the page and changes nothing drawn from the seed.
/// Owner: app
#[test]
fn the_persons_own_is_chained_and_mixed_into_the_seed() {
    use faraday_kernel::session::OwnSource::Dice;
    let sha = |parts: &[&[u8]]| faraday_crypto::sha256(&parts.concat());
    let first = sha(&[b"faraday own", &[0; 32], &[5; 32]]);
    let second = sha(&[b"faraday own", &first, &[6; 32]]);
    let drawn = |random: &Random| {
        let secret = random.draw(b"a use", b"");
        secret.map(|d| *d.expose())
    };

    let mut before = Random::default();
    assert!(before.own_add(Dice, 1, &[5; 32]) && before.own_add(Dice, 1, &[6; 32]));
    assert!(before.arrived(&[1; 32]));
    let seed = sha(&[b"faraday reseed", &[1; 32], &second]);
    assert_eq!(drawn(&before), Some(sha(&[b"a use", &seed])));

    let mut after = Random::default();
    assert!(after.arrived(&[1; 32]) && after.own_add(Dice, 1, &[5; 32]));
    let seed = sha(&[b"faraday reseed", &[1; 32], &first]);
    assert_eq!(drawn(&after), Some(sha(&[b"a use", &seed])));
}

/// Invariant: When every ask of the system fails, the next tick asks again for the seed and for what a draw waits on; while those are on their way, and once nothing waits, a tick asks for nothing.
/// Regression: A failed ask is never made again, so a system slow to give randomness is read as giving none; or every tick asks for more.
/// Owner: app
#[test]
fn a_failed_ask_is_made_again_at_the_next_tick() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let draw = Change::Draw(Draw {
        what: "a test",
        n: 32,
    });
    assert!(give(&mut state, &cx, 1, draw).dones.is_empty());
    let tick = |state: &mut State| {
        let time = Notice::Facts(faraday_kernel::FactsChanged::Time);
        seen(Session::notice(state, &time, &cx)).asks.len()
    };
    assert_eq!(tick(&mut state), 0, "the first asks are still out");
    for _ in 0..=POOL {
        let failed = Msg::Entropy(Err(faraday_port::Failure::Unavailable));
        assert!(
            seen(Session::update(&mut state, failed, &cx))
                .dones
                .is_empty()
        );
    }
    assert_eq!(tick(&mut state), 2, "the seed and the draw's answer");
    assert_eq!(tick(&mut state), 0, "both are on their way");
    let mut answered = 0;
    for byte in 1..=2 {
        let came = Msg::Entropy(Ok(entropy(byte)));
        answered += seen(Session::update(&mut state, came, &cx)).dones.len();
    }
    assert_eq!(answered, 1);
}

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .filter_map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}

fn fingerprint_of_seed(bytes: &[u8]) -> faraday_bip::keys::Fingerprint {
    let mut keys = faraday_keys::Keys::on(faraday_bip::keys::Network::Mainnet, true);
    keys.add_seed(faraday_app_test::test_compute(), bytes, "")
        .unwrap()
}

fn add_shares(state: &mut State, cx: &Ctx<'_>, n: u32, strings: &[&str]) -> session::Done {
    let fx = give(
        state,
        cx,
        n,
        Change::AddKey(AddKey {
            key: KeyInput::Shares(strings.iter().map(|s| SecretText::of(s)).collect()),
            passphrase: None,
        }),
    );
    match fx.dones.into_iter().next() {
        Some((_, Done::Session(done))) => done,
        _ => panic!("no answer"),
    }
}

/// Invariant: A codex32 secret string loads the master seed it carries, and a set of shares loads the seed they recover, as BIP 93's vectors give them.
/// Regression: The string's 5-bit symbols are loaded as the seed, or a share nobody typed is recorded with the key.
/// Owner: app
#[test]
fn codex32_strings_load_the_seed_of_bip_93s_vectors() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();

    let mut state = started(&view);
    let done = add_shares(
        &mut state,
        &cx,
        1,
        &["ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw"],
    );
    assert!(matches!(done, session::Done::AddKey(Ok(_))));
    assert_eq!(
        state.keys().first().map(|k| k.fingerprint),
        Some(fingerprint_of_seed(&hex(
            "318c6318c6318c6318c6318c6318c631"
        )))
    );

    // Vector 2: shares A and C recover the seed, and only those two are recorded.
    let mut state = started(&view);
    let done = add_shares(
        &mut state,
        &cx,
        1,
        &[
            "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm",
            "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn",
        ],
    );
    assert!(matches!(done, session::Done::AddKey(Ok(_))));
    let key = state.keys().first().unwrap();
    assert_eq!(
        key.fingerprint,
        fingerprint_of_seed(&hex("d1808e096b35b209ca12132b264662a5"))
    );
    assert_eq!(key.codex32.as_ref().map(|c| c.strings.len()), Some(2));
}

/// A finished set of strings typed in: vector 2's shares A and C, with one share made.
fn codex_key() -> faraday_keys::CodexKey {
    let c = faraday_app_test::test_compute();
    let given: Vec<_> = [
        "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm",
        "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn",
    ]
    .iter()
    .map(|s| faraday_bip::codex32::Codex32::parse(s).unwrap())
    .collect();
    faraday_keys::WorkSet::given(c, &given, faraday_keys::Making::Rest(3))
        .unwrap()
        .key()
        .unwrap()
}

fn add_codex(
    state: &mut State,
    cx: &Ctx<'_>,
    n: u32,
    passphrase: Option<SecretText>,
) -> session::Done {
    let fx = give(
        state,
        cx,
        n,
        Change::AddKey(AddKey {
            key: KeyInput::Codex32(codex_key()),
            passphrase,
        }),
    );
    match fx.dones.into_iter().next() {
        Some((_, Done::Session(done))) => done,
        _ => panic!("no answer"),
    }
}

/// Invariant: Lock in on a finished codex32 set adds the key the set gives, with its set's facts, and the session refuses it as it refuses any key: with a stick in, in Practice for a key that is no published sample, with a passphrase, or when it is already held.
/// Regression: The codex32 variant skips the key store's refusals, or loads the seed without the set's facts, so Check and Back up find no set.
/// Owner: app
#[test]
fn a_codex32_set_locked_in_adds_its_key_and_is_refused_as_any_key_is() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let done = add_codex(&mut state, &cx, 1, None);
    assert!(matches!(done, session::Done::AddKey(Ok(_))));
    let key = state.keys().first().unwrap();
    assert_eq!(
        key.fingerprint,
        fingerprint_of_seed(&hex("d1808e096b35b209ca12132b264662a5"))
    );
    assert!(key.codex32.is_some());
    assert!(matches!(
        add_codex(&mut state, &cx, 2, None),
        session::Done::AddKey(Err(Refusal::Duplicate(_)))
    ));

    let mut state = started(&view);
    assert!(matches!(
        add_codex(&mut state, &cx, 1, Some(SecretText::of("a"))),
        session::Done::AddKey(Err(_))
    ));
    state.store.set_stick(Some("stick"));
    assert!(matches!(
        add_codex(&mut state, &cx, 2, None),
        session::Done::AddKey(Err(Refusal::StickAttached(_)))
    ));
    assert_eq!(state.keys().len(), 0);

    let set = Box::leak(Box::new(faraday_kernel::PracticeSamples {
        handouts: &[],
        public: &[],
        nodes: &[],
        signer: None,
        texts: &[],
    }));
    let demo = TestView::demo().with_selftest_passed().with_samples(set);
    let mut state = started(&demo);
    assert!(matches!(
        add_codex(&mut state, &demo.ctx(), 1, None),
        session::Done::AddKey(Err(Refusal::NotAllowed(_)))
    ));
    assert_eq!(state.keys().len(), 0);
}

/// Invariant: SLIP-39 shares load the seed they recover with the passphrase given, and a passphrase changes the key.
/// Regression: SLIP-39 shares are refused as codex32, or the passphrase is dropped.
/// Owner: app
#[test]
fn slip39_shares_load_with_their_passphrase() {
    const SHARE: &str = "duckling enlarge academic academic agency result length solution \
                         fridge kidney coal piece deal husband erode duke ajar critical \
                         decision keyboard";
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut keys_seen = Vec::new();
    for pass in [Some("TREZOR"), None] {
        let mut state = started(&view);
        let fx = give(
            &mut state,
            &cx,
            1,
            Change::AddKey(AddKey {
                key: KeyInput::Shares(vec![SecretText::of(SHARE)]),
                passphrase: pass.map(SecretText::of),
            }),
        );
        assert!(matches!(
            fx.dones.as_slice(),
            [(_, Done::Session(session::Done::AddKey(Ok(_))))]
        ));
        keys_seen.push(state.keys().first().map(|k| k.fingerprint));
    }
    assert_ne!(keys_seen[0], keys_seen[1]);
    let c = faraday_app_test::test_compute();
    let share = faraday_bip::slip39::Share::parse(SHARE).unwrap();
    let seed = faraday_keys::slip39_seed(c, &[share], b"TREZOR").unwrap();
    assert_eq!(keys_seen[0], Some(fingerprint_of_seed(&seed)));
}

/// Invariant: In Practice the key store takes only the published samples.
/// Regression: Practice's session takes any typed key, because nothing set the demo's list.
/// Owner: app
#[test]
fn practice_takes_only_the_published_samples() {
    let public: Vec<[u8; 4]> = faraday_keys::published::samples().to_vec();
    let set = Box::leak(Box::new(faraday_kernel::PracticeSamples {
        handouts: &[],
        public: public.leak(),
        nodes: &[],
        signer: None,
        texts: &[],
    }));
    let view = TestView::demo().with_selftest_passed().with_samples(set);
    let cx = view.ctx();
    let mut state = started(&view);
    let fx = give(
        &mut state,
        &cx,
        1,
        Change::AddKey(AddKey {
            key: KeyInput::Words(SecretText::of(
                "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong",
            )),
            passphrase: None,
        }),
    );
    assert!(matches!(
        fx.dones.as_slice(),
        [(
            _,
            Done::Session(session::Done::AddKey(Err(Refusal::NotAllowed(_))))
        )]
    ));
    let _ = add_words(&mut state, &cx, 2);
    assert_eq!(state.keys().len(), 1);
}

/// Invariant: A Practice given no samples takes no key at all.
/// Regression: A Practice the product gave no set takes any key, so the boundary fails open.
/// Owner: app
#[test]
fn practice_with_no_samples_takes_no_key() {
    let view = TestView::demo().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let fx = give(
        &mut state,
        &cx,
        1,
        Change::AddKey(AddKey {
            key: KeyInput::Words(SecretText::of(WORDS)),
            passphrase: None,
        }),
    );
    assert!(matches!(
        fx.dones.as_slice(),
        [(
            _,
            Done::Session(session::Done::AddKey(Err(Refusal::NotAllowed(_))))
        )]
    ));
}

/// Invariant: Codex32 strings of two sets, or two different strings at one index, load no key, and the same string twice is one.
/// Regression: A secret string typed with a share of another seed loads, and the share is kept with the key.
/// Owner: app
#[test]
fn codex32_strings_of_another_set_or_clashing_load_no_key() {
    const SHARE_A: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
    const SHARE_C: &str = "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn";
    const OTHER_SECRET: &str = "ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw";
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();

    let mut state = started(&view);
    let done = add_shares(&mut state, &cx, 1, &[SHARE_A, OTHER_SECRET]);
    assert!(matches!(
        done,
        session::Done::AddKey(Err(Refusal::Words(t))) if t.as_str() == faraday_strings::EN.forms_other_seed_string
    ));
    assert!(state.keys().is_empty());

    // A string at an index already given that differs from it.
    #[expect(
        clippy::disallowed_methods,
        reason = "a test makes two secret strings of one id, which no domain loader does"
    )]
    let made = |seed: u8| {
        faraday_bip::codex32::Codex32::from_seed(0, *b"test", &[seed; 16])
            .unwrap()
            .encode()
            .as_str()
            .to_owned()
    };
    let (one, two) = (made(1), made(2));
    let clash = add_shares(&mut state, &cx, 2, &[&one, &two]);
    assert!(matches!(
        clash,
        session::Done::AddKey(Err(Refusal::Words(t))) if t.as_str() == faraday_strings::EN.forms_string_clash
    ));
    assert!(state.keys().is_empty());

    // The same string twice is one string: two shares still make the key.
    let done = add_shares(&mut state, &cx, 3, &[SHARE_A, SHARE_A, SHARE_C]);
    assert!(matches!(done, session::Done::AddKey(Ok(_))));
}

// ---- the wallets ----

use faraday_bip::bitcoin::bip32::DerivationPath;
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{AddRefusal, AddWallet, Confirm, FileKind, WalletSource};
use faraday_kernel::{FileBox, WalletId};
use faraday_text::Text;

/// The extended public key of the loaded key `0` at `path`, as text.
fn xpub(state: &State, path: &str) -> String {
    let c = faraday_app_test::test_compute();
    let path: DerivationPath = path.parse().unwrap_or_default();
    match state.store.keys().xpub_at(c, 0, &path) {
        Some(x) => x.to_string(),
        None => panic!("no key at the path"),
    }
}

fn fingerprint(state: &State) -> String {
    match state.store.keys().info(0) {
        Some(k) => String::from_utf8_lossy(&k.fingerprint.to_hex()).into_owned(),
        None => panic!("no key"),
    }
}

fn read(text: &str) -> WalletPolicy {
    match faraday_intake::wallet::read_wallet(faraday_app_test::test_compute(), text) {
        Ok(policy) => policy,
        Err(_) => panic!("the descriptor does not read"),
    }
}

fn add_wallet(state: &mut State, cx: &Ctx<'_>, n: u32, policy: WalletPolicy) -> seen_type::Seen {
    give(
        state,
        cx,
        n,
        Change::AddWallet(AddWallet {
            policy,
            name: None,
            source: WalletSource::Made,
        }),
    )
}

#[expect(
    clippy::result_large_err,
    reason = "the answer is the kernel's `AddRefusal`"
)]
fn wallet_answer(fx: seen_type::Seen) -> Result<WalletId, AddRefusal> {
    match fx.dones.into_iter().next() {
        Some((_, Done::Session(session::Done::AddWallet(answer)))) => answer,
        _ => panic!("the wallet was not answered"),
    }
}

/// The wallet of the loaded key at its own account.
fn own_wallet(state: &State) -> WalletPolicy {
    read(&format!(
        "wpkh([{}/84'/0'/0']{}/0/*)",
        fingerprint(state),
        xpub(state, "m/84'/0'/0'")
    ))
}

/// Invariant: A wallet of a loaded key comes in once: the same wallet again is the same handle, and each coming in is told.
/// Regression: The same descriptor held twice, or a wallet that came in not told to the other features.
/// Owner: app
#[test]
fn a_wallet_comes_in_once_and_is_told() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    add_words(&mut state, &cx, 1);
    let policy = own_wallet(&state);

    let first = add_wallet(&mut state, &cx, 2, policy.clone());
    assert!(matches!(
        first.outs.as_slice(),
        [Top::Shared(Changed::Session(session::Changed::WalletCame(
            _
        )))]
    ));
    let first = wallet_answer(first).ok();
    let again = wallet_answer(add_wallet(&mut state, &cx, 3, policy)).ok();
    assert!(first.is_some() && first == again);
    assert_eq!(state.wallets().len(), 1);
    assert!(first.is_some_and(|id| state.wallet(id).is_some()));
}

/// The lines the session pane draws, in a page's mode, from what `present` gives.
fn pane_texts(state: &State, view: &TestView) -> Vec<String> {
    view.showing(|v, show| {
        let pane = <Session as faraday_present::Present>::present(state, v, show).into_pane();
        faraday_app_test::texts_of((1366, 768), |ui| {
            faraday_organisms::session_pane::draw_page(&pane, ui, (0.0, 0.0, 400.0, 700.0));
        })
    })
}

/// Invariant: A wallet's row in the session pane says "Not backed up" while a key of it is held for its backup, and gives its shape otherwise.
/// Regression: The wallet's row keeps an empty line, or its shape, while a key of it waits for its backup, so the stick is pulled with a wallet whose seed is written nowhere.
/// Owner: app
#[test]
fn a_wallets_row_says_not_backed_up_while_its_key_is_held() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let key = add_words(&mut state, &cx, 1);
    let policy = own_wallet(&state);
    assert!(wallet_answer(add_wallet(&mut state, &cx, 2, policy)).is_ok());
    let s = &faraday_strings::EN;
    let texts = pane_texts(&state, &view);
    assert!(texts.iter().any(|t| t == s.sidebar_single_key), "{texts:?}");
    assert!(
        !texts.iter().any(|t| t == s.home_card_not_backed_up),
        "{texts:?}"
    );
    give(&mut state, &cx, 3, Change::Hold(session::Hold(key)));
    let texts = pane_texts(&state, &view);
    assert!(
        texts.iter().any(|t| t == s.home_card_not_backed_up),
        "{texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t == s.sidebar_single_key),
        "{texts:?}"
    );
}

/// The hits the session pane draws in a page's mode, from what `present` gives, with each
/// press as the root would read it.
fn pane_hits(state: &State, view: &TestView) -> Vec<faraday_app_test::Hit<crate::Press>> {
    view.showing(|v, show| {
        let pane = <Session as faraday_present::Present>::present(state, v, show).into_pane();
        faraday_app_test::hits_of((1366, 768), |ui| {
            faraday_organisms::session_pane::draw_page(&pane, ui, (0.0, 0.0, 400.0, 700.0));
        })
    })
}

/// What a press at the middle of the hit that sends `press` takes: the press itself where the
/// button is drawn, and none where it is not.
fn pressing(
    hits: &[faraday_app_test::Hit<crate::Press>],
    press: &crate::Press,
) -> Option<crate::Press> {
    let h = hits.iter().find(|h| h.press == *press)?;
    faraday_app_test::hit_at(hits, h.rect.x + h.rect.w / 2, h.rect.y + h.rect.h / 2)
        .map(|h| h.press.clone())
}

const TWO_OF_THREE_POLICY: &str = include_str!("../../../../tools/vectors/psbt/wallet-2of3.policy");

/// A session on regtest, wide, holding the 2 of 3 wallet with none of its keys here.
fn short_session(view: &TestView) -> (State, WalletId) {
    let cx = view.ctx();
    let mut state = started(view);
    add_words(&mut state, &cx, 1);
    let multi = match WalletPolicy::parse(faraday_app_test::test_compute(), TWO_OF_THREE_POLICY) {
        Ok(policy) => policy,
        Err(_) => panic!("the 2 of 3 does not read"),
    };
    let _ = give(
        &mut state,
        &cx,
        2,
        Change::AddKept(session::AddKept {
            policy: multi,
            name: None,
            source: WalletSource::Made,
        }),
    );
    match state.wallets.views().last().map(|w| w.id) {
        Some(id) => (state, id),
        None => panic!("the 2 of 3 was refused"),
    }
}

/// Invariant: A wallet with too few of its keys here carries Add a key on its row, pressed on its own, with a press on the rest of the row opening the wallet on a wide window and none on a phone's.
/// Regression: Add a key missing from a wallet that cannot sign, or sending the wallet's press (so Add a key opens the wallet), or a phone's row keeping a press beside its button.
/// Owner: app
#[test]
fn a_wallet_short_of_keys_carries_add_a_key() {
    let wide = TestView::device_on(Network::Regtest)
        .with_selftest_passed()
        .with_display(1366, 768);
    let (state, short) = short_session(&wide);
    let hits = pane_hits(&state, &wide);
    assert_eq!(
        hits.iter()
            .filter(|h| h.press == crate::Press::AddKey(short))
            .count(),
        1
    );
    assert!(pressing(&hits, &crate::Press::AddKey(short)) == Some(crate::Press::AddKey(short)));
    assert!(hits.iter().any(|h| h.press == crate::Press::Wallet(short)));
    let phone = TestView::device_on(Network::Regtest)
        .with_selftest_passed()
        .with_display(360, 740)
        .with_dpi(160);
    let on_phone = pane_hits(&state, &phone);
    assert_eq!(
        on_phone
            .iter()
            .filter(|h| h.press == crate::Press::AddKey(short))
            .count(),
        1
    );
    assert!(
        !on_phone
            .iter()
            .any(|h| h.press == crate::Press::Wallet(short)),
        "the button is the row's only press on a phone"
    );
}

/// Invariant: A wallet with enough of its keys here, and a silent payments wallet, carry no Add a key.
/// Regression: Add a key drawn on a wallet that can sign, or on a silent payments wallet whose keys are never added so.
/// Owner: app
#[test]
fn a_wallet_that_can_sign_and_a_silent_wallet_carry_none() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_display(1366, 768);
    let cx = view.ctx();
    let mut state = started(&view);
    add_words(&mut state, &cx, 1);
    let own = own_wallet(&state);
    assert!(wallet_answer(add_wallet(&mut state, &cx, 2, own)).is_ok());
    assert!(wallet_answer(add_wallet(&mut state, &cx, 3, silent_wallet(0))).is_ok());
    assert_eq!(state.wallets.views().len(), 2);
    let hits = pane_hits(&state, &view);
    assert!(
        !hits
            .iter()
            .any(|h| matches!(h.press, crate::Press::AddKey(_)))
    );
}

/// Invariant: Add a key on a wallet's row is drawn from the one gate: with a stick in the way it is still drawn and still sends its press, so the frame can answer it.
/// Regression: The button dropped while keys cannot be loaded, or sending nothing, so a press on it is silent.
/// Owner: app
#[test]
fn add_a_key_stays_pressable_while_keys_cannot_be_loaded() {
    let view = TestView::device_on(Network::Regtest)
        .with_selftest_passed()
        .with_display(1366, 768);
    let (state, short) = short_session(&view);
    let offer = |view: &TestView| {
        view.showing(|v, show| {
            let pane = <Session as faraday_present::Present>::present(&state, v, show).into_pane();
            pane.rows()
                .find_map(|r| r.button.as_ref().map(|(_, offered)| offered.clone()))
        })
    };
    assert!(offer(&view) == Some(faraday_organisms::Offered::Yes(crate::Press::AddKey(short))));
    let blocked = view.with_stick_attached();
    assert!(
        offer(&blocked)
            == Some(faraday_organisms::Offered::Refused(
                crate::Press::AddKey(short),
                faraday_organisms::Drawn::Dimmed
            ))
    );
    let hits = pane_hits(&state, &blocked);
    assert!(pressing(&hits, &crate::Press::AddKey(short)) == Some(crate::Press::AddKey(short)));
}

/// Invariant: A wallet whose script states no quorum is short of keys by seeds, each counted once: a seed used in two of its keys does not make it enough.
/// Regression: A seed used twice counted twice against the seeds the script needs, so a wallet with one of its two seeds here shows no Add a key.
/// Owner: app
#[test]
fn a_miniscript_wallet_counts_each_seed_once() {
    let view = TestView::device_on(Network::Regtest)
        .with_selftest_passed()
        .with_display(1366, 768);
    let cx = view.ctx();
    let mut state = started(&view);
    add_words(&mut state, &cx, 1);
    let key = |state: &State, i: usize, account: u8| {
        let path: DerivationPath = format!("m/48'/1'/{account}'/2'")
            .parse()
            .unwrap_or_default();
        let x = match state
            .store
            .keys()
            .xpub_at(faraday_app_test::test_compute(), i, &path)
        {
            Some(x) => x.to_string(),
            None => panic!("no key"),
        };
        let fp = match state.store.keys().info(i) {
            Some(k) => String::from_utf8_lossy(&k.fingerprint.to_hex()).into_owned(),
            None => panic!("no key"),
        };
        format!("[{fp}/48h/1h/{account}h/2h]{x}")
    };
    let second = give(
        &mut state,
        &cx,
        2,
        Change::AddKey(AddKey {
            key: KeyInput::Words(SecretText::of(
                "legal winner thank year wave sausage worth useful legal winner thank yellow",
            )),
            passphrase: None,
        }),
    );
    drop(second);
    assert_eq!(state.store.infos().count(), 2);
    let (a, b, a2) = (key(&state, 0, 0), key(&state, 1, 0), key(&state, 0, 1));
    let policy = match WalletPolicy::parse(
        faraday_app_test::test_compute(),
        &format!(
            "wsh(or_d(multi(2,@0/**,@1/**),and_v(v:pkh(@2/**),older(100))))\n{a}\n{b}\n{a2}\n"
        ),
    ) {
        Ok(policy) => policy,
        Err(_) => panic!("the policy does not read"),
    };
    assert!(policy.quorum().is_none());
    let kept = |state: &mut State, policy: WalletPolicy| {
        let _ = give(
            state,
            &cx,
            3,
            Change::AddKept(session::AddKept {
                policy,
                name: None,
                source: WalletSource::Made,
            }),
        );
        assert_eq!(state.wallets.views().len(), 1);
    };
    // Only the first seed is here.
    let mut only_a = started(&view);
    add_words(&mut only_a, &cx, 1);
    kept(&mut only_a, policy.clone());
    let adds = |state: &State| {
        pane_hits(state, &view)
            .iter()
            .filter(|h| matches!(h.press, crate::Press::AddKey(_)))
            .count()
    };
    assert_eq!(adds(&only_a), 1);
    kept(&mut state, policy);
    assert_eq!(adds(&state), 0);
}

/// Invariant: A key held for its backup puts Backups last in the Wallets group, and its press is the one that opens the backups list; with no key held there is none.
/// Regression: No Backups row while a key waits for its backup (the stick is pulled with a seed written nowhere), or one that stands before the wallets.
/// Owner: app
#[test]
fn a_key_held_for_its_backup_puts_backups_last_in_wallets() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_display(1366, 768);
    let cx = view.ctx();
    let mut state = started(&view);
    let key = add_words(&mut state, &cx, 1);
    let own = own_wallet(&state);
    assert!(wallet_answer(add_wallet(&mut state, &cx, 2, own)).is_ok());
    let hits = pane_hits(&state, &view);
    assert!(!hits.iter().any(|h| h.press == crate::Press::Backups));
    give(&mut state, &cx, 3, Change::Hold(session::Hold(key)));
    let hits = pane_hits(&state, &view);
    assert!(pressing(&hits, &crate::Press::Backups) == Some(crate::Press::Backups));
    let at = |p: &crate::Press| hits.iter().position(|h| h.press == *p);
    let wallet = state
        .wallets
        .views()
        .first()
        .map(|w| crate::Press::Wallet(w.id));
    assert!(wallet.is_some_and(|w| at(&w) < at(&crate::Press::Backups)));
}

/// Invariant: A wallet with a key under a loaded fingerprint that is not what that key gives at its path is refused, and so is one whose key is the key held for its backup under another fingerprint: refused as it is added, and taken out when the key begins to be held.
/// Regression: A forged wallet comes in and its receive address or its spend is then trusted as the person's own; one naming the device's own key not yet backed up under another fingerprint showed its addresses as not held (main 89aa14678, be1213326).
/// Owner: app
#[test]
fn a_wallet_with_a_forged_key_is_refused() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let key = add_words(&mut state, &cx, 1);

    let forged = read(&format!(
        "wpkh([{}/84'/0'/0']{}/0/*)",
        fingerprint(&state),
        xpub(&state, "m/84'/0'/1'")
    ));
    assert!(matches!(
        wallet_answer(add_wallet(&mut state, &cx, 2, forged)),
        Err(AddRefusal::Refused(Refusal::NotYourKey(_)))
    ));

    // The account's own public key with another chain code: every address below it is another's.
    let path: DerivationPath = "m/84'/0'/0'".parse().unwrap_or_default();
    let mut account = state
        .store
        .keys()
        .xpub_at(faraday_app_test::test_compute(), 0, &path)
        .expect("an account key");
    account.chain_code = faraday_bip::bitcoin::bip32::ChainCode::from([9; 32]);
    let chained = read(&format!(
        "wpkh([{}/84'/0'/0']{account}/0/*)",
        fingerprint(&state)
    ));
    assert!(matches!(
        wallet_answer(add_wallet(&mut state, &cx, 6, chained)),
        Err(AddRefusal::Refused(Refusal::NotYourKey(_)))
    ));

    // The loaded key's own account under a fingerprint nobody has: free to come in, until the key
    // is held for its backup.
    let renamed = read(&format!(
        "wpkh([deadbeef/84'/0'/0']{}/0/*)",
        xpub(&state, "m/84'/0'/0'")
    ));
    assert!(wallet_answer(add_wallet(&mut state, &cx, 3, renamed.clone())).is_ok());
    assert_eq!(state.wallets().len(), 1);
    let _ = give(&mut state, &cx, 4, Change::Hold(session::Hold(key)));
    assert!(state.wallets().is_empty(), "the hold leaves the wallet in");
    assert!(matches!(
        wallet_answer(add_wallet(&mut state, &cx, 5, renamed)),
        Err(AddRefusal::Refused(Refusal::NotBackedUp(_)))
    ));
    assert!(state.wallets().is_empty());
}

/// Invariant: A wallet of several keys one of which is not a loaded key's own comes in only through the sheet that shows its keys, and only the one that sheet asked for; one whose every key is the person's asks for no sheet.
/// Regression: A multisig a file brought in is added with no sheet, or a sheet's confirmation is taken for a wallet never shown.
/// Owner: app
#[test]
fn a_wallet_of_several_keys_comes_in_only_through_its_sheet() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    add_words(&mut state, &cx, 1);
    let policy = read(&format!(
        "wsh(sortedmulti(1,[{}/48'/0'/0'/2']{}/0/*,[deadbeef/48'/0'/1'/2']{}/0/*))",
        fingerprint(&state),
        xpub(&state, "m/48'/0'/0'/2'"),
        xpub(&state, "m/48'/0'/1'/2'"),
    ));

    let confirm = Confirm {
        policy: policy.clone(),
        name: None,
        source: WalletSource::Made,
    };
    // Never asked for: refused.
    let fx = give(
        &mut state,
        &cx,
        2,
        Change::ConfirmWallet(session::ConfirmWallet(confirm.clone())),
    );
    assert!(matches!(
        fx.dones.into_iter().next(),
        Some((
            _,
            Done::Session(session::Done::ConfirmWallet(Err(Refusal::Unconfirmed)))
        ))
    ));

    let asked = wallet_answer(add_wallet(&mut state, &cx, 3, policy));
    assert!(matches!(asked, Err(AddRefusal::Unconfirmed(_))));
    assert!(state.wallets().is_empty() && state.wallets.asked() == 1);
    // Another wallet than the one whose sheet is up is not let in by it.
    let other = Confirm {
        policy: read(&format!(
            "wsh(sortedmulti(1,[deadbeef/48'/0'/2'/2']{}/0/*,[deadbeef/48'/0'/1'/2']{}/0/*))",
            xpub(&state, "m/48'/0'/2'/2'"),
            xpub(&state, "m/48'/0'/1'/2'"),
        )),
        ..confirm.clone()
    };
    let fx = give(
        &mut state,
        &cx,
        5,
        Change::ConfirmWallet(session::ConfirmWallet(other)),
    );
    assert!(matches!(
        only_done(fx),
        session::Done::ConfirmWallet(Err(Refusal::Unconfirmed))
    ));
    assert!(state.wallets().is_empty());

    let fx = give(
        &mut state,
        &cx,
        4,
        Change::ConfirmWallet(session::ConfirmWallet(confirm)),
    );
    assert!(matches!(
        fx.dones.into_iter().next(),
        Some((_, Done::Session(session::Done::ConfirmWallet(Ok(_)))))
    ));
    assert_eq!(state.wallets().len(), 1);
    assert_eq!(state.wallets.asked(), 0);

    // A wallet whose every key is the person's own asks for none.
    let own = read(&format!(
        "wsh(sortedmulti(1,[{fp}/48'/0'/0'/2']{}/0/*,[{fp}/48'/0'/1'/2']{}/0/*))",
        xpub(&state, "m/48'/0'/0'/2'"),
        xpub(&state, "m/48'/0'/1'/2'"),
        fp = fingerprint(&state),
    ));
    assert!(wallet_answer(add_wallet(&mut state, &cx, 6, own)).is_ok());
}

/// Invariant: The sheet of a wallet held back is given the name the wallet is then held under: a long name cut, and none for a name that reads as a seed.
/// Regression: The sheet showed the whole name a description carried, a seed phrase in it included, and the wallet added had another.
/// Owner: app
#[test]
fn the_sheet_of_a_held_wallet_has_the_name_it_is_held_under() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let long = "Savings ".repeat(20);
    let seed = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    for (given, kept) in [(long.as_str(), true), (seed, false)] {
        let mut state = started(&view);
        add_words(&mut state, &cx, 1);
        let policy = read(&format!(
            "wsh(sortedmulti(1,[{}/48'/0'/0'/2']{}/0/*,[deadbeef/48'/0'/1'/2']{}/0/*))",
            fingerprint(&state),
            xpub(&state, "m/48'/0'/0'/2'"),
            xpub(&state, "m/48'/0'/1'/2'"),
        ));
        let add = AddWallet {
            policy,
            name: Some(Text::of(given)),
            source: WalletSource::Made,
        };
        let Err(AddRefusal::Unconfirmed(sheet)) =
            wallet_answer(give(&mut state, &cx, 2, Change::AddWallet(add)))
        else {
            panic!("the wallet waits for its sheet");
        };
        let shown = sheet.name.clone().unwrap_or_default();
        assert!(shown.as_str() != given && shown.is_empty() != kept);
        let _ = give(
            &mut state,
            &cx,
            3,
            Change::ConfirmWallet(session::ConfirmWallet(sheet)),
        );
        assert_eq!(state.wallets()[0].name, shown);
    }
}

/// Invariant: A Taproot wallet a key not of its own spends alone waits for its sheet, though every key it lists is the person's.
/// Regression: Only the listed keys are read, so a wallet file with a stranger's internal key comes in unasked, and the stranger can spend every coin.
/// Owner: app
#[test]
fn a_wallet_a_strangers_key_spends_alone_waits_for_its_sheet() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    add_words(&mut state, &cx, 1);
    let own = format!(
        "[{}/86'/0'/0']{}/0/*",
        fingerprint(&state),
        xpub(&state, "m/86'/0'/0'")
    );
    // The internal key: a plain public key (the generator's), no key of the wallet.
    let policy = read(&format!("tr({},pk({own}))", &NODE_ID[2..]));
    assert_eq!(policy.keys().len(), 1);
    assert!(matches!(
        wallet_answer(add_wallet(&mut state, &cx, 2, policy)),
        Err(AddRefusal::Unconfirmed(_))
    ));
    assert!(state.wallets().is_empty());
}

/// Invariant: A MuSig2 wallet two of whose keys are of one seed is refused, and so is a wallet of another kind of network than the session's, by the named way past the sheet too.
/// Regression: The named way adds what the sheet would have stopped: a joint key one person holds alone, or a testnet wallet beside mainnet's.
/// Owner: app
#[test]
fn a_musig_of_one_seed_and_another_networks_wallet_are_refused() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    add_words(&mut state, &cx, 1);
    let c = faraday_app_test::test_compute();
    let key = |path: &str| {
        format!(
            "[{}/{}]{}",
            fingerprint(&state),
            &path[2..],
            xpub(&state, path)
        )
    };
    let keys = [key("m/86'/0'/0'"), key("m/86'/0'/1'")];
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    let Ok(musig) = WalletPolicy::from_parts(c, "tr(musig(@0,@1)/**)", &keys) else {
        panic!("the policy does not build");
    };
    let Ok(testnet) = WalletPolicy::parse(c, TWO_OF_THREE_POLICY) else {
        panic!("the 2 of 3 does not read");
    };
    let mut kept = |n: u32, policy: WalletPolicy| {
        let add = session::AddKept {
            policy,
            name: None,
            source: WalletSource::Made,
        };
        match only_done(give(&mut state, &cx, n, Change::AddKept(add))) {
            session::Done::AddKept(answer) => answer.err(),
            _ => panic!("the wallet was not answered"),
        }
    };
    assert!(matches!(kept(2, musig), Some(Refusal::MuSigOneSeed)));
    assert!(matches!(kept(3, testnet), Some(Refusal::Network { .. })));
    assert!(state.wallets().is_empty());
}

/// Invariant: A wallet removed leaves nothing of itself: another wallet held is still the same one when it is added again, and the one removed comes back as a new wallet.
/// Regression: What tells a wallet from another is kept at the wrong place after a removal, so a wallet is held twice, or a removed one answers for another.
/// Owner: app
#[test]
fn a_removed_wallet_leaves_nothing_of_itself() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    add_words(&mut state, &cx, 1);
    let at = |state: &State, account: u32| {
        read(&format!(
            "wpkh([{}/84'/0'/{account}']{}/0/*)",
            fingerprint(state),
            xpub(state, &format!("m/84'/0'/{account}'"))
        ))
    };
    let add = |state: &mut State, n: u32, account: u32| {
        let policy = at(state, account);
        wallet_answer(add_wallet(state, &cx, n, policy)).ok()
    };
    let (one, two) = (add(&mut state, 2, 0), add(&mut state, 3, 1));
    let gone = one.expect("the first wallet");
    let _ = give(
        &mut state,
        &cx,
        4,
        Change::RemoveWallet(session::RemoveWallet(gone)),
    );
    assert!(two.is_some() && add(&mut state, 5, 1) == two);
    let back = add(&mut state, 6, 0);
    assert!(back.is_some() && back != one && back != two);
    assert_eq!(state.wallets().len(), 2);
}

/// Invariant: A silent payments record comes in only as a loaded key gives it: under that key's fingerprint with both its points; other points under it, and its points under a fingerprint no key has (at the record's account or at account 0), are refused, and a record added before its key goes when the key shows it false.
/// Regression: One point alone is compared, or another key's record passes, so money is received that the key named cannot find or spend.
/// Owner: app
#[test]
fn a_silent_record_is_taken_only_as_its_key_gives_it() {
    use faraday_bip::keys::Fingerprint;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    add_words(&mut state, &cx, 1);
    let own = state.store.keys().info(0).map(|k| k.fingerprint);
    let own = own.expect("the key");
    let stranger = Fingerprint([0xde, 0xad, 0xbe, 0xef]);
    let points = |account: u32| {
        let c = faraday_app_test::test_compute();
        let r = state.store.keys().silent_receiver(c, 0, account);
        let r = r.expect("the key's own");
        (r.scan_public_key(), r.spend_public_key())
    };
    let ours = points(0);
    let other = points(1);
    let record = |fingerprint, account, (scan, spend)| {
        let mut w = silent_wallet(1).silent().cloned().expect("a record");
        (w.fingerprint, w.account, w.scan, w.spend) = (fingerprint, account, scan, spend);
        WalletPolicy::of_silent(w)
    };
    let mut add = |policy| wallet_answer(add_wallet(&mut state, &cx, 2, policy)).err();
    // The spending point alone differs.
    let mixed = (ours.0, other.1);
    assert!(matches!(
        add(record(own, 0, mixed)),
        Some(AddRefusal::Refused(Refusal::SilentDiffers(_)))
    ));
    for (account, points) in [(0, ours), (1, other), (1, ours)] {
        assert!(matches!(
            add(record(stranger, account, points)),
            Some(AddRefusal::Refused(Refusal::SilentOtherKey { .. }))
        ));
    }
    assert!(add(record(own, 0, ours)).is_none());

    // Added with no key loaded, a false record goes when its key comes; a true one stays.
    let mut empty = started(&view);
    for (n, policy) in [(1, record(stranger, 0, ours)), (2, record(own, 1, other))] {
        assert!(wallet_answer(add_wallet(&mut empty, &cx, n, policy)).is_ok());
    }
    let _ = add_words(&mut empty, &cx, 3);
    assert!(
        matches!(empty.wallets(), [w] if w.policy.silent().is_some_and(|s| s.fingerprint == own))
    );
}

/// Invariant: A vault's own wallet and a public sample come in past the sheet through the one named way, and every refusal before the sheet stands.
/// Regression: The named way asks for a sheet no one can answer, or lets in a wallet of a key held for its backup.
/// Owner: app
#[test]
fn the_named_way_past_the_sheet_keeps_the_other_refusals() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let key = add_words(&mut state, &cx, 1);
    let kept = |policy: WalletPolicy| {
        Change::AddKept(session::AddKept {
            policy,
            name: None,
            source: WalletSource::Vault(faraday_text::Text::from_utf8_lossy(b"v")),
        })
    };
    let answer = |fx: seen_type::Seen| match fx.dones.into_iter().next() {
        Some((_, Done::Session(session::Done::AddKept(answer)))) => answer,
        _ => panic!("the wallet was not answered"),
    };
    let policy = read(&format!(
        "wsh(sortedmulti(1,[{}/48'/0'/0'/2']{}/0/*,[deadbeef/48'/0'/1'/2']{}/0/*))",
        fingerprint(&state),
        xpub(&state, "m/48'/0'/0'/2'"),
        xpub(&state, "m/48'/0'/1'/2'"),
    ));
    // The same wallet asks for a sheet through `AddWallet`, and comes in with none here.
    assert!(answer(give(&mut state, &cx, 2, kept(policy))).is_ok());
    assert_eq!(state.wallets().len(), 1);
    assert_eq!(state.wallets.asked(), 0);

    // A key held for its backup still refuses a wallet under a forged fingerprint.
    let renamed = read(&format!(
        "wpkh([deadbeef/84'/0'/0']{}/0/*)",
        xpub(&state, "m/84'/0'/0'")
    ));
    let _ = give(&mut state, &cx, 3, Change::Hold(session::Hold(key)));
    assert!(matches!(
        answer(give(&mut state, &cx, 4, kept(renamed))),
        Err(Refusal::NotBackedUp(_))
    ));
}

/// Invariant: A wallet is taken out when a key loaded after it shows its key forged.
/// Regression: A wallet added before its key stays when the key comes with another xpub at the path, and signs for it (main 89aa14678).
/// Owner: app
#[test]
fn a_wallet_added_before_its_key_goes_when_the_key_shows_it_forged() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    add_words(&mut state, &cx, 1);
    let good = own_wallet(&state);
    let forged = read(&format!(
        "wpkh([{}/84'/0'/0']{}/0/*)",
        fingerprint(&state),
        xpub(&state, "m/84'/0'/1'")
    ));
    // A wallet is added with no key loaded; the key then comes.
    let mut empty = started(&view);
    assert!(wallet_answer(add_wallet(&mut empty, &cx, 1, good)).is_ok());
    assert!(wallet_answer(add_wallet(&mut empty, &cx, 2, forged)).is_ok());
    assert_eq!(empty.wallets().len(), 2);
    let _ = add_words(&mut empty, &cx, 3);
    assert_eq!(empty.wallets().len(), 1);
}

/// A wallet of the checksum `6kjg6089`, of public test keys (`main`'s `WALLET_ID_FIRST`).
const FIRST: &str = concat!(
    "wsh(sortedmulti(2,[9a6a2580/48h/1h/0h/2h]tpubDFZk17LmJpm9HZWfxoggu7yC1KeUm26JA2gCHnCXdo9oV",
    "PnpGZb9ErVXmiRiDMBgTiQ9oNdC3TDE4PvVy7eMvubhZqkcrPyCkiZvzWBVqrr/<0;1>/*,[5d388376/48h/1h/0h",
    "/2h]tpubDFcsPThm5auRC835VVQsJ4U3cwqobwd2NUsMBHh7ngRtyRVFtKcWrWMUK5jQ6nFmUVfC5aLckrGaPSkRkx",
    "DYZL2Qxf3weKxbYb4uSvdc5fb/<0;1>/*,[cf2e083d/48h/1h/0h/2h]tpubDFUzvqxLm1V5MSw6HUgSCEWVUVfzF",
    "UtPD9hbnCg1uWKdUX9PqYpBqLvcBgDCWfDWZKUMQeczGQyccANPFYyK9nhTcszQGCZrKXDzVacHUzh/<0;1>/*))#6",
    "kjg6089",
);

/// Another wallet of [`FIRST`]'s checksum: threshold 1, another origin.
const TWIN: &str = concat!(
    "wsh(sortedmulti(1,[9a6a2580/48h/1h/0h/2h]tpubDFZk17LmJpm9HZWfxoggu7yC1KeUm26JA2gCHnCXdo9oV",
    "PnpGZb9ErVXmiRiDMBgTiQ9oNdC3TDE4PvVy7eMvubhZqkcrPyCkiZvzWBVqrr/<0;1>/*,[5d388376/48h/1h/0h",
    "/2h]tpubDFcsPThm5auRC835VVQsJ4U3cwqobwd2NUsMBHh7ngRtyRVFtKcWrWMUK5jQ6nFmUVfC5aLckrGaPSkRkx",
    "DYZL2Qxf3weKxbYb4uSvdc5fb/<0;1>/*,[05764152/48h/1h/107727000h/2h]tpubDFUzvqxLm1V5MSw6HUgSC",
    "EWVUVfzFUtPD9hbnCg1uWKdUX9PqYpBqLvcBgDCWfDWZKUMQeczGQyccANPFYyK9nhTcszQGCZrKXDzVacHUzh/<0;",
    "1>/*))#6kjg6089",
);

/// Invariant: A wallet whose check passed stays checked across a lock: added again it reads checked, and one never checked does not. The lock carries its id alone, never its descriptor or a key of it.
/// Regression: Every lock forgot which wallets were checked, so Spend from a backup asked for the check again on a wallet checked minutes before; or the lock carried the descriptor to know it by.
/// Owner: app
/// Holds: main `memory/mod.rs` (`checked-wallets`).
#[test]
fn a_wallet_checked_stays_checked_across_a_lock() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    add_words(&mut state, &cx, 1);
    let own = own_wallet(&state);
    let descriptor = own.to_descriptor_checksummed();
    assert!(wallet_answer(add_wallet(&mut state, &cx, 2, own)).is_ok());
    let id = state.wallets()[0].id;
    assert!(!state.wallets()[0].checked);
    let mark = Change::MarkChecked(session::MarkChecked(id));
    let _ = give(&mut state, &cx, 3, mark);

    let mut carried = Lockbox::empty();
    carry(&mut state, &mut carried);
    state.at_lock();
    assert!(state.wallets().is_empty());
    let mut next = start(&mut carried, &view.ctx()).0;
    add_words(&mut next, &cx, 1);
    let again = read(descriptor.as_str());
    assert!(wallet_answer(add_wallet(&mut next, &cx, 2, again)).is_ok());
    assert!(next.wallets()[0].checked);

    let mut fresh = started(&view);
    add_words(&mut fresh, &cx, 1);
    let never = read(descriptor.as_str());
    assert!(wallet_answer(add_wallet(&mut fresh, &cx, 2, never)).is_ok());
    assert!(!fresh.wallets()[0].checked);
}

/// Invariant: The mark a lock carries is the checked wallet's own: another wallet of the same 8-character checksum, added after the lock to the same session, is not checked.
/// Regression: Every wallet added after a lock read as checked once any one was, or the mark was known by the checksum and a wallet with another threshold took it.
/// Owner: app
/// Holds: main `tests/all/wallet_id.rs` (`a_lock_keeps_the_two_wallets_apart`).
#[test]
fn a_lock_keeps_the_checked_wallet_and_its_twin_apart() {
    let view = TestView::device_on(Network::Testnet).with_selftest_passed();
    let cx = view.ctx();
    let add = |state: &mut State, n: u32, text: &str| {
        let asked = wallet_answer(add_wallet(state, &cx, n, read(text)));
        let Err(AddRefusal::Unconfirmed(sheet)) = asked else {
            panic!("the sheet that shows the keys is asked first");
        };
        let confirm = Change::ConfirmWallet(session::ConfirmWallet(sheet));
        match only_done(give(state, &cx, n + 1, confirm)) {
            session::Done::ConfirmWallet(Ok(wallet)) => wallet,
            _ => panic!("the wallet is not added"),
        }
    };
    let mut state = started(&view);
    let first = add(&mut state, 1, FIRST);
    let mark = Change::MarkChecked(session::MarkChecked(first));
    let _ = give(&mut state, &cx, 3, mark);

    let mut carried = Lockbox::empty();
    carry(&mut state, &mut carried);
    state.at_lock();
    let mut next = start(&mut carried, &view.ctx()).0;
    let (twin, first) = (add(&mut next, 4, TWIN), add(&mut next, 6, FIRST));
    let checked = |id| next.wallet(id).is_some_and(|w| w.checked);
    assert!(checked(first) && !checked(twin));
}

/// Invariant: After a lock the session holds no wallet, no wallet waiting for its sheet and no file; what crosses is the Outbox and the Inbox files that cannot hold a secret, moved.
/// Regression: A lock leaves the wallets or a queued sheet in the state, or carries an Inbox file that may hold a secret.
/// Owner: app
#[test]
fn a_lock_leaves_no_wallet_no_sheet_and_no_secret_file() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    add_words(&mut state, &cx, 1);
    let own = own_wallet(&state);
    assert!(wallet_answer(add_wallet(&mut state, &cx, 2, own)).is_ok());
    let multi = read(&format!(
        "wsh(sortedmulti(1,[{}/48'/0'/0'/2']{}/0/*,[deadbeef/48'/0'/1'/2']{}/0/*))",
        fingerprint(&state),
        xpub(&state, "m/48'/0'/0'/2'"),
        xpub(&state, "m/48'/0'/1'/2'"),
    ));
    assert!(wallet_answer(add_wallet(&mut state, &cx, 3, multi)).is_err());
    let bytes = |text: &str| faraday_port::bytes::Bytes::new(text.as_bytes().to_vec());
    state.files.add(
        FileBox::Inbox,
        Text::of("words.txt"),
        bytes("some text"),
        FileKind::Other,
    );
    state.files.add(
        FileBox::Inbox,
        Text::of("signed.psbt"),
        bytes("public"),
        FileKind::Psbt,
    );
    assert!(matches!(
        only_done(give(
            &mut state,
            &cx,
            4,
            put_change("note.txt", "for the stick", false)
        )),
        session::Done::PutOutbox(Ok(_))
    ));
    let held = state.holds();
    assert!(held.session);

    let mut carried = Lockbox::empty();
    carry(&mut state, &mut carried);
    let inbox = carried.take_files(FileBox::Inbox);
    assert!(matches!(inbox.as_slice(), [(name, _)] if name.as_str() == "signed.psbt"));
    // The Outbox the session put crosses whole and is there again at the next start.
    let outbox = carried.take_files(FileBox::Outbox);
    assert!(matches!(
        outbox.as_slice(),
        [(name, bytes)]
            if name.as_str() == "note.txt" && bytes.expose() == picture("for the stick").expose()
    ));
    let mut carried_again = Lockbox::empty();
    for (name, bytes) in outbox {
        carried_again.put_file(FileBox::Outbox, name, bytes);
    }
    let next = start(&mut carried_again, &view.ctx()).0;
    assert!(matches!(next.outbox(), [f] if f.name.as_str() == "note.txt" && !f.secret));

    // Files that come after the carry took the lists go with the state.
    let _ = arrive(&mut state, &cx, 5, "late.txt", PHRASE.as_bytes());
    let _ = give(&mut state, &cx, 6, put_change("late.png", "late", false));
    assert!(!state.inbox().is_empty() && !state.outbox().is_empty());
    state.at_lock();
    assert!(state.wallets().is_empty() && state.wallets.asked() == 0);
    assert!(state.inbox().is_empty() && state.outbox().is_empty());
    assert!(!state.holds().session);
}

/// Invariant: A key held for its backup, or a sealed vault in the Outbox, marks the carry as the only copy.
/// Regression: A lock hands on a vault or a key with no mark, and a failed keep then loses the only copy.
/// Owner: app
#[test]
fn the_carry_is_the_only_copy_for_a_held_key_and_for_a_sealed_vault() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();

    let mut state = started(&view);
    let mut carried = Lockbox::empty();
    carry(&mut state, &mut carried);
    assert!(!carried.only_copy());

    let key = add_words(&mut state, &cx, 1);
    let _ = give(&mut state, &cx, 2, Change::Hold(session::Hold(key)));
    let mut carried = Lockbox::empty();
    carry(&mut state, &mut carried);
    assert!(carried.only_copy());

    // A vault file as a lock carries it: read again at the start, by what its header says.
    let mut carried = Lockbox::empty();
    carried.put_file(FileBox::Outbox, Text::of("vault.kdbx"), vault_bytes());
    let mut state = start(&mut carried, &view.ctx()).0;
    assert!(matches!(state.outbox(), [f] if f.kind == FileKind::Vault));
    let mut carried = Lockbox::empty();
    carry(&mut state, &mut carried);
    assert!(carried.only_copy());
    assert_eq!(carried.take_files(FileBox::Outbox).len(), 1);
}

/// Invariant: A key made here and not yet written to its backup stays held across a lock and the restart after it, with no other entry carried: typed in again, it is listed among what waits (`waiting()`). A key whose backup was written is not held after the restart.
/// Regression: The holds are not carried (`main`'s `backup-gate` was not ported), so a lock opens the gate and the key signs before its only copy is written.
/// Owner: app
#[test]
fn a_key_unwritten_at_a_lock_is_held_again_after_the_restart() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let key = add_words(&mut state, &cx, 1);
    let _ = give(&mut state, &cx, 2, Change::Hold(session::Hold(key)));
    let mut carried = Lockbox::empty();
    carry(&mut state, &mut carried);
    state.at_lock();

    let mut next = start(&mut carried, &view.ctx()).0;
    // The hold stays with nothing here to hold: the next lock carries it again.
    assert!(next.waiting().is_empty() && next.holds().session);
    let mut again = Lockbox::empty();
    carry(&mut next, &mut again);
    assert!(again.only_copy());
    let typed = add_words(&mut next, &cx, 3);
    assert!(matches!(next.waiting(), [WaitingItem::Held(held)] if *held == typed));

    // Its backup written: released, so the next lock carries no hold and the restart holds none.
    let _ = give(&mut next, &cx, 4, Change::Release(session::Release(typed)));
    let mut carried = Lockbox::empty();
    carry(&mut next, &mut carried);
    let mut after = start(&mut carried, &view.ctx()).0;
    let _ = add_words(&mut after, &cx, 5);
    assert!(after.waiting().is_empty() && !after.holds().session);
}

/// Invariant: A change of mode the person chose carries no hold of a key.
/// Regression: The holds cross a change of mode, where `main` kept nothing.
/// Owner: app
#[test]
fn a_chosen_change_of_mode_carries_no_hold() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let key = add_words(&mut state, &cx, 1);
    let _ = give(&mut state, &cx, 2, Change::Hold(session::Hold(key)));
    let mut carried = Lockbox::empty();
    carry(&mut state, &mut carried);
    carried.entries.keep_for_a_change();
    let mut after = start(&mut carried, &view.ctx()).0;
    let _ = add_words(&mut after, &cx, 3);
    assert!(after.waiting().is_empty());
}

/// Invariant: A bad byte, an unknown version line, a repeated line or lines past the limit in the carried holds cost only their own lines: every other hold is kept.
/// Regression: One bad byte or another version drops the whole entry and releases every hold, or an entry of a million lines is read.
/// Owner: app
#[test]
fn the_carried_holds_cost_only_their_bad_lines() {
    use faraday_kernel::CarryValue;
    let (a, b) = ("ab".repeat(32), "cd".repeat(32));
    let mut bytes = format!("held-keys 99\n{a}\n").into_bytes();
    bytes.extend_from_slice(b"\xff\n");
    bytes.extend_from_slice(format!("{b}\n{a}\n").as_bytes());
    let held = crate::holds::HeldKeys::decode(&bytes).expect("read");
    assert_eq!(
        held.encode().expose(),
        format!("held-keys 1\n{a}\n{b}\n").as_bytes()
    );

    // A hold a backup flow keeps says so, with the key's fingerprint; what is not known after the
    // digits, a word or a fingerprint that is none, leaves the hold.
    let c = "ef".repeat(32);
    let bytes = format!("held-keys 1\n{a} flow 0a0b0c0d\n{b} other\n{c} flow 0a0b\n");
    let held = crate::holds::HeldKeys::decode(bytes.as_bytes()).expect("read");
    assert_eq!(
        held.encode().expose(),
        format!("held-keys 1\n{a} flow 0a0b0c0d\n{b}\n{c}\n").as_bytes()
    );

    let many: String = (0..5000u32).map(|n| format!("{n:064x}\n")).collect();
    let held = crate::holds::HeldKeys::decode(many.as_bytes()).expect("read");
    assert_eq!(held.0.len(), 1024);
}

/// The bytes of a real vault file: a published vector, read by its header.
fn vault_bytes() -> faraday_port::bytes::Bytes {
    faraday_port::bytes::Bytes::new(
        include_bytes!(
            "../../../../tools/vectors/kdbx/pykeepass-chacha20-argon2id-plain-history.kdbx"
        )
        .to_vec(),
    )
}

/// Invariant: The session's read of its vault files follows the Inbox and the Outbox as they change: one vault file by its name, several, none once they are removed, and none after a lock.
/// Regression: The way to a vault read a stale count and offered to unlock a vault file that was gone, or to make one beside one waiting.
/// Owner: app
#[test]
fn the_vault_files_read_follows_the_files() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut carried = Lockbox::empty();
    carried.put_file(FileBox::Outbox, Text::of("vault.kdbx"), vault_bytes());
    let mut state = start(&mut carried, &cx).0;
    assert_eq!(
        *state.vault_files(),
        session::VaultFiles::One(Text::of("vault.kdbx"))
    );
    let _ = give(
        &mut state,
        &cx,
        1,
        Change::PutInbox(session::PutInbox {
            name: Text::of("other.kdbx"),
            bytes: vault_bytes(),
            scanned: false,
        }),
    );
    assert_eq!(*state.vault_files(), session::VaultFiles::Several);
    let outbox = state.outbox()[0].id;
    let _ = give(
        &mut state,
        &cx,
        2,
        Change::RemoveFile(session::RemoveFile(outbox)),
    );
    assert_eq!(
        *state.vault_files(),
        session::VaultFiles::One(Text::of("other.kdbx"))
    );
    state.at_lock();
    assert_eq!(*state.vault_files(), session::VaultFiles::None);
}

/// Invariant: A file read from a stick is known to be on one, over a lock too, and a scanned one is not, until the same file is read from a stick; a scan of it afterwards changes nothing.
/// Regression: A scanned file was said to be from the stick, so that a change of mode, which empties Files, named it as safe where it was the only copy.
/// Owner: app
#[test]
fn a_file_is_on_a_stick_only_where_it_was_read_from_one() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let descriptor = faraday_testkit::kits()[0].descriptor.clone();
    let put = |state: &mut State, n: u32, name: &str, scanned: bool| {
        let bytes = faraday_port::bytes::Bytes::new(descriptor.as_bytes().to_vec());
        let name = Text::of(name);
        let put = session::PutInbox {
            name,
            bytes,
            scanned,
        };
        let _ = give(state, &cx, n, Change::PutInbox(put));
    };
    let on = |state: &State| -> Vec<(String, bool)> {
        let inbox = state.inbox().iter();
        inbox
            .map(|f| (f.name.as_str().to_owned(), state.read_from_stick(f.id)))
            .collect()
    };
    let said = |a: bool, b: bool| vec![("read.txt".to_owned(), a), ("seen.txt".to_owned(), b)];
    put(&mut state, 1, "read.txt", false);
    put(&mut state, 2, "seen.txt", true);
    assert_eq!(on(&state), said(true, false));
    let mut carried = Lockbox::empty();
    carry(&mut state, &mut carried);
    let mut state = start(&mut carried, &cx).0;
    assert_eq!(on(&state), said(true, false), "over a lock");
    put(&mut state, 3, "seen.txt", false);
    put(&mut state, 4, "read.txt", true);
    assert_eq!(on(&state), said(true, true));
}

/// Invariant: A file put in the Outbox under a name already there replaces it; renaming onto another file's name, in letters of either case, is refused; a write marks the file written only for the bytes it holds.
/// Regression: Two files of one name in the Outbox, one written over the other on a stick, or a file marked written for other bytes.
/// Owner: app
#[test]
fn the_outbox_keeps_one_file_to_a_name_and_marks_only_what_was_written() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let put = |state: &mut State, n: u32, name: &str, text: &str| {
        let fx = give(
            state,
            &cx,
            n,
            Change::PutOutbox(session::PutOutbox {
                name: Text::of(name),
                bytes: picture(text),
                admit: Admit::Public(PublicFile::Picture),
            }),
        );
        match fx.dones.into_iter().next() {
            Some((_, Done::Session(session::Done::PutOutbox(Ok(file))))) => file,
            _ => panic!("the file was refused"),
        }
    };
    let first = put(&mut state, 1, "a.txt", "one");
    let _ = put(&mut state, 2, "A.TXT", "two");
    assert_eq!(state.outbox().len(), 1);
    let b = put(&mut state, 3, "b.txt", "three");
    assert_eq!(state.outbox().len(), 2);
    assert!(state.outbox().iter().all(|f| f.id != first));

    let fx = give(
        &mut state,
        &cx,
        4,
        Change::RenameFile(session::RenameFile {
            file: b,
            name: Text::of("a.TXT"),
        }),
    );
    assert!(matches!(
        fx.dones.into_iter().next(),
        Some((
            _,
            Done::Session(session::Done::RenameFile(Err(Refusal::NameTaken(_))))
        ))
    ));
    let free = Change::RenameFile(session::RenameFile {
        file: b,
        name: Text::of("c.txt"),
    });
    assert!(tells_renamed(&give(&mut state, &cx, 40, free)));

    let sha =
        |text: &str| faraday_port::storage::Sha256(faraday_crypto::sha256(picture(text).expose()));
    let written = |state: &mut State, n: u32, sha| {
        let fx = give(
            state,
            &cx,
            n,
            Change::MarkWritten(session::MarkWritten { file: b, sha }),
        );
        matches!(
            fx.dones.into_iter().next(),
            Some((_, Done::Session(session::Done::MarkWritten(Ok(())))))
        )
    };
    assert!(!written(&mut state, 5, sha("other")));
    assert_eq!(state.outbox().len(), 2);
    assert!(written(&mut state, 6, sha("three")));
    assert_eq!(state.outbox().len(), 1);
}

/// Invariant: A file put beside one of its name never replaces it: each different file keeps its own name (`a.txt`, `a-2.txt`, then `A-3.TXT` for a third put as `A.TXT`: taken in letters of either case, named in the letters asked), the answer says the name it got, and the same file put again is answered with the name it already has and is not listed twice; a replacing put still replaces.
/// Regression: A part file put beside another of its name over it, losing a signed part (main 1a5cc4e15, 3da328e7c).
/// Owner: app
#[test]
fn a_file_put_beside_keeps_the_one_waiting_and_says_its_name() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let mut next = 0;
    let mut beside = |state: &mut State, name: &str, text: &str| {
        next += 1;
        let fx = give(
            state,
            &cx,
            next,
            Change::PutOutboxBeside(session::PutOutboxBeside {
                name: Text::of(name),
                bytes: picture(text),
                admit: Admit::Public(PublicFile::Picture),
            }),
        );
        match only_done(fx) {
            session::Done::PutOutboxBeside(Ok(placed)) => placed,
            _ => panic!("the file was refused"),
        }
    };
    let one = beside(&mut state, "a.txt", "one");
    let two = beside(&mut state, "a.txt", "two");
    let three = beside(&mut state, "A.TXT", "three");
    assert_eq!(
        [one.name.as_str(), two.name.as_str(), three.name.as_str()],
        ["a.txt", "a-2.txt", "A-3.TXT"]
    );
    assert_eq!(state.outbox().len(), 3);
    let again = beside(&mut state, "a.txt", "one");
    assert_eq!(again, one);
    assert_eq!(state.outbox().len(), 3);

    // The replacing put is a file's own earlier pass: it still goes over the file of its name.
    let fx = give(&mut state, &cx, 90, put_change("a.txt", "newer", false));
    assert!(matches!(only_done(fx), session::Done::PutOutbox(Ok(_))));
    assert_eq!(state.outbox().len(), 3);
    assert!(state.outbox().iter().all(|f| f.id != one.file));
}

/// Invariant: A file put over its earlier copy replaces only a file of its name whose SHA-256 is one of the copies named, in the same change, and says the file gone; a file of its name that is not one goes beside under the first name free in the Outbox and the Inbox; a refused put leaves the earlier copy as it was.
/// Regression: A seal replaced a KeePass export or another file of the same name in the Outbox, or went beside its own earlier copy so the old passphrase still opened a file left in Files, or a copy went over the original (main ca8d2fddb, e06019dd8).
/// Owner: app
#[test]
fn a_file_put_over_replaces_its_own_earlier_copy_and_nothing_else() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let sha = |text: &str| faraday_crypto::sha256(picture(text).expose());
    let mut next = 0;
    let mut over = |state: &mut State,
                    name: &str,
                    bytes: faraday_port::bytes::Bytes,
                    copies: Vec<[u8; 32]>| {
        next += 1;
        let fx = give(
            state,
            &cx,
            next,
            Change::PutOutboxOver(session::PutOutboxOver {
                name: Text::of(name),
                bytes,
                admit: Admit::Public(PublicFile::Picture),
                copies,
            }),
        );
        let gone: Vec<_> = fx
            .outs
            .iter()
            .filter_map(|o| match o {
                Top::Shared(Changed::Session(session::Changed::FileGone(f))) => Some(*f),
                _ => None,
            })
            .collect();
        (only_done(fx), gone)
    };
    let placed = |done: session::Done| match done {
        session::Done::PutOutboxOver(Ok(placed)) => placed,
        _ => panic!("the file was refused"),
    };
    let (one, _) = over(&mut state, "a.txt", picture("one"), Vec::new());
    let one = placed(one);
    assert_eq!(one.name.as_str(), "a.txt");

    // Its own earlier copy is replaced, in either case of its name.
    let (two, gone) = over(&mut state, "A.TXT", picture("two"), vec![sha("one")]);
    let two = placed(two);
    assert_eq!(gone, vec![one.file]);
    assert_eq!(state.outbox().len(), 1);
    assert_eq!(two.name.as_str(), "A.TXT");

    // A file of its name that is not a copy named stays, and the put goes beside it.
    let (three, gone) = over(&mut state, "a.txt", picture("three"), vec![sha("one")]);
    let three = placed(three);
    assert!(gone.is_empty());
    assert_eq!(three.name.as_str(), "a-2.txt");
    assert_eq!(state.outbox().len(), 2);

    // A name the Inbox holds is taken too.
    let _ = give(
        &mut state,
        &cx,
        60,
        Change::PutInbox(session::PutInbox {
            name: Text::of("b.txt"),
            bytes: picture("inbox"),
            scanned: false,
        }),
    );
    let (four, _) = over(&mut state, "b.txt", picture("four"), vec![sha("inbox")]);
    assert_eq!(placed(four).name.as_str(), "b-2.txt");

    // A refused put takes nothing out.
    let (refused, gone) = over(
        &mut state,
        "a-2.txt",
        faraday_port::bytes::Bytes::new(PHRASE.as_bytes().to_vec()),
        vec![sha("three")],
    );
    assert!(matches!(
        refused,
        session::Done::PutOutboxOver(Err(Refusal::SecretNotHeld))
    ));
    assert!(gone.is_empty());
    assert!(state.outbox().iter().any(|f| f.id == three.file));
}

/// Invariant: A file put beside is refused when its bytes read as a secret and the person did not hold to save it as it is, as the replacing put refuses it; nothing is listed.
/// Regression: The beside put taking a seed phrase into the Outbox without the person's hold.
/// Owner: app
#[test]
fn a_secret_put_beside_without_the_hold_is_refused() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let fx = give(
        &mut state,
        &cx,
        1,
        Change::PutOutboxBeside(session::PutOutboxBeside {
            name: Text::of("words.txt"),
            bytes: faraday_port::bytes::Bytes::new(PHRASE.as_bytes().to_vec()),
            admit: Admit::Public(PublicFile::Wallet),
        }),
    );
    assert!(matches!(
        only_done(fx),
        session::Done::PutOutboxBeside(Err(Refusal::SecretNotHeld))
    ));
    assert!(state.outbox().is_empty());
}

/// Invariant: A pair of files that share a stem is put beside what the Outbox and the Inbox hold under either name, under one suffix for both (`a.png` and `a.kef`, then `a-2.png` and `a-2.kef`), a name held in the Inbox by another file counts as taken, and the same pair put again is not listed twice.
/// Regression: A picture and its `.kef` put one at a time took different suffixes, so the pair no longer shared a stem.
/// Owner: app
/// Over 0.1 s: each picture is a full code, read back.
#[test]
fn a_pair_put_beside_keeps_one_stem_and_goes_beside_any_file() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let bytes = |t: &str| faraday_port::bytes::Bytes::new(t.as_bytes().to_vec());
    let mut next = 0;
    let mut pair = |state: &mut State, png: &str, kef: &str, text: &str| {
        next += 1;
        let fx = give(
            state,
            &cx,
            next,
            Change::PutOutboxPairBeside(session::PutOutboxPairBeside {
                png: Some((Text::of(png), picture(text))),
                file: (Text::of(kef), picture(text)),
                admit: Admit::Public(PublicFile::Picture),
            }),
        );
        assert!(
            fx.outs.iter().all(|o| matches!(
                o,
                Top::Shared(Changed::Session(session::Changed::FileCame(_)))
            )),
            "a pair put beside sends no FileGone"
        );
        match only_done(fx) {
            session::Done::PutOutboxPairBeside(Ok(placed)) => placed,
            _ => panic!("the pair was refused"),
        }
    };
    let names = |p: &session::PlacedPair| {
        (
            p.png.as_ref().map(|x| x.name.as_str().to_owned()),
            p.file.name.as_str().to_owned(),
        )
    };
    let one = pair(&mut state, "a.png", "a.kef", "one");
    assert_eq!(names(&one), (Some("a.png".into()), "a.kef".into()));
    // Only the picture's name is taken by another file: the pair moves on together.
    let _ = give(&mut state, &cx, 50, put_change("b.png", "other", false));
    let two = pair(&mut state, "b.png", "b.kef", "two");
    assert_eq!(names(&two), (Some("b-2.png".into()), "b-2.kef".into()));
    let three = pair(&mut state, "a.png", "a.kef", "three");
    assert_eq!(names(&three), (Some("a-2.png".into()), "a-2.kef".into()));
    let again = pair(&mut state, "a.png", "a.kef", "one");
    assert_eq!(again, one);
    assert_eq!(state.outbox().len(), 7);
    // A name Files holds for another file is taken too.
    let _ = give(
        &mut state,
        &cx,
        60,
        Change::PutInbox(session::PutInbox {
            name: Text::of("c.png"),
            bytes: bytes("inbox"),
            scanned: false,
        }),
    );
    let four = pair(&mut state, "c.png", "c.kef", "four");
    assert_eq!(names(&four), (Some("c-2.png".into()), "c-2.kef".into()));
}

/// The person's hold for exactly these bytes, or a wallet's public file said by kind (a file the
/// reader names, here a secret's own format, which the Outbox refuses all the same).
fn held(secret: bool, bytes: &[u8]) -> Admit {
    if secret {
        Admit::Held(consent(bytes))
    } else {
        Admit::Public(PublicFile::Wallet)
    }
}

/// The consent of a hold held to its end for exactly these bytes.
fn consent(bytes: &[u8]) -> Consent {
    let hold = faraday_app_test::hold_done()
        .take()
        .expect("a hold held to its end");
    Consent::held(faraday_app_test::test_compute(), &hold, bytes)
}

/// What a lock carries, as the runtime holds it: the entries, and the files it hands the session
/// alone.
struct Lockbox {
    entries: Carried,
    files: CarriedFiles,
}

impl Lockbox {
    fn empty() -> Lockbox {
        Lockbox {
            entries: Carried::empty(),
            files: CarriedFiles::empty(),
        }
    }

    fn put_file(
        &mut self,
        to: faraday_kernel::FileBox,
        name: Text,
        bytes: faraday_port::bytes::Bytes,
    ) {
        self.files.put_file(to, name, bytes);
    }

    fn take_files(&mut self, from: faraday_kernel::FileBox) -> faraday_port::storage::Files {
        self.files.take_files(from)
    }

    fn only_copy(&self) -> bool {
        self.files.only_copy()
    }
}

/// The session's carry at a lock, its files with it.
fn carry(state: &mut State, into: &mut Lockbox) {
    Session::carry_with_files(state, &mut into.entries, &mut into.files);
}

/// The session started from what a lock carried, its files with it.
fn start(
    from: &mut Lockbox,
    cx: &Ctx<'_>,
) -> (State, faraday_kernel::Effects<Msg, faraday_kernel::Top>) {
    let files = core::mem::replace(&mut from.files, CarriedFiles::empty());
    Session::start_with_files(&mut from.entries, files, cx)
}

/// A Lightning node's id: secp256k1's generator, compressed.
const NODE_ID: &str = "0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";

/// A public code's picture with the remark `text`: a node id's code as a small PNG. The remark
/// tells one picture's bytes from another's.
fn picture(text: &str) -> faraday_port::bytes::Bytes {
    small_picture(faraday_codec::qr::Payload::Bytes(NODE_ID.as_bytes()), text)
}

/// The code of `payload` as a small PNG with the remark `text`: [`code_picture`]'s, at Faraday's
/// own size, takes seconds to read back in a debug build.
fn small_picture(
    payload: faraday_codec::qr::Payload<'_>,
    text: &str,
) -> faraday_port::bytes::Bytes {
    let c = faraday_app_test::test_compute();
    let code =
        faraday_codec::qr::encode(c, payload, faraday_codec::qr::Ecc::Medium).expect("a code");
    let png = faraday_port::bytes::Bytes::new(faraday_codec::png::qr_png(&code, 4));
    with_a_text_chunk(&png, text)
}

/// The picture of the code of `payload`, labelled `label`, as Faraday writes one.
fn code_picture(
    payload: faraday_codec::qr::Payload<'_>,
    label: &str,
) -> faraday_port::bytes::Bytes {
    let c = faraday_app_test::test_compute();
    let code =
        faraday_codec::qr::encode(c, payload, faraday_codec::qr::Ecc::Medium).expect("a code");
    let png = faraday_organisms::labelled_png(c, &code, label, &[]);
    faraday_port::bytes::Bytes::new(png.expose().to_vec())
}

/// A pair sharing `text`: held to save as it is, or, public, a code's picture beside its picture.
fn pair_change(png: &str, kef: &str, text: &str, secret: bool) -> Change {
    let (file, admit) = if secret {
        (
            faraday_port::bytes::Bytes::new(text.as_bytes().to_vec()),
            held(true, text.as_bytes()),
        )
    } else {
        (picture(text), Admit::Public(PublicFile::Picture))
    };
    Change::PutOutboxPairBeside(session::PutOutboxPairBeside {
        png: Some((Text::of(png), picture(text))),
        file: (Text::of(kef), file),
        admit,
    })
}

/// Invariant: A secret no reader names (a password as plain text) is refused at the Outbox whatever public file it is said to be; with the person's hold for its bytes it goes in, and after a lock it is the one file the Outbox holds, still marked held.
/// Regression: The Outbox let in any file that did not read as a known secret, so a password or a secret of a format Faraday does not read crossed a lock with no hold.
/// Owner: app
#[test]
fn a_secret_of_no_known_format_enters_the_outbox_only_with_its_hold() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let password = "Tr0ub4dor&3 is my passphrase";
    let put = |admit| {
        Change::PutOutbox(session::PutOutbox {
            name: Text::of("password.txt"),
            bytes: faraday_port::bytes::Bytes::new(password.as_bytes().to_vec()),
            admit,
        })
    };
    let kinds = [
        PublicFile::Psbt,
        PublicFile::Transaction,
        PublicFile::SignedMessage,
        PublicFile::Wallet,
        PublicFile::AccountKey,
        PublicFile::Sheet,
        PublicFile::Gpg,
        PublicFile::Enrolment,
        PublicFile::EfiImage,
        PublicFile::Sealed,
        PublicFile::Picture,
    ];
    for (n, kind) in (1..).zip(kinds) {
        let done = only_done(give(&mut state, &cx, n, put(Admit::Public(kind))));
        assert!(
            matches!(done, session::Done::PutOutbox(Err(Refusal::SecretNotHeld))),
            "a password said to be {kind:?} was let in"
        );
    }
    assert!(listed(&state).is_empty());
    let done = only_done(give(
        &mut state,
        &cx,
        20,
        put(Admit::Held(consent(password.as_bytes()))),
    ));
    assert!(matches!(done, session::Done::PutOutbox(Ok(_))));
    let mut carried = Lockbox::empty();
    carry(&mut state, &mut carried);
    let next = start(&mut carried, &view.ctx()).0;
    assert_eq!(listed(&next), vec![("password.txt".to_owned(), true)]);
}

/// Invariant: Bitcoin Core's import file of a wallet, for Core 29 or later and for Core before it, goes in the Outbox with no hold as a wallet's public file, and is there after a lock; one with a seed's words put in it, or with anything of it changed, is refused.
/// Regression: The file starts as a JSON list, which the wallet reader does not take in, so it was read as no wallet's file and refused: Bitcoin Core's file could not be made at all.
/// Owner: app
#[test]
fn bitcoin_cores_import_file_enters_the_outbox() {
    use faraday_bip::core_import::{Rescan, import_descriptors, import_descriptors_pair};
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let c = faraday_app_test::test_compute();
    let wallet = WalletPolicy::parse_any(c, &faraday_testkit::savings());
    let wallet = wallet.expect("the wallet");
    let descriptor = wallet.to_descriptor_checksummed();
    let one = import_descriptors(&descriptor, Rescan::Start);
    let pair = import_descriptors_pair(&wallet).expect("a file for Core before 29");
    let put = |name: &str, text: &str| {
        Change::PutOutbox(session::PutOutbox {
            name: Text::of(name),
            bytes: faraday_port::bytes::Bytes::new(text.as_bytes().to_vec()),
            admit: Admit::Public(PublicFile::Wallet),
        })
    };
    let words = faraday_testkit::test_seeds()[0].words;
    let with_words = format!("\"note\": \"{words}\",\n    \"active\"");
    for (n, name, file) in [(1, "core.json", &one), (4, "core-before-29.json", &pair)] {
        let words_in = file.replacen("\"active\"", &with_words, 1);
        let changed = file.replacen("999", "998", 1);
        for (n, other) in [(n, words_in), (n + 1, changed)] {
            assert_ne!(other, *file);
            let done = only_done(give(&mut state, &cx, n, put(name, &other)));
            assert!(matches!(
                done,
                session::Done::PutOutbox(Err(Refusal::SecretNotHeld))
            ));
        }
        let done = only_done(give(&mut state, &cx, n + 2, put(name, file)));
        assert!(matches!(done, session::Done::PutOutbox(Ok(_))));
    }
    let mut carried = Lockbox::empty();
    carry(&mut state, &mut carried);
    let next = start(&mut carried, &view.ctx()).0;
    let files = ["core-before-29.json", "core.json"].map(|n| (n.to_owned(), false));
    assert_eq!(listed(&next), files);
}

/// `text` as the pictures of its BBQr parts, each `part` bytes of it.
fn parts_of(text: &str, part: usize) -> Vec<(Text, faraday_port::bytes::Bytes)> {
    faraday_qr::bbqr::encode('U', text.as_bytes(), part)
        .expect("the parts")
        .iter()
        .enumerate()
        .map(|(n, p)| {
            let code = faraday_codec::qr::Payload::Alphanumeric(p.as_bytes());
            (
                Text::formatted(format_args!("parts-{}.png", n + 1)),
                small_picture(code, "part"),
            )
        })
        .collect()
}

/// Invariant: The pictures of a wallet description's parts go in the Outbox together with no hold; the parts of a seed's words, and a description's parts with one missing or with a picture over (a seed's), are refused and none of them goes in.
/// Regression: Each part was asked to be a public code alone, so a description too long for one code never went out as pictures; or a secret cut in parts went out, as no part reads as one.
/// Owner: app
/// Over 0.1 s: each picture is a full code, read back.
#[test]
fn a_texts_parts_enter_the_outbox_only_whole_and_public() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let put = |files| Change::PutOutboxParts(session::PutOutboxParts { files });
    let wallet = faraday_testkit::savings();
    let mut short = parts_of(&wallet, 200);
    assert!(short.len() > 2);
    let _ = short.pop();
    let words = faraday_testkit::test_seeds()[0].words;
    let mut over = parts_of(&wallet, 200);
    let seed = small_picture(faraday_codec::qr::Payload::Bytes(words.as_bytes()), "part");
    over.push((Text::of("parts-over.png"), seed));
    for (n, files) in (1..).zip([parts_of(words, 20), short, over]) {
        assert!(matches!(
            only_done(give(&mut state, &cx, n, put(files))),
            session::Done::PutOutboxParts(Err(Refusal::SecretNotHeld))
        ));
        assert!(state.outbox().is_empty());
    }
    let whole = parts_of(&wallet, 200);
    let k = whole.len();
    assert!(matches!(
        only_done(give(&mut state, &cx, 9, put(whole))),
        session::Done::PutOutboxParts(Ok(files)) if files.len() == k
    ));
    assert_eq!(state.outbox().len(), k);
}

/// `picture`, a PNG, with `text` in a `tEXt` chunk before its end: the code it draws is unchanged.
fn with_a_text_chunk(
    picture: &faraday_port::bytes::Bytes,
    text: &str,
) -> faraday_port::bytes::Bytes {
    let png = picture.expose();
    // The end chunk is the last twelve bytes: no length, its name and its sum.
    let (body, end) = png.split_at(png.len() - 12);
    assert_eq!(&end[4..8], b"IEND");
    let mut chunk = b"tEXtComment\0".to_vec();
    chunk.extend_from_slice(text.as_bytes());
    let mut out = body.to_vec();
    out.extend_from_slice(
        &u32::try_from(chunk.len() - 4)
            .expect("a short chunk")
            .to_be_bytes(),
    );
    out.extend_from_slice(&chunk);
    out.extend_from_slice(&faraday_crypto::crc32(&chunk).to_be_bytes());
    out.extend_from_slice(end);
    faraday_port::bytes::Bytes::new(out)
}

/// Invariant: A picture goes in the Outbox as public only where its file holds no secret beside its drawing: with a seed's words in its text chunk, its code public, a single picture is refused, and so is the whole set of a text's parts where one has them; with a plain remark there the set goes in.
/// Regression: The pictures of a text's parts were let in by their codes alone, and a single picture's text chunk was not read, so a seed written beside a public code left as public.
/// Owner: app
/// Over 0.1 s: each picture is a full code, read back.
#[test]
fn a_part_whose_picture_carries_a_seed_keeps_the_whole_set_out() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let put = |files| Change::PutOutboxParts(session::PutOutboxParts { files });
    let marked = |text: &str| {
        let mut files = parts_of(&faraday_testkit::savings(), 200);
        assert!(files.len() > 2);
        files[1].1 = with_a_text_chunk(&files[1].1, text);
        files
    };
    let words = faraday_testkit::test_seeds()[0].words;
    let one = Change::PutOutbox(session::PutOutbox {
        name: Text::of("code.png"),
        bytes: with_a_text_chunk(&picture(&faraday_testkit::savings()), words),
        admit: Admit::Public(PublicFile::Picture),
    });
    assert!(matches!(
        only_done(give(&mut state, &cx, 1, one)),
        session::Done::PutOutbox(Err(Refusal::SecretNotHeld))
    ));
    assert!(matches!(
        only_done(give(&mut state, &cx, 3, put(marked(words)))),
        session::Done::PutOutboxParts(Err(Refusal::SecretNotHeld))
    ));
    assert!(state.outbox().is_empty());
    let plain = marked("the savings wallet");
    let k = plain.len();
    assert!(matches!(
        only_done(give(&mut state, &cx, 2, put(plain))),
        session::Done::PutOutboxParts(Ok(files)) if files.len() == k
    ));
}

/// Invariant: A held pair never goes over a file of the same bytes that is not held: the file stays listed with its handle, no `FileGone` is sent, and the pair is put beside it under one suffix.
/// Regression: The pair counted a name free when its holder had the same bytes whatever the hold, then replaced it and dropped its handle without a word.
/// Owner: app
#[test]
fn a_held_pair_goes_beside_an_unheld_file_of_the_same_bytes() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    // A code's picture waits as `a.kef`, not held; the held pair's file is those very bytes.
    let first = match only_done(give(&mut state, &cx, 1, put_change("a.kef", "x", false))) {
        session::Done::PutOutbox(Ok(f)) => f,
        _ => panic!("the file was refused"),
    };
    let held_pair = Change::PutOutboxPairBeside(session::PutOutboxPairBeside {
        png: Some((Text::of("a.png"), picture("x"))),
        file: (Text::of("a.kef"), picture("x")),
        admit: held(true, picture("x").expose()),
    });
    let fx = give(&mut state, &cx, 2, held_pair);
    assert!(fx.outs.iter().all(|o| !matches!(
        o,
        Top::Shared(Changed::Session(session::Changed::FileGone(_)))
    )),);
    let session::Done::PutOutboxPairBeside(Ok(placed)) = only_done(fx) else {
        panic!("the pair was refused");
    };
    assert_eq!(
        placed.png.map(|p| p.name.as_str().to_owned()).as_deref(),
        Some("a-2.png")
    );
    assert_eq!(placed.file.name.as_str(), "a-2.kef");
    assert_eq!(state.outbox().len(), 3);
    assert!(state.outbox().iter().any(|f| f.id == first));
}

/// Invariant: A file waiting under the name in other letters, with the same bytes and the same hold, is left as it is and answered with the name the Outbox lists, not the name asked.
/// Regression: The pair answered the name it asked for while the Outbox listed the file as `A.PNG`.
/// Owner: app
#[test]
fn a_pair_answers_the_name_the_outbox_lists_for_a_file_it_leaves() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let first = match only_done(give(&mut state, &cx, 1, put_change("A.PNG", "x", false))) {
        session::Done::PutOutbox(Ok(f)) => f,
        _ => panic!("the file was refused"),
    };
    let session::Done::PutOutboxPairBeside(Ok(placed)) = only_done(give(
        &mut state,
        &cx,
        2,
        pair_change("a.png", "a.kef", "x", false),
    )) else {
        panic!("the pair was refused");
    };
    let png = placed.png.unwrap_or_else(|| panic!("no picture answered"));
    assert_eq!((png.file, png.name.as_str()), (first, "A.PNG"));
    assert_eq!(placed.file.name.as_str(), "a.kef");
    assert_eq!(state.outbox().len(), 2);
}

/// Invariant: A pair whose bytes read as a secret is refused as a whole without the person's hold: neither file is listed.
/// Regression: The pair put its picture and was then refused for its file, leaving half a pair.
/// Owner: app
#[test]
fn a_pair_with_a_secret_is_refused_whole() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let fx = give(
        &mut state,
        &cx,
        1,
        Change::PutOutboxPairBeside(session::PutOutboxPairBeside {
            png: Some((Text::of("a.png"), picture("x"))),
            file: (
                Text::of("a.txt"),
                faraday_port::bytes::Bytes::new(PHRASE.as_bytes().to_vec()),
            ),
            admit: Admit::Public(PublicFile::Wallet),
        }),
    );
    assert!(matches!(
        only_done(fx),
        session::Done::PutOutboxPairBeside(Err(Refusal::SecretNotHeld))
    ));
    assert!(state.outbox().is_empty());
}

// ---- the review's fixes ----

/// `text` held to save as it is, or, public, a code's picture of it.
fn put_change(name: &str, text: &str, secret: bool) -> Change {
    if secret {
        put_bytes(name, text.as_bytes(), true)
    } else {
        Change::PutOutbox(session::PutOutbox {
            name: Text::of(name),
            bytes: picture(text),
            admit: Admit::Public(PublicFile::Picture),
        })
    }
}

fn only_done(fx: seen_type::Seen) -> session::Done {
    match fx.dones.into_iter().next() {
        Some((_, Done::Session(done))) => done,
        _ => panic!("nothing was answered"),
    }
}

const PHRASE: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                      abandon abandon about";
/// The same twelve words as a numbered list, as a seed is usually written down.
const NUMBERED: &str = "1. abandon 2. abandon 3. abandon 4. abandon 5. abandon 6. abandon \
                        7. abandon 8. abandon 9. abandon 10. abandon 11. abandon 12. about";
/// Two of the short shapes `main` refused: a WIF key and a codex32 secret.
const WIF: &str = "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn";
const CODEX32: &str = "ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw";

fn put_bytes(name: &str, bytes: &[u8], secret: bool) -> Change {
    Change::PutOutbox(session::PutOutbox {
        name: Text::of(name),
        bytes: faraday_port::bytes::Bytes::new(bytes.to_vec()),
        admit: held(secret, bytes),
    })
}

const XPRV: &str = "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";

/// The name a wallet is held under after it is added or renamed with `name`.
fn name_kept(name: &str, rename: bool) -> String {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    add_words(&mut state, &cx, 1);
    let policy = own_wallet(&state);
    let first = if rename { None } else { Some(Text::of(name)) };
    let fx = give(
        &mut state,
        &cx,
        2,
        Change::AddWallet(AddWallet {
            policy,
            name: first,
            source: WalletSource::Made,
        }),
    );
    let Ok(id) = wallet_answer(fx) else {
        panic!("the wallet was refused");
    };
    if rename {
        let fx = give(
            &mut state,
            &cx,
            3,
            Change::RenameWallet(session::RenameWallet {
                wallet: id,
                name: Text::of(name),
            }),
        );
        assert!(tells_renamed(&fx));
    }
    match state.wallet(id) {
        Some(w) => w.name.as_str().to_owned(),
        None => panic!("no wallet"),
    }
}

/// Invariant: A wallet name that holds seed words (numbered or not), a key of the short shapes `main` refused or an extended private key anywhere in it, or is too long for the field, is never kept as the wallet's public name; it gets the default name, as it is added and as it is renamed.
/// Regression: The secret check runs after the name is cut to 64 bytes, so 12 words cut to 8 stay as the name, and a key inside other text is kept; seed words in a file's name line became the wallet's name (main 8121c90cd, e6a94955a).
/// Owner: app
#[test]
fn a_wallet_name_that_reads_as_a_secret_is_not_kept() {
    let long = "x".repeat(16 * 1024 + 1);
    for rename in [false, true] {
        assert_eq!(name_kept(PHRASE, rename), "", "the phrase was kept");
        assert_eq!(name_kept(&format!("cold {XPRV}"), rename), "");
        assert_eq!(name_kept(&format!("{PHRASE}\nsavings"), rename), "");
        assert_eq!(name_kept(&long, rename), "");
        assert_eq!(
            name_kept(NUMBERED, rename),
            "",
            "the numbered phrase was kept"
        );
        assert_eq!(name_kept(WIF, rename), "");
        assert_eq!(name_kept(CODEX32, rename), "");
        assert_eq!(name_kept("Savings", rename), "Savings");
        // As long as a compact SeedQR's 32 bytes, and a plain name.
        let plain = "The joint savings of 2026 and 27";
        assert_eq!(name_kept(plain, rename), plain);
    }
}

/// Invariant: Seed words written another way (a numbered list, words with a stray byte that is no UTF-8, a codex32 secret) are refused at the Outbox as the plain words are, without the person's hold.
/// Regression: Only the bytes as they stand were read, so seed words with one odd byte or with numbers were let in as public.
/// Owner: app
#[test]
fn seed_words_written_another_way_need_the_hold_too() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let mut stray = PHRASE.as_bytes().to_vec();
    stray.push(0xFF);
    // A bare WIF key is a text file to `main`'s classifier, so it is a name's case only.
    let cases = [
        PHRASE.as_bytes().to_vec(),
        NUMBERED.replace(". ", "\n").into_bytes(),
        stray,
        CODEX32.as_bytes().to_vec(),
    ];
    for (n, bytes) in (10..).zip(&cases) {
        let done = only_done(give(
            &mut state,
            &cx,
            n,
            put_bytes("seed.txt", bytes, false),
        ));
        assert!(
            matches!(done, session::Done::PutOutbox(Err(Refusal::SecretNotHeld))),
            "case {n} was kept"
        );
    }
    assert!(state.outbox().is_empty());
}

/// Invariant: A secret the person held to save is listed as held by whichever way it is put: beside, over its earlier copy or as a pair's file.
/// Regression: One way in kept the file without its mark, so it showed as public and the next lock dropped the person's only copy.
/// Owner: app
#[test]
fn a_held_secret_is_marked_by_each_way_into_the_outbox() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let bytes = || faraday_port::bytes::Bytes::new(PHRASE.as_bytes().to_vec());
    let name = || Text::of("seed.txt");
    let admit = || held(true, PHRASE.as_bytes());
    let ways = [
        Change::PutOutboxBeside(session::PutOutboxBeside {
            name: name(),
            bytes: bytes(),
            admit: admit(),
        }),
        Change::PutOutboxOver(session::PutOutboxOver {
            name: name(),
            bytes: bytes(),
            admit: admit(),
            copies: Vec::new(),
        }),
        Change::PutOutboxPairBeside(session::PutOutboxPairBeside {
            png: None,
            file: (name(), bytes()),
            admit: admit(),
        }),
    ];
    for (n, way) in (1..).zip(ways) {
        let mut state = started(&view);
        let _ = give(&mut state, &cx, n, way);
        assert_eq!(
            listed(&state),
            vec![("seed.txt".to_owned(), true)],
            "way {n}"
        );
    }
}

/// Invariant: A picture in the Inbox is what its codes hold: one of a seed is marked secret, and a lock carries only one whose codes are public files (a wallet description), again at the next lock; one of a node id alone, and one that came with the carry and no mark, do not cross.
/// Regression: A lock dropped every picture, or carried a SeedQR's; or the mark of a picture kept once was lost, so the second lock dropped it.
/// Owner: app
/// Over 0.1 s: each picture is a full code, read back.
#[test]
fn a_picture_crosses_every_lock_only_when_its_codes_are_public_files() {
    use faraday_codec::qr::Payload;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let digits = "0000".repeat(11) + "0003";
    let wallet = small_picture(Payload::Bytes(faraday_testkit::savings().as_bytes()), "w");
    let pictures = [
        ("wallet.png", wallet, false),
        (
            "seed.png",
            small_picture(Payload::Numeric(digits.as_bytes()), "s"),
            true,
        ),
        ("node.png", picture("n"), false),
    ];
    for (n, (name, bytes, secret)) in (1..).zip(&pictures) {
        let file = arrive(&mut state, &cx, n, name, bytes.expose()).file;
        let marked = state.inbox().iter().any(|f| f.id == file && f.secret);
        assert_eq!(marked, *secret, "{name}");
    }
    for _ in 0..2 {
        let mut carried = Lockbox::empty();
        carry(&mut state, &mut carried);
        carried.put_file(FileBox::Inbox, Text::of("stray.png"), picture("stray"));
        state = start(&mut carried, &view.ctx()).0;
        let kept: Vec<_> = state.inbox().iter().map(|f| f.name.as_str()).collect();
        assert_eq!(kept, ["wallet.png"]);
    }
}

/// What the Outbox lists as (name, secret mark), sorted.
fn listed(state: &State) -> Vec<(String, bool)> {
    let mut rows: Vec<_> = state
        .outbox()
        .iter()
        .map(|f| (f.name.as_str().to_owned(), f.secret))
        .collect();
    rows.sort();
    rows
}

/// Invariant: A file that reads as a secret enters the Outbox only with a completed hold for those very bytes, whatever kind of secret it is: a hold for other bytes does not let it in.
/// Regression: The hold was a flag the sender set, so a secret file put with the flag of another file's hold, or put by a path that never held, was kept (main 25033271f).
/// Owner: app
#[test]
fn a_secret_file_enters_the_outbox_only_with_the_hold_for_its_bytes() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    for (n, text) in [(1, PHRASE), (3, CODEX32), (4, XPRV)] {
        let other = held(true, b"some other file");
        let change = |consent| {
            Change::PutOutbox(session::PutOutbox {
                name: Text::of("secret.txt"),
                bytes: faraday_port::bytes::Bytes::new(text.as_bytes().to_vec()),
                admit: consent,
            })
        };
        for (k, consent) in [Admit::Public(PublicFile::Wallet), other]
            .into_iter()
            .enumerate()
        {
            let done = only_done(give(&mut state, &cx, n * 10 + k as u32, change(consent)));
            assert!(
                matches!(done, session::Done::PutOutbox(Err(Refusal::SecretNotHeld))),
                "{text} was kept without its hold"
            );
        }
        let done = only_done(give(
            &mut state,
            &cx,
            n * 10 + 5,
            change(held(true, text.as_bytes())),
        ));
        assert!(matches!(done, session::Done::PutOutbox(Ok(_))));
        assert_eq!(listed(&state), vec![("secret.txt".to_owned(), true)]);
        state = started(&view);
    }
}

/// Invariant: A secret put with its hold stays in the Outbox across every lock until it is written to a stick, and is gone once written; a secret that reaches the carry with no hold is dropped at each of those locks.
/// Regression: A secret file with no consent that came back with the carry was kept and marked, because the carry restored whatever read as a secret.
/// Owner: app
#[test]
fn a_held_secret_crosses_every_lock_until_it_is_written() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    assert!(matches!(
        only_done(give(
            &mut state,
            &cx,
            1,
            put_change("seed.txt", PHRASE, true)
        )),
        session::Done::PutOutbox(Ok(_))
    ));
    for _ in 0..3 {
        let mut carried = Lockbox::empty();
        carry(&mut state, &mut carried);
        state.at_lock();
        carried.put_file(
            FileBox::Outbox,
            Text::of("stray.txt"),
            faraday_port::bytes::Bytes::new(NUMBERED.as_bytes().to_vec()),
        );
        state = start(&mut carried, &view.ctx()).0;
        assert_eq!(listed(&state), vec![("seed.txt".to_owned(), true)]);
    }
    let id = state.outbox()[0].id;
    // Moved to Files, it keeps its mark there, and the lock drops it.
    let mut moved = Lockbox::empty();
    carry(&mut state, &mut moved);
    let mut done = start(&mut moved, &view.ctx()).0;
    let file = done.outbox()[0].id;
    let _ = give(&mut done, &cx, 3, Change::ToFiles(session::ToFiles(file)));
    assert!(done.outbox().is_empty() && done.inbox()[0].secret && done.inbox()[0].id == file);
    let mut left = Lockbox::empty();
    carry(&mut done, &mut left);
    let done = start(&mut left, &view.ctx()).0;
    assert!(done.outbox().is_empty() && done.inbox().is_empty());
    let sha = faraday_port::storage::Sha256(faraday_crypto::sha256(PHRASE.as_bytes()));
    let _ = give(
        &mut state,
        &cx,
        2,
        Change::MarkWritten(session::MarkWritten { file: id, sha }),
    );
    let mut carried = Lockbox::empty();
    carry(&mut state, &mut carried);
    state = start(&mut carried, &view.ctx()).0;
    assert!(state.outbox().is_empty());
}

/// Invariant: A secret file that reached the Outbox without a hold is dropped at a lock while a public file beside it crosses; the mark of a held secret follows its bytes, so a secret of another content under the same name has none and a renamed held one keeps it.
/// Regression: The mark was the file's name, so a name reused by another secret file kept the mark and crossed.
/// Owner: app
#[test]
fn a_secret_without_a_hold_is_dropped_at_a_lock_and_the_mark_follows_the_bytes() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let _ = give(&mut state, &cx, 1, put_change("seed.txt", PHRASE, true));
    let mut carried = Lockbox::empty();
    carry(&mut state, &mut carried);
    // The held file comes back under another name, and another secret under its old name.
    let mut files = carried.take_files(FileBox::Outbox);
    let (_, held_bytes) = files.remove(0);
    let bytes = |t: &str| faraday_port::bytes::Bytes::new(t.as_bytes().to_vec());
    carried.put_file(FileBox::Outbox, Text::of("renamed.txt"), held_bytes);
    carried.put_file(FileBox::Outbox, Text::of("seed.txt"), bytes(NUMBERED));
    carried.put_file(FileBox::Outbox, Text::of("note.txt"), bytes("hello"));
    let next = start(&mut carried, &view.ctx()).0;
    assert_eq!(
        listed(&next),
        vec![
            ("note.txt".to_owned(), false),
            ("renamed.txt".to_owned(), true)
        ]
    );
}

/// Invariant: A wallet text with any piece its reader skips (a comment, a name line) is not a wallet file to the session, so a lock drops it from the Inbox; the same wallet with nothing unread crosses.
/// Regression: A wallet file whose comment holds seed words is classed Wallet and carried past a lock.
/// Owner: app
#[test]
fn a_wallet_file_with_unread_text_is_dropped_at_a_lock() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    add_words(&mut state, &cx, 1);
    let text = format!(
        "wpkh([{}/84'/0'/0']{}/0/*)",
        fingerprint(&state),
        xpub(&state, "m/84'/0'/0'")
    );
    let bytes = |t: &str| faraday_port::bytes::Bytes::new(t.as_bytes().to_vec());
    let mut carried = Lockbox::empty();
    carried.put_file(FileBox::Inbox, Text::of("plain.txt"), bytes(&text));
    carried.put_file(
        FileBox::Inbox,
        Text::of("noted.txt"),
        bytes(&format!("{text}\n# seed: {PHRASE}")),
    );
    // A checksummed descriptor and a JSON wallet are public, as on `main`: their unread text
    // holds no secret.
    let sum = faraday_bip::descriptor::descriptor_checksum(&text)
        .map(|s| String::from_utf8_lossy(&s).into_owned())
        .unwrap_or_default();
    carried.put_file(
        FileBox::Inbox,
        Text::of("checked.txt"),
        bytes(&format!("{text}#{sum}")),
    );
    carried.put_file(
        FileBox::Inbox,
        Text::of("export.json"),
        bytes(&format!(
            "{{\"name\":\"Savings\",\"descriptor\":\"{text}\"}}"
        )),
    );
    let next = start(&mut carried, &view.ctx()).0;
    let mut kept: Vec<_> = next
        .inbox()
        .iter()
        .map(|f| (f.name.as_str().to_owned(), f.kind))
        .collect();
    kept.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        kept,
        [
            ("checked.txt".to_owned(), FileKind::Wallet),
            ("export.json".to_owned(), FileKind::Wallet),
            ("plain.txt".to_owned(), FileKind::Wallet),
        ]
    );
}

/// A silent payments wallet of a key no one loaded, with `labels` handed out.
fn silent_wallet(labels: u32) -> WalletPolicy {
    use faraday_bip::bitcoin::secp256k1::PublicKey;
    use faraday_bip::keys::{Fingerprint, Network};
    use faraday_bip::silent_wallet::SilentWallet;
    // The points of the generator and its double: public keys, not any key's.
    let point = |hex: &str| {
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0))
            .collect();
        PublicKey::from_slice(&bytes).expect("a point")
    };
    WalletPolicy::of_silent(SilentWallet {
        network: Network::Mainnet,
        fingerprint: Fingerprint([0xde, 0xad, 0xbe, 0xef]),
        account: 0,
        scan: point("0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798"),
        spend: point("02c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5"),
        labels,
    })
}

/// Invariant: A silent payments wallet already held and added again with more labels is raised, counted as an edit and told as the wallet came; the same wallet again is not.
/// Regression: A raise of the label count changes the wallet and tells no one, so the pane and the saved session keep the old count (main 9be40529a).
/// Owner: app
#[test]
fn a_silent_wallet_raised_with_more_labels_is_an_edit() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let first = add_wallet(&mut state, &cx, 1, silent_wallet(1));
    assert!(wallet_answer(first).is_ok());
    let edits = state.edits();
    let repeat = add_wallet(&mut state, &cx, 2, silent_wallet(1));
    assert!(repeat.outs.is_empty() && state.edits() == edits);
    let raised = add_wallet(&mut state, &cx, 3, silent_wallet(3));
    assert!(state.edits() != edits);
    assert!(matches!(
        raised.outs.as_slice(),
        [Top::Shared(Changed::Session(session::Changed::WalletCame(
            _
        )))]
    ));
    assert_eq!(state.wallets().len(), 1);
}

/// Invariant: A file put in the Outbox over one of the same name tells the old file gone before the new one came; the same file again, and a wallet already held, are told to no one and change nothing.
/// Regression: A replace tells only the new file, leaving a stick visit holding a dead handle, and a repeat is told and counted as an edit again.
/// Owner: app
#[test]
fn a_replace_tells_the_old_file_gone_and_a_repeat_tells_nothing() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let first = match only_done(give(&mut state, &cx, 1, put_change("a.txt", "one", false))) {
        session::Done::PutOutbox(Ok(f)) => f,
        _ => panic!("the file was refused"),
    };
    let edits = state.edits();
    let fx = give(&mut state, &cx, 2, put_change("a.txt", "one", false));
    assert!(fx.outs.is_empty() && state.edits() == edits);

    let fx = give(&mut state, &cx, 3, put_change("A.txt", "two", false));
    assert!(matches!(
        fx.outs.as_slice(),
        [
            Top::Shared(Changed::Session(session::Changed::FileGone(old))),
            Top::Shared(Changed::Session(session::Changed::FileCame(new))),
        ] if *old == first && *new != first
    ));

    add_words(&mut state, &cx, 4);
    let policy = own_wallet(&state);
    let _ = add_wallet(&mut state, &cx, 5, policy.clone());
    let edits = state.edits();
    let again = add_wallet(&mut state, &cx, 6, policy);
    assert!(again.outs.is_empty() && state.edits() == edits);
}

fn follow(
    state: &mut State,
    cx: &Ctx<'_>,
    n: u32,
    network: faraday_bip::keys::Network,
) -> seen_type::Seen {
    give(
        state,
        cx,
        n,
        Change::Follow(session::Follow(network, faraday_kernel::Losses::NONE)),
    )
}

fn follow_answer(fx: &seen_type::Seen) -> Result<session::Followed, Refusal> {
    match fx.dones.first() {
        Some((_, Done::Session(session::Done::Follow(answer)))) => answer.clone(),
        _ => panic!("the follow was not answered"),
    }
}

/// Invariant: An empty session that is not in Practice, asked to follow a network of another kind its product offers, answers `Moves` once, the move goes up after the answer, and any key, wallet or further Follow is then refused as moving; a network of the session's kind is `Same` and moves nothing.
/// Regression: `main`'s `follow` (wallet.rs:898) moved an empty session in place; losing the move leaves a Testnet wallet refused on an empty device, and a session that goes on taking keys after the answer loses them at the restart.
/// Owner: app
#[test]
fn an_empty_session_moves_once_and_then_takes_nothing() {
    use faraday_bip::keys::Network;
    use session::Followed;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);

    let same = follow(&mut state, &cx, 1, Network::Mainnet);
    assert_eq!(follow_answer(&same), Ok(Followed::Same));
    assert!(same.outs.is_empty());

    let moves = follow(&mut state, &cx, 2, Network::Testnet);
    assert_eq!(follow_answer(&moves), Ok(Followed::Moves(Network::Testnet)));
    assert!(matches!(moves.outs.as_slice(), [Top::ModeMove(2)]));

    let again = follow(&mut state, &cx, 3, Network::Signet);
    assert_eq!(follow_answer(&again), Err(Refusal::Moving));
    assert!(again.outs.is_empty());
    let key = give(
        &mut state,
        &cx,
        4,
        Change::AddKey(AddKey {
            key: KeyInput::Words(SecretText::of(WORDS)),
            passphrase: None,
        }),
    );
    assert!(matches!(
        key.dones.as_slice(),
        [(
            _,
            Done::Session(session::Done::AddKey(Err(Refusal::Moving)))
        )]
    ));
    assert_eq!(state.keys().len(), 0);
    let mut other = started(&view);
    add_words(&mut other, &cx, 1);
    let wallet = add_wallet(&mut state, &cx, 5, own_wallet(&other));
    assert!(matches!(
        wallet_answer(wallet),
        Err(AddRefusal::Refused(Refusal::Moving))
    ));
}

/// Invariant: A session that has answered a move takes nothing more in: each change that would bring in a key, a source, a wallet or a record is refused as moving, and a check given to be kept is dropped, since the lock that follows wipes all.
/// Regression: One way in had no refusal of its own, so what it brought was lost at the restart the move ends in.
/// Owner: app
/// Over 0.1 s: a vault file is made and opened, each a stretch at the lowest cost one takes.
#[test]
fn a_moving_session_refuses_every_other_way_in() {
    use session::Done as D;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut other = started(&view);
    add_words(&mut other, &cx, 1);
    let policy = || own_wallet(&other);
    let fp = faraday_bip::keys::Fingerprint([1, 2, 3, 4]);
    let words = || SecretText::of("abandon");
    let mut state = started(&view);
    let moves = follow(&mut state, &cx, 1, Network::Testnet);
    assert!(follow_answer(&moves).is_ok());
    let mut flow = faraday_keys::Keys::on(Network::Mainnet, true);
    assert!(flow.check_read(cx.compute, WORDS, "").is_ok());
    let check = flow.check_take().expect("the check holds a key");
    let changes = [
        Change::KeepCheck(session::KeepCheck {
            taken: check,
            mark: None,
        }),
        Change::AddFound(session::AddFound {
            key: KeyId::minted(1),
            suffix: words(),
            label: Text::new(),
        }),
        Change::AddChild(session::AddChild {
            parent: fp,
            words: 12,
            index: 0,
            record: false,
        }),
        Change::AddLoaded(session::AddLoaded(vault_load(Network::Mainnet))),
        Change::AddKept(session::AddKept {
            policy: policy(),
            name: None,
            source: WalletSource::Made,
        }),
        Change::ConfirmWallet(session::ConfirmWallet(Confirm {
            policy: policy(),
            name: None,
            source: WalletSource::Made,
        })),
        Change::ReadAezeed(session::ReadAezeed {
            words: words(),
            passphrase: words(),
        }),
        Change::ReadNode(session::ReadNode {
            from: session::NodeFrom::Aezeed {
                words: words(),
                passphrase: words(),
            },
        }),
        Change::HoldShare(session::HoldShare { share: words() }),
        Change::RecordSet(session::RecordSet {
            key: fp,
            made: session::SetMade::Xor(faraday_vault::xor::XorFacts {
                parts: vec![[1; 4], [2; 4]],
            }),
        }),
    ];
    for (i, change) in changes.into_iter().enumerate() {
        let fx = give(&mut state, &cx, 10 + i as u32, change);
        assert!(fx.jobs.is_empty(), "way {i} starts no job");
        let moving = matches!(
            only_done(fx),
            D::KeepCheck(Err(session::NotKept {
                why: Refusal::Moving,
                check: None,
            })) | D::AddFound(Err(Refusal::Moving))
                | D::AddChild(Err(Refusal::Moving))
                | D::AddLoaded(Err(Refusal::Moving))
                | D::AddKept(Err(Refusal::Moving))
                | D::ConfirmWallet(Err(Refusal::Moving))
                | D::ReadAezeed(Err(session::AezeedRefusal::Moving))
                | D::ReadNode(Err(session::NodeRefusal::Moving))
                | D::HoldShare(Err(session::ShareRefusal::Moving))
                | D::RecordSet(Err(session::RecordRefusal::Moving))
        );
        assert!(moving, "way {i} is refused as moving");
    }
}

/// Invariant: A session with a key, in Practice, with a file a lock drops, or whose product does not offer the network's mode, is refused as before, naming both networks, and moves nothing.
/// Regression: `main`'s `follow` (wallet.rs:898) refused a loaded session; a move that restarts a session holding a key, a file or a Practice build loses them without a sheet.
/// Owner: app
#[test]
fn a_session_that_holds_something_or_cannot_go_there_is_refused_naming_both_networks() {
    use faraday_bip::keys::Network;
    let refused = Err(Refusal::Network {
        offered: Network::Testnet,
        loaded: Network::Mainnet,
    });

    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    add_words(&mut state, &cx, 1);
    let fx = follow(&mut state, &cx, 2, Network::Testnet);
    assert_eq!(follow_answer(&fx), refused);
    assert!(fx.outs.is_empty());

    // A file a lock drops: a seed phrase in the Inbox.
    let mut with_file = started(&view);
    with_file.files.add(
        FileBox::Inbox,
        Text::of("seed.txt"),
        faraday_port::bytes::Bytes::new(PHRASE.as_bytes().to_vec()),
        FileKind::Words,
    );
    assert!(with_file.files.drops());
    let fx = follow(&mut with_file, &cx, 3, Network::Testnet);
    assert_eq!(follow_answer(&fx), refused);

    // Practice whose product offers Mainnet: only the Practice check refuses the move.
    let demo = TestView::demo().with_selftest_passed();
    let practice = started(&demo);
    let mode = faraday_kernel::Mode {
        offered: faraday_kernel::Modes::new(&[0, 1, 2, 3, 4]),
        ..demo.ctx().view.mode
    };
    assert!(mode.practice);
    assert_eq!(
        crate::wallets::followed(
            &practice,
            &mode,
            faraday_kernel::Started::Power,
            false,
            Network::Mainnet
        ),
        Err(Refusal::Network {
            offered: Network::Mainnet,
            loaded: Network::Testnet
        })
    );

    // A build that began as a move moves no further.
    let fresh = started(&view);
    let mode = view.ctx().view.mode;
    assert_eq!(
        crate::wallets::followed(
            &fresh,
            &mode,
            faraday_kernel::Started::Moved,
            false,
            Network::Testnet
        ),
        refused
    );

    // The device offers Mainnet and Testnet, not this one: the demo offers no Mainnet either.
    let empty = started(&view);
    let mode = faraday_kernel::Mode {
        offered: faraday_kernel::Modes::new(&[1]),
        ..view.ctx().view.mode
    };
    assert_eq!(
        crate::wallets::followed(
            &empty,
            &mode,
            faraday_kernel::Started::Power,
            false,
            Network::Testnet
        ),
        refused
    );
}

/// Invariant: The session's answer to `Follow` comes before its move in the effects it returns, so the asker reads `Moves` and keeps its item before the lock drops the scope.
/// Regression: `.out(Top::ModeMove)` ahead of the answer queues the lock ahead of the asker's reply, which the lock drops unread.
/// Owner: app
#[test]
fn the_answer_to_a_move_comes_before_the_move() {
    use faraday_app_test::Kind;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let fx = follow(&mut state, &cx, 1, faraday_bip::keys::Network::Testnet);
    let done = fx.order.iter().position(|k| *k == Kind::Done);
    let moved = fx.order.iter().position(|k| *k == Kind::Out);
    assert!(done.is_some() && moved.is_some() && done < moved);
}

/// Invariant: A move whose lock stops is over: the session takes a key again.
/// Regression: The session went on refusing every key and wallet as moving, on a device that had not moved, until the next lock.
/// Owner: app
#[test]
fn a_move_whose_lock_stops_leaves_the_session_taking_keys() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let moves = follow_testnet(&mut state, &cx, 1);
    assert!(matches!(moves, Ok(session::Followed::Moves(_))));
    let _ = seen(Session::notice(&mut state, &Notice::LockStopped, &cx));
    let _ = add_words(&mut state, &cx, 2);
}

/// What the move test's empty Mainnet device answers to `Follow(Testnet)`.
fn follow_testnet(state: &mut State, cx: &Ctx<'_>, n: u32) -> Result<session::Followed, Refusal> {
    follow_answer(&follow(state, cx, n, faraday_bip::keys::Network::Testnet))
}

/// Invariant: A session that holds anything its restart would lose, though it has no key, no wallet and no file a lock drops, answers no `Moves`: the person's own randomness, a wallet waiting on its confirm sheet, and a key's backup hold left after the key was removed.
/// Regression: `main`'s `follow` (wallet.rs:898) counted keys and wallets alone because it moved in place; the move's sealing lock with no sheet silently lost the randomness the person rolled, the wallet they were asked to confirm and the hold of a key's backup.
/// Owner: app
#[test]
fn a_session_holding_anything_the_restart_loses_is_not_moved() {
    use faraday_bip::keys::Network;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let refused = Err(Refusal::Network {
        offered: Network::Testnet,
        loaded: Network::Mainnet,
    });

    // The person's own randomness.
    let mut state = started(&view);
    let _ = give(
        &mut state,
        &cx,
        1,
        Change::AddOwn(session::AddOwn {
            source: session::OwnSource::Dice,
            n: 6,
            commitment: EntropyBytes::new([9; 32]),
        }),
    );
    assert_eq!(follow_testnet(&mut state, &cx, 2), refused);

    // A key held for its backup, then removed: the hold stays.
    let mut state = started(&view);
    let key = add_words(&mut state, &cx, 1);
    let _ = give(&mut state, &cx, 2, Change::Hold(session::Hold(key)));
    let _ = give(
        &mut state,
        &cx,
        3,
        Change::RemoveKey(session::RemoveKey(key)),
    );
    assert_eq!(state.keys().len(), 0);
    assert_eq!(follow_testnet(&mut state, &cx, 4), refused);

    // A wallet waiting on its confirm sheet, its key since removed.
    let mut state = started(&view);
    let key = add_words(&mut state, &cx, 1);
    let policy = read(&format!(
        "wsh(sortedmulti(1,[{}/48'/0'/0'/2']{}/0/*,[deadbeef/48'/0'/1'/2']{}/0/*))",
        fingerprint(&state),
        xpub(&state, "m/48'/0'/0'/2'"),
        xpub(&state, "m/48'/0'/1'/2'"),
    ));
    let asked = wallet_answer(add_wallet(&mut state, &cx, 2, policy));
    assert!(matches!(asked, Err(AddRefusal::Unconfirmed(_))));
    let _ = give(
        &mut state,
        &cx,
        3,
        Change::RemoveKey(session::RemoveKey(key)),
    );
    assert!(state.wallets.asked() == 1 && state.keys().is_empty());
    assert_eq!(follow_testnet(&mut state, &cx, 4), refused);
}

/// Invariant: A loss the asker of `Follow` names as its own, which it carries across the move, does not stop an empty session's move; another part's loss still does.
/// Regression: Every part's `asks_first` refused the move, so Make a new wallet, which asks first once a kind is chosen, could never be moved by the cosigner's key it was given, or a part's own claim let another part's loss through.
/// Owner: app
#[test]
fn a_loss_the_asker_carries_does_not_stop_its_move() {
    use faraday_bip::keys::Network;
    use faraday_kernel::{Holds, Loss, Losses};
    const OWN: Loss = Loss::new("create.keys", |s| s.flow_loss_key_nowhere);
    const OTHER: Loss = Loss::new("vaults.unsealed", |s| s.flow_loss_key_nowhere);
    let asked = |asks_first: Losses, carries: Losses| {
        let view = TestView::device().with_selftest_passed().with_holds(Holds {
            asks_first,
            ..Holds::NONE
        });
        let cx = view.ctx();
        let mut state = started(&view);
        follow_answer(&give(
            &mut state,
            &cx,
            1,
            Change::Follow(session::Follow(Network::Testnet, carries)),
        ))
    };
    let moves = Ok(session::Followed::Moves(Network::Testnet));
    let refused = Err(Refusal::Network {
        offered: Network::Testnet,
        loaded: Network::Mainnet,
    });
    assert_eq!(asked(Losses::one(OWN), Losses::one(OWN)), moves);
    assert_eq!(asked(Losses::one(OWN), Losses::NONE), refused);
    assert_eq!(
        asked(Losses::one(OWN).merge(Losses::one(OTHER)), Losses::one(OWN)),
        refused
    );
}

/// Invariant: An empty session whose app holds a backup under way moves to the network offered, as one without does: the move's lock carries the backup.
/// Regression: The offer was refused naming both networks, though the move loses nothing.
/// Owner: app
#[test]
fn a_backup_under_way_does_not_stop_a_move() {
    use faraday_bip::keys::Network;
    use faraday_kernel::{Loss, Losses};
    const BACKUP: Loss = Loss::new("backup.key", |s| s.flow_loss_backup_key);
    let asked = |lost: Losses| {
        let view = TestView::device()
            .with_selftest_passed()
            .with_lost_by_move(lost);
        let cx = view.ctx();
        let mut state = started(&view);
        follow_answer(&follow(&mut state, &cx, 1, Network::Testnet))
    };
    for lost in [Losses::one(BACKUP), Losses::NONE] {
        assert_eq!(asked(lost), Ok(session::Followed::Moves(Network::Testnet)));
    }
}

/// A vault holding the words of [`WORDS`] as a key record, loaded for `network` as a vault's load
/// job works it out.
fn vault_load(network: faraday_bip::keys::Network) -> faraday_keys::job::KeysLoaded {
    use faraday_crypto::Zeroizing;
    use faraday_keys::job::StretchJob;
    use faraday_keys::vault::{OpenVaults, SEAL_RANDOM_LEN};
    use faraday_vault::records::{field, kind, words_payload};
    use faraday_vault::{Cost, Record};
    let c = faraday_app_test::test_compute();
    let made = StretchJob::make(
        [7; 16],
        faraday_text::Text::of("t"),
        Cost {
            memory_kib: 64 * 1024,
            passes: 3,
            lanes: faraday_vault::file::LANES,
        },
        SecretText::of("abc"),
        Zeroizing::new([9; SEAL_RANDOM_LEN]),
        None,
    )
    .run(c)
    .into_made()
    .unwrap_or_default();
    let mut store = OpenVaults::default();
    let Ok((vault, _)) = store.adopt(StretchJob::open(made, SecretText::of("abc")).run(c)) else {
        panic!("the vault file opens")
    };
    let Ok(m) = faraday_keys::words::parse(c, faraday_bip::bip39::Language::English, WORDS) else {
        panic!("the words parse")
    };
    store.insert(
        vault,
        Record::new(kind::KEY).with(field::KEY, &words_payload(&m)),
    );
    let at: std::collections::BTreeSet<usize> =
        store.records(vault).of(kind::KEY).map(|(i, _)| i).collect();
    store
        .load_job(c, network, vault, &at, &Default::default())
        .run(c)
}

/// Invariant: No key joins the session before the self-test has passed, whoever sends the change: each way a key is added (typed, found, a child, a vault's load) is refused with the self-test's refusal and adds nothing.
/// Regression: A sender that forgets its own check (Files' load of a words file, Vanity's use of a find) puts a key into the session before the self-test has passed.
/// Owner: app
/// Over 0.1 s: a vault file is made and opened, each a stretch at the lowest cost one takes.
#[test]
fn no_key_comes_in_before_the_self_test_has_passed() {
    let passed = TestView::device().with_selftest_passed();
    let early_view = TestView::device();
    let mut state = started(&passed);
    let held = add_words(&mut state, &passed.ctx(), 1);
    let cx = early_view.ctx();
    let refused = |fx: seen_type::Seen| fx.dones.into_iter().next().map(|(_, done)| done);
    const OTHER: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";
    let words = || {
        Change::AddKey(AddKey {
            key: KeyInput::Words(SecretText::of(OTHER)),
            passphrase: None,
        })
    };
    let fx = give(&mut state, &cx, 2, words());
    assert!(matches!(
        refused(fx),
        Some(Done::Session(session::Done::AddKey(Err(Refusal::SelfTest))))
    ));
    let fx = give(
        &mut state,
        &cx,
        3,
        Change::AddFound(session::AddFound {
            key: held,
            suffix: SecretText::of("x"),
            label: faraday_text::Text::of("found"),
        }),
    );
    assert!(matches!(
        refused(fx),
        Some(Done::Session(session::Done::AddFound(Err(
            Refusal::SelfTest
        ))))
    ));
    let fx = give(
        &mut state,
        &cx,
        4,
        Change::AddChild(session::AddChild {
            parent: faraday_bip::keys::Fingerprint([0; 4]),
            words: 12,
            index: 0,
            record: false,
        }),
    );
    assert!(matches!(
        refused(fx),
        Some(Done::Session(session::Done::AddChild(Err(
            Refusal::SelfTest
        ))))
    ));
    let fx = give(
        &mut state,
        &cx,
        5,
        Change::AddLoaded(session::AddLoaded(vault_load(
            faraday_bip::keys::Network::Mainnet,
        ))),
    );
    assert!(matches!(
        refused(fx),
        Some(Done::Session(session::Done::AddLoaded(Err(
            Refusal::SelfTest
        ))))
    ));
    // Nothing came in: the same words are taken once the self-test has passed.
    let fx = give(&mut state, &passed.ctx(), 6, words());
    assert!(matches!(
        refused(fx),
        Some(Done::Session(session::Done::AddKey(Ok(_))))
    ));
}

/// Invariant: The keys a vault's load worked out come in under handles, once each: a key already held, a stick attached and a load worked out on another network each leave the keys as they were and say why.
/// Regression: The load adds a key twice, past a stick, or on a session of another network, or hands back no handle for the key it added (main 146bf6c86, 6004da064).
/// Owner: app
/// Over 0.1 s: a vault file is made and opened, each a stretch at the lowest cost one takes.
#[test]
fn a_vaults_loaded_keys_come_in_once_and_the_refusals_stand() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);

    let fx = give(
        &mut state,
        &cx,
        1,
        Change::AddLoaded(session::AddLoaded(vault_load(
            faraday_bip::keys::Network::Mainnet,
        ))),
    );
    let [(_, Done::Session(session::Done::AddLoaded(Ok(loaded))))] = fx.dones.as_slice() else {
        panic!("the load was answered")
    };
    assert_eq!(loaded.keys.len(), 1);
    assert!(loaded.refused.is_empty());
    assert_eq!(state.keys().len(), 1);

    // The same key again: left out as held, nothing added.
    let fx = give(
        &mut state,
        &cx,
        2,
        Change::AddLoaded(session::AddLoaded(vault_load(
            faraday_bip::keys::Network::Mainnet,
        ))),
    );
    let [(_, Done::Session(session::Done::AddLoaded(Ok(again))))] = fx.dones.as_slice() else {
        panic!("the load was answered")
    };
    assert!(again.keys.is_empty());
    assert!(matches!(again.refused.as_slice(), [Refusal::Duplicate(_)]));
    assert_eq!(state.keys().len(), 1);

    // Another network than the session's: no key, and the answer says so.
    let mut other = started(&view);
    let fx = give(
        &mut other,
        &cx,
        3,
        Change::AddLoaded(session::AddLoaded(vault_load(
            faraday_bip::keys::Network::Testnet,
        ))),
    );
    let [(_, Done::Session(session::Done::AddLoaded(Ok(wrong))))] = fx.dones.as_slice() else {
        panic!("the load was answered")
    };
    assert!(wrong.keys.is_empty());
    assert!(matches!(
        wrong.refused.as_slice(),
        [Refusal::Network { .. }]
    ));
    assert_eq!(other.keys().len(), 0);

    // A stick attached: left out.
    let mut stuck = started(&view);
    stuck.store.set_stick(Some("stick"));
    let fx = give(
        &mut stuck,
        &cx,
        4,
        Change::AddLoaded(session::AddLoaded(vault_load(
            faraday_bip::keys::Network::Mainnet,
        ))),
    );
    let [(_, Done::Session(session::Done::AddLoaded(Ok(none))))] = fx.dones.as_slice() else {
        panic!("the load was answered")
    };
    assert!(none.keys.is_empty());
    assert!(matches!(
        none.refused.as_slice(),
        [Refusal::StickAttached(_)]
    ));
    assert_eq!(stuck.keys().len(), 0);
}

/// Invariant: In Practice a vault's loaded keys come in only where they are published samples; a vault's own key is left out as not allowed.
/// Regression: A load from a vault reaches Practice's session past the samples' list, as the typed way is not the only way a key comes in.
/// Owner: app
/// Over 0.1 s: a vault file is made and opened, each a stretch at the lowest cost one takes.
#[test]
fn practice_takes_no_loaded_key_that_is_not_a_sample() {
    let view = TestView::demo().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let fx = give(
        &mut state,
        &cx,
        1,
        Change::AddLoaded(session::AddLoaded(vault_load(cx.view.mode.network))),
    );
    let [(_, Done::Session(session::Done::AddLoaded(Ok(loaded))))] = fx.dones.as_slice() else {
        panic!("the load was answered")
    };
    assert!(loaded.keys.is_empty());
    assert!(matches!(
        loaded.refused.as_slice(),
        [Refusal::NotAllowed(_)]
    ));
    assert_eq!(state.keys().len(), 0);
}

/// The open vaults a view reads: one store.
struct Shelf(faraday_keys::vault::OpenVaults);

impl faraday_kernel::vaults::Read for Shelf {
    fn open(&self) -> &faraday_keys::vault::OpenVaults {
        &self.0
    }
    fn current(&self) -> Option<faraday_keys::vault::VaultId> {
        None
    }
    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }
}

/// Invariant: A passphrase check is worked out in a job and answered once, with its change: true when the passphrase makes the loaded key's fingerprint, false when it does not and for a key not loaded (no job).
/// Regression: The check ran in update (stalling the screen for the key stretch), answered true for any passphrase, or answered a key not loaded with a job that never ends.
/// Owner: app
#[test]
fn a_passphrase_check_is_a_job_answered_with_whether_it_matches() {
    use faraday_app_test::work;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let _ = add_words(&mut state, &cx, 1);
    let fp = state
        .store
        .keys()
        .all()
        .next()
        .map_or([0; 4], |k| k.fingerprint.0);
    let check = |state: &mut State, n: u32, key: [u8; 4], pass: &str| {
        give(
            state,
            &cx,
            n,
            Change::CheckPassphrase(session::CheckPassphrase {
                key,
                passphrase: SecretText::of(pass),
            }),
        )
    };
    // The key made with no passphrase matches the empty one and no other.
    let mut fx = check(&mut state, 2, fp, "");
    assert!(
        fx.dones.is_empty(),
        "nothing is answered before the job ends"
    );
    assert_eq!(fx.jobs.len(), 1);
    let (_, msg) = work(fx.jobs.remove(0));
    let fx = seen(Session::update(&mut state, msg, &cx));
    assert!(matches!(
        fx.dones.as_slice(),
        [(i, Done::Session(session::Done::CheckPassphrase(session::PassCheck::Matches)))] if *i == id(2)
    ));
    let mut fx = check(&mut state, 3, fp, "wrong");
    let (_, msg) = work(fx.jobs.remove(0));
    let fx = seen(Session::update(&mut state, msg, &cx));
    assert!(matches!(
        fx.dones.as_slice(),
        [(i, Done::Session(session::Done::CheckPassphrase(session::PassCheck::Differs)))] if *i == id(3)
    ));
    let fx = check(&mut state, 4, [0; 4], "");
    assert!(fx.jobs.is_empty());
    assert!(matches!(
        fx.dones.as_slice(),
        [(
            _,
            Done::Session(session::Done::CheckPassphrase(session::PassCheck::Differs))
        )]
    ));
}

/// BIP 39's first test vector with the passphrase "TREZOR": its published master key
/// (`tools/vectors/bip39/vectors.json`, the first English entry), made of the words above.
const TREZOR_XPRV: &str = "xprv9s21ZrQH143K3h3fDYiay8mocZ3afhfULfb5GX8kCBdno77K4HiA15Tg23wpbeF1pLfs1c5SPmYHrEpTuuRhxMwvKDwqdKiGJS9XFKzUsAF";

/// Works out the key the loaded key `key` and `pass` make, as the change asks, and answers what
/// the job ended with.
fn with_passphrase(
    state: &mut State,
    cx: &Ctx<'_>,
    n: u32,
    key: [u8; 4],
    pass: &str,
    then: session::PassphraseThen,
) -> Result<session::PassphrasedKey, Refusal> {
    use faraday_app_test::work;
    let mut fx = give(
        state,
        cx,
        n,
        Change::WithPassphrase(session::WithPassphrase {
            key,
            passphrase: SecretText::of(pass),
            then,
        }),
    );
    if fx.jobs.is_empty() {
        return match fx.dones.pop() {
            Some((_, Done::Session(session::Done::WithPassphrase(done)))) => done,
            _ => panic!("no answer"),
        };
    }
    assert!(
        fx.dones.is_empty(),
        "nothing is answered before the job ends"
    );
    let (_, msg) = work(fx.jobs.remove(0));
    let mut fx = seen(Session::update(state, msg, cx));
    match fx.dones.pop() {
        Some((i, Done::Session(session::Done::WithPassphrase(done)))) if i == id(n) => done,
        _ => panic!("the change was not answered once with its own id"),
    }
}

fn loaded_fingerprint(state: &State) -> [u8; 4] {
    state
        .store
        .keys()
        .all()
        .next()
        .map_or([0; 4], |k| k.fingerprint.0)
}

/// Invariant: The key a loaded key's words and the passphrase "TREZOR" make is the key BIP 39's published vector gives (its fingerprint is the vector's); asked for its fingerprint alone it is not added, added it stands beside the loaded key, and the same passphrase again answers the key already held.
/// Regression: The key came out of the words alone (the passphrase dropped), the loaded key was replaced by the made one, or the passphrase typed again was refused as a duplicate.
/// Owner: app
#[test]
fn a_passphrase_makes_the_published_key_beside_the_loaded_one() {
    use faraday_kernel::session::PassphraseThen::{Add, Fingerprint};
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let loaded = add_words(&mut state, &cx, 1);
    let plain = loaded_fingerprint(&state);
    let mut vector = faraday_keys::Keys::on(state.store.keys().network(), true);
    let published = vector
        .add_xprv(cx.compute, TREZOR_XPRV, "")
        .map_err(|_| ())
        .expect("the vector's key");

    // The fingerprint alone adds nothing.
    let seen_fp = with_passphrase(&mut state, &cx, 2, plain, "TREZOR", Fingerprint)
        .map(|k| (k.fingerprint, k.key));
    assert_eq!(seen_fp, Ok((published, None)));
    assert_eq!(state.store.keys().len(), 1);

    // Added: beside the loaded key.
    let added = with_passphrase(&mut state, &cx, 4, plain, "TREZOR", Add).expect("the key");
    assert_eq!(added.fingerprint, published);
    assert!(added.key.is_some_and(|k| k != loaded));
    assert_eq!(state.store.keys().len(), 2);
    assert!(state.store.keys().position_of(plain).is_some());
    assert!(state.store.keys().position(published).is_some());

    // Again: the key already held is the answer, not a refusal.
    let again = with_passphrase(&mut state, &cx, 5, plain, "TREZOR", Add).expect("the key");
    assert_eq!(
        (again.fingerprint, again.key),
        (added.fingerprint, added.key)
    );
    assert_eq!(state.store.keys().len(), 2);
}

/// Invariant: A key that is not loaded, or has no words, makes no key with a passphrase: it is refused with no job, and nothing is added.
/// Regression: A seed loaded without words was given a made-up key, or a key not loaded started a job that never answered.
/// Owner: app
#[test]
fn a_key_without_words_makes_none_with_a_passphrase() {
    use faraday_kernel::session::PassphraseThen::Add;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    // A key with words stands first, so one that is not loaded cannot pass for a wordless one.
    let first = add_words(&mut state, &cx, 9);
    let fx = give(
        &mut state,
        &cx,
        1,
        Change::AddKey(AddKey {
            key: KeyInput::Seed(faraday_port::bytes::Bytes::new(vec![7; 32])),
            passphrase: None,
        }),
    );
    assert!(matches!(
        fx.dones.as_slice(),
        [(_, Done::Session(session::Done::AddKey(Ok(_))))]
    ));
    let seed = state
        .store
        .infos()
        .find(|(key, _)| *key != first)
        .map_or([0; 4], |(_, k)| k.fingerprint.0);
    assert!(matches!(
        with_passphrase(&mut state, &cx, 2, seed, "TREZOR", Add),
        Err(Refusal::Words(_))
    ));
    assert!(matches!(
        with_passphrase(&mut state, &cx, 3, [1, 2, 3, 4], "TREZOR", Add),
        Err(Refusal::Words(_))
    ));
    assert_eq!(state.store.keys().len(), 2);
}

// ---- signing ----

mod signing {
    use super::*;
    use faraday_app_test::work;
    use faraday_bip::keys::{Network, ScriptType};
    use faraday_kernel::session::{MessageAt, MessageRefusal, NotSigned, SignMessage, SignRefusal};
    use faraday_psbt::message::Format;
    use faraday_psbt::{MusigSession, Psbt, WarningKind};

    const DEMO: &str = include_str!("../../../../tools/vectors/psbt/demo-regtest.psbt");
    const CORE_FINAL: &str = include_str!("../../../../tools/vectors/psbt/signer-core-final.psbt");
    const ABSURD: &str = include_str!("../../../../tools/vectors/psbt/warn-absurd-fee-rate.psbt");
    const MUSIG_POLICY: &str =
        include_str!("../../../../tools/vectors/psbt/wallet-musig-regtest.policy");
    const MUSIG_FIRST: &str =
        include_str!("../../../../tools/vectors/psbt/wallet-musig-device-first.psbt");
    const MUSIG_CORE_FIRST: &str =
        include_str!("../../../../tools/vectors/psbt/wallet-musig-core-first.psbt");
    const TWO_OF_THREE: &str = include_str!("../../../../tools/vectors/psbt/wallet-2of3.policy");
    const MESSAGE: &str = "This is an example of a signed message.";
    const BIP137: &str = include_str!("../../../../tools/vectors/message/bip137.txt");

    fn psbt_of(text: &str) -> Psbt {
        match Psbt::parse_base64(faraday_app_test::test_compute(), text.trim()) {
            Ok(psbt) => psbt,
            Err(_) => panic!("the fixture does not read"),
        }
    }

    fn bytes_of(text: &str) -> faraday_port::bytes::Bytes {
        faraday_port::bytes::Bytes::new(psbt_of(text).to_bytes())
    }

    fn sign_change(
        psbt: faraday_port::bytes::Bytes,
        round: Option<MusigSession>,
        accepted: Vec<WarningKind>,
    ) -> Change {
        Change::Sign(session::Sign {
            psbt,
            round,
            accepted,
        })
    }

    /// The answer of a change that may have started a job: the job is worked and its message
    /// given back to the session.
    fn settled(state: &mut State, cx: &Ctx<'_>, mut fx: seen_type::Seen) -> session::Done {
        if !fx.jobs.is_empty() {
            let (_, msg) = work(fx.jobs.remove(0));
            fx = seen(Session::update(state, msg, cx));
        }
        only_done(fx)
    }

    #[expect(
        clippy::result_large_err,
        reason = "the answer is the kernel's `NotSigned`"
    )]
    fn signed(
        state: &mut State,
        cx: &Ctx<'_>,
        n: u32,
        change: Change,
    ) -> Result<session::Signed, NotSigned> {
        let fx = give(state, cx, n, change);
        match settled(state, cx, fx) {
            session::Done::Sign(answer) => answer,
            _ => panic!("not a signing answer"),
        }
    }

    fn message(
        state: &mut State,
        cx: &Ctx<'_>,
        n: u32,
        at: MessageAt,
        format: Format,
    ) -> Result<faraday_psbt::message::Signed, MessageRefusal> {
        let fx = give(
            state,
            cx,
            n,
            Change::SignMessage(SignMessage {
                at,
                text: Text::of(MESSAGE),
                format,
            }),
        );
        match settled(state, cx, fx) {
            session::Done::SignMessage(answer) => answer,
            _ => panic!("not a message answer"),
        }
    }

    fn regtest() -> TestView {
        TestView::device_on(Network::Regtest).with_selftest_passed()
    }

    fn fp_of(state: &State) -> faraday_bip::keys::Fingerprint {
        match state.store.keys().info(0) {
            Some(k) => k.fingerprint,
            None => panic!("no key"),
        }
    }

    fn seed(state: &mut State, cx: &Ctx<'_>, n: u32) {
        let _ = give(state, cx, n, Change::Seed(session::Seed(entropy(7))));
    }

    fn musig_wallet(state: &mut State, cx: &Ctx<'_>, n: u32) {
        let policy = match WalletPolicy::parse(faraday_app_test::test_compute(), MUSIG_POLICY) {
            Ok(policy) => policy,
            Err(_) => panic!("the policy does not read"),
        };
        let _ = give(
            state,
            cx,
            n,
            Change::AddKept(session::AddKept {
                policy,
                name: None,
                source: WalletSource::Made,
            }),
        );
    }

    fn unhex(text: &str) -> Vec<u8> {
        (0..text.len() / 2)
            .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap_or(0))
            .collect()
    }

    /// Invariant: Sign answers the PSBT with the signature the key makes, the same bytes Bitcoin Core's wallet wrote for the "abandon" key over the same transaction, and says which key signed.
    /// Regression: Sign answers SigningUnavailable, signs with another key or nonce rule, or leaves who signed unsaid.
    /// Owner: app
    #[test]
    fn a_psbt_is_signed_with_the_signature_bitcoin_core_makes() {
        let view = regtest();
        let cx = view.ctx();
        let mut state = started(&view);
        add_words(&mut state, &cx, 1);
        let fp = fp_of(&state);
        let answer = match signed(
            &mut state,
            &cx,
            2,
            sign_change(bytes_of(DEMO), None, vec![]),
        ) {
            Ok(answer) => answer,
            Err(_) => panic!("the PSBT was refused"),
        };
        assert!(answer.round.is_none());
        assert!(answer.signing.complete);
        assert_eq!(answer.signing.signed_inputs.len(), 1);
        assert_eq!(answer.signing.signed_inputs[0].fingerprint, fp);
        let core = psbt_of(CORE_FINAL);
        let witness = core.inner().inputs[0]
            .final_script_witness
            .clone()
            .unwrap_or_default();
        let theirs = witness.iter().next().unwrap_or_default().to_vec();
        assert_eq!(answer.signing.signed_inputs[0].sig_bytes, theirs);
        let back = Psbt::parse_bytes(faraday_app_test::test_compute(), answer.psbt.expose());
        let sigs = back.map(|p| p.inner().inputs[0].partial_sigs.len());
        assert_eq!(sigs.ok(), Some(1));
    }

    /// A spend of a miniscript wallet whose device key is at account 1 of BIP 48's script 2,
    /// which no standard account of the key covers: 100 000 sat in, 99 000 out, the wallet's
    /// receive script with its witness script and key origins filled in.
    #[expect(
        clippy::disallowed_types,
        reason = "the witness script of a miniscript wallet, which the policy type does not give"
    )]
    fn account_one_spend(state: &State, policy: &WalletPolicy) -> faraday_port::bytes::Bytes {
        use faraday_bip::bitcoin::absolute::LockTime;
        use faraday_bip::bitcoin::bip32::ChildNumber;
        use faraday_bip::bitcoin::transaction::Version;
        use faraday_bip::bitcoin::{
            Amount, OutPoint, ScriptBuf, Sequence, Transaction, TxIn, TxOut,
        };
        use faraday_bip::miniscript::descriptor::{Descriptor, DescriptorPublicKey};
        let _ = state;
        let c = faraday_app_test::test_compute();
        let spk = policy.script_at(c, false, 0).unwrap_or_default();
        let funding = Transaction {
            version: Version::TWO,
            lock_time: LockTime::ZERO,
            input: vec![TxIn::default()],
            output: vec![TxOut {
                value: Amount::from_sat(100_000),
                script_pubkey: spk,
            }],
        };
        let theirs = psbt_of(DEMO).inner().unsigned_tx.output[0]
            .script_pubkey
            .clone();
        let tx = Transaction {
            version: Version::TWO,
            lock_time: LockTime::ZERO,
            input: vec![TxIn {
                previous_output: OutPoint::new(funding.compute_txid(), 0),
                script_sig: ScriptBuf::new(),
                sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
                witness: faraday_bip::bitcoin::Witness::new(),
            }],
            output: vec![TxOut {
                value: Amount::from_sat(99_000),
                script_pubkey: theirs,
            }],
        };
        let mut psbt = match faraday_bip::bitcoin::Psbt::from_unsigned_tx(tx) {
            Ok(p) => p,
            Err(_) => panic!("unsigned"),
        };
        psbt.inputs[0].witness_utxo = Some(funding.output[0].clone());
        psbt.inputs[0].non_witness_utxo = Some(funding);
        let descriptor: Descriptor<DescriptorPublicKey> = match policy.to_descriptor().parse() {
            Ok(d) => d,
            Err(_) => panic!("a descriptor"),
        };
        let receive = match descriptor.into_single_descriptors() {
            Ok(mut two) => two.remove(0),
            Err(_) => panic!("two chains"),
        };
        psbt.inputs[0].witness_script = receive
            .at_derivation_index(0)
            .ok()
            .and_then(|d| d.explicit_script().ok());
        let at = [
            ChildNumber::from_normal_idx(0).unwrap_or(ChildNumber::Normal { index: 0 }),
            ChildNumber::from_normal_idx(0).unwrap_or(ChildNumber::Normal { index: 0 }),
        ];
        for (fp, key) in policy.keys_at(false, 0) {
            let origin = policy
                .key(fp)
                .and_then(|k| k.path())
                .map(|path| path.clone().extend(at));
            if let Some(origin) = origin {
                psbt.inputs[0]
                    .bip32_derivation
                    .insert(key.inner, (fp.into(), origin));
            }
        }
        faraday_port::bytes::Bytes::new(faraday_psbt::Psbt::from(psbt).to_bytes())
    }

    /// Invariant: A wallet whose key of the person's is at an account no standard one covers (BIP 48's script 2, account 1) is the person's: Sign signs its input as it does a wallet at account 0.
    /// Regression: Sign refers to its keys by the standard accounts alone, so a miniscript wallet at another account is not seen as the person's and its input is left unsigned or refused.
    /// Owner: app
    #[test]
    fn a_wallet_at_another_account_signs() {
        let view = regtest();
        let cx = view.ctx();
        let mut state = started(&view);
        add_words(&mut state, &cx, 1);
        let zoo = include_str!("../../../../tools/vectors/psbt/wallet-liana.policy")
            .lines()
            .nth(2)
            .unwrap_or_default();
        let mine = format!(
            "[{}/48'/1'/1'/2']{}",
            fingerprint(&state),
            xpub(&state, "m/48'/1'/1'/2'")
        );
        let policy = match WalletPolicy::from_parts(
            faraday_app_test::test_compute(),
            "wsh(or_d(pk(@0/**),and_v(v:pkh(@1/**),older(1000))))",
            &[mine.as_str(), zoo],
        ) {
            Ok(p) => p,
            Err(_) => panic!("the policy does not build"),
        };
        let _ = give(
            &mut state,
            &cx,
            2,
            Change::AddKept(session::AddKept {
                policy: policy.clone(),
                name: None,
                source: WalletSource::Made,
            }),
        );
        let spend = account_one_spend(&state, &policy);
        let answer = signed(&mut state, &cx, 3, sign_change(spend, None, vec![]));
        let Ok(answer) = answer else {
            let why = match answer.err().map(|n| n.why) {
                Some(SignRefusal::Psbt(e)) => format!("{e:?}"),
                Some(SignRefusal::NoSigningKey) => "no signing key".to_string(),
                _ => "another refusal".to_string(),
            };
            panic!("the spend was refused: {why}");
        };
        assert_eq!(answer.signing.signed_inputs.len(), 1);
    }

    /// Invariant: A danger the person held past on Review signs when it is accepted and refuses when it is not.
    /// Regression: Sign ignores `accepted` (signs past every danger, or refuses every one), or answers a half-signed PSBT with a refusal.
    /// Owner: app
    #[test]
    fn a_held_danger_signs_only_when_it_is_accepted() {
        let view = regtest();
        let cx = view.ctx();
        let mut state = started(&view);
        add_words(&mut state, &cx, 1);
        let c = faraday_app_test::test_compute();
        let refs = state.store.keys().key_refs(c);
        let held = faraday_psbt::inspect(
            c,
            &psbt_of(ABSURD),
            &faraday_psbt::Context {
                network: Network::Regtest,
                keys: &refs,
                wallets: &[],
                musig_session: None,
            },
        )
        .holdable();
        assert!(held.contains(&WarningKind::AbsurdFeeRate));
        let refused = signed(
            &mut state,
            &cx,
            2,
            sign_change(bytes_of(ABSURD), None, vec![]),
        );
        assert!(matches!(
            refused,
            Err(NotSigned {
                why: SignRefusal::Psbt(_),
                round: None
            })
        ));
        let past = signed(
            &mut state,
            &cx,
            3,
            sign_change(bytes_of(ABSURD), None, held),
        );
        assert!(past.is_ok_and(|s| s.signing.signed_inputs.len() == 1));
    }

    /// Invariant: A lock that stops answers each signing and each passphrase check it dropped, once and as stopped by the lock, so Spend, Sign a message and a wallet's chart end their wait and say why.
    /// Regression: The session keeps no note of a signing or a check under way, so the job a stopped lock dropped is never answered and the spend says it is signing until power-off.
    /// Owner: app
    #[test]
    fn a_stopped_lock_answers_the_signings_and_checks_it_dropped() {
        let view = regtest();
        let cx = view.ctx();
        let mut state = started(&view);
        add_words(&mut state, &cx, 1);
        let fp = fp_of(&state);
        let at = MessageAt::Key {
            fingerprint: fp,
            path: "84'/1'/0'/0/0".parse().unwrap_or_default(),
            script: ScriptType::NativeSegwit,
            address: Text::new(),
        };
        let message = || {
            Change::SignMessage(SignMessage {
                at: at.clone(),
                text: Text::of(MESSAGE),
                format: Format::Bip137,
            })
        };
        let check = || {
            Change::CheckPassphrase(session::CheckPassphrase {
                key: fp.0,
                passphrase: SecretText::of("x"),
            })
        };
        let sign = || sign_change(bytes_of(DEMO), None, vec![]);
        // One of each answers before the lock, one of each is still out when it stops.
        for (n, change) in [(2, sign()), (3, message()), (4, check())] {
            let fx = give(&mut state, &cx, n, change);
            let _ = settled(&mut state, &cx, fx);
        }
        let mut late = Vec::new();
        for (n, change) in [(5, sign()), (6, message()), (7, check())] {
            late.extend(give(&mut state, &cx, n, change).jobs);
        }
        assert_eq!(late.len(), 3);
        let fx = seen(Session::notice(&mut state, &Notice::LockStopped, &cx));
        assert!(matches!(
            fx.dones.as_slice(),
            [
                (a, Done::Session(session::Done::Sign(Err(NotSigned { why: SignRefusal::Stopped, round: None })))),
                (b, Done::Session(session::Done::SignMessage(Err(MessageRefusal::Stopped)))),
                (c, Done::Session(session::Done::CheckPassphrase(session::PassCheck::Stopped))),
            ] if (*a, *b, *c) == (id(5), id(6), id(7))
        ));
        // Nothing answers them again: not a second lock, and not the jobs themselves.
        assert!(
            seen(Session::notice(&mut state, &Notice::LockStopped, &cx))
                .dones
                .is_empty()
        );
        for job in late {
            let (_, msg) = work(job);
            assert!(
                seen(route::<Session>(&mut state, msg, &cx))
                    .dones
                    .is_empty()
            );
        }
    }

    /// Invariant: Every refusal of Sign gives the MuSig2 round back whole, with the reason, whichever refusal it is.
    /// Regression: A refusal drops the round (its secret nonces are lost and the spend cannot finish), or answers the wrong reason for a network, a held key, a missing seed, no key, other amounts (said before the missing key), a danger not accepted or a PSBT that does not read.
    /// Owner: app
    #[test]
    fn every_refusal_of_a_sign_gives_the_round_back() {
        let view = regtest();
        let cx = view.ctx();
        let mut state = started(&view);
        let key = add_words(&mut state, &cx, 1);
        let fp = fp_of(&state);
        musig_wallet(&mut state, &cx, 2);
        seed(&mut state, &cx, 3);
        // Round 1: the device writes its public nonce and keeps the secret one in the round.
        let first = match signed(
            &mut state,
            &cx,
            4,
            sign_change(bytes_of(MUSIG_FIRST), None, vec![]),
        ) {
            Ok(first) => first,
            Err(_) => panic!("round 1 was refused"),
        };
        assert_eq!(first.signing.nonces_written.len(), 1);
        assert_eq!(first.signing.nonces_shared, 1);
        assert!(first.signing.signed_inputs.is_empty());
        let mut round = first.round;
        let txid = round.as_ref().map(MusigSession::txid);
        assert!(round.as_ref().is_some_and(|r| r.len() == 1));
        let refused = |state: &mut State, n: u32, psbt, round: Option<MusigSession>| {
            let cx = view.ctx();
            match signed(state, &cx, n, sign_change(psbt, round, vec![])) {
                Err(NotSigned { why, round }) => {
                    assert_eq!(round.as_ref().map(MusigSession::txid), txid);
                    assert!(round.as_ref().is_some_and(|r| r.len() == 1));
                    (why, round)
                }
                Ok(_) => panic!("the PSBT was signed"),
            }
        };
        // A file that is no PSBT.
        let junk = faraday_port::bytes::Bytes::new(b"not a psbt".to_vec());
        let (why, back) = refused(&mut state, 5, junk, round.take());
        assert!(matches!(why, SignRefusal::Psbt(_)));
        round = back;
        // A key held for its backup.
        let _ = give(&mut state, &cx, 6, Change::Hold(session::Hold(key)));
        let (why, back) = refused(&mut state, 7, bytes_of(MUSIG_FIRST), round.take());
        assert!(matches!(&why, SignRefusal::BackupFirst(held) if *held == vec![fp]));
        round = back;
        let _ = give(&mut state, &cx, 8, Change::Release(session::Release(key)));
        // A PSBT of another kind of network, in a session on mainnet.
        let main_view = TestView::device().with_selftest_passed();
        let main_cx = main_view.ctx();
        let mut main_state = started(&main_view);
        add_words(&mut main_state, &main_cx, 1);
        seed(&mut main_state, &main_cx, 2);
        let main_round = round.take();
        let answer = signed(
            &mut main_state,
            &main_cx,
            3,
            sign_change(bytes_of(MUSIG_FIRST), main_round, vec![]),
        );
        let (why, back) = match answer {
            Err(NotSigned { why, round }) => (why, round),
            Ok(_) => panic!("signed on another network"),
        };
        assert!(matches!(
            why,
            SignRefusal::Keys(faraday_keys::Refusal::Network { .. })
        ));
        assert_eq!(back.as_ref().map(MusigSession::txid), txid);
        round = back;
        // No seed, in a session that has not drawn one: a round opens only on bytes the system gave.
        let unseeded = regtest();
        let un_cx = unseeded.ctx();
        let mut un_state = started(&unseeded);
        add_words(&mut un_state, &un_cx, 1);
        musig_wallet(&mut un_state, &un_cx, 2);
        let answer = signed(
            &mut un_state,
            &un_cx,
            3,
            sign_change(bytes_of(MUSIG_FIRST), round.take(), vec![]),
        );
        let (why, back) = match answer {
            Err(NotSigned { why, round }) => (why, round),
            Ok(_) => panic!("signed with no seed"),
        };
        assert!(matches!(why, SignRefusal::NoRandomness));
        assert_eq!(back.as_ref().map(MusigSession::txid), txid);
        round = back;
        // No key of the session signs it.
        let empty = regtest();
        let em_cx = empty.ctx();
        let mut em_state = started(&empty);
        seed(&mut em_state, &em_cx, 1);
        let answer = signed(
            &mut em_state,
            &em_cx,
            2,
            sign_change(bytes_of(MUSIG_FIRST), round.take(), vec![]),
        );
        let (why, back) = match answer {
            Err(NotSigned { why, round }) => (why, round),
            Ok(_) => panic!("signed with no key"),
        };
        assert!(matches!(why, SignRefusal::NoSigningKey));
        assert_eq!(back.as_ref().map(MusigSession::txid), txid);
        round = back;
        // The same transaction signed before with other amounts: said before the missing key is.
        let Some(faraday_kernel::vaults::SignedAmounts { tx, amounts }) =
            faraday_kernel::vaults::SignedAmounts::stated(&psbt_of(MUSIG_FIRST))
        else {
            panic!("the fixture states its amounts");
        };
        let other: Vec<u64> = amounts.iter().map(|a| a + 1).collect();
        let mut noted = faraday_kernel::vaults::Amounts::default();
        noted.note(tx, &other);
        let signed_before = regtest().with_vaults(Box::new(Remembering {
            open: faraday_kernel::shared::Empty::new(),
            amounts: noted,
        }));
        let answer = signed(
            &mut em_state,
            &signed_before.ctx(),
            3,
            sign_change(bytes_of(MUSIG_FIRST), round.take(), vec![]),
        );
        let (why, back) = match answer {
            Err(NotSigned { why, round }) => (why, round),
            Ok(_) => panic!("signed with other amounts"),
        };
        assert!(matches!(why, SignRefusal::OtherAmounts));
        assert_eq!(back.as_ref().map(MusigSession::txid), txid);
        round = back;
        // The signing's own refusal, from the job: a danger not accepted.
        let (why, _) = refused(&mut state, 9, bytes_of(ABSURD), round.take());
        assert!(matches!(why, SignRefusal::Psbt(_)));
    }

    /// The vaults as `Sign` reads them: none open, holding what the signed amounts remember.
    struct Remembering {
        open: faraday_kernel::shared::Empty,
        amounts: faraday_kernel::vaults::Amounts,
    }

    impl faraday_kernel::vaults::Read for Remembering {
        fn open(&self) -> &faraday_keys::vault::OpenVaults {
            faraday_kernel::vaults::Read::open(&self.open)
        }

        fn current(&self) -> Option<faraday_keys::vault::VaultId> {
            None
        }

        fn edits(&self) -> faraday_kernel::Edits {
            faraday_kernel::Edits::NONE
        }

        fn amounts(&self) -> faraday_kernel::vaults::Amounts {
            self.amounts.clone()
        }
    }

    /// A regtest view whose signed amounts hold the demo transaction as signed with `amounts`
    /// (one more satoshi than it states when `other`), and the setting `on` or off.
    fn remembering(other: bool, on: bool) -> TestView {
        let faraday_kernel::vaults::SignedAmounts {
            tx,
            amounts: stated,
        } = faraday_kernel::vaults::SignedAmounts::stated(&psbt_of(DEMO))
            .expect("the demo states its amounts");
        let mut amounts = faraday_kernel::vaults::Amounts::default();
        let signed_with: Vec<u64> = stated.iter().map(|a| a + u64::from(other)).collect();
        amounts.note(tx, &signed_with);
        amounts.set_on(on);
        regtest().with_vaults(Box::new(Remembering {
            open: faraday_kernel::shared::Empty::new(),
            amounts,
        }))
    }

    #[expect(
        clippy::result_large_err,
        reason = "the answer is the kernel's `NotSigned`"
    )]
    fn demo_answer(state: &mut State, cx: &Ctx<'_>, n: u32) -> Result<session::Signed, NotSigned> {
        signed(state, cx, n, sign_change(bytes_of(DEMO), None, vec![]))
    }

    /// Invariant: A transaction signed before that now states other amounts for its inputs is refused and nothing is signed, with the setting on or off; one stating the same amounts signs again.
    /// Regression: Sign signs the same transaction twice with an input amount lied about the second time (the fee attack on a signer that trusts what the PSBT states), or refuses a transaction whose amounts are the same.
    /// Owner: app
    #[test]
    fn a_transaction_stating_other_amounts_than_when_signed_is_refused() {
        for on in [true, false] {
            let view = remembering(true, on);
            let cx = view.ctx();
            let mut state = started(&view);
            add_words(&mut state, &cx, 1);
            let answer = demo_answer(&mut state, &cx, 2);
            assert!(matches!(
                answer,
                Err(NotSigned {
                    why: SignRefusal::OtherAmounts,
                    ..
                })
            ));
            // After a lock the session holds nothing; what remembers is not the session's.
            state.at_lock();
            add_words(&mut state, &cx, 3);
            let again = demo_answer(&mut state, &cx, 4);
            assert!(matches!(
                again,
                Err(NotSigned {
                    why: SignRefusal::OtherAmounts,
                    ..
                })
            ));
        }
        let same = remembering(false, true);
        let cx = same.ctx();
        let mut state = started(&same);
        add_words(&mut state, &cx, 1);
        assert!(demo_answer(&mut state, &cx, 2).is_ok());
    }

    /// The demo transaction and a second input of 700 sat that is not the device's (a segwit v0
    /// output of someone else's: the device signs nothing there). `stripped` takes that input's
    /// amount away; the unsigned transaction is the same either way.
    fn two_inputs(stripped: bool) -> Psbt {
        use faraday_bip::bitcoin::absolute::LockTime;
        use faraday_bip::bitcoin::transaction::Version;
        use faraday_bip::bitcoin::{
            Amount, OutPoint, ScriptBuf, Sequence, Transaction, TxIn, TxOut,
        };
        let mut psbt = psbt_of(DEMO);
        let theirs = psbt.inner().unsigned_tx.output[0].script_pubkey.clone();
        let funding = Transaction {
            version: Version::TWO,
            lock_time: LockTime::ZERO,
            input: vec![TxIn::default()],
            output: vec![TxOut {
                value: Amount::from_sat(700),
                script_pubkey: theirs,
            }],
        };
        let inner = psbt.inner_mut();
        inner.unsigned_tx.input.push(TxIn {
            previous_output: OutPoint::new(funding.compute_txid(), 0),
            script_sig: ScriptBuf::new(),
            sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: faraday_bip::bitcoin::Witness::new(),
        });
        let mut input = faraday_bip::bitcoin::psbt::Input::default();
        if !stripped {
            input.witness_utxo = Some(funding.output[0].clone());
            input.non_witness_utxo = Some(funding);
        }
        inner.inputs.push(input);
        psbt
    }

    /// A regtest view that remembers `two_inputs(false)` as signed, noted here or held by an open
    /// vault's record.
    fn remembering_two(in_vault: bool) -> TestView {
        use faraday_kernel::vaults::{Amounts, SignedAmounts};
        let Some(entry) = SignedAmounts::stated(&two_inputs(false)) else {
            panic!("the fixture states both amounts");
        };
        assert_eq!(entry.amounts.len(), 2);
        let amounts = if in_vault {
            Amounts::of_entries(&[entry])
        } else {
            let mut amounts = Amounts::default();
            amounts.note(entry.tx, &entry.amounts);
            amounts
        };
        regtest().with_vaults(Box::new(Remembering {
            open: faraday_kernel::shared::Empty::new(),
            amounts,
        }))
    }

    fn two_change(stripped: bool) -> Change {
        sign_change(
            faraday_port::bytes::Bytes::new(two_inputs(stripped).to_bytes()),
            None,
            vec![],
        )
    }

    /// Invariant: A transaction signed before that comes back with the amount of an input the device does not sign missing is refused and nothing is signed, whether the record is noted here or held by an open vault; one never signed before is not refused for it and one stating the same amounts signs.
    /// Regression: A coordinator strips the amount of another party's segwit v0 input on the second round and only the PSBT's missing-UTXO danger stops it, not the other-amounts refusal that holds with no override (the two-round fee attack), or Sign refuses a transaction never signed for a missing amount.
    /// Owner: app
    #[test]
    fn a_signed_transaction_with_an_amount_stripped_is_refused() {
        for in_vault in [false, true] {
            let view = remembering_two(in_vault);
            let cx = view.ctx();
            let mut state = started(&view);
            add_words(&mut state, &cx, 1);
            assert!(matches!(
                signed(&mut state, &cx, 2, two_change(true)),
                Err(NotSigned {
                    why: SignRefusal::OtherAmounts,
                    ..
                })
            ));
            assert!(signed(&mut state, &cx, 3, two_change(false)).is_ok());
        }
        let fresh = regtest();
        let cx = fresh.ctx();
        let mut state = started(&fresh);
        add_words(&mut state, &cx, 1);
        assert!(!matches!(
            signed(&mut state, &cx, 2, two_change(true)),
            Err(NotSigned {
                why: SignRefusal::OtherAmounts,
                ..
            })
        ));
    }

    /// Invariant: A MuSig2 pass of a seeded session draws a nonce of its own each time, and signing last after Bitcoin Core writes the device's partial signature beside its nonce.
    /// Regression: Every pass draws from the same seed (a nonce shared twice), or a signing that follows Core's round writes no partial signature.
    /// Owner: app
    #[test]
    fn a_musig_pass_draws_its_own_nonce_and_signs_after_core() {
        let view = regtest();
        let cx = view.ctx();
        let mut state = started(&view);
        add_words(&mut state, &cx, 1);
        musig_wallet(&mut state, &cx, 2);
        seed(&mut state, &cx, 3);
        let one = signed(
            &mut state,
            &cx,
            4,
            sign_change(bytes_of(MUSIG_FIRST), None, vec![]),
        );
        let two = signed(
            &mut state,
            &cx,
            5,
            sign_change(bytes_of(MUSIG_FIRST), None, vec![]),
        );
        let (Ok(one), Ok(two)) = (one, two) else {
            panic!("a round 1 was refused");
        };
        assert_ne!(one.psbt.expose(), two.psbt.expose());
        let last = signed(
            &mut state,
            &cx,
            6,
            sign_change(bytes_of(MUSIG_CORE_FIRST), None, vec![]),
        );
        let Ok(last) = last else {
            panic!("the signing after Core was refused");
        };
        assert_eq!(last.signing.signed_inputs.len(), 1);
        assert_eq!(
            last.signing.signed_inputs[0].musig,
            Some(faraday_psbt::MusigRole::Partial)
        );
        assert!(!last.signing.complete);
        // Core's nonce and this device's, and this device's partial signature beside them.
        let back = Psbt::parse_bytes(faraday_app_test::test_compute(), last.psbt.expose());
        let input = back.map(|p| p.inner().inputs[0].clone());
        let counts = input.map(|i| {
            (
                faraday_psbt::musig::pub_nonces(&i).map(|n| n.len()).ok(),
                faraday_psbt::musig::partial_sigs(&i).map(|n| n.len()).ok(),
            )
        });
        assert_eq!(counts.ok(), Some((Some(2), Some(1))));
    }

    /// The records of the file of BIP-137 vectors: `key: value` lines, a blank line between.
    fn trezor_records() -> Vec<Vec<(String, String)>> {
        BIP137
            .split("\n\n")
            .map(|block| {
                block
                    .lines()
                    .filter(|l| !l.starts_with('#'))
                    .filter_map(|l| l.split_once(": "))
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect::<Vec<_>>()
            })
            .filter(|r: &Vec<(String, String)>| {
                let get = |k: &str| r.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
                get("source") == Some("trezor")
                    && get("no-script-type").is_none()
                    && get("case").is_some_and(|c| c.ends_with("mainnet"))
            })
            .collect()
    }

    /// Invariant: A message signed in BIP-137 for a loaded key's address is for the address Trezor's published vectors give for the same words and path, carries Trezor's header byte, checks against that address, and is Trezor's own bytes where its first nonce has a low r.
    /// Regression: SignMessage signs with another key or path, writes another header byte for the address form, or answers another address than the one found.
    /// Owner: app
    #[test]
    fn a_message_is_signed_as_trezor_signs_it() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let words = "all all all all all all all all all all all all";
        let fx = give(
            &mut state,
            &cx,
            1,
            Change::AddKey(AddKey {
                key: KeyInput::Words(SecretText::of(words)),
                passphrase: None,
            }),
        );
        assert!(matches!(only_done(fx), session::Done::AddKey(Ok(_))));
        let fp = fp_of(&state);
        let records = trezor_records();
        assert!(records.len() >= 3, "the file has Trezor's three forms");
        for (n, record) in records.iter().enumerate() {
            let get = |k: &str| {
                record
                    .iter()
                    .find(|(name, _)| name == k)
                    .map(|(_, v)| v.clone())
                    .unwrap_or_default()
            };
            let script = match get("script").as_str() {
                "legacy" => ScriptType::Legacy,
                "nested-segwit" => ScriptType::NestedSegwit,
                "native-segwit" => ScriptType::NativeSegwit,
                other => panic!("a script {other}"),
            };
            let at = MessageAt::Key {
                fingerprint: fp,
                path: get("path").parse().unwrap_or_default(),
                script,
                address: Text::of(&get("address")),
            };
            let answer = match message(&mut state, &cx, 10 + n as u32, at, Format::Bip137) {
                Ok(answer) => answer,
                Err(_) => panic!("{} was refused", get("case")),
            };
            assert_eq!(answer.address, Text::of(&get("address")));
            // Trezor draws the first RFC 6979 nonce and Faraday grinds a low `r` as Electrum and
            // Sparrow do, so the bytes differ; the header byte is Trezor's and the signature
            // holds for Trezor's address.
            let theirs = unhex(&get("signature-hex"));
            let ours = faraday_psbt::base64::decode(&answer.signature)
                .map(|d| d.to_vec())
                .unwrap_or_default();
            assert_eq!(ours.first(), theirs.first(), "{}", get("case"));
            // Where Trezor's first nonce already has a low `r`, the signature is the same bytes.
            if theirs.get(1).is_some_and(|r| *r < 0x80) {
                assert_eq!(ours, theirs, "{}", get("case"));
            }
            let address = get("address")
                .parse::<faraday_bip::bitcoin::Address<_>>()
                .map(|a| a.assume_checked());
            let checked =
                address.map(|a| faraday_psbt::message::verify(&a, MESSAGE, &answer.signature));
            assert!(matches!(checked, Ok(Ok(c)) if c.format == Format::Bip137));
        }
    }

    /// Invariant: A single-key wallet's receive address signs in BIP-322 and BIP-137 for the address BIP 84 publishes for that key, and both signatures check against it.
    /// Regression: The wallet's path is not the key's origin then 0 then the index, the signature is for another address than the wallet's, or a format is answered in the other's form.
    /// Owner: app
    #[test]
    fn a_wallets_receive_address_signs_in_both_formats() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        add_words(&mut state, &cx, 1);
        let policy = own_wallet(&state);
        let wallet = match wallet_answer(add_wallet(&mut state, &cx, 2, policy)) {
            Ok(wallet) => wallet,
            Err(_) => panic!("the wallet was refused"),
        };
        let at = || MessageAt::Wallet { wallet, index: 0 };
        // BIP 84's first receive address of the "abandon" key.
        let theirs = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu";
        for (n, format) in [Format::Bip137, Format::Bip322].into_iter().enumerate() {
            let answer = match message(&mut state, &cx, 3 + n as u32, at(), format) {
                Ok(answer) => answer,
                Err(_) => panic!("{format:?} was refused"),
            };
            assert_eq!(answer.address, Text::of(theirs));
            assert_eq!(answer.format, format);
            let address = theirs
                .parse::<faraday_bip::bitcoin::Address<_>>()
                .map(|a| a.assume_checked());
            let checked =
                address.map(|a| faraday_psbt::message::verify(&a, MESSAGE, &answer.signature));
            assert!(matches!(checked, Ok(Ok(c)) if c.format == format));
        }
    }

    /// Invariant: SignMessage refuses before it signs, with the reason: no wallet, a wallet of several keys, a wallet's key with no master fingerprint, a key held for its backup or not loaded, an address the key does not give at its path (before a format the address cannot carry is), an index no normal child has, and a format the address cannot carry; a key held when the job ends is refused as held.
    /// Regression: A held key signs (at the press or while the job ran), a wallet of several keys signs, or a refusal answers another reason.
    /// Owner: app
    #[test]
    fn a_message_refuses_with_its_reason() {
        macro_rules! same {
            ($a:expr, $b:expr $(,)?) => {
                assert!($a == $b)
            };
        }
        let view = regtest();
        let cx = view.ctx();
        let mut state = started(&view);
        let key = add_words(&mut state, &cx, 1);
        let fp = fp_of(&state);
        let here = |state: &mut State, n: u32, at: MessageAt, format: Format| {
            message(state, &cx, n, at, format)
        };
        let wallet_of = |state: &mut State, n: u32, policy: WalletPolicy| {
            let _ = give(
                state,
                &cx,
                n,
                Change::AddKept(session::AddKept {
                    policy,
                    name: None,
                    source: WalletSource::Made,
                }),
            );
            state.wallets.views().last().map(|w| w.id)
        };
        // No wallet under the handle.
        let gone = WalletId::minted(99);
        same!(
            here(
                &mut state,
                2,
                MessageAt::Wallet {
                    wallet: gone,
                    index: 0
                },
                Format::Bip137
            )
            .err(),
            Some(MessageRefusal::Gone)
        );
        // A wallet of several keys.
        let multi = match WalletPolicy::parse(faraday_app_test::test_compute(), TWO_OF_THREE) {
            Ok(policy) => policy,
            Err(_) => panic!("the 2 of 3 does not read"),
        };
        let multi = wallet_of(&mut state, 3, multi);
        same!(
            here(
                &mut state,
                4,
                MessageAt::Wallet {
                    wallet: multi.unwrap_or(gone),
                    index: 0
                },
                Format::Bip137
            )
            .err(),
            Some(MessageRefusal::NotSingle)
        );
        // A wallet of a bare xpub has no master fingerprint.
        let xpub = state.store.keys().xpub_at(
            faraday_app_test::test_compute(),
            0,
            &"m/84'/1'/0'".parse().unwrap_or_default(),
        );
        let bare = xpub
            .and_then(|x| WalletPolicy::from_xpub(x, ScriptType::NativeSegwit).ok())
            .and_then(|policy| wallet_of(&mut state, 5, policy));
        same!(
            here(
                &mut state,
                6,
                MessageAt::Wallet {
                    wallet: bare.unwrap_or(gone),
                    index: 0
                },
                Format::Bip137
            )
            .err(),
            Some(MessageRefusal::NoFingerprint)
        );
        // A key the session does not hold, for a found address.
        let stranger = faraday_bip::keys::Fingerprint([1, 2, 3, 4]);
        let key_at = |fingerprint, path: &str, script, address: &str| MessageAt::Key {
            fingerprint,
            path: path.parse().unwrap_or_default(),
            script,
            address: Text::of(address),
        };
        same!(
            here(
                &mut state,
                7,
                key_at(stranger, "m/84'/1'/0'/0/0", ScriptType::NativeSegwit, "x"),
                Format::Bip137
            )
            .err(),
            Some(MessageRefusal::NotLoaded(stranger))
        );
        // Another address than the one the key gives at the path.
        same!(
            here(
                &mut state,
                8,
                key_at(
                    fp,
                    "m/84'/1'/0'/0/0",
                    ScriptType::NativeSegwit,
                    "bcrt1qnotthis"
                ),
                Format::Bip137
            )
            .err(),
            Some(MessageRefusal::NotThisAddress(fp))
        );
        // A path too long to derive.
        let long = format!("m{}", "/0".repeat(faraday_bip::keys::MAX_PATH_STEPS + 1));
        same!(
            here(
                &mut state,
                9,
                key_at(fp, &long, ScriptType::NativeSegwit, "x"),
                Format::Bip137
            )
            .err(),
            Some(MessageRefusal::CannotDerive(fp))
        );
        // The address of a legacy key cannot carry BIP-322's simple form.
        let legacy = match state.store.keys().xpub_at(
            faraday_app_test::test_compute(),
            0,
            &"m/44'/1'/0'/0/0".parse().unwrap_or_default(),
        ) {
            Some(x) => super::super::signing::address_text(
                &faraday_bip::bitcoin::CompressedPublicKey(x.public_key),
                ScriptType::Legacy,
                Network::Regtest,
            ),
            None => panic!("no key at the path"),
        };
        assert!(matches!(
            here(
                &mut state,
                10,
                key_at(fp, "m/44'/1'/0'/0/0", ScriptType::Legacy, legacy.as_str()),
                Format::Bip322
            )
            .err(),
            Some(MessageRefusal::Format(_))
        ));
        // A wrong address is refused as such before the format is: the key does not sign first.
        same!(
            here(
                &mut state,
                101,
                key_at(fp, "m/44'/1'/0'/0/0", ScriptType::Legacy, "bcrt1qnotthis"),
                Format::Bip322
            )
            .err(),
            Some(MessageRefusal::NotThisAddress(fp))
        );
        // A key held for its backup, at the press and when the job ends.
        let good = key_at(fp, "m/84'/1'/0'/0/0", ScriptType::NativeSegwit, "x");
        let mut fx = give(
            &mut state,
            &cx,
            11,
            Change::SignMessage(SignMessage {
                at: MessageAt::Key {
                    fingerprint: fp,
                    path: "m/44'/1'/0'/0/0".parse().unwrap_or_default(),
                    script: ScriptType::Legacy,
                    address: legacy.clone(),
                },
                text: Text::of("hi"),
                format: Format::Bip137,
            }),
        );
        assert!(fx.dones.is_empty() && fx.jobs.len() == 1, "the job signs");
        let _ = give(&mut state, &cx, 12, Change::Hold(session::Hold(key)));
        let (_, msg) = work(fx.jobs.remove(0));
        let fx = seen(Session::update(&mut state, msg, &cx));
        assert!(matches!(
            only_done(fx),
            session::Done::SignMessage(Err(MessageRefusal::Held(h))) if h == fp
        ));
        let at_press = |at| {
            Change::SignMessage(SignMessage {
                at,
                text: Text::of("hi"),
                format: Format::Bip137,
            })
        };
        // No job signs for a key held at the press, on either way in.
        let fx = give(&mut state, &cx, 13, at_press(good));
        assert!(fx.jobs.is_empty());
        assert!(matches!(
            only_done(fx),
            session::Done::SignMessage(Err(MessageRefusal::Held(h))) if h == fp
        ));
        let policy = own_wallet(&state);
        let own = wallet_of(&mut state, 14, policy).unwrap_or(gone);
        let fx = give(
            &mut state,
            &cx,
            15,
            at_press(MessageAt::Wallet {
                wallet: own,
                index: 0,
            }),
        );
        assert!(fx.jobs.is_empty());
        assert!(matches!(
            only_done(fx),
            session::Done::SignMessage(Err(MessageRefusal::Held(h))) if h == fp
        ));
        let _ = give(&mut state, &cx, 16, Change::Release(session::Release(key)));
        // An index no normal child has.
        let fx = give(
            &mut state,
            &cx,
            17,
            at_press(MessageAt::Wallet {
                wallet: own,
                index: 1 << 31,
            }),
        );
        assert!(fx.jobs.is_empty());
        assert!(matches!(
            only_done(fx),
            session::Done::SignMessage(Err(MessageRefusal::Index))
        ));
    }
}

/// Invariant: A lock that stops at the seal ends the wait of a passphrase job it dropped: the change is answered once with a refusal, and a job that already answered is not answered again.
/// Regression: A lock stopped at the seal left the seeds sheet waiting for an add that never answered, with Cancel and every press ignored.
/// Owner: app
#[test]
fn a_stopped_lock_answers_the_passphrase_jobs_it_dropped() {
    use faraday_kernel::session::PassphraseThen::Add;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let _ = add_words(&mut state, &cx, 1);
    let plain = loaded_fingerprint(&state);
    // One job answers before the lock, one is still out when it stops.
    let answered = with_passphrase(&mut state, &cx, 2, plain, "a", Add);
    assert!(answered.is_ok());
    let fx = give(
        &mut state,
        &cx,
        3,
        Change::WithPassphrase(session::WithPassphrase {
            key: plain,
            passphrase: SecretText::of("b"),
            then: Add,
        }),
    );
    assert_eq!(fx.jobs.len(), 1);
    let fx = seen(Session::notice(&mut state, &Notice::LockStopped, &cx));
    assert!(matches!(
        fx.dones.as_slice(),
        [(i, Done::Session(session::Done::WithPassphrase(Err(_))))] if *i == id(3)
    ));
    let fx = seen(Session::notice(&mut state, &Notice::LockStopped, &cx));
    assert!(fx.dones.is_empty(), "each job is answered once");
}

// ---- arrivals in the Inbox ----

fn arrive(state: &mut State, cx: &Ctx<'_>, n: u32, name: &str, bytes: &[u8]) -> session::Arrived {
    let fx = give(
        state,
        cx,
        n,
        Change::PutInbox(session::PutInbox {
            name: Text::of(name),
            bytes: faraday_port::bytes::Bytes::new(bytes.to_vec()),
            scanned: false,
        }),
    );
    match only_done(fx) {
        session::Done::PutInbox(Ok(arrived)) => arrived,
        _ => panic!("the arrival was not answered"),
    }
}

/// Invariant: The same file read from a stick again is not listed twice, and a different file under a name the Inbox has is kept under the first free numbered name (`a-2.txt`, in letters of either case) and the answer says it was renamed.
/// Regression: A file in Files with the same name and other bytes overwrote or was lost, and a second read of one stick listed every file twice.
/// Owner: app
#[test]
fn an_arrival_read_again_is_one_file_and_a_different_one_is_kept_by_a_new_name() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let one = arrive(&mut state, &cx, 1, "a.txt", b"one");
    assert_eq!(one.how, session::Arrival::Listed);
    let again = arrive(&mut state, &cx, 2, "A.TXT", b"one");
    assert_eq!(again.how, session::Arrival::Already);
    assert_eq!(again.file, one.file);
    assert_eq!(state.inbox().len(), 1);
    let two = arrive(&mut state, &cx, 3, "a.txt", b"two");
    assert_eq!(two.how, session::Arrival::Renamed);
    assert_eq!(two.name.as_str(), "a-2.txt");
    assert_eq!(state.inbox().len(), 2);
}

/// Invariant: A file that passes the vault length and tag test but whose own header does not read is listed as an ordinary file, not as a vault.
/// Regression: Classification stopped at the length and tag, so a crafted file was offered as a vault to open.
/// Owner: app
#[test]
fn a_file_that_looks_like_a_vault_and_has_no_header_is_not_a_vault() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    // KDBX's signatures and major version 4, at a length a vault can have, and nothing else.
    let mut bytes = vec![0x03, 0xD9, 0xA2, 0x9A, 0x67, 0xFB, 0x4B, 0xB5, 0, 0, 4, 0];
    bytes.resize(400, 0);
    let by_tag = faraday_secrets::classify(faraday_app_test::test_compute(), "fake.kdbx", &bytes);
    assert_eq!(by_tag, FileKind::Vault);
    let arrived = arrive(&mut state, &cx, 1, "fake.kdbx", &bytes);
    let listed = state.inbox().iter().find(|f| f.id == arrived.file);
    assert!(matches!(listed, Some(f) if f.kind == FileKind::Other));
}

/// Invariant: A file that arrived and may hold a secret (seed words, or text Faraday cannot tell) is held for the session and is not carried across a lock, while a public file is.
/// Regression: Arrivals were listed without the secret mark, so a lock carried a seed file into the next process.
/// Owner: app
#[test]
fn an_arrival_that_may_hold_a_secret_does_not_cross_a_lock() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let _ = arrive(&mut state, &cx, 1, "seed.txt", PHRASE.as_bytes());
    assert!(state.holds().session);
    let mut carried = Lockbox::empty();
    carry(&mut state, &mut carried);
    assert!(carried.take_files(FileBox::Inbox).is_empty());
}

// ---- keep a checked key, and compare ----

/// Invariant: A key typed with its passphrase is added as the key a check of the same showed, and its coming is told to every part.
/// Regression: Add a key loaded another key than the check of the same words showed, or added it without telling, so no part that lists keys followed.
/// Owner: app
#[test]
fn a_key_added_is_the_one_its_check_showed_and_is_told() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let mut checked = faraday_keys::Keys::on(state.store.keys().network(), true);
    let facts = checked
        .check_read(cx.compute, WORDS, "TREZOR")
        .map_err(|_| ())
        .expect("the check reads");
    let fx = give(
        &mut state,
        &cx,
        1,
        Change::AddKey(AddKey {
            key: KeyInput::Words(SecretText::of(WORDS)),
            passphrase: Some(SecretText::of("TREZOR")),
        }),
    );
    let Some((_, Done::Session(session::Done::AddKey(Ok(key))))) = fx.dones.first() else {
        panic!("the key was refused");
    };
    assert_eq!(
        state.store.view(*key).map(|k| k.fingerprint),
        Some(facts.fingerprint)
    );
    assert!(fx.outs.iter().any(|o| matches!(
        o,
        faraday_kernel::Top::Shared(Changed::Session(session::Changed::KeyCame(k))) if k == key
    )));
}

/// A vault open with the codex32 strings `strings` kept for the key of fingerprint `of`.
fn vault_of_strings(of: [u8; 4], strings: &[&str]) -> faraday_keys::vault::OpenVaults {
    vault_of_strings_marked(of, strings, false)
}

/// `vault_of_strings`, each string's record marked made online where `online` is set.
fn vault_of_strings_marked(
    of: [u8; 4],
    strings: &[&str],
    online: bool,
) -> faraday_keys::vault::OpenVaults {
    use faraday_crypto::Zeroizing;
    use faraday_keys::job::StretchJob;
    use faraday_keys::vault::{OpenVaults, SEAL_RANDOM_LEN};
    use faraday_vault::records::{field, kind};
    use faraday_vault::{Cost, Record};
    let c = faraday_app_test::test_compute();
    let made = StretchJob::make(
        [7; 16],
        faraday_text::Text::of("t"),
        Cost {
            memory_kib: 64 * 1024,
            passes: 3,
            lanes: faraday_vault::file::LANES,
        },
        SecretText::of("abc"),
        Zeroizing::new([9; SEAL_RANDOM_LEN]),
        None,
    )
    .run(c)
    .into_made()
    .unwrap_or_default();
    let mut store = OpenVaults::default();
    let Ok((vault, _)) = store.adopt(StretchJob::open(made, SecretText::of("abc")).run(c)) else {
        panic!("the vault file opens")
    };
    for s in strings {
        let mut record = Record::new(kind::CODEX32_SHARE)
            .with(field::CODEX32_STRING, s.as_bytes())
            .with(field::CODEX32_KEY, &of);
        if online {
            faraday_vault::records::mark_made_online(&mut record);
        }
        store.insert(vault, record);
    }
    store
}

/// The open vaults a test gives the session.
struct Vaults(faraday_keys::vault::OpenVaults);

impl faraday_kernel::vaults::Read for Vaults {
    fn open(&self) -> &faraday_keys::vault::OpenVaults {
        &self.0
    }
    fn current(&self) -> Option<faraday_keys::vault::VaultId> {
        None
    }
    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }
}

/// What a keep answered: the key, or the refusal and whether the check came back.
fn kept(fx: &seen_type::Seen) -> Result<KeyId, (Refusal, bool)> {
    match fx.dones.as_slice() {
        [(_, Done::Session(session::Done::KeepCheck(Ok(key))))] => Ok(*key),
        [(_, Done::Session(session::Done::KeepCheck(Err(no))))] => {
            let session::NotKept { why, check } = no;
            Err((why.clone(), check.is_some()))
        }
        _ => panic!("the keep was not answered"),
    }
}

fn keep_check(
    state: &mut State,
    cx: &Ctx<'_>,
    n: u32,
    from: &mut faraday_keys::Keys,
) -> seen_type::Seen {
    let taken = from.check_take().expect("the check holds a key");
    let keep = session::KeepCheck { taken, mark: None };
    give(state, cx, n, Change::KeepCheck(keep))
}

/// Invariant: Keep this key for a check of words, of words with a passphrase or of a master seed loads the key checked, as Add a key loads it, and the flow's store gives it up and holds no check after.
/// Regression: Keep loaded the words without the passphrase, left the check's copy in the flow's store, or loaded another key.
/// Owner: app
#[test]
fn a_kept_check_joins_the_session_and_leaves_the_flows_store_empty() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let net = state.store.keys().network();
    for n in 1..=3u32 {
        let mut flow = faraday_keys::Keys::on(net, true);
        let read = match n {
            1 => flow.check_read(cx.compute, WORDS, ""),
            2 => flow.check_read(cx.compute, WORDS, "TREZOR"),
            _ => flow.check_read_seed(cx.compute, &[7u8; 32]),
        };
        let facts = read.map_err(|_| ()).expect("the check reads");
        let fx = keep_check(&mut state, &cx, n, &mut flow);
        let key = kept(&fx).map_err(|(e, _)| e).expect("kept");
        assert_eq!(
            state.store.view(key).map(|k| k.fingerprint),
            Some(facts.fingerprint)
        );
        assert!(flow.check_facts().is_none(), "the check flow reads empty");
        assert!(flow.check_take().is_none());
        assert!(fx.outs.iter().any(|o| matches!(
            o,
            faraday_kernel::Top::Shared(Changed::Session(session::Changed::KeyCame(k))) if *k == key
        )));
    }
    assert_eq!(state.store.keys().len(), 3);
}

/// Invariant: A check kept with the mark of a corrected codex32 string leaves the key carrying it.
/// Regression: Keep this key dropped the mark, so a key of a string nobody read again looked like any other.
/// Owner: app
#[test]
fn a_kept_check_of_a_corrected_string_carries_its_mark() {
    use faraday_kernel::session::Mark;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let mut flow = faraday_keys::Keys::on(state.store.keys().network(), true);
    let read = flow.check_read_seed(cx.compute, &[7u8; 32]);
    let facts = read.map_err(|_| ()).expect("the check reads");
    let taken = flow.check_take().expect("the check holds a key");
    let mark = Some(Mark::Repaired);
    let keep = session::KeepCheck { taken, mark };
    let fx = give(&mut state, &cx, 1, Change::KeepCheck(keep));
    assert!(kept(&fx).is_ok());
    assert_eq!(state.store.mark_of(facts.fingerprint), mark);
}

/// Invariant: A key that is already loaded, and any key while a stick is attached, are refused as Add a key refuses them, and the check comes back whole for the flow to hold again.
/// Regression: Keep loaded a key twice, loaded past a stick, or lost the check on a refusal so Back found nothing.
/// Owner: app
#[test]
fn a_kept_check_is_refused_as_add_a_key_refuses_and_comes_back() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let net = state.store.keys().network();
    let _ = add_words(&mut state, &cx, 1);
    let mut flow = faraday_keys::Keys::on(net, true);
    assert!(flow.check_read(cx.compute, WORDS, "").is_ok());
    let fx = keep_check(&mut state, &cx, 2, &mut flow);
    assert!(matches!(kept(&fx), Err((Refusal::Duplicate(_), true))));
    assert_eq!(state.store.keys().len(), 1);
    state.store.set_stick(Some("stick"));
    let _ = state.store.remove_all();
    assert!(flow.check_read(cx.compute, WORDS, "").is_ok());
    let fx = keep_check(&mut state, &cx, 3, &mut flow);
    assert!(matches!(kept(&fx), Err((Refusal::StickAttached(_), true))));
    assert!(state.store.keys().is_empty());
}

/// Invariant: A key a passphrase makes, and a key a check keeps, are refused once the self-test has failed (a re-run), and nothing is added.
/// Regression: A way a key joins the session other than Add a key (Keep, a passphrase's Add) had no self-test refusal of its own, so a failed re-run left it open.
/// Owner: app
#[test]
fn no_passphrase_key_and_no_kept_check_joins_after_the_self_test_fails() {
    use faraday_kernel::session::PassphraseThen::Add;
    let view = TestView::device().with_selftest_passed();
    let failed = TestView::device().with_selftest_failed("aes");
    let (cx, late) = (view.ctx(), failed.ctx());
    let mut state = started(&view);
    add_words(&mut state, &cx, 1);
    let plain = loaded_fingerprint(&state);
    assert!(matches!(
        with_passphrase(&mut state, &late, 2, plain, "TREZOR", Add),
        Err(Refusal::SelfTest)
    ));
    assert_eq!(state.store.keys().len(), 1);
    let _ = state.store.remove_all();
    let mut flow = faraday_keys::Keys::on(state.store.keys().network(), true);
    assert!(flow.check_read(cx.compute, WORDS, "").is_ok());
    let fx = keep_check(&mut state, &late, 3, &mut flow);
    assert!(matches!(kept(&fx), Err((Refusal::SelfTest, true))));
    assert!(state.store.keys().is_empty());
}

/// A codex32 set of `seed`, split 2 of 3: its strings.
fn codex_set(seed: &[u8], random: u8) -> Vec<String> {
    named_set(seed, random, 7)
}

/// [`codex_set`], its identifier made of the byte `name`.
fn named_set(seed: &[u8], random: u8, name: u8) -> Vec<String> {
    let c = faraday_app_test::test_compute();
    let mut owner = faraday_keys::Keys::on(faraday_bip::keys::Network::Mainnet, true);
    owner.add_seed(c, seed, "").expect("a key");
    let need = faraday_bip::codex32::symbols_for(seed.len());
    let mut bytes = vec![random; need + 4];
    bytes[need..].fill(name);
    owner
        .codex32_shares(0, 2, 3, &bytes, faraday_keys::Reveal::PaperForm)
        .expect("shares")
        .iter()
        .map(|s| s.as_str().to_string())
        .collect()
}

fn codex_facts(strings: &[String]) -> faraday_vault::codex32::SetFacts {
    let typed: Vec<_> = strings
        .iter()
        .map(|s| faraday_bip::codex32::Codex32::parse(s).expect("parses"))
        .collect();
    faraday_vault::codex32::SetFacts {
        threshold: typed[0].threshold(),
        identifier: typed[0].identifier(),
        length: u8::try_from(strings[0].len()).unwrap_or(0),
        unknown: 0,
        strings: typed
            .iter()
            .map(|s| (s.share_index(), faraday_vault::codex32::State::Made))
            .collect(),
    }
}

/// Invariant: A key read from a codex32 set keeps the set's facts and the strings typed, whether it is added or kept from a check.
/// Regression: The key was loaded as its seed alone, so Check and Back up found no set for it, or a set with no string to compare.
/// Owner: app
#[test]
fn a_kept_check_of_a_codex32_set_keeps_its_strings() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let seed: Vec<u8> = (1..=16).collect();
    let set = codex_set(&seed, 1);
    let mut flow = faraday_keys::Keys::on(state.store.keys().network(), true);
    assert!(flow.check_read_seed(cx.compute, &seed).is_ok());
    let refs: Vec<&str> = set[..2].iter().map(String::as_str).collect();
    flow.check_set_codex32(codex_facts(&set[..2]), &refs);
    let fx = keep_check(&mut state, &cx, 1, &mut flow);
    let key = kept(&fx).map_err(|(e, _)| e).expect("kept");
    assert!(flow.check_facts().is_none());
    let info = state.keys().into_iter().next().expect("one key");
    assert_eq!(
        Some(info.fingerprint),
        state.store.view(key).map(|k| k.fingerprint)
    );
    assert_eq!(info.codex32.as_ref().map(|c| c.strings.len()), Some(2));

    // Add a key with the same strings keeps them as well, each read back as it was typed.
    let mut added = started(&view);
    let done = add_shares(&mut added, &cx, 1, &refs);
    assert!(matches!(done, session::Done::AddKey(Ok(_))));
    for keys in [state.store.keys(), added.store.keys()] {
        for s in &refs {
            let index = s.as_bytes()[8];
            assert_eq!(keys.codex32_reads_as(0, index, s.as_bytes()), Some(true));
        }
    }
}

/// Invariant: A check whose typed codex32 strings, with the open vaults', make a seed other than the key checked is refused with nothing loaded, and the check comes back.
/// Regression: Keep loaded the key the strings make, or the key checked, though the two differ.
/// Owner: app
/// Over 0.1 s: a vault file is made and opened, each a stretch at the lowest cost one takes.
#[test]
fn a_kept_check_whose_set_makes_another_seed_is_refused() {
    let seed: Vec<u8> = (1..=16).collect();
    let other: Vec<u8> = (21..=36).collect();
    let set = codex_set(&other, 1);
    let c = faraday_app_test::test_compute();
    let mut keys = faraday_keys::Keys::on(faraday_bip::keys::Network::Mainnet, true);
    keys.add_seed(c, &other, "").expect("a key");
    let of = keys.info(0).expect("info").fingerprint.0;
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(Vaults(vault_of_strings(of, &[&set[1]]))));
    let cx = view.ctx();
    let mut state = started(&view);
    let mut flow = faraday_keys::Keys::on(state.store.keys().network(), true);
    assert!(flow.check_read_seed(cx.compute, &seed).is_ok());
    flow.check_set_codex32(codex_facts(&set[..1]), &[set[0].as_str()]);
    let fx = keep_check(&mut state, &cx, 1, &mut flow);
    match kept(&fx) {
        Err((Refusal::Words(t), true)) => {
            assert_eq!(t.as_str(), faraday_strings::EN.c32_vault_other_seed);
        }
        _ => panic!("the keep was not refused as another seed"),
    }
    assert!(state.store.keys().is_empty());
}

/// Invariant: Keep this key for a codex32 set finished with an open vault's strings loads the key with the made-online mark, the typed and the vault's strings kept and Placed, and every other fact as Add a key loads it for the same strings.
/// Regression: Keep loaded such a set through the words path, so the key lost the made-online mark and the vault's strings, and Check and Back up saw a set of typed strings alone.
/// Owner: app
/// Over 0.1 s: a vault file is made and opened, each a stretch at the lowest cost one takes.
#[test]
fn a_kept_check_of_a_set_finished_with_a_vaults_strings_keeps_what_add_a_key_keeps() {
    let seed: Vec<u8> = (1..=16).collect();
    let set = codex_set(&seed, 1);
    let of = fingerprint_of_seed(&seed).0;
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(Vaults(vault_of_strings_marked(
            of,
            &[&set[1]],
            true,
        ))));
    let cx = view.ctx();
    let mut state = started(&view);
    let mut flow = faraday_keys::Keys::on(state.store.keys().network(), true);
    assert!(flow.check_read_seed(cx.compute, &seed).is_ok());
    flow.check_set_codex32(codex_facts(&set[..1]), &[set[0].as_str()]);
    let fx = keep_check(&mut state, &cx, 1, &mut flow);
    let key = kept(&fx).map_err(|(e, _)| e).expect("kept");
    let fp = state.store.view(key).expect("loaded").fingerprint;
    assert_eq!(fp, fingerprint_of_seed(&seed));
    assert!(state.store.keys().made_online(fp), "marked made online");
    let info = state.keys().into_iter().next().expect("one key");
    let strings = &info.codex32.as_ref().expect("the set's facts").strings;
    assert_eq!(strings.len(), 2);
    assert!(
        strings
            .iter()
            .any(|(_, s)| *s == faraday_vault::codex32::State::Placed),
        "the vault's string is placed"
    );
    for s in &set[..2] {
        assert_eq!(
            state
                .store
                .keys()
                .codex32_reads_as(0, s.as_bytes()[8], s.as_bytes()),
            Some(true),
            "the typed string and the vault's are kept"
        );
    }

    let mut added = started(&view);
    let done = add_shares(&mut added, &cx, 1, &[set[0].as_str()]);
    assert!(matches!(done, session::Done::AddKey(Ok(_))));
    assert!(added.store.keys().made_online(fp));
    let other = added.keys().into_iter().next().expect("one key");
    assert_eq!(info.codex32, other.codex32);
}

mod compare {
    mod origin;
    mod wallet;

    use super::*;
    use faraday_app_test::work;
    use faraday_bip::bitcoin::bip32::{DerivationPath, Xpub};
    use faraday_bip::keys::{Fingerprint, ScriptType};
    use faraday_kernel::session::{Compare, CompareSeed, Compared};
    use faraday_strings::EN;
    use faraday_text::Text;

    /// BIP 84's published first receive and change addresses of the account `m/84'/0'/0'` of the
    /// twelve words above (`tools/vectors/` has no copy; the BIP's own test vectors).
    const RECEIVE_0: &str = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu";
    const CHANGE_0: &str = "bc1q8c6fshw2dlwun7ekn9qwf37cu2rn755upcp6el";

    /// What the Result shows of an account of the words: public values.
    struct Account {
        fingerprint: Fingerprint,
        without: Option<Fingerprint>,
        xpub: Xpub,
        derivation: DerivationPath,
    }

    fn path() -> DerivationPath {
        "m/84'/0'/0'".parse().expect("a path")
    }

    fn account(cx: &Ctx<'_>, pass: &str) -> Account {
        let mut keys = faraday_keys::Keys::on(faraday_bip::keys::Network::Mainnet, true);
        let facts = keys
            .check_read(cx.compute, WORDS, pass)
            .map_err(|_| ())
            .expect("the check reads");
        let derivation = path();
        let xpub = keys
            .check_xpub_at(cx.compute, &derivation)
            .expect("an xpub");
        Account {
            fingerprint: facts.fingerprint,
            without: facts.without,
            xpub,
            derivation,
        }
    }

    /// The key as a wallet app writes it: its origin, then the key.
    fn origin_key(fp: Fingerprint, xpub: &Xpub) -> String {
        format!("[{fp}/84h/0h/0h]{xpub}")
    }

    fn change(seed: CompareSeed, a: &Account, text: &str) -> Change {
        Change::Compare(Compare {
            seed,
            fingerprint: a.fingerprint,
            without: a.without,
            derivation: a.derivation.clone(),
            path: Text::of("m/84h/0h/0h"),
            xpub: a.xpub,
            kind: ScriptType::NativeSegwit,
            cosigner: false,
            text: Text::of(text),
        })
    }

    fn words(pass: &str) -> CompareSeed {
        CompareSeed::Words {
            words: SecretText::of(WORDS),
            passphrase: (!pass.is_empty()).then(|| SecretText::of(pass)),
        }
    }

    /// The answer of a compare: the job is worked and its message given back.
    fn ask(state: &mut State, cx: &Ctx<'_>, n: u32, change: Change) -> Result<Compared, Refusal> {
        let mut fx = give(state, cx, n, change);
        if fx.jobs.is_empty() {
            return answer_of(fx);
        }
        assert!(
            fx.dones.is_empty(),
            "nothing is answered before the job ends"
        );
        let (_, msg) = work(fx.jobs.remove(0));
        answer_of(seen(Session::update(state, msg, cx)))
    }

    fn answer_of(fx: seen_type::Seen) -> Result<Compared, Refusal> {
        match fx.dones.into_iter().next() {
            Some((_, Done::Session(session::Done::Compare(done)))) => done.result,
            _ => panic!("the compare was not answered"),
        }
    }

    /// Invariant: A key and an address the person gives are held against the key a check made of its words and passphrase: the account's own key and its first receive and change addresses (BIP 84's published ones) match, the key of another origin or at another path differs, and the key the same words make with no passphrase is named.
    /// Regression: The comparison ignored the passphrase (the key without it was read), matched a key at another path, or looked for an address on one chain only.
    /// Owner: app
    #[test]
    fn a_checked_key_is_compared_with_a_key_an_address_and_the_key_without_its_passphrase() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let plain = account(&cx, "");
        let pass = account(&cx, "TREZOR");
        let mut run = |n: u32, a: &Account, text: &str, p: &str| {
            ask(&mut state, &cx, n, change(words(p), a, text))
        };
        // The account of the words with no passphrase.
        let own = origin_key(plain.fingerprint, &plain.xpub);
        assert_eq!(run(1, &plain, &own, ""), Ok(Compared::Matches(None)));
        let found = run(2, &plain, RECEIVE_0, "");
        assert_eq!(
            found,
            Ok(Compared::Matches(Some(Text::fill(
                EN.seed_check_found_receive,
                &[&Text::num(0), &Text::of("m/84h/0h/0h/0/0")]
            ))))
        );
        let found = run(3, &plain, CHANGE_0, "");
        assert_eq!(
            found,
            Ok(Compared::Matches(Some(Text::fill(
                EN.seed_check_found_change,
                &[&Text::num(0), &Text::of("m/84h/0h/0h/1/0")]
            ))))
        );
        // Another origin, and the same key at another path.
        let other = origin_key(Fingerprint([1, 2, 3, 4]), &plain.xpub);
        assert_eq!(
            run(4, &plain, &other, ""),
            Ok(Compared::Differs(None, false))
        );
        let elsewhere = format!("[{}/84h/0h/1h]{}", plain.fingerprint, plain.xpub);
        assert_eq!(
            run(5, &plain, &elsewhere, ""),
            Ok(Compared::Differs(
                Some(Text::fill(
                    EN.seed_check_other_path,
                    &[&Text::of("m/84h/0h/1h")]
                )),
                false
            ))
        );
        // With the passphrase, its own key matches and the one without it is named as such.
        let with = origin_key(pass.fingerprint, &pass.xpub);
        assert_eq!(run(6, &pass, &with, "TREZOR"), Ok(Compared::Matches(None)));
        assert_eq!(
            run(7, &pass, &own, "TREZOR"),
            Ok(Compared::Differs(
                Some(Text::of(EN.seed_check_without_pass)),
                false
            ))
        );
    }

    /// Invariant: The loaded key named is the one compared, whichever place it has, and a key a check made of a master seed with no words is compared as the words are: the account's own key matches, another differs, and a key not loaded is refused.
    /// Regression: The compare of a loaded key read the check's store (nothing there) or the first key's, or the seed's key was read with another network's master.
    /// Owner: app
    #[test]
    fn a_loaded_key_and_a_checked_seed_are_compared_with_their_own_account() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        // Not the first key held: its place is not 0.
        let _ = add_text(&mut state, &cx, 9, OTHER_WORDS);
        let loaded = add_words(&mut state, &cx, 1);
        let a = account(&cx, "");
        let own = origin_key(a.fingerprint, &a.xpub);
        assert_eq!(
            ask(
                &mut state,
                &cx,
                2,
                change(CompareSeed::Loaded(loaded), &a, &own)
            ),
            Ok(Compared::Matches(None))
        );
        // A key not loaded is refused, with no job.
        let gone = faraday_kernel::KeyId::minted(99);
        assert!(matches!(
            ask(
                &mut state,
                &cx,
                4,
                change(CompareSeed::Loaded(gone), &a, &own)
            ),
            Err(Refusal::Words(_))
        ));
        // A master seed with no words: its own account.
        let seed = [7u8; 32];
        let mut keys = faraday_keys::Keys::on(faraday_bip::keys::Network::Mainnet, true);
        let facts = keys
            .check_read_seed(cx.compute, &seed)
            .map_err(|_| ())
            .expect("the check reads");
        let derivation = path();
        let xpub = keys
            .check_xpub_at(cx.compute, &derivation)
            .expect("an xpub");
        let s = Account {
            fingerprint: facts.fingerprint,
            without: None,
            xpub,
            derivation,
        };
        let mine = origin_key(s.fingerprint, &s.xpub);
        let kept = || CompareSeed::Seed(faraday_port::bytes::Bytes::new(seed.to_vec()));
        assert_eq!(
            ask(&mut state, &cx, 5, change(kept(), &s, &mine)),
            Ok(Compared::Matches(None))
        );
        assert_eq!(
            ask(&mut state, &cx, 6, change(kept(), &s, &own)),
            Ok(Compared::Differs(None, false))
        );
    }

    /// The answer of a compare, whole: the job is worked and its message given back.
    fn ask_whole(state: &mut State, cx: &Ctx<'_>, n: u32, change: Change) -> session::Comparison {
        let mut fx = give(state, cx, n, change);
        assert!(
            fx.dones.is_empty(),
            "nothing is answered before the job ends"
        );
        let (_, msg) = work(fx.jobs.remove(0));
        match seen(Session::update(state, msg, cx))
            .dones
            .into_iter()
            .next()
        {
            Some((_, Done::Session(session::Done::Compare(done)))) => done,
            _ => panic!("the compare was not answered"),
        }
    }

    /// The check of the words as a flow's store gives it up.
    fn taken(cx: &Ctx<'_>, pass: &str) -> (faraday_keys::Keys, faraday_keys::TakenCheck) {
        let mut flow = faraday_keys::Keys::on(faraday_bip::keys::Network::Mainnet, true);
        assert!(flow.check_read(cx.compute, WORDS, pass).is_ok());
        let check = flow.check_take().expect("the check holds a key");
        (flow, check)
    }

    /// Invariant: A check the flow gave up whole is compared with its passphrase, as its words are, and the answer gives the check back whole, so that it can be compared again and then kept.
    /// Regression: A compare of a taken check dropped its passphrase, or left the check in the job so that Keep this key had nothing to keep.
    /// Owner: app
    #[test]
    fn a_taken_check_compares_as_its_words_do_and_comes_back_to_be_kept() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let plain = account(&cx, "");
        let pass = account(&cx, "TREZOR");
        let (mut flow, mut check) = taken(&cx, "TREZOR");
        let without = Text::of(EN.seed_check_without_pass);
        for (n, of, want) in [
            (1, &pass, Compared::Matches(None)),
            (2, &plain, Compared::Differs(Some(without), false)),
        ] {
            let text = origin_key(of.fingerprint, &of.xpub);
            let given = change(CompareSeed::Check(check), &pass, &text);
            let got = ask_whole(&mut state, &cx, n, given);
            assert_eq!(got.result, Ok(want));
            check = got.check.expect("the check came back whole");
        }
        // The check that came back is kept as the key the words and the passphrase make.
        flow.check_return(check);
        let key = kept(&keep_check(&mut state, &cx, 50, &mut flow))
            .map_err(|(why, _)| why)
            .expect("the returned check is kept");
        assert_eq!(
            state.store.view(key).map(|k| k.fingerprint),
            Some(pass.fingerprint)
        );
    }

    /// Invariant: A value no comparison takes (the check's own words, a private key, a value over the size limit) is refused at once with no job and told as a secret to clear, and the check given with it comes back whole in that answer, to be kept.
    /// Regression: A typed seed or private key went to the worker and was read as a wallet, or the refusal dropped the taken check, so the flow had no key to keep or compare again.
    /// Owner: app
    #[test]
    fn a_refused_secret_gives_the_taken_check_back() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let a = account(&cx, "");
        let (mut flow, mut check) = taken(&cx, "");
        let long = "x".repeat(faraday_secrets::MAX_TEXT + 1);
        for (n, text) in [
            (1, WORDS.to_string()),
            (2, XPRV.to_string()),
            (3, WIF.to_string()),
            (4, long),
        ] {
            let fx = give(
                &mut state,
                &cx,
                n,
                change(CompareSeed::Check(check), &a, &text),
            );
            assert!(fx.jobs.is_empty(), "a secret starts no job");
            check = match fx.dones.into_iter().next() {
                Some((_, Done::Session(session::Done::Compare(done)))) => {
                    assert!(matches!(done.result, Ok(Compared::Secret(_))));
                    done.check.expect("the check came back")
                }
                _ => panic!("the compare was not answered"),
            };
        }
        flow.check_return(check);
        let fx = keep_check(&mut state, &cx, 9, &mut flow);
        assert!(kept(&fx).is_ok(), "the returned check is kept");
    }

    /// Invariant: Each compare is answered exactly once with its own change: one that a newer compare or a refused secret replaces is answered `Replaced` at once, and its job's late result is delivered to no one.
    /// Regression: A replaced compare was never answered (its reply entry stayed), or its late result still answered under the newer compare's value.
    /// Owner: app
    #[test]
    fn every_compare_is_answered_once_and_a_replaced_one_at_once() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let a = account(&cx, "");
        let own = origin_key(a.fingerprint, &a.xpub);
        let replaced = |fx: &seen_type::Seen, n: u32| {
            matches!(
                fx.dones.first(),
                Some((i, Done::Session(session::Done::Compare(session::Comparison { result: Ok(Compared::Replaced), .. })))) if *i == id(n)
            )
        };
        let mut older = give(&mut state, &cx, 1, change(words(""), &a, &own));
        assert!(older.dones.is_empty());
        let mut newer = give(&mut state, &cx, 2, change(words(""), &a, RECEIVE_0));
        assert!(replaced(&newer, 1) && newer.dones.len() == 1);
        // The older one's job ends after: nothing more is answered for it.
        let (_, msg) = work(older.jobs.remove(0));
        let fx = seen(Session::update(&mut state, msg, &cx));
        assert!(fx.dones.is_empty(), "a replaced compare answers once");
        let (_, msg) = work(newer.jobs.remove(0));
        let fx = seen(Session::update(&mut state, msg, &cx));
        assert!(matches!(
            fx.dones.as_slice(),
            [(i, Done::Session(session::Done::Compare(session::Comparison { result: Ok(Compared::Matches(Some(_))), .. })))] if *i == id(2)
        ));
        // A secret given in its place answers the one out too.
        let mut out = give(&mut state, &cx, 3, change(words(""), &a, &own));
        let fx = give(&mut state, &cx, 4, change(words(""), &a, WORDS));
        assert!(replaced(&fx, 3));
        assert!(matches!(
            fx.dones.get(1),
            Some((i, Done::Session(session::Done::Compare(session::Comparison { result: Ok(Compared::Secret(_)), .. })))) if *i == id(4)
        ));
        let (_, msg) = work(out.jobs.remove(0));
        assert!(seen(Session::update(&mut state, msg, &cx)).dones.is_empty());
    }

    /// Invariant: A newer compare that is refused (a key not held, a session that is moving) retires the one out: the older is answered `Replaced`, the newer refused, and the older job's result is delivered to no one.
    /// Regression: The older job's result still answered after a newer compare was refused, so its answer showed under the newer pick.
    /// Owner: app
    #[test]
    fn a_refused_newer_compare_drops_the_older_job() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let a = account(&cx, "");
        let own = origin_key(a.fingerprint, &a.xpub);
        let gone = faraday_kernel::KeyId::minted(99);
        let mut older = give(&mut state, &cx, 1, change(words(""), &a, &own));
        let fx = give(
            &mut state,
            &cx,
            2,
            change(CompareSeed::Loaded(gone), &a, &own),
        );
        assert!(matches!(
            fx.dones.as_slice(),
            [
                (i, Done::Session(session::Done::Compare(session::Comparison { result: Ok(Compared::Replaced), .. }))),
                (j, Done::Session(session::Done::Compare(session::Comparison { result: Err(Refusal::Words(_)), .. }))),
            ] if *i == id(1) && *j == id(2)
        ));
        let (_, msg) = work(older.jobs.remove(0));
        let fx = seen(Session::update(&mut state, msg, &cx));
        assert!(fx.dones.is_empty(), "the older result is dropped");
        // The same when the newer is refused for a move.
        let mut older = give(&mut state, &cx, 3, change(words(""), &a, &own));
        state.move_answered();
        let fx = give(&mut state, &cx, 4, change(words(""), &a, &own));
        assert!(matches!(
            fx.dones.as_slice(),
            [
                (i, Done::Session(session::Done::Compare(session::Comparison { result: Ok(Compared::Replaced), .. }))),
                (j, Done::Session(session::Done::Compare(session::Comparison { result: Err(Refusal::Moving), .. }))),
            ] if *i == id(3) && *j == id(4)
        ));
        let (_, msg) = work(older.jobs.remove(0));
        let fx = seen(Session::update(&mut state, msg, &cx));
        assert!(fx.dones.is_empty(), "the older result is dropped");
    }

    /// Invariant: A lock that stops at the seal answers the compare it dropped once with a refusal, and the check's key does not join the session's keys.
    /// Regression: The part that asked waited for a compare that never answered, or the compare's key was loaded into the session.
    /// Owner: app
    #[test]
    fn a_stopped_lock_answers_the_compare_it_dropped() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let a = account(&cx, "");
        let own = origin_key(a.fingerprint, &a.xpub);
        let fx = give(&mut state, &cx, 1, change(words("TREZOR"), &a, &own));
        assert_eq!(fx.jobs.len(), 1);
        assert!(
            state.store.keys().is_empty(),
            "the check's key is not the session's"
        );
        let fx = seen(Session::notice(&mut state, &Notice::LockStopped, &cx));
        assert!(matches!(
            fx.dones.as_slice(),
            [(i, Done::Session(session::Done::Compare(session::Comparison { result: Err(Refusal::Moving), .. })))] if *i == id(1)
        ));
        let fx = seen(Session::notice(&mut state, &Notice::LockStopped, &cx));
        assert!(fx.dones.is_empty(), "each compare is answered once");
    }
}

/// Invariant: Reading a held file by its handle gives its bytes and leaves the file listed, and says nothing of it leaving.
/// Regression: The Details sheet asked the session for a file's bytes and the file left its list with them.
/// Owner: app
#[test]
fn a_read_of_a_held_file_leaves_it_listed() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let arrived = arrive(&mut state, &cx, 1, "a.txt", b"abc");
    let fx = give(
        &mut state,
        &cx,
        2,
        Change::ReadFile(session::ReadFile(arrived.file)),
    );
    assert!(
        fx.outs.is_empty(),
        "a read says nothing of the file leaving or coming"
    );
    match only_done(fx) {
        session::Done::ReadFile(Ok(bytes)) => assert_eq!(bytes.expose().as_slice(), b"abc"),
        _ => panic!("the read was not answered with the bytes"),
    }
    assert_eq!(state.inbox().len(), 1);
}

/// Invariant: A held file is told apart by a SHA-256 as its text in 64 hex digits of either case with white space around them, as its whole-file hash, as neither, or as no longer held; a file held as a secret answers the same and no byte of it comes out.
/// Regression: A text file of the proof's SHA-256 is marked secret as a key line, so the OTS check could not read it, and a key line that was itself the stamped file got no Result.
/// Owner: app
#[test]
fn a_held_file_is_told_apart_by_a_sha256_without_giving_a_byte() {
    use session::HeldDigest::{Gone, Neither, Text as Written, Whole};
    const STAMPED: &[u8] = include_bytes!(
        "../../../../tools/vectors/opentimestamps/examples/different-blockchains.txt"
    );
    let digest = faraday_crypto::sha256(STAMPED);
    let lower = faraday_crypto::hex::encode_string(&digest);
    let upper = lower.as_str().to_ascii_uppercase();
    let mut one_off = lower.as_str().to_owned();
    one_off.replace_range(
        63..,
        if lower.as_str().ends_with('0') {
            "1"
        } else {
            "0"
        },
    );
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let ask = |state: &mut State, n: u32, file, digest: [u8; 32]| match only_done(give(
        state,
        &cx,
        n,
        Change::HeldIsDigest(session::HeldIsDigest {
            file,
            kind: session::HeldHash::Sha256,
            digest: digest.to_vec(),
        }),
    )) {
        session::Done::HeldIsDigest(held) => held,
        _ => panic!("the compare was not answered"),
    };
    let cases: [(&str, String, session::HeldDigest); 5] = [
        ("lower.txt", lower.as_str().to_owned(), Written),
        ("upper.txt", upper, Written),
        ("newline.txt", format!("{}\n", lower.as_str()), Written),
        ("off.txt", one_off, Neither),
        (
            "stamped.txt",
            String::from_utf8_lossy(STAMPED).into_owned(),
            Whole,
        ),
    ];
    for (n, (name, text, want)) in cases.into_iter().enumerate() {
        let arrived = arrive(&mut state, &cx, 1 + n as u32, name, text.as_bytes());
        assert_eq!(
            ask(&mut state, 50 + n as u32, arrived.file, digest),
            want,
            "{name}"
        );
    }
    // A key line that is itself the stamped file: its own hash is the digest asked about.
    let line = format!("{}\n", lower.as_str());
    let own = faraday_crypto::sha256(line.as_bytes());
    let arrived = arrive(&mut state, &cx, 20, "own.txt", line.as_bytes());
    assert_eq!(ask(&mut state, 60, arrived.file, own), Whole);
    let lower_file = state
        .inbox()
        .iter()
        .find(|f| f.name.as_str() == "lower.txt")
        .map(|f| (f.id, f.secret, f.kind));
    let Some((id, secret, kind)) = lower_file else {
        panic!("the file is not held");
    };
    assert!(
        secret && kind == FileKind::KeyLine,
        "held as a key line, a secret"
    );
    let _ = give(
        &mut state,
        &cx,
        80,
        Change::RemoveFile(session::RemoveFile(id)),
    );
    assert_eq!(ask(&mut state, 81, id, digest), Gone);
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).expect("hex"))
        .collect()
}

fn held_is(file: faraday_kernel::FileId, kind: session::HeldHash, digest: &str) -> Change {
    Change::HeldIsDigest(session::HeldIsDigest {
        file,
        kind,
        digest: unhex(digest),
    })
}

/// Invariant: A held key line file of 128 hex digits is the file a SHA-1 or RIPEMD-160 proof stands for when its whole hash under that kind is the proof's digest, and no byte of it comes out; under a different kind it is neither.
/// Regression: The compare took a SHA-256 only, so a key line under a SHA-1 or RIPEMD-160 proof (`main`'s seed.hex under seed.hex.ots, Committed) was not offered.
/// Owner: app
#[test]
fn a_held_key_line_is_told_apart_by_the_hash_the_proof_names() {
    use session::HeldDigest::{Neither, Whole};
    use session::HeldHash::{Ripemd160, Sha1, Sha256};
    // 64 bytes in hex; the digests are from sha1sum, openssl and sha256sum.
    let line = "ab".repeat(64);
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let arrived = arrive(&mut state, &cx, 1, "seed.hex", line.as_bytes());
    let held = state.inbox().iter().find(|f| f.id == arrived.file);
    assert!(
        held.is_some_and(|f| f.secret && f.kind == FileKind::KeyLine),
        "held as a key line, a secret"
    );
    let sha1 = "6e9991cc317b7f45c267add54ac4d98fc6857156";
    let rmd = "475828f8b713ac020d988712bfe8fa92185881f6";
    let sha256 = "31a4d733c8bc88da3d5d77e5645b7d20c3c4e30825438820c4df72d7eda8e469";
    let cases = [
        (Sha1, sha1, Whole),
        (Ripemd160, rmd, Whole),
        (Sha256, sha256, Whole),
        (Ripemd160, sha1, Neither),
    ];
    for (n, (kind, digest, want)) in cases.into_iter().enumerate() {
        let said = only_done(give(
            &mut state,
            &cx,
            10 + n as u32,
            held_is(arrived.file, kind, digest),
        ));
        assert!(
            matches!(said, session::Done::HeldIsDigest(h) if h == want),
            "{kind:?} {digest}"
        );
    }
}

/// Invariant: A held file over 3 MiB is hashed as the session's job and answered to the change when the job ends; a lock that comes first answers it as not held, and the late answer is delivered to no one.
/// Regression: The session hashed the whole file inline at any size, where `main` used a background job above 3 MiB, or a lock left the check waiting.
/// Owner: app
/// Over 0.1 s: the size is the rule, and the file has to be hashed whole.
#[test]
fn a_held_file_over_3_mib_is_hashed_as_a_job_and_a_lock_answers_it() {
    use faraday_app_test::work;
    use session::HeldDigest::{Gone, Whole};
    use session::HeldHash::Sha256;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    // Zero bytes; the digest is from sha256sum of that many.
    let big = arrive(&mut state, &cx, 2, "big.bin", &vec![0; (3 << 20) + 1]);
    let digest = "5983281b51c767c831104f52c95e4075f27e6f4fa8dd0526e3929f79176a1217";
    let mut fx = give(&mut state, &cx, 10, held_is(big.file, Sha256, digest));
    assert!(
        fx.dones.is_empty(),
        "nothing is answered before the job ends"
    );
    let (_, msg) = work(fx.jobs.remove(0));
    let fx = seen(Session::update(&mut state, msg, &cx));
    assert!(matches!(
        fx.dones.as_slice(),
        [(i, Done::Session(session::Done::HeldIsDigest(Whole)))] if *i == id(10)
    ));
    // A lock that comes first answers the change itself, and the job's late answer is dropped.
    let mut fx = give(&mut state, &cx, 20, held_is(big.file, Sha256, digest));
    let (_, late) = work(fx.jobs.remove(0));
    let fx = seen(Session::notice(&mut state, &Notice::LockStopped, &cx));
    assert!(matches!(
        fx.dones.as_slice(),
        [(i, Done::Session(session::Done::HeldIsDigest(Gone)))] if *i == id(20)
    ));
    let fx = seen(Session::update(&mut state, late, &cx));
    assert!(fx.dones.is_empty());
}

mod kef {
    use super::*;
    use faraday_app_test::{work, work_stopped};
    use faraday_kernel::FactsChanged;
    use faraday_kernel::session::{
        CheckKef, KefId, KefJob, KefRefusal, KefTime, OpenFailure, OpenKef, SealFailure, SealFrom,
        SealKef, StopKef,
    };
    use faraday_keys::kef::{Envelope, SealError};
    use faraday_port::bytes::Bytes;

    const COUNT: u32 = 10_000;
    const PASS: &str = "correct horse";

    fn view() -> TestView {
        TestView::device().with_selftest_passed()
    }

    fn seal_of(from: SealFrom, id: KefId, pass: &str) -> Change {
        Change::SealKef(SealKef {
            passphrase: SecretText::of(pass),
            from,
            version: 20,
            id,
            count: COUNT,
            iv: vec![3; 12],
        })
    }

    fn plain(bytes: &[u8]) -> SealFrom {
        SealFrom::Plaintext(Bytes::new(bytes.to_vec()))
    }

    fn open_of(code: &[u8], forms: &[&str]) -> Change {
        let envelope: Envelope = faraday_keys::kef::unwrap(code).expect("a code");
        Change::OpenKef(OpenKef {
            envelope,
            forms: forms
                .iter()
                .map(|f| Bytes::new(f.as_bytes().to_vec()))
                .collect(),
        })
    }

    /// Runs the one job a change started and gives what the owner answers.
    fn run(state: &mut State, cx: &Ctx<'_>, mut fx: seen_type::Seen) -> seen_type::Seen {
        assert!(
            fx.dones.is_empty(),
            "nothing is answered before the job ends"
        );
        let (_, msg) = work(fx.jobs.remove(0));
        seen(Session::update(state, msg, cx))
    }

    fn sealed(fx: seen_type::Seen) -> Result<Vec<u8>, SealFailure> {
        match fx.dones.into_iter().next() {
            Some((_, Done::Session(session::Done::SealKef(done)))) => done,
            _ => panic!("the seal was not answered"),
        }
    }

    fn opened(fx: seen_type::Seen) -> Result<session::KefOpened, OpenFailure> {
        match fx.dones.into_iter().next() {
            Some((_, Done::Session(session::Done::OpenKef(done)))) => done,
            _ => panic!("the open was not answered"),
        }
    }

    fn code(state: &mut State, cx: &Ctx<'_>, n: u32, plaintext: &[u8]) -> Vec<u8> {
        let fx = give(
            state,
            cx,
            n,
            seal_of(plain(plaintext), KefId::Bytes(b"id".to_vec()), PASS),
        );
        sealed(run(state, cx, fx)).expect("a code")
    }

    /// Invariant: A code the session seals opens under its passphrase to what was sealed, the forms are tried in order until one opens, and when none does the open answers a failure.
    /// Regression: The open stopped at the first form that failed, so a code whose passphrase was the second form never opened, or a failed open answered nothing.
    /// Owner: app
    #[test]
    fn a_sealed_code_opens_under_the_second_form_and_no_form_is_a_failure() {
        let view = view();
        let cx = view.ctx();
        let mut state = started(&view);
        let sealed = code(&mut state, &cx, 1, b"sixteen byte txt");
        let fx = give(&mut state, &cx, 2, open_of(&sealed, &["wrong", PASS]));
        let got = opened(run(&mut state, &cx, fx)).expect("it opens");
        assert_eq!(got.plaintext.expose().as_slice(), b"sixteen byte txt");
        assert!(!got.retried);
        let fx = give(&mut state, &cx, 3, open_of(&sealed, &["wrong", "worse"]));
        assert!(matches!(
            opened(run(&mut state, &cx, fx)),
            Err(OpenFailure::Failed)
        ));
    }

    /// Invariant: A code Faraday seals from a loaded key under the default id is byte for byte the code Krux seals for the same words (the id is the fingerprint's 8 lower-case hex characters), and Faraday opens the code Krux sealed.
    /// Regression: The owner wrote the fingerprint as its 4 raw bytes, so a code from a key did not read in Krux and Krux's did not match (main 44e9cc139).
    /// Owner: app
    #[test]
    fn a_code_from_a_key_is_the_code_krux_seals_for_its_words() {
        // Made by Krux's own `kef.py` (selfcustody/krux tag v26.09.0, commit
        // 2b20e3370169731a0d89839a4113ad9a1b732078, `tools/reference/krux/` on `main`, not on this
        // branch), through `main`'s `tools/crosscheck/area_kef.py`'s `krux_seal_pass(b"correct horse", bytes(16), 20,
        // b"73c5da0a", 10000, bytes([3]) * 12)`: the id is the master fingerprint of the
        // words "abandon ... about" as Krux writes it.
        const KRUX: &str = "0837336335646130611400000103030303030303030303030353bfec8e3ae638c51cad3186ee21a29ff3d1bc22";
        let krux: Vec<u8> = (0..KRUX.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&KRUX[i..i + 2], 16).expect("hex"))
            .collect();
        let view = view();
        let cx = view.ctx();
        let mut state = started(&view);
        let key = add_words(&mut state, &cx, 1);
        let fx = give(
            &mut state,
            &cx,
            2,
            seal_of(SealFrom::Key(key), KefId::WordsFingerprint, PASS),
        );
        let ours = sealed(run(&mut state, &cx, fx)).expect("a code");
        assert_eq!(ours, krux);
        let fx = give(&mut state, &cx, 3, open_of(&krux, &[PASS]));
        let got = opened(run(&mut state, &cx, fx)).expect("it opens");
        assert_eq!(got.plaintext.expose().as_slice(), &[0u8; 16]);
    }

    fn checked(fx: seen_type::Seen) -> Result<bool, OpenFailure> {
        match fx.dones.into_iter().next() {
            Some((_, Done::Session(session::Done::CheckKef(done)))) => done,
            _ => panic!("the check was not answered"),
        }
    }

    fn check_of(code: &[u8], forms: &[&str], key: KeyId) -> Change {
        let Change::OpenKef(OpenKef { envelope, forms }) = open_of(code, forms) else {
            unreachable!()
        };
        Change::CheckKef(CheckKef {
            envelope,
            forms,
            key,
        })
    }

    /// Invariant: Check my code on a code made from a loaded key answers yes only when the code opens to that key's own seed: a code of another 12-word seed reads no, a wrong passphrase a failure, a key not loaded a refusal with no job, a key removed while the check runs the same refusal, and a stop answers the check itself as stopped.
    /// Regression: The check compared only the length of what opened, so the code of another 12-word seed read Checked; a key gone since the ask read as a code that does not match; or a stopped check was answered as a plain open and its wait never ended.
    /// Owner: app
    #[test]
    fn a_code_is_checked_against_its_own_keys_seed_inside_the_key_store() {
        const OTHER: &str =
            "legal winner thank year wave sausage worth useful legal winner thank yellow";
        let view = view();
        let cx = view.ctx();
        let mut state = started(&view);
        let ours = add_words(&mut state, &cx, 1);
        let fx = give(
            &mut state,
            &cx,
            2,
            Change::AddKey(AddKey {
                key: KeyInput::Words(SecretText::of(OTHER)),
                passphrase: None,
            }),
        );
        let theirs = match fx.dones.into_iter().next() {
            Some((_, Done::Session(session::Done::AddKey(Ok(key))))) => key,
            _ => panic!("the key was refused"),
        };
        let fx = give(
            &mut state,
            &cx,
            3,
            seal_of(SealFrom::Key(theirs), KefId::WordsFingerprint, PASS),
        );
        let made = sealed(run(&mut state, &cx, fx)).expect("a code");
        let fx = give(&mut state, &cx, 4, check_of(&made, &[PASS], theirs));
        assert_eq!(checked(run(&mut state, &cx, fx)), Ok(true));
        let fx = give(&mut state, &cx, 5, check_of(&made, &[PASS], ours));
        assert_eq!(checked(run(&mut state, &cx, fx)), Ok(false));
        let fx = give(&mut state, &cx, 6, check_of(&made, &["wrong"], theirs));
        assert_eq!(checked(run(&mut state, &cx, fx)), Err(OpenFailure::Failed));
        let fx = give(
            &mut state,
            &cx,
            7,
            check_of(&made, &[PASS], KeyId::minted(99)),
        );
        assert!(fx.jobs.is_empty());
        assert_eq!(checked(fx), Err(OpenFailure::Refused(KefRefusal::NoKey)));
        let mut fx = give(&mut state, &cx, 8, check_of(&made, &[PASS], theirs));
        let (_, late) = work(fx.jobs.remove(0));
        let fx = give(&mut state, &cx, 9, Change::StopKef(StopKef(KefJob::Open)));
        assert!(matches!(
            fx.dones.as_slice(),
            [(i, Done::Session(session::Done::CheckKef(Err(OpenFailure::Stopped)))), _]
                if *i == id(8)
        ));
        assert!(
            seen(Session::update(&mut state, late, &cx))
                .dones
                .is_empty()
        );
        // The key goes while its check runs: the answer is that it is gone, not that it differs.
        let fx = give(&mut state, &cx, 10, check_of(&made, &[PASS], theirs));
        let _ = give(
            &mut state,
            &cx,
            11,
            Change::RemoveKey(session::RemoveKey(theirs)),
        );
        assert_eq!(
            checked(run(&mut state, &cx, fx)),
            Err(OpenFailure::Refused(KefRefusal::NoKey))
        );
    }

    /// Invariant: A key that is not loaded, and a plaintext asked for a fingerprint id, are refused with no job, while a passphrase the kef does not write is answered as the kef says, after its job.
    /// Regression: A key not held was sealed as nothing, a refusal of the session still started a job, or the kef's refusal of the passphrase was not answered.
    /// Owner: app
    #[test]
    fn a_seal_that_cannot_be_made_is_refused_with_its_reason() {
        let view = view();
        let cx = view.ctx();
        let mut state = started(&view);
        let gone = KeyId::minted(99);
        for (n, change, why) in [
            (
                4,
                seal_of(SealFrom::Key(gone), KefId::WordsFingerprint, PASS),
                KefRefusal::NoKey,
            ),
            (
                5,
                seal_of(plain(b"x"), KefId::WordsFingerprint, PASS),
                KefRefusal::NotOffered,
            ),
        ] {
            let fx = give(&mut state, &cx, n, change);
            assert!(fx.jobs.is_empty());
            assert_eq!(sealed(fx), Err(SealFailure::Refused(why)));
        }
        // What the kef refuses before its work is answered as it says, after the job.
        let fx = give(
            &mut state,
            &cx,
            6,
            seal_of(plain(b"x"), KefId::Bytes(vec![]), "pass\u{e9}"),
        );
        assert_eq!(
            sealed(run(&mut state, &cx, fx)),
            Err(SealFailure::Sealing(SealError::Passphrase))
        );
    }

    /// Invariant: No code is opened or sealed while the session is moving, a stick is in the way or the self-test has not passed, and each is answered a refusal with no job.
    /// Regression: An open or a seal ran with a stick attached, before the self-test, or after the session moved.
    /// Owner: app
    #[test]
    fn an_open_and_a_seal_are_refused_with_a_stick_in_the_way_before_the_self_test_and_when_moving()
    {
        let sealing = view();
        let cx = sealing.ctx();
        let mut state = started(&sealing);
        let made = code(&mut state, &cx, 1, b"a note");
        let both = |state: &mut State, cx: &Ctx<'_>, n: u32, why: KefRefusal| {
            let fx = give(state, cx, n, open_of(&made, &[PASS]));
            assert!(fx.jobs.is_empty());
            assert!(matches!(opened(fx), Err(OpenFailure::Refused(w)) if w == why));
            let fx = give(
                state,
                cx,
                n + 1,
                seal_of(plain(b"x"), KefId::Bytes(vec![]), PASS),
            );
            assert!(fx.jobs.is_empty());
            assert_eq!(sealed(fx), Err(SealFailure::Refused(why)));
        };
        let stick = view().with_stick_attached();
        both(&mut state, &stick.ctx(), 2, KefRefusal::Stick);
        let early = TestView::device();
        both(&mut state, &early.ctx(), 4, KefRefusal::SelfTest);
        state.move_answered();
        both(&mut state, &cx, 6, KefRefusal::Moving);
    }

    /// Invariant: Each open is answered once with its own change: a newer open, a stop, a stick arriving or a lock answers the one out `Stopped` at once, its job ends without opening the code, and its late result is delivered to no one.
    /// Regression: A stopped or replaced open answered twice or never, its job stretched on to the end with the passphrase in it, or its late plaintext reached the part that asked.
    /// Owner: app
    #[test]
    fn every_open_is_answered_once_and_a_stopped_one_never_delivers_its_late_result() {
        let view = view();
        let cx = view.ctx();
        let mut state = started(&view);
        let made = code(&mut state, &cx, 1, b"a note");
        let stopped = |fx: &seen_type::Seen, n: u32| {
            matches!(
                fx.dones.first(),
                Some((i, Done::Session(session::Done::OpenKef(Err(OpenFailure::Stopped))))) if *i == id(n)
            )
        };
        let late = |state: &mut State, mut fx: seen_type::Seen| {
            let (_, msg) = work(fx.jobs.remove(0));
            seen(Session::update(state, msg, &cx))
        };
        // A newer open answers the older `Stopped`; the older's result is dropped.
        let older = give(&mut state, &cx, 2, open_of(&made, &[PASS]));
        let newer = give(&mut state, &cx, 3, open_of(&made, &[PASS]));
        assert!(stopped(&newer, 2) && newer.dones.len() == 1);
        assert!(late(&mut state, older).dones.is_empty());
        assert!(opened(late(&mut state, newer)).is_ok());
        // A stop answers the open and itself; the late result is dropped.
        let out = give(&mut state, &cx, 4, open_of(&made, &[PASS]));
        let fx = give(&mut state, &cx, 5, Change::StopKef(StopKef(KefJob::Open)));
        assert!(stopped(&fx, 4));
        assert!(matches!(
            fx.dones.get(1),
            Some((i, Done::Session(session::Done::StopKef(())))) if *i == id(5)
        ));
        let mut out = out;
        let (_, msg) = work(out.jobs.remove(0));
        assert!(
            matches!(msg, crate::Msg::KefOpened(_, Err(OpenFailure::Stopped))),
            "the job sees its stop"
        );
        assert!(seen(Session::update(&mut state, msg, &cx)).dones.is_empty());
        // A lock stopping at the seal, and a stick arriving, answer it once.
        let out = give(&mut state, &cx, 6, open_of(&made, &[PASS]));
        let fx = seen(Session::notice(&mut state, &Notice::LockStopped, &cx));
        assert!(stopped(&fx, 6) && fx.dones.len() == 1);
        assert!(
            seen(Session::notice(&mut state, &Notice::LockStopped, &cx))
                .dones
                .is_empty()
        );
        assert!(late(&mut state, out).dones.is_empty());
        let out = give(&mut state, &cx, 7, open_of(&made, &[PASS]));
        let stuck = self::view().with_stick_attached();
        let fx = seen(Session::notice(
            &mut state,
            &Notice::Facts(FactsChanged::Sticks),
            &stuck.ctx(),
        ));
        assert!(stopped(&fx, 7));
        assert!(late(&mut state, out).dones.is_empty());
    }

    /// Invariant: A seal is answered once with its own change, and a newer seal, a stop or a lock answers the one out `Stopped` so its late code is delivered to no one.
    /// Regression: A stopped seal answered its code afterwards, or a replaced seal answered twice.
    /// Owner: app
    #[test]
    fn every_seal_is_answered_once_and_a_stopped_one_never_delivers_its_late_code() {
        let view = view();
        let cx = view.ctx();
        let mut state = started(&view);
        let ask = |state: &mut State, n: u32| {
            give(
                state,
                &cx,
                n,
                seal_of(plain(b"a note"), KefId::Bytes(vec![]), PASS),
            )
        };
        let older = ask(&mut state, 1);
        let newer = ask(&mut state, 2);
        assert!(matches!(
            newer.dones.first(),
            Some((i, Done::Session(session::Done::SealKef(Err(SealFailure::Stopped))))) if *i == id(1)
        ));
        assert!(run_late(&mut state, &cx, older).dones.is_empty());
        let out = ask(&mut state, 3);
        let fx = give(&mut state, &cx, 4, Change::StopKef(StopKef(KefJob::Seal)));
        assert_eq!(fx.dones.len(), 2);
        assert!(run_late(&mut state, &cx, out).dones.is_empty());
        // The newer one was replaced by the one stopped; the last asked is the one answered.
        assert!(run_late(&mut state, &cx, newer).dones.is_empty());
        let last = ask(&mut state, 5);
        assert!(sealed(run(&mut state, &cx, last)).is_ok());
        // A lock answers the seal out `Stopped` and drops its late code.
        let out = ask(&mut state, 6);
        let fx = seen(Session::notice(&mut state, &Notice::LockStopped, &cx));
        assert!(matches!(
            fx.dones.first(),
            Some((i, Done::Session(session::Done::SealKef(Err(SealFailure::Stopped))))) if *i == id(6)
        ));
        assert!(run_late(&mut state, &cx, out).dones.is_empty());
    }

    /// Invariant: A job whose run is asked to stop, as a lock asks it, answers an open and a seal `Stopped` and a timed run `None` without its answer, though the session set no stop of its own.
    /// Regression: The Krux jobs looked only at the session's own flags, so a lock waited for the whole PBKDF2 and the passphrase forms stayed live.
    /// Owner: app
    #[test]
    fn a_lock_asking_the_running_jobs_to_stop_ends_an_open_a_seal_and_a_timed_run() {
        let view = view();
        let cx = view.ctx();
        let mut state = started(&view);
        let made = code(&mut state, &cx, 1, b"a note");
        // The first form is never tried, let alone the second.
        let fx = give(&mut state, &cx, 2, open_of(&made, &["wrong", PASS]));
        assert!(matches!(
            opened(run_stopped(&mut state, &cx, fx)),
            Err(OpenFailure::Stopped)
        ));
        let fx = give(
            &mut state,
            &cx,
            3,
            seal_of(plain(b"x"), KefId::Bytes(vec![]), PASS),
        );
        assert_eq!(
            sealed(run_stopped(&mut state, &cx, fx)),
            Err(SealFailure::Stopped)
        );
        let fx = give(&mut state, &cx, 4, Change::KefTime(KefTime));
        match run_stopped(&mut state, &cx, fx).dones.into_iter().next() {
            Some((_, Done::Session(session::Done::KefTime(ms)))) => assert_eq!(ms, None),
            _ => panic!("the run was not answered"),
        }
    }

    fn run_stopped(state: &mut State, cx: &Ctx<'_>, mut fx: seen_type::Seen) -> seen_type::Seen {
        let (_, msg) = work_stopped(fx.jobs.remove(0));
        seen(Session::update(state, msg, cx))
    }

    fn run_late(state: &mut State, cx: &Ctx<'_>, mut fx: seen_type::Seen) -> seen_type::Seen {
        let (_, msg) = work(fx.jobs.remove(0));
        seen(Session::update(state, msg, cx))
    }

    /// Invariant: The timed run answers the milliseconds the clock saw from its change to its job's end, and nothing for a run that was stopped (its job ends early), replaced, ended by a lock, or asked while an open or a seal is out; an open or a seal stops the run as it starts.
    /// Regression: The rate was the clock's reading rather than the time taken, a stopped run kept a rate or ran on, a lock left it waiting, or a run was timed beside an open or a seal.
    /// Owner: app
    #[test]
    fn the_timed_run_answers_the_time_taken_and_nothing_when_stopped_or_beside_an_open() {
        let start = view().with_now(1000);
        let end = view().with_now(1040);
        let mut state = started(&start);
        let timed = |fx: seen_type::Seen| match fx.dones.into_iter().next() {
            Some((_, Done::Session(session::Done::KefTime(ms)))) => ms,
            _ => panic!("the run was not answered"),
        };
        let fx = give(&mut state, &start.ctx(), 1, Change::KefTime(KefTime));
        assert_eq!(timed(run(&mut state, &end.ctx(), fx)), Some(40));
        // A stop answers it `None`; its late result is dropped.
        let out = give(&mut state, &start.ctx(), 2, Change::KefTime(KefTime));
        let fx = give(
            &mut state,
            &start.ctx(),
            3,
            Change::StopKef(StopKef(KefJob::Timing)),
        );
        assert_eq!(timed(fx), None);
        let mut out = out;
        let (_, msg) = work(out.jobs.remove(0));
        assert!(
            matches!(msg, crate::Msg::KefTimed(_, false)),
            "the job sees its stop"
        );
        let fx = seen(Session::update(&mut state, msg, &end.ctx()));
        assert!(fx.dones.is_empty());
        // A lock that stops answers it `None` too.
        let _ = give(&mut state, &start.ctx(), 30, Change::KefTime(KefTime));
        let fx = seen(Session::notice(
            &mut state,
            &Notice::LockStopped,
            &start.ctx(),
        ));
        assert_eq!(timed(fx), None);
        // A newer run answers the older `None`, and only the newer is answered at its end.
        let older = give(&mut state, &start.ctx(), 20, Change::KefTime(KefTime));
        let newer = give(&mut state, &start.ctx(), 21, Change::KefTime(KefTime));
        assert!(matches!(
            newer.dones.first(),
            Some((i, Done::Session(session::Done::KefTime(None)))) if *i == id(20)
        ));
        assert!(run_late(&mut state, &end.ctx(), older).dones.is_empty());
        assert_eq!(timed(run_late(&mut state, &end.ctx(), newer)), Some(40));
        // A seal stops a run out as it starts, and leaves no room for the next.
        let _ = give(&mut state, &start.ctx(), 31, Change::KefTime(KefTime));
        let sealing = give(
            &mut state,
            &start.ctx(),
            4,
            seal_of(plain(b"x"), KefId::Bytes(vec![]), PASS),
        );
        assert!(matches!(
            sealing.dones.as_slice(),
            [(i, Done::Session(session::Done::KefTime(None)))] if *i == id(31)
        ));
        let fx = give(&mut state, &start.ctx(), 5, Change::KefTime(KefTime));
        assert!(fx.jobs.is_empty());
        assert_eq!(timed(fx), None);
        // An open stops a run out as it starts.
        let mut state = started(&start);
        let made = code(&mut state, &start.ctx(), 6, b"a note");
        let out = give(&mut state, &start.ctx(), 7, Change::KefTime(KefTime));
        let fx = give(&mut state, &start.ctx(), 8, open_of(&made, &[PASS]));
        assert!(matches!(
            fx.dones.first(),
            Some((i, Done::Session(session::Done::KefTime(None)))) if *i == id(7)
        ));
        assert!(run_late(&mut state, &end.ctx(), out).dones.is_empty());
    }
}

// ---- what the Inbox's files give together ----

const OTHER_WORDS: &str =
    "legal winner thank year wave sausage worth useful legal winner thank yellow";

/// Invariant: The Inbox says which wallet file describes a wallet the session already holds, which words file makes a seed that is not loaded, and drops both when the file is removed or the session locks.
/// Regression: Load was offered for a wallet already loaded and a seed from a deleted or locked-away file stayed listed, because what the files give was worked out once and kept.
/// Owner: app
#[test]
fn the_inbox_finds_what_its_files_give_and_forgets_it_with_them() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let _ = add_words(&mut state, &cx, 1);
    let own = format!(
        "wpkh([{}/84'/0'/0']{}/0/*)",
        fingerprint(&state),
        xpub(&state, "m/84'/0'/0'")
    );
    let loaded = wallet_answer(add_wallet(&mut state, &cx, 2, read(&own))).ok();
    assert!(loaded.is_some(), "the wallet is added");
    let wallet_file = arrive(&mut state, &cx, 3, "own-wallet.txt", own.as_bytes());
    let seed_file = arrive(&mut state, &cx, 4, "other.txt", OTHER_WORDS.as_bytes());
    let found = state.found();
    let w = found
        .wallets
        .iter()
        .find(|w| w.files.contains(&wallet_file.file))
        .expect("the wallet file is read");
    assert_eq!(w.loaded, loaded);
    assert_eq!(found.loaded_for(wallet_file.file), loaded);
    assert_eq!(w.seeds_here, 1, "the loaded key is its seed");
    let seed = found
        .seeds
        .iter()
        .find(|s| s.files().any(|f| f == seed_file.file))
        .expect("the words file makes a seed");
    assert!(!seed.loaded);
    assert_eq!(seed.label.as_str(), "other");
    assert!(found.seeds.iter().any(|s| s.loaded && s.sets.is_empty()));
    let _ = give(
        &mut state,
        &cx,
        5,
        Change::RemoveFile(session::RemoveFile(seed_file.file)),
    );
    assert!(
        state
            .found()
            .seeds
            .iter()
            .all(|s| !s.files().any(|f| f == seed_file.file))
    );
    let _ = arrive(&mut state, &cx, 6, "again.txt", OTHER_WORDS.as_bytes());
    assert!(state.found().seeds.iter().any(|s| !s.loaded));
    state.at_lock();
    let after = state.found();
    assert!(after.wallets.is_empty() && after.seeds.is_empty() && after.xpubs.is_empty());
}

/// Invariant: A codex32 set short of its threshold is a line saying how many of how many strings the Inbox holds and no seed; once enough are held it is one seed, listed once, and the line is gone.
/// Regression: Strings of a split seed gave nothing in the Inbox, so a person with one of two strings was not told one more was needed, and with both had no seed listed.
/// Owner: app
#[test]
fn a_codex32_set_is_a_waiting_line_until_its_strings_are_enough() {
    const SHARE_A: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
    const SHARE_C: &str = "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn";
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let a = arrive(&mut state, &cx, 1, "a.txt", SHARE_A.as_bytes());
    let found = state.found();
    assert_eq!(found.waiting.len(), 1);
    assert_eq!(
        found.waiting[0].as_str(),
        faraday_text::Text::fill(
            faraday_strings::EN.inbox_codex32_shares_inline,
            &[&*faraday_text::Text::num(1), &*faraday_text::Text::num(2)]
        )
        .as_str()
    );
    assert!(found.seeds.is_empty());
    let c = arrive(&mut state, &cx, 2, "c.txt", SHARE_C.as_bytes());
    let found = state.found();
    assert!(found.waiting.is_empty());
    let [seed] = found.seeds.as_slice() else {
        panic!("one seed of the two strings");
    };
    assert_eq!(seed.label.as_str(), faraday_strings::EN.inbox_codex32_seed);
    assert_eq!(seed.sets, vec![vec![a.file, c.file]]);
    let _ = give(
        &mut state,
        &cx,
        3,
        Change::RemoveFile(session::RemoveFile(c.file)),
    );
    assert_eq!(
        state.found().waiting.len(),
        1,
        "a string gone is short again"
    );
    assert!(state.found().seeds.is_empty());
}

/// Invariant: A second copy of a share in the Inbox counts for nothing, however it is written, for SLIP-39 and codex32 alike: one share twice is still one of two, and with the other share the set is its seed, listed by one file of each share.
/// Regression: The copies were put together with the set, which refuses a share given twice, so a person with a share on two sticks was told they had two of two and got no seed.
/// Owner: app
#[test]
fn a_share_kept_twice_counts_once() {
    // SLIP-39's published vector 4 (2 of 3) and BIP-93's vector 2, two shares of each.
    let slip = [
        "shadow pistol academic always adequate wildlife fancy gross oasis cylinder mustang \
         wrist rescue view short owner flip making coding armed",
        "shadow pistol academic acid actress prayer class unknown daughter sweater depict flip \
         twice unkind craft early superior advocate guest smoking",
    ];
    let codex = [
        "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm",
        "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn",
    ];
    let s = &faraday_strings::EN;
    // SLIP-39's words are read by their first four letters: the same share, other letters.
    let short: Vec<&str> = slip[0]
        .split_whitespace()
        .map(|w| w.get(..4).unwrap_or(w))
        .collect();
    let short = short.join(" ");
    for ([one, two], again, line, label) in [
        (
            slip,
            short.as_str(),
            s.inbox_slip_39_shares,
            s.inbox_slip_39_seed,
        ),
        (
            codex,
            codex[0],
            s.inbox_codex32_shares_inline,
            s.inbox_codex32_seed,
        ),
    ] {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let first = arrive(&mut state, &cx, 1, "one.txt", one.as_bytes()).file;
        let copy = format!("{}\n", one.to_uppercase());
        let copy = arrive(&mut state, &cx, 2, "copy.txt", copy.as_bytes()).file;
        let again = format!("{again}\n");
        let again = arrive(&mut state, &cx, 4, "again.txt", again.as_bytes()).file;
        assert!(state.found().seeds.is_empty());
        let short = Text::fill(line, &[&Text::num(1), &Text::num(2)]);
        assert_eq!(state.found().waiting, vec![short]);
        let second = arrive(&mut state, &cx, 3, "two.txt", two.as_bytes()).file;
        assert!(state.found().waiting.is_empty(), "the set is whole");
        let [seed] = state.found().seeds.as_slice() else {
            panic!("the two shares are one seed");
        };
        assert_eq!(seed.label.as_str(), label);
        assert_eq!(seed.sets, vec![vec![first, second]]);
        // A copy is a file of a set that is whole: its row keeps its Restore button.
        assert!(state.found().shares_enough(copy) && state.found().shares_enough(again));
    }
}

/// Invariant: A words file and the passphrase file kept beside it (named for the fingerprint the two make) are listed once, as the seed they make together; the words alone are not a seed of their own, and a passphrase file that does not make its named fingerprint pairs with nothing.
/// Regression: A seed kept with its passphrase was listed as the seed of its words alone, so it loaded as a different key than the one the passphrase file names.
/// Owner: app
#[test]
fn a_words_file_and_its_passphrase_file_are_one_seed() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let c = faraday_app_test::test_compute();
    let with = faraday_keys::identity::fingerprint_of_words(c, WORDS, "pw").unwrap();
    let alone = faraday_keys::identity::fingerprint_of_words(c, WORDS, "").unwrap();
    let mut state = started(&view);
    let words = arrive(&mut state, &cx, 1, "seed.txt", WORDS.as_bytes());
    assert_eq!(state.found().seeds[0].fingerprint, alone);
    let _ = arrive(&mut state, &cx, 2, "passphrase-00000000.txt", b"pw\n");
    assert_eq!(
        state.found().seeds.len(),
        1,
        "a passphrase that makes another key pairs nothing"
    );
    assert_eq!(state.found().seeds[0].sets, vec![vec![words.file]]);
    let name = format!("passphrase-{}.txt", faraday_keys::fp_text(with).as_str());
    let pass = arrive(&mut state, &cx, 3, &name, b"pw\n");
    let [seed] = state.found().seeds.as_slice() else {
        panic!("the pair is one seed");
    };
    assert_eq!(seed.fingerprint, with);
    assert_eq!(seed.sets, vec![vec![words.file, pass.file]]);
    assert_eq!(seed.label.as_str(), "seed");
}

/// Invariant: A file of one master seed in hex, or of one extended private key, is listed as the key it makes, with its file, and a hex file that is no seed length is not.
/// Regression: A key line (an extended private key or a hex seed) gave nothing in the Inbox, so it was never listed beside the seeds the files make.
/// Owner: app
#[test]
fn a_key_line_file_is_listed_as_the_key_it_makes() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let c = faraday_app_test::test_compute();
    let mut state = started(&view);
    let hex = "07".repeat(32);
    let line = arrive(&mut state, &cx, 1, "line.txt", hex.as_bytes());
    let fp = faraday_keys::identity::fingerprint_of_seed(c, &[7u8; 32]).unwrap();
    let [seed] = state.found().seeds.as_slice() else {
        panic!("the key line is a seed");
    };
    assert_eq!(
        (seed.fingerprint, seed.files().collect()),
        (fp, vec![line.file])
    );
    let _ = arrive(&mut state, &cx, 2, "short.txt", b"0707");
    assert_eq!(state.found().seeds.len(), 1);
    // BIP-39's published master key of the words and "TREZOR".
    let made = faraday_keys::identity::fingerprint_of_words(c, WORDS, "TREZOR").unwrap();
    let xprv = arrive(&mut state, &cx, 3, "xprv.txt", TREZOR_XPRV.as_bytes());
    assert!(
        state
            .found()
            .seeds
            .iter()
            .any(|s| s.fingerprint == made && s.sets == vec![vec![xprv.file]])
    );
}

/// The key expression of another seed's account key at `path`, as a key file holds it.
fn foreign_key_file(path: &str) -> String {
    let c = faraday_app_test::test_compute();
    let mut keys = faraday_keys::Keys::on(faraday_bip::keys::Network::Mainnet, true);
    let Ok(fp) = keys.add_seed(c, &[7u8; 32], "") else {
        panic!("the seed is refused");
    };
    let parsed: DerivationPath = path.parse().unwrap_or_default();
    let xpub = keys.xpub_at(c, 0, &parsed).expect("an account key");
    format!(
        "[{}/{}]{}",
        String::from_utf8_lossy(&fp.to_hex()),
        path.trim_start_matches("m/"),
        xpub
    )
}

/// Invariant: A public Inbox file carried across a lock still gives what it gave: the wallet it describes is in `found` after the restart, with the file listed, and a wallet loaded then is its wallet.
/// Regression: Carried files were listed with nothing read from them, so after every lock the panel lost the wallet and the file's menu offered Load for a wallet already loaded.
/// Owner: app
#[test]
fn a_carried_wallet_file_still_gives_its_wallet_after_the_restart() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let _ = add_words(&mut state, &cx, 1);
    let own = format!(
        "wpkh([{}/84'/0'/0']{}/0/*)",
        fingerprint(&state),
        xpub(&state, "m/84'/0'/0'")
    );
    let _ = arrive(&mut state, &cx, 2, "family-wallet.txt", own.as_bytes());
    let mut carried = Lockbox::empty();
    carry(&mut state, &mut carried);
    let mut next = start(&mut carried, &cx).0;
    let file = next.inbox().first().expect("the file is carried").id;
    let found = next.found();
    let w = found
        .wallets
        .iter()
        .find(|w| w.files.contains(&file))
        .expect("the carried file still gives its wallet");
    assert_eq!(w.loaded, None);
    let _ = add_words(&mut next, &cx, 3);
    let loaded = wallet_answer(add_wallet(&mut next, &cx, 4, read(&own))).ok();
    assert!(loaded.is_some());
    assert_eq!(next.found().loaded_for(file), loaded);
}

/// Invariant: A PSBT of the Inbox is one to sign only while a loaded wallet can sign it and a key held is left to: not before its wallet is loaded, never one of another wallet, and not once the one key held has signed it, though its wallet stays loaded.
/// Regression: Files offered Sign for every PSBT, one no loaded wallet can sign and one signed already among them (main 0ff5ce3f8).
/// Owner: app
#[test]
fn a_psbt_is_one_to_sign_while_its_wallet_is_loaded_and_a_key_held_is_left_to_sign_it() {
    const UNSIGNED: &str = include_str!("../../../../tools/vectors/psbt/wallet-2of3.psbt");
    const ZOO_SIGNED: &str = include_str!("../../../../tools/vectors/psbt/signer-core-signed.psbt");
    const ZOO: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";
    let view = TestView::device_on(Network::Regtest).with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let zoo = Change::AddKey(AddKey {
        key: KeyInput::Words(SecretText::of(ZOO)),
        passphrase: None,
    });
    let _ = give(&mut state, &cx, 1, zoo);
    let unsigned = arrive(&mut state, &cx, 2, "spend.psbt", UNSIGNED.as_bytes()).file;
    let signed = arrive(&mut state, &cx, 3, "signed.psbt", ZOO_SIGNED.as_bytes()).file;
    // A PSBT of another wallet, which is never one to sign here.
    let other = include_str!("../../../../tools/vectors/psbt/demo-regtest.psbt");
    let _ = arrive(&mut state, &cx, 6, "other.psbt", other.as_bytes());
    assert!(
        state.found().to_sign.is_empty(),
        "no loaded wallet can sign either"
    );
    let policy = WalletPolicy::parse(faraday_app_test::test_compute(), TWO_OF_THREE_POLICY);
    let policy = policy.unwrap_or_else(|_| panic!("the 2 of 3 does not read"));
    let kept = session::AddKept {
        policy,
        name: None,
        source: WalletSource::Made,
    };
    let _ = give(&mut state, &cx, 4, Change::AddKept(kept));
    assert_eq!(state.wallets.views().len(), 1, "the wallet is loaded");
    assert_eq!(state.found().to_sign, vec![unsigned]);
    // The key that signs second comes: the copy the first one signed is one to sign too.
    let _ = add_words(&mut state, &cx, 5);
    assert_eq!(state.found().to_sign, vec![unsigned, signed]);
}

/// Invariant: What several files give is found once: two files of one seed are one seed, a wallet counts only the seeds here, and an account key is offered only when no seed and no wallet here has it.
/// Regression: Each file was listed for itself, so a seed kept in two files read as two, a wallet of another person's key read as signable, and a wallet's own account key was offered as a wallet to make.
/// Owner: app
#[test]
fn what_several_files_give_is_found_once() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut keyed = started(&view);
    let _ = add_words(&mut keyed, &cx, 1);
    let own = |path: &str| {
        format!(
            "[{}/{}]{}",
            fingerprint(&keyed),
            &path[2..],
            xpub(&keyed, path)
        )
    };
    let foreign = foreign_key_file("m/84'/0'/0'");
    let mut state = started(&view);
    let one = arrive(&mut state, &cx, 1, "a.txt", WORDS.as_bytes()).file;
    let two = arrive(&mut state, &cx, 2, "b.txt", WORDS.as_bytes()).file;
    let _ = arrive(&mut state, &cx, 3, "own.txt", own("m/84'/0'/0'").as_bytes());
    let _ = arrive(&mut state, &cx, 4, "theirs.txt", foreign.as_bytes());
    assert!(matches!(state.found().seeds.as_slice(), [s] if s.sets == vec![vec![one], vec![two]]));
    // The seed's own account key is no wallet to make; the other one is.
    assert_eq!(state.found().xpubs.len(), 1);
    let pair = format!(
        "wsh(sortedmulti(1,{}/0/*,{}/0/*))",
        own("m/84'/0'/0'"),
        foreign.trim()
    );
    let _ = arrive(&mut state, &cx, 5, "pair.txt", pair.as_bytes());
    assert!(matches!(state.found().wallets.as_slice(), [w] if w.seeds_here == 1));
    assert!(state.found().xpubs.is_empty(), "a wallet here has it");
}

/// Invariant: What the Inbox finds follows the session: a wallet file read before its wallet is loaded says it is loaded once it is, and a words file's seed is loaded once its key is.
/// Regression: Found was worked out when a file arrived and not again when a wallet or a key arrived later, so Load stayed on offer for a wallet the session held.
/// Owner: app
#[test]
fn what_the_inbox_finds_follows_a_wallet_and_a_key_that_come_later() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let _ = add_words(&mut state, &cx, 1);
    let own = format!(
        "wpkh([{}/84'/0'/0']{}/0/*)",
        fingerprint(&state),
        xpub(&state, "m/84'/0'/0'")
    );
    let mut fresh = started(&view);
    let wallet_file = arrive(&mut fresh, &cx, 2, "mine.txt", own.as_bytes());
    let words_file = arrive(&mut fresh, &cx, 3, "words.txt", WORDS.as_bytes());
    assert_eq!(fresh.found().loaded_for(wallet_file.file), None);
    assert!(fresh.found().seeds.iter().all(|s| !s.loaded));
    let _ = add_words(&mut fresh, &cx, 4);
    let seed = fresh
        .found()
        .seeds
        .iter()
        .find(|s| s.files().any(|f| f == words_file.file))
        .expect("the words file gives its seed");
    assert!(seed.loaded, "the key came after the file");
    let loaded = wallet_answer(add_wallet(&mut fresh, &cx, 5, read(&own))).ok();
    assert!(loaded.is_some());
    assert_eq!(fresh.found().loaded_for(wallet_file.file), loaded);
}

/// Invariant: Of the account key files in the Inbox, only a single-key purpose with its origin is offered as a potential wallet: a BIP-84 key is found, a BIP-48 cosigner key is not.
/// Regression: A change to the purpose filter listed cosigner keys as wallets of their own, or dropped every key file.
/// Owner: app
#[test]
fn only_a_single_key_account_file_is_found_as_a_potential_wallet() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let single = arrive(
        &mut state,
        &cx,
        1,
        "single.txt",
        foreign_key_file("m/84'/0'/0'").as_bytes(),
    );
    let cosigner = arrive(
        &mut state,
        &cx,
        2,
        "cosigner.txt",
        foreign_key_file("m/48'/0'/0'/2'").as_bytes(),
    );
    let xpubs = &state.found().xpubs;
    assert_eq!(xpubs.len(), 1);
    assert!(xpubs[0].files.contains(&single.file));
    assert!(!xpubs[0].files.contains(&cosigner.file));
    assert_eq!(xpubs[0].path.as_str(), "m/84h/0h/0h");
}

/// Invariant: A seed's words as plain text behind a few odd bytes, or behind a UTF-16 mark they do not follow, are marked secret in the Inbox and do not cross a lock; a wallet's descriptor and a note that are UTF-16 are not marked, with a rule or a row of kana in it as long as a seed's words, and neither is a plain note behind a mark.
/// Regression: One zero byte made the file UTF-16 text and nothing else, so its seed was read as other characters and the file stood in the Inbox as a public one.
/// Owner: app
#[test]
fn a_plain_seed_behind_odd_bytes_is_marked_and_a_real_utf16_file_is_not() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let phrase = PHRASE.as_bytes();
    let descriptor = &faraday_testkit::kits()[0].descriptor;
    let utf16 = |text: &str| -> Vec<u8> {
        let units = text.encode_utf16().flat_map(u16::to_le_bytes);
        [0xFF, 0xFE].into_iter().chain(units).collect()
    };
    let utf16_be = |text: &str| -> Vec<u8> {
        let units = text.encode_utf16().flat_map(u16::to_be_bytes);
        [0xFE, 0xFF].into_iter().chain(units).collect()
    };
    // Two printable ASCII bytes to a character: `═` is 50 25, and あ to ほ 30 and a letter.
    let rule = "Watch only.\r\n════════════════════════════════════════\r\nBought in 2024.\r\n";
    let kana = "あのときはたしかにここにおいたはずなのですがどこにもない。";
    let files: [(&str, Vec<u8>, bool); 12] = [
        (
            "odd.txt",
            [&[0x00, 0xFF, 0x01, 0x20], phrase].concat(),
            true,
        ),
        ("mark-le.txt", [&[0xFF, 0xFE], phrase].concat(), true),
        ("mark-be.txt", [&[0xFE, 0xFF], phrase].concat(), true),
        (
            "among.txt",
            [&[0x00, 0xFF, 0x01, 0x20][..], b"my old seed: ", phrase].concat(),
            true,
        ),
        ("seed-16.txt", utf16(PHRASE), true),
        ("wallet-16.txt", utf16(descriptor), false),
        (
            "note-16.txt",
            utf16("Watch only, the key is in the safe.\r\n"),
            false,
        ),
        ("rule-le.txt", utf16(rule), false),
        ("rule-be.txt", utf16_be(rule), false),
        ("kana-le.txt", utf16(kana), false),
        ("kana-be.txt", utf16_be(kana), false),
        (
            "plain-note.txt",
            [&[0xFF, 0xFE][..], b"Watch only, the key is in the safe."].concat(),
            false,
        ),
    ];
    let mut put = Vec::new();
    for (ticket, (name, body, secret)) in (1..).zip(&files) {
        put.push((
            arrive(&mut state, &cx, ticket, name, body).file,
            name,
            *secret,
        ));
    }
    for (file, name, secret) in put {
        let row = state.inbox().iter().find(|f| f.id == file);
        assert_eq!(row.map(|f| f.secret), Some(secret), "{name}");
    }
    let mut carried = Lockbox::empty();
    carry(&mut state, &mut carried);
    for (name, _) in carried.take_files(FileBox::Inbox) {
        let secret = files.iter().any(|f| f.0 == name.as_str() && f.2);
        assert!(!secret, "{} crossed the lock", name.as_str());
    }
}

/// Invariant: An arrival that reads as a secret by more than its kind (seed words with one stray non-UTF-8 byte, or bytes that are no text and of no kind known) is marked secret in the Inbox and does not cross a lock, while a public file beside it does.
/// Regression: The arrival's secret mark was dropped, so the Inbox row lost its Secret tag for text only the second read recognises, and a lock carried it.
/// Owner: app
#[test]
fn an_arrival_read_as_a_secret_is_marked_and_a_public_file_beside_it_is_carried() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let mut stray = PHRASE.as_bytes().to_vec();
    stray.push(0xFF);
    let secret = arrive(&mut state, &cx, 1, "stray.txt", &stray);
    let public = arrive(
        &mut state,
        &cx,
        2,
        "notes.txt",
        foreign_key_file("m/84'/0'/0'").as_bytes(),
    );
    // Bytes no reader names and no text: nothing can be said of them.
    let noise: Vec<u8> = (0..64u8).map(|n| n.wrapping_mul(37) ^ 0x80).collect();
    let unknown = arrive(&mut state, &cx, 3, "noise.bin", &noise);
    let row = |id| state.inbox().iter().find(|f| f.id == id).map(|f| f.secret);
    assert_eq!(row(secret.file), Some(true));
    assert_eq!(row(unknown.file), Some(true));
    assert_eq!(row(public.file), Some(false));
    let mut carried = Lockbox::empty();
    carry(&mut state, &mut carried);
    let kept = carried.take_files(FileBox::Inbox);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].0.as_str(), "notes.txt");
}

mod search {
    use super::*;
    use crate::search::Slice;
    use faraday_app_test::{work, work_stopped};
    use faraday_bip::keys::ScriptType;
    use faraday_bip::vanity::Kind;
    use faraday_kernel::session::{Search, SearchDial, SearchFound, Searched, StopSearch};
    use faraday_text::Text;

    /// BIP 84's published first receive address of the account `m/84'/0'/0'` of the twelve words.
    const RECEIVE_0: &str = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu";
    const NATIVE: Kind = Kind::Script(ScriptType::NativeSegwit);

    fn search(key: KeyId, dial: SearchDial, prefix: &str, from: u64) -> Change {
        Change::Search(Search {
            key,
            dial,
            kind: NATIVE,
            prefix: Text::of(prefix),
            from,
        })
    }

    fn searched(fx: &seen_type::Seen) -> Option<(&ChangeId, &Searched)> {
        match fx.dones.as_slice() {
            [(i, Done::Session(session::Done::Search(s)))] => Some((i, s)),
            _ => None,
        }
    }

    /// What the one search says once its slices have run: each slice's job, then the next one the
    /// owner starts from its answer, until the search is answered.
    fn finished(state: &mut State, cx: &Ctx<'_>, mut fx: seen_type::Seen) -> seen_type::Seen {
        assert!(
            fx.dones.is_empty(),
            "nothing is answered before the job ends"
        );
        loop {
            let (_, msg) = work(fx.jobs.remove(0));
            fx = seen(Session::update(state, msg, cx));
            if !fx.dones.is_empty() {
                return fx;
            }
            assert_eq!(fx.jobs.len(), 1, "a search not over goes on in one slice");
        }
    }

    fn found(fx: &seen_type::Seen, n: u32) -> &SearchFound {
        match searched(fx) {
            Some((i, Searched::Found(f))) if *i == id(n) => f,
            _ => panic!("no find answered for the search"),
        }
    }

    /// The engine's own find over the owner's store, in one slice: what `main` found by ticks.
    fn engine(
        state: &State,
        cx: &Ctx<'_>,
        dial: faraday_keys::Dial,
        prefix: &str,
    ) -> (u64, u32, String, String) {
        let out = state
            .store
            .keys()
            .vanity_grind(cx.compute, 0, dial, NATIVE, prefix, 0, 100_000)
            .expect("a grind");
        let f = out.find.expect("the engine finds it");
        (
            f.counter,
            f.account,
            f.address.as_str().to_string(),
            f.suffix.as_str().to_string(),
        )
    }

    /// Invariant: A search on the account dial for the start of the twelve words' first receive address answers BIP 84's published address, at account 0 and with no suffix.
    /// Regression: The dial turned another part of the path, or answered another account's address, which a check against Faraday's own engine would agree with.
    /// Owner: app
    #[test]
    fn an_account_search_finds_the_published_first_address() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let key = add_words(&mut state, &cx, 1);
        let fx = give(
            &mut state,
            &cx,
            2,
            search(key, SearchDial::Account, "bc1qc", 0),
        );
        let fx = finished(&mut state, &cx, fx);
        let f = found(&fx, 2);
        assert_eq!(
            (f.counter, f.account, f.address.as_str()),
            (0, 0, RECEIVE_0)
        );
        assert!(f.suffix.as_str().is_empty());
    }

    /// Invariant: A search with no counter left to try, or a prefix no address can begin with, answers every counter tried, as `main` showed it.
    /// Regression: The job went on past the end of the counters, or a refused prefix answered a find or nothing.
    /// Owner: app
    #[test]
    fn a_search_with_nothing_left_to_try_is_exhausted() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let key = add_words(&mut state, &cx, 1);
        for (n, prefix, from) in [(2, "bc1qc", 1u64 << 31), (3, "bc1qb", 0)] {
            let fx = give(
                &mut state,
                &cx,
                n,
                search(key, SearchDial::Account, prefix, from),
            );
            let fx = finished(&mut state, &cx, fx);
            assert!(matches!(searched(&fx), Some((i, Searched::Exhausted)) if *i == id(n)));
        }
    }

    /// Invariant: A search is refused, with no job, for a key that is not held; over a key with a passphrase of its own the passphrase dial finds what the engine finds with the suffix appended to that passphrase.
    /// Regression: A search over a missing key started a job, or the passphrase dial searched without the key's own passphrase and found addresses of another key.
    /// Owner: app
    #[test]
    fn a_search_over_no_key_is_refused_and_over_a_passphrased_key_appends_to_it() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let gone = KeyId::minted(99);
        let fx = give(
            &mut state,
            &cx,
            1,
            search(gone, SearchDial::Account, "bc1qc", 0),
        );
        assert!(fx.jobs.is_empty());
        assert!(matches!(searched(&fx), Some((i, Searched::NoKey)) if *i == id(1)));
        let fx = give(
            &mut state,
            &cx,
            2,
            Change::AddKey(AddKey {
                key: KeyInput::Words(SecretText::of(WORDS)),
                passphrase: Some(SecretText::of("TREZOR")),
            }),
        );
        let Some((_, Done::Session(session::Done::AddKey(Ok(held))))) = fx.dones.into_iter().next()
        else {
            panic!("the key was refused");
        };
        let (counter, _, address, suffix) =
            engine(&state, &cx, faraday_keys::Dial::Passphrase, "bc1qq");
        let fx = give(
            &mut state,
            &cx,
            3,
            search(held, SearchDial::Passphrase, "bc1qq", 0),
        );
        let fx = finished(&mut state, &cx, fx);
        let f = found(&fx, 3);
        assert_eq!(
            (f.counter, f.address.as_str(), f.suffix.as_str()),
            (counter, address.as_str(), suffix.as_str())
        );
    }

    /// Invariant: A stop answers the search out as stopped at once and the stop itself once, its job's late find is delivered to no one, and a job that finds its stop asked ends with no find.
    /// Regression: A stopped search still delivered its find, or the stop left the ask unanswered, or the job went on to find after its stop.
    /// Owner: app
    #[test]
    fn a_stopped_search_is_answered_and_its_late_find_dropped() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let key = add_words(&mut state, &cx, 1);
        let mut out = give(
            &mut state,
            &cx,
            2,
            search(key, SearchDial::Account, "bc1qc", 0),
        );
        let fx = give(&mut state, &cx, 3, Change::StopSearch(StopSearch));
        assert!(matches!(
            fx.dones.as_slice(),
            [
                (i, Done::Session(session::Done::Search(Searched::Stopped))),
                (j, Done::Session(session::Done::StopSearch(()))),
            ] if *i == id(2) && *j == id(3)
        ));
        let (_, msg) = work(out.jobs.remove(0));
        assert!(
            matches!(msg, Msg::Searched(_, Slice::Ended(Searched::Stopped))),
            "the job sees its stop"
        );
        assert!(seen(Session::update(&mut state, msg, &cx)).dones.is_empty());
        let fx = give(&mut state, &cx, 4, Change::StopSearch(StopSearch));
        assert!(
            matches!(fx.dones.as_slice(), [(j, Done::Session(session::Done::StopSearch(())))] if *j == id(4))
        );
        // A job whose compute token was asked to stop (a lock) ends the same way.
        let mut out = give(
            &mut state,
            &cx,
            5,
            search(key, SearchDial::Account, "bc1qc", 0),
        );
        let (_, msg) = work_stopped(out.jobs.remove(0));
        assert!(matches!(
            msg,
            Msg::Searched(_, Slice::Ended(Searched::Stopped))
        ));
    }

    /// Invariant: A newer search answers the one out as stopped at once and is the only one answered; a search asked while the session moves is refused and stops the one out.
    /// Regression: Two finds were answered, the older's find showed under the newer search, or a moving session started a job.
    /// Owner: app
    #[test]
    fn a_newer_search_drops_the_older_one() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let key = add_words(&mut state, &cx, 1);
        let mut older = give(
            &mut state,
            &cx,
            2,
            search(key, SearchDial::Account, "bc1qc", 0),
        );
        let mut newer = give(
            &mut state,
            &cx,
            3,
            search(key, SearchDial::Account, "bc1qc", 0),
        );
        assert!(matches!(
            newer.dones.as_slice(),
            [(i, Done::Session(session::Done::Search(Searched::Stopped)))] if *i == id(2)
        ));
        let (_, msg) = work(older.jobs.remove(0));
        assert!(seen(Session::update(&mut state, msg, &cx)).dones.is_empty());
        let (_, msg) = work(newer.jobs.remove(0));
        let fx = seen(Session::update(&mut state, msg, &cx));
        found(&fx, 3);
        let mut out = give(
            &mut state,
            &cx,
            4,
            search(key, SearchDial::Account, "bc1qc", 0),
        );
        state.move_answered();
        let fx = give(
            &mut state,
            &cx,
            5,
            search(key, SearchDial::Account, "bc1qc", 0),
        );
        assert!(fx.jobs.is_empty());
        assert!(matches!(
            fx.dones.as_slice(),
            [
                (i, Done::Session(session::Done::Search(Searched::Stopped))),
                (j, Done::Session(session::Done::Search(Searched::Moving))),
            ] if *i == id(4) && *j == id(5)
        ));
        let (_, msg) = work(out.jobs.remove(0));
        assert!(seen(Session::update(&mut state, msg, &cx)).dones.is_empty());
    }

    /// Invariant: A lock answers the search out as stopped, once, and delivers no find after it.
    /// Regression: A search was left unanswered at a lock, or its find (and the passphrase suffix in it) reached the asker after the lock.
    /// Owner: app
    #[test]
    fn a_lock_stops_the_search_and_no_find_follows() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let key = add_words(&mut state, &cx, 1);
        let mut out = give(
            &mut state,
            &cx,
            2,
            search(key, SearchDial::Passphrase, "bc1qq", 0),
        );
        let fx = seen(Session::notice(&mut state, &Notice::LockStopped, &cx));
        assert!(matches!(searched(&fx), Some((i, Searched::Stopped)) if *i == id(2)));
        let fx = seen(Session::notice(&mut state, &Notice::LockStopped, &cx));
        assert!(fx.dones.is_empty(), "each search is answered once");
        let (_, msg) = work(out.jobs.remove(0));
        assert!(seen(Session::update(&mut state, msg, &cx)).dones.is_empty());
    }

    /// Invariant: A search is one bounded slice a job: a prefix that takes many rounds ends its first job with the counter reached and no answer, the owner starts the next job from that counter, each slice ends between its start and the find, and a running slice reports the counter it starts at.
    /// Regression: The job went round after round until a find, holding the one light lane (Sign, Compare and the others waited unstarted behind it), or a frame read no progress for the whole slice.
    /// Owner: app
    /// Over 0.1 s: the find it stops short of is worked out first.
    #[test]
    fn a_search_runs_one_slice_a_job_and_the_owner_starts_the_next() {
        faraday_app_test::forget_counts();
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let key = add_words(&mut state, &cx, 1);
        let (counter, ..) = engine(&state, &cx, faraday_keys::Dial::Account, "bc1qqq");
        let mut fx = give(
            &mut state,
            &cx,
            2,
            search(key, SearchDial::Account, "bc1qqq", 0),
        );
        let mut start = 0u64;
        for _ in 0..2 {
            let (_, msg) = work(fx.jobs.remove(0));
            let Msg::Searched(i, Slice::Next(n)) = &msg else {
                panic!("a slice ends at the counter reached, not at the find");
            };
            assert_eq!(*i, id(2));
            let n = *n;
            assert!(
                start < n && n < counter,
                "the slice ends between its start and the find"
            );
            start = n;
            fx = seen(Session::update(&mut state, msg, &cx));
            assert!(fx.dones.is_empty());
            assert_eq!(fx.jobs.len(), 1, "the owner starts the next slice");
        }
        // The slice the owner started runs from where the last one ended.
        let _ = work(fx.jobs.remove(0));
        assert_eq!(
            faraday_app_test::progressed().map(|(done, _)| u64::from(done)),
            Some(start)
        );
    }

    /// Invariant: Removing the searched key, or every key, answers the search out as stopped at once, starts no further slice and delivers no find for the gone key; removing another key leaves the search going.
    /// Regression: The search went on over a removed key's words (or masters), and a find for a gone key was answered later.
    /// Owner: app
    #[test]
    fn removing_the_searched_key_stops_the_search() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let key = add_words(&mut state, &cx, 1);
        let other = give(
            &mut state,
            &cx,
            2,
            Change::AddKey(AddKey {
                key: KeyInput::Words(SecretText::of(OTHER_WORDS)),
                passphrase: None,
            }),
        );
        let Some((_, Done::Session(session::Done::AddKey(Ok(other))))) =
            other.dones.into_iter().next()
        else {
            panic!("the second key was refused");
        };
        let mut out = give(
            &mut state,
            &cx,
            3,
            search(key, SearchDial::Passphrase, "bc1qq", 0),
        );
        let fx = give(
            &mut state,
            &cx,
            4,
            Change::RemoveKey(session::RemoveKey(other)),
        );
        assert!(
            !fx.dones
                .iter()
                .any(|(_, d)| matches!(d, Done::Session(session::Done::Search(_)))),
            "another key's removal stops nothing"
        );
        let (_, msg) = work(out.jobs.remove(0));
        let mut out = seen(Session::update(&mut state, msg, &cx));
        assert_eq!(out.jobs.len(), 1);
        let fx = give(
            &mut state,
            &cx,
            5,
            Change::RemoveKey(session::RemoveKey(key)),
        );
        assert!(fx.dones.iter().any(|(i, d)| *i == id(3)
            && matches!(d, Done::Session(session::Done::Search(Searched::Stopped)))));
        let (_, msg) = work(out.jobs.remove(0));
        let fx = seen(Session::update(&mut state, msg, &cx));
        assert!(fx.dones.is_empty() && fx.jobs.is_empty());
        // Every key removed stops it too, a find that was about to come included.
        let key = add_words(&mut state, &cx, 7);
        let (counter, ..) = engine(&state, &cx, faraday_keys::Dial::Passphrase, "bc1qq");
        let mut out = give(
            &mut state,
            &cx,
            8,
            search(key, SearchDial::Passphrase, "bc1qq", counter),
        );
        let fx = give(&mut state, &cx, 9, Change::RemoveAll(session::RemoveAll));
        assert!(fx.dones.iter().any(|(i, d)| *i == id(8)
            && matches!(d, Done::Session(session::Done::Search(Searched::Stopped)))));
        let (_, msg) = work(out.jobs.remove(0));
        assert!(seen(Session::update(&mut state, msg, &cx)).dones.is_empty());
    }

    /// Invariant: In Practice the passphrase dial is refused with no job, as `main` refused it there, and the account dial over a sample key searches.
    /// Regression: A Practice session ran a passphrase search and answered a suffix, which `main` refused at the dial.
    /// Owner: app
    #[test]
    fn the_passphrase_dial_is_refused_in_practice() {
        let public: Vec<[u8; 4]> = faraday_keys::published::samples().to_vec();
        let set = Box::leak(Box::new(faraday_kernel::PracticeSamples {
            handouts: &[],
            public: public.leak(),
            nodes: &[],
            signer: None,
            texts: &[],
        }));
        let view = TestView::demo().with_selftest_passed().with_samples(set);
        let cx = view.ctx();
        let mut state = started(&view);
        let key = add_words(&mut state, &cx, 1);
        let fx = give(
            &mut state,
            &cx,
            2,
            search(key, SearchDial::Passphrase, "bc1qq", 0),
        );
        assert!(fx.jobs.is_empty());
        assert!(matches!(searched(&fx), Some((i, Searched::Practice)) if *i == id(2)));
        let fx = give(
            &mut state,
            &cx,
            3,
            search(key, SearchDial::Account, "bc1qq", 0),
        );
        assert_eq!(fx.jobs.len(), 1);
    }

    /// Invariant: With two keys loaded, a search over the second finds that key's address, not the first's.
    /// Regression: The account dial passed place 0 to the grind (or the passphrase dial the store's place), so a search over the second key answered the first key's find.
    /// Owner: app
    #[test]
    fn a_search_over_the_second_key_finds_its_address() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let first = add_words(&mut state, &cx, 1);
        let fx = give(
            &mut state,
            &cx,
            2,
            Change::AddKey(AddKey {
                key: KeyInput::Words(SecretText::of(OTHER_WORDS)),
                passphrase: None,
            }),
        );
        let Some((_, Done::Session(session::Done::AddKey(Ok(second))))) =
            fx.dones.into_iter().next()
        else {
            panic!("the second key was refused");
        };
        let place = state.store.place(second).expect("held");
        assert_eq!(place, 1);
        fn engine_of(
            state: &State,
            cx: &Ctx<'_>,
            at: usize,
            dial: faraday_keys::Dial,
        ) -> (u64, String) {
            let f = state
                .store
                .keys()
                .vanity_grind(cx.compute, at, dial, NATIVE, "bc1qq", 0, 100_000)
                .and_then(|r| r.find)
                .expect("a find");
            (f.counter, f.address.as_str().to_string())
        }
        assert_ne!(
            engine_of(&state, &cx, 0, faraday_keys::Dial::Account),
            engine_of(&state, &cx, 1, faraday_keys::Dial::Account)
        );
        for (n, dial, at_dial) in [
            (3, SearchDial::Account, faraday_keys::Dial::Account),
            (5, SearchDial::Passphrase, faraday_keys::Dial::Passphrase),
        ] {
            let (counter, address) = engine_of(&state, &cx, 1, at_dial);
            let fx = give(&mut state, &cx, n, search(second, dial, "bc1qq", 0));
            let fx = finished(&mut state, &cx, fx);
            let f = found(&fx, n);
            assert_eq!((f.counter, f.address.as_str()), (counter, address.as_str()));
        }
        assert_ne!(first, second);
    }
}

mod add_found {
    use super::*;
    use faraday_kernel::session::AddFound;
    use faraday_text::Text;

    fn add_with(state: &mut State, cx: &Ctx<'_>, n: u32, pass: &str) -> KeyId {
        let fx = give(
            state,
            cx,
            n,
            Change::AddKey(AddKey {
                key: KeyInput::Words(SecretText::of(WORDS)),
                passphrase: Some(SecretText::of(pass)),
            }),
        );
        match fx.dones.into_iter().next() {
            Some((_, Done::Session(session::Done::AddKey(Ok(key))))) => key,
            _ => panic!("the key was refused"),
        }
    }

    fn found(
        state: &mut State,
        cx: &Ctx<'_>,
        n: u32,
        key: KeyId,
        suffix: &str,
    ) -> Result<KeyId, Refusal> {
        let fx = give(
            state,
            cx,
            n,
            Change::AddFound(AddFound {
                key,
                suffix: SecretText::of(suffix),
                label: Text::of("found"),
            }),
        );
        match fx.dones.into_iter().next() {
            Some((_, Done::Session(session::Done::AddFound(answer)))) => answer,
            _ => panic!("the add was not answered"),
        }
    }

    /// Invariant: A found suffix adds the key the named key's own words give under its own passphrase followed by the suffix, the key `main`'s `add_with_suffix` made, beside the key it came from.
    /// Regression: The suffix replaces the passphrase, is dropped, is put to another held key's words, or the key is added over the held one.
    /// Owner: app
    #[test]
    fn a_found_suffix_adds_the_key_of_the_passphrase_and_the_suffix() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        // Not the first key held.
        let _ = add_text(&mut state, &cx, 9, OTHER_WORDS);
        let base = add_with(&mut state, &cx, 1, "TRE");
        let new = found(&mut state, &cx, 2, base, "ZOR").expect("added");
        assert_ne!(new, base);
        let mut whole = started(&view);
        let want = add_with(&mut whole, &cx, 1, "TREZOR");
        let fp = |s: &State, k: KeyId| s.store.view(k).map(|v| v.fingerprint);
        assert!(fp(&state, new).is_some());
        assert_eq!(fp(&state, new), fp(&whole, want));
        assert_ne!(fp(&state, new), fp(&state, base));
        assert_eq!(state.keys().len(), 3);
    }
}

mod add_child {
    use super::*;
    use faraday_bip::keys::{Fingerprint, Network};
    use faraday_kernel::session::AddChild;

    /// BIP-85's published master and its published 12- and 24-word children at index 0.
    const MASTER: &str = "xprv9s21ZrQH143K2LBWUUQRFXhucrQqBpKdRRxNVq2zBqsx8HVqFk2uYo8kmbaLLHRdqtQpUm98uKfu3vca1LqdGhUtyoFnCNkfmXRyPXLjbKb";
    const TWELVE: &str = "girl mad pet galaxy egg matter matrix prison refuse sense ordinary nose";
    const TWENTY_FOUR: &str = "puppy ocean match cereal symbol another shed magic wrap hammer bulb intact gadget divorce twin tonight reason outdoor destroy simple truth cigar social volcano";

    fn parent(state: &mut State, cx: &Ctx<'_>, n: u32) -> Fingerprint {
        let fx = give(
            state,
            cx,
            n,
            Change::AddKey(AddKey {
                key: KeyInput::Xprv(SecretText::of(MASTER)),
                passphrase: None,
            }),
        );
        match fx.dones.into_iter().next() {
            Some((_, Done::Session(session::Done::AddKey(Ok(key))))) => {
                state.store.view(key).expect("held").fingerprint
            }
            _ => panic!("the master was refused"),
        }
    }

    fn load(
        state: &mut State,
        cx: &Ctx<'_>,
        n: u32,
        of: Fingerprint,
        words: u8,
        record: bool,
    ) -> Result<KeyId, Refusal> {
        let fx = give(
            state,
            cx,
            n,
            Change::AddChild(AddChild {
                parent: of,
                words,
                index: 0,
                record,
            }),
        );
        match fx.dones.into_iter().next() {
            Some((_, Done::Session(session::Done::AddChild(answer)))) => answer,
            _ => panic!("the load was not answered"),
        }
    }

    fn fingerprint_of(view: &TestView, words: &str) -> Fingerprint {
        let cx = view.ctx();
        let mut other = started(view);
        let fx = give(
            &mut other,
            &cx,
            1,
            Change::AddKey(AddKey {
                key: KeyInput::Words(SecretText::of(words)),
                passphrase: None,
            }),
        );
        match fx.dones.into_iter().next() {
            Some((_, Done::Session(session::Done::AddKey(Ok(key))))) => {
                other.store.view(key).expect("held").fingerprint
            }
            _ => panic!("the words were refused"),
        }
    }

    /// Invariant: Load as a key adds the key of BIP-85's published child words (12 and 24 of them, index 0) of the published master, and records it as a child seed only when asked.
    /// Regression: The child loaded is another key than the standard's child, or is recorded as a child seed unasked or never.
    /// Owner: app
    #[test]
    fn a_loaded_child_is_the_published_child() {
        let view = TestView::device_on(Network::Mainnet).with_selftest_passed();
        let cx = view.ctx();
        for (n, words, record) in [(12u8, TWELVE, false), (24, TWENTY_FOUR, true)] {
            let mut state = started(&view);
            let of = parent(&mut state, &cx, 1);
            let child = load(&mut state, &cx, 2, of, n, record).expect("loaded");
            let fp = state.store.view(child).expect("held").fingerprint;
            assert_eq!(fp, fingerprint_of(&view, words), "{n} words");
            let at = state.store.place(child).expect("held");
            let kept = state.store.keys().info(at).and_then(|k| k.child_of);
            assert_eq!(
                kept.map(|c| (c.parent, c.words, c.index)),
                record.then_some((of.0, n, 0)),
                "{n} words"
            );
        }
    }

    /// Invariant: A child loaded from a key written on an online computer is marked so, and the published-keys caution names it, though the person kept its parent.
    /// Regression: The child loaded without noting its parent, so a key from a published or online-made parent lost the caution `main` showed.
    /// Owner: app
    #[test]
    fn a_loaded_child_carries_its_parent_s_mark() {
        let view = TestView::device_on(Network::Mainnet).with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let fx = give(
            &mut state,
            &cx,
            1,
            Change::AddKey(AddKey {
                key: KeyInput::Words(SecretText::of(WORDS)),
                passphrase: Some(SecretText::of("a passphrase of no sample")),
            }),
        );
        let Some((_, Done::Session(session::Done::AddKey(Ok(key))))) = fx.dones.into_iter().next()
        else {
            panic!("the parent was refused");
        };
        let of = state.store.view(key).expect("held").fingerprint;
        state.store.keys_mut().note_made_online(of);
        // The person has kept the parent, so only a child that carries its mark is warned about.
        state.store.keys_mut().keep_published(of);
        assert_eq!(state.store.keys().published_pending(), None);
        let child = load(&mut state, &cx, 2, of, 12, false).expect("loaded");
        let fp = state.store.view(child).expect("held").fingerprint;
        assert_eq!(state.store.keys().published_pending(), Some(fp));
    }

    /// Invariant: A child that is already held, a parent not loaded and a words count BIP-85 does not take are each refused, and add no key.
    /// Regression: A second load of the same child is held twice, or a missing parent or a length of 13 adds a wrong key.
    /// Owner: app
    #[test]
    fn a_child_the_session_cannot_take_is_refused() {
        let view = TestView::device_on(Network::Mainnet).with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let of = parent(&mut state, &cx, 1);
        load(&mut state, &cx, 2, of, 12, false).expect("loaded");
        assert!(matches!(
            load(&mut state, &cx, 3, of, 12, false),
            Err(Refusal::Duplicate(_))
        ));
        assert!(matches!(
            load(&mut state, &cx, 4, Fingerprint([1, 2, 3, 4]), 12, false),
            Err(Refusal::Words(_))
        ));
        assert!(matches!(
            load(&mut state, &cx, 5, of, 13, false),
            Err(Refusal::Words(_))
        ));
        assert_eq!(state.keys().len(), 2);
    }
}

mod aezeed_source {
    use super::*;
    use faraday_app_test::{test_compute, work};
    use faraday_bip::keys::Network;
    use faraday_kernel::session::{AezeedRefusal, ForgetAezeed, ReadAezeed, StopAezeed};
    use faraday_keys::{Keys, Reveal};

    // Seeds LND's own aezeed package made at the production cost (`tools/reference/aezeed`), the
    // ones the keys' own test uses; the second is made under a passphrase. The sample is a
    // published node, which Mainnet refuses: the view is on the test network.
    const LND: &str = "above judge emerge veteran reform crunch system all snap please \
        shoulder vault hurt city quarter cover enlist swear success suggest drink wagon enrich body";
    const LND_WITH_PASSPHRASE: &str = "absorb century submit father path glove gloom super divert \
        garden ice mirror wisdom grass dice kit ugly castle success suggest drink monster \
        congress flight";

    fn read(words: &str, pass: &str) -> Change {
        Change::ReadAezeed(ReadAezeed {
            words: SecretText::of(words),
            passphrase: SecretText::of(pass),
        })
    }

    /// The read given and its job run to its end, as the runtime does: the answer, if the job's
    /// message gave one.
    fn answered(
        state: &mut State,
        cx: &Ctx<'_>,
        n: u32,
        change: Change,
    ) -> Result<faraday_bip::keys::Fingerprint, AezeedRefusal> {
        let mut fx = give(state, cx, n, change);
        if fx.jobs.is_empty() {
            return match fx.dones.pop() {
                Some((_, Done::Session(session::Done::ReadAezeed(answer)))) => answer,
                _ => panic!("the read was not answered"),
            };
        }
        assert!(
            fx.dones.is_empty(),
            "nothing is answered before the job ends"
        );
        let (_, msg) = work(fx.jobs.remove(0));
        let mut fx = seen(Session::update(state, msg, cx));
        match fx.dones.pop() {
            Some((i, Done::Session(session::Done::ReadAezeed(answer)))) if i == id(n) => answer,
            _ => panic!("the read was not answered"),
        }
    }

    fn held_hex(state: &State) -> Option<String> {
        let keys = state.store.keys();
        keys.source_info(Keys::AEZEED_SOURCE)?;
        let hex = keys
            .master_seed_hex(test_compute(), Keys::AEZEED_SOURCE, Reveal::PaperForm)
            .ok()?;
        Some(hex.duplicate().as_str().to_string())
    }

    /// Invariant: The vector made under a passphrase is read with that passphrase; a wrong one, a word count other than 24 and a word off the list say which, and leave the source read before as it was.
    /// Regression: A wrong passphrase reads a different seed as a right one, or a refused read leaves an earlier source replaced.
    /// Owner: app
    /// Over 0.1 s: an aezeed's passphrase is stretched at LND's cost.
    #[test]
    fn a_wrong_passphrase_or_bad_words_hold_nothing() {
        let view = TestView::device_on(Network::Testnet).with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let right = "!very_safe_55345_password*";
        assert!(answered(&mut state, &cx, 1, read(LND_WITH_PASSPHRASE, right)).is_ok());
        let kept = held_hex(&state);
        assert!(kept.is_some());
        assert!(matches!(
            answered(&mut state, &cx, 2, read(LND_WITH_PASSPHRASE, "wrong")),
            Err(AezeedRefusal::Refused(_))
        ));
        let short = LND.split(' ').take(23).collect::<Vec<_>>().join(" ");
        assert!(matches!(
            answered(&mut state, &cx, 4, read(&short, "")),
            Err(AezeedRefusal::Count(23))
        ));
        let off = LND.replacen("above", "abovex", 1);
        assert!(matches!(
            answered(&mut state, &cx, 5, read(&off, "")),
            Err(AezeedRefusal::NotInList(1))
        ));
        // Each refusal left the source read before as it was.
        assert_eq!(held_hex(&state), kept);
    }

    /// Invariant: A forget drops the held aezeed, a lock drops it and a read out, and a stop, a newer read or a lock answers the read out `Stopped` so its late result holds nothing.
    /// Regression: The aezeed outlives the flow or a lock, or the result of a read stopped arrives late and is held as the source.
    /// Owner: app
    /// Over 0.1 s: an aezeed's passphrase is stretched at LND's cost.
    #[test]
    fn forget_and_lock_drop_it_and_a_stopped_read_holds_nothing() {
        let view = TestView::device_on(Network::Testnet).with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        assert!(answered(&mut state, &cx, 1, read(LND, "")).is_ok());
        let fx = give(&mut state, &cx, 2, Change::ForgetAezeed(ForgetAezeed));
        assert!(matches!(
            fx.dones.as_slice(),
            [(i, Done::Session(session::Done::ForgetAezeed(())))] if *i == id(2)
        ));
        assert_eq!(held_hex(&state), None);

        // A stop answers the read out and drops its late result.
        let mut fx = give(&mut state, &cx, 3, read(LND, ""));
        let (_, late) = work(fx.jobs.remove(0));
        let fx = give(&mut state, &cx, 4, Change::StopAezeed(StopAezeed));
        assert!(matches!(
            fx.dones.as_slice(),
            [
                (a, Done::Session(session::Done::ReadAezeed(Err(AezeedRefusal::Stopped)))),
                (b, Done::Session(session::Done::StopAezeed(()))),
            ] if *a == id(3) && *b == id(4)
        ));
        assert!(
            seen(Session::update(&mut state, late, &cx))
                .dones
                .is_empty()
        );
        assert_eq!(held_hex(&state), None);

        // A newer read answers the older one `Stopped`.
        let mut first = give(&mut state, &cx, 5, read(LND, ""));
        let (_, older) = work(first.jobs.remove(0));
        let newer = give(&mut state, &cx, 6, read(LND, ""));
        assert!(matches!(
            newer.dones.as_slice(),
            [(i, Done::Session(session::Done::ReadAezeed(Err(AezeedRefusal::Stopped))))]
                if *i == id(5)
        ));
        assert!(
            seen(Session::update(&mut state, older, &cx))
                .dones
                .is_empty()
        );

        // A lock stops the read out and the keys' lock drops what is held.
        let fx = seen(Session::notice(&mut state, &Notice::LockStopped, &cx));
        assert!(matches!(
            fx.dones.as_slice(),
            [(i, Done::Session(session::Done::ReadAezeed(Err(AezeedRefusal::Stopped))))]
                if *i == id(6)
        ));
        let mut held = started(&view);
        assert!(answered(&mut held, &cx, 1, read(LND, "")).is_ok());
        assert!(held.store.keys().holds_secret());
        held.at_lock();
        assert_eq!(held_hex(&held), None);
        assert!(!held.store.keys().holds_secret());
    }

    /// Invariant: A read before the self-test has passed, or with a stick attached, is refused before any work, as every way a key comes in is, with the sentence the keys' own refusal says, and holds nothing.
    /// Regression: The owner starts the stretch and holds an aezeed while keys may not load, which `main` refused.
    /// Owner: app
    #[test]
    fn no_read_before_the_self_test_or_beside_a_stick() {
        let early = TestView::device_on(Network::Testnet);
        let stick = TestView::device_on(Network::Testnet)
            .with_selftest_passed()
            .with_stick_attached();
        let noun =
            faraday_kernel::medium::stick_in_the_way(stick.ctx().view.facts).expect("a stick in");
        let stick_line =
            faraday_text::Text::fill(faraday_strings::EN.stick_keys_keys_load, &[noun]);
        for (view, said) in [
            (&early, faraday_strings::EN.vault_load_after_selftest),
            (&stick, stick_line.as_str()),
        ] {
            let cx = view.ctx();
            let mut state = started(view);
            let fx = give(&mut state, &cx, 1, read(LND, ""));
            assert!(fx.jobs.is_empty(), "no stretch is started");
            match fx.dones.as_slice() {
                [
                    (
                        _,
                        Done::Session(session::Done::ReadAezeed(Err(AezeedRefusal::Refused(line)))),
                    ),
                ] => {
                    assert_eq!(line.as_str(), said);
                }
                other => panic!("expected the read refused, got {} answers", other.len()),
            }
            assert_eq!(held_hex(&state), None);
        }
    }
}

/// BIP 39's second test vector: published, and no sample of Faraday's.
const PUBLISHED: &str =
    "legal winner thank year wave sausage worth useful legal winner thank yellow";

fn add_text(state: &mut State, cx: &Ctx<'_>, n: u32, words: &str) -> KeyId {
    let fx = give(
        state,
        cx,
        n,
        Change::AddKey(AddKey {
            key: KeyInput::Words(SecretText::of(words)),
            passphrase: None,
        }),
    );
    match fx.dones.into_iter().next() {
        Some((_, Done::Session(session::Done::AddKey(Ok(key))))) => key,
        _ => panic!("the key was refused"),
    }
}

/// Invariant: On Mainnet a published key that is no sample is the key the caution waits on until Keep for testing, which ends the wait and keeps the key; a sample stays the one it waits on whatever Keep is sent, and only Remove ends it.
/// Regression: The session answered no pending key and took no Keep, so the Published words caution had nothing to draw or to answer (main 4ee099fea).
/// Owner: app
#[test]
fn keep_ends_the_wait_for_a_published_key_and_never_for_a_sample() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let published = add_text(&mut state, &cx, 1, PUBLISHED);
    assert_eq!(state.published_pending(), Some(published));
    let _ = give(
        &mut state,
        &cx,
        2,
        Change::KeepPublished(session::KeepPublished(published)),
    );
    assert_eq!(state.published_pending(), None);
    assert!(state.key(published).is_some());

    let sample = add_words(&mut state, &cx, 3);
    assert!(state.key(sample).is_some_and(|k| k.sample));
    assert_eq!(state.published_pending(), Some(sample));
    let _ = give(
        &mut state,
        &cx,
        4,
        Change::KeepPublished(session::KeepPublished(sample)),
    );
    assert_eq!(state.published_pending(), Some(sample));
    let _ = give(
        &mut state,
        &cx,
        5,
        Change::RemoveKey(session::RemoveKey(sample)),
    );
    assert_eq!(state.published_pending(), None);
    assert!(state.key(sample).is_none());
}

mod slip39_set_source {
    use super::*;
    use faraday_bip::keys::Network;
    use faraday_bip::slip39::Share;
    use faraday_kernel::session::{ForgetSet, HoldShare, ShareRefusal};

    // SLIP-39's published vectors (`tools/vectors/slip39/vectors.json`): vector 4 is a 2-of-3 set
    // (two shares of it), vector 2 a share with a bad checksum, vector 6 two shares of different
    // sets. The view is on the test network, as the vectors are public samples.
    const A: &str = "shadow pistol academic always adequate wildlife fancy gross oasis cylinder \
        mustang wrist rescue view short owner flip making coding armed";
    const B: &str = "shadow pistol academic acid actress prayer class unknown daughter sweater \
        depict flip twice unkind craft early superior advocate guest smoking";
    const BAD_CHECKSUM: &str = "duckling enlarge academic academic agency result length solution \
        fridge kidney coal piece deal husband erode duke ajar critical decision kidney";
    const OTHER_SET: &str = "adequate smoking academic acid debut wine petition glen cluster slow \
        rhyme slow simple epidemic rumor junk tracks treat olympic tolerate";

    fn hold(share: &str) -> Change {
        Change::HoldShare(HoldShare {
            share: SecretText::of(share),
        })
    }

    /// The share given, answered at once (holding is no job).
    fn held(state: &mut State, cx: &Ctx<'_>, n: u32, share: &str) -> Result<(), ShareRefusal> {
        let mut fx = give(state, cx, n, hold(share));
        assert!(fx.jobs.is_empty(), "holding a share is no job");
        match fx.dones.pop() {
            Some((i, Done::Session(session::Done::HoldShare(answer)))) if i == id(n) => answer,
            _ => panic!("the share was not answered"),
        }
    }

    fn refused(answer: Result<(), ShareRefusal>) -> String {
        match answer {
            Err(ShareRefusal::Refused(line)) => line.as_str().to_string(),
            Err(ShareRefusal::Moving) => panic!("moving, not refused by the keys"),
            Ok(()) => panic!("the share was held"),
        }
    }

    /// Invariant: Typed shares of a SLIP-39 set are held one at a time as Convert's source, not as keys: the set's facts say when a quorum is typed, and the key list does not change.
    /// Regression: A share is added to the key list, a share typed in capitals or with spaces round it is refused, or the set recovers before its threshold is typed.
    /// Owner: app
    #[test]
    fn typed_shares_are_held_until_the_set_recovers() {
        let view = TestView::device_on(Network::Testnet).with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let loud = format!("  {}  ", A.to_uppercase());
        assert!(held(&mut state, &cx, 1, &loud).is_ok());
        let facts = state.store.keys().slip39_set_facts().expect("held");
        assert!(!facts.recoverable);
        assert_eq!(facts.groups[0].members.len(), 1);
        assert!(held(&mut state, &cx, 2, B).is_ok());
        let facts = state.store.keys().slip39_set_facts().expect("held");
        assert!(facts.recoverable && facts.groups[0].quorum);
        assert_eq!(state.keys().len(), 0);
    }

    /// Invariant: A share with a bad checksum is refused in the words `main` gave SLIP-39's own error, and it and a share of another set leave what was held as it was.
    /// Regression: A refusal replaces or clears the set held, or says something other than the error SLIP-39 gave.
    /// Owner: app
    #[test]
    fn a_refused_share_says_why_and_keeps_the_set() {
        let view = TestView::device_on(Network::Testnet).with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        assert!(held(&mut state, &cx, 1, A).is_ok());
        let before = state
            .store
            .keys()
            .slip39_set_facts()
            .cloned()
            .expect("held");

        let bad = Share::parse(BAD_CHECKSUM).expect_err("a bad checksum");
        assert_eq!(
            refused(held(&mut state, &cx, 2, BAD_CHECKSUM)),
            faraday_strings::bip::slip39_error(&bad).as_str()
        );
        let _ = refused(held(&mut state, &cx, 3, OTHER_SET));
        assert_eq!(state.store.keys().slip39_set_facts().cloned(), Some(before));
    }

    /// Invariant: A forget drops the set held, and a lock drops it with the keys.
    /// Regression: The set outlives the flow that held it or a lock.
    /// Owner: app
    #[test]
    fn forget_and_lock_drop_the_set() {
        let view = TestView::device_on(Network::Testnet).with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        assert!(held(&mut state, &cx, 1, A).is_ok());
        let fx = give(&mut state, &cx, 2, Change::ForgetSet(ForgetSet));
        assert!(matches!(
            fx.dones.as_slice(),
            [(i, Done::Session(session::Done::ForgetSet(())))] if *i == id(2)
        ));
        assert!(state.store.keys().slip39_set_facts().is_none());

        let mut locked = started(&view);
        assert!(held(&mut locked, &cx, 1, A).is_ok());
        assert!(locked.store.keys().holds_secret());
        locked.at_lock();
        assert!(locked.store.keys().slip39_set_facts().is_none());
        assert!(!locked.store.keys().holds_secret());
    }

    /// Invariant: A share reaching a session with a stick attached or before the self-test has passed is refused with the keys' own sentence, and holds nothing.
    /// Regression: A share is held beside an attached stick or while keys may not load, which `main` refused.
    /// Owner: app
    #[test]
    fn a_share_beside_a_stick_or_before_the_self_test_holds_nothing() {
        let early = TestView::device_on(Network::Testnet);
        let stick = TestView::device_on(Network::Testnet)
            .with_selftest_passed()
            .with_stick_attached();
        let noun =
            faraday_kernel::medium::stick_in_the_way(stick.ctx().view.facts).expect("a stick in");
        let stick_line =
            faraday_text::Text::fill(faraday_strings::EN.stick_keys_keys_load, &[noun]);
        for (view, said) in [
            (&early, faraday_strings::EN.vault_load_after_selftest),
            (&stick, stick_line.as_str()),
        ] {
            let cx = view.ctx();
            let mut state = started(view);
            assert_eq!(refused(held(&mut state, &cx, 1, A)), said);
            assert!(state.store.keys().slip39_set_facts().is_none());
        }
    }
}

mod vault_key_source {
    use super::*;
    use faraday_app_test::{test_compute, work};
    use faraday_bip::keys::Fingerprint;
    use faraday_kernel::session::{LoadVaultKey, VaultKeyRefusal};
    use faraday_keys::Keys;
    use faraday_keys::vault::{OpenVaults, VaultId};

    /// The words' key under `passphrase`, as the keys make it.
    fn key_of(passphrase: &str) -> Fingerprint {
        let mut keys = Keys::on(faraday_bip::keys::Network::Mainnet, true);
        keys.add_words_with(test_compute(), WORDS, passphrase, "", None)
            .expect("the words make a key")
    }

    /// An open vault with the key of [`WORDS`] kept, with `passphrase` stored beside it. The tests
    /// that open one take over 0.1 s: the lowest cost a vault file takes is stretched to make it
    /// and again to open it.
    pub(super) fn vault_with(passphrase: Option<&str>) -> (OpenVaults, VaultId) {
        use faraday_crypto::Zeroizing;
        use faraday_keys::job::StretchJob;
        use faraday_keys::vault::SEAL_RANDOM_LEN;
        use faraday_vault::records::{field, kind, words_payload};
        use faraday_vault::{Cost, Record};
        let c = test_compute();
        let made = StretchJob::make(
            [7; 16],
            faraday_text::Text::of("t"),
            Cost {
                memory_kib: 64 * 1024,
                passes: 3,
                lanes: faraday_vault::file::LANES,
            },
            SecretText::of("abc"),
            Zeroizing::new([9; SEAL_RANDOM_LEN]),
            None,
        )
        .run(c)
        .into_made()
        .unwrap_or_default();
        let mut store = OpenVaults::default();
        let Ok((vault, _)) = store.adopt(StretchJob::open(made, SecretText::of("abc")).run(c))
        else {
            panic!("the vault file opens")
        };
        let Ok(m) = faraday_keys::words::parse(c, faraday_bip::bip39::Language::English, WORDS)
        else {
            panic!("the words parse")
        };
        let mut record = Record::new(kind::KEY).with(field::KEY, &words_payload(&m));
        if let Some(p) = passphrase {
            record = record.with(field::KEY_PASSPHRASE, p.as_bytes());
        }
        store.insert(vault, record);
        (store, vault)
    }

    /// The vault written to its file and opened again from it.
    fn reopened((mut store, vault): (OpenVaults, VaultId)) -> (OpenVaults, VaultId) {
        let uuids: Vec<u8> = (1..=64u8).flat_map(|n| [n; 16]).collect();
        let random = [9; faraday_keys::vault::SEAL_RANDOM_LEN];
        let file = store
            .seal_job(vault, &random, &uuids, None)
            .and_then(|job| job.run(test_compute()).into_file().ok())
            .expect("the vault is written");
        let job = faraday_keys::job::StretchJob::open(file, SecretText::of("abc"));
        let mut again = OpenVaults::default();
        match again.adopt(job.run(test_compute())) {
            Ok((vault, _)) => (again, vault),
            Err(_) => panic!("the vault file opens"),
        }
    }

    /// The place of the vault's key record.
    pub(super) fn place(store: &OpenVaults, vault: VaultId) -> usize {
        store
            .records(vault)
            .of(faraday_vault::records::kind::KEY)
            .map(|(i, _)| i)
            .next()
            .expect("the vault keeps a key")
    }

    fn ask(vault: VaultId, record: usize, fingerprint: Fingerprint) -> Change {
        Change::LoadVaultKey(LoadVaultKey {
            vault,
            record,
            fingerprint,
            wallet: None,
        })
    }

    fn answer(fx: &mut seen_type::Seen) -> Result<Fingerprint, VaultKeyRefusal> {
        match fx.dones.pop() {
            Some((_, Done::Session(session::Done::LoadVaultKey(answer)))) => answer,
            _ => panic!("the load was not answered"),
        }
    }

    /// The change given and its job run to its end, as the runtime does.
    fn loaded(
        state: &mut State,
        cx: &Ctx<'_>,
        n: u32,
        change: Change,
    ) -> Result<Fingerprint, VaultKeyRefusal> {
        let mut fx = give(state, cx, n, change);
        if fx.jobs.is_empty() {
            return answer(&mut fx);
        }
        assert!(
            fx.dones.is_empty(),
            "nothing is answered before the job ends"
        );
        let (_, msg) = work(fx.jobs.remove(0));
        answer(&mut seen(Session::update(state, msg, cx)))
    }

    pub(super) fn view_with(store: OpenVaults) -> TestView {
        TestView::device()
            .with_selftest_passed()
            .with_vaults(Box::new(Shelf(store)))
    }

    /// Invariant: A vault's key record chosen in Convert is loaded into the session with the passphrase the record stores, as a key of its own fingerprint.
    /// Regression: The record's stored passphrase is dropped (a different key loads or none).
    /// Owner: app
    #[test]
    fn a_vault_key_loads_with_its_stored_passphrase() {
        let (store, vault) = vault_with(Some("kept"));
        let at = place(&store, vault);
        let view = view_with(store);
        let cx = view.ctx();
        let mut state = started(&view);
        let fp = key_of("kept");
        assert_ne!(fp, key_of(""));
        assert_eq!(
            loaded(&mut state, &cx, 1, ask(vault, at, fp)).ok(),
            Some(fp)
        );
        assert_eq!(
            state
                .keys()
                .all()
                .map(|k| k.fingerprint)
                .collect::<Vec<_>>(),
            vec![fp]
        );
        // The key without the passphrase is not the one chosen: nothing more loads.
        assert!(matches!(
            loaded(&mut state, &cx, 2, ask(vault, at, key_of(""))),
            Err(VaultKeyRefusal::Gone)
        ));
        assert_eq!(state.keys().len(), 1);
        // Asked again for the key held, the answer is the key.
        assert_eq!(
            loaded(&mut state, &cx, 3, ask(vault, at, fp)).ok(),
            Some(fp)
        );
        assert_eq!(state.keys().len(), 1);
    }

    /// A wallet of one key that names the fingerprint of [`WORDS`]' key, its extended public key
    /// the one `words` give at the wallet's path.
    fn wallet_of(words: &str) -> WalletPolicy {
        let c = test_compute();
        let mut keys = Keys::on(faraday_bip::keys::Network::Mainnet, true);
        keys.add_words_with(c, words, "", "", None)
            .expect("the words make a key");
        let path: DerivationPath = "m/84'/0'/0'".parse().unwrap_or_default();
        let xpub = keys.xpub_at(c, 0, &path).expect("a key at the path");
        let fp = String::from_utf8_lossy(&key_of("").to_hex()).into_owned();
        read(&format!("wpkh([{fp}/84'/0'/0']{xpub}/0/*)"))
    }

    /// Invariant: A vault key asked for a wallet joins the session only when it is that wallet's key at the wallet's path: one of the wallet key's fingerprint that is another key is refused and nothing is held, and the wallet's own loads.
    /// Regression: The session checked only the four-byte fingerprint, so another key of it stood as the wallet's key.
    /// Owner: app
    #[test]
    fn a_vault_key_for_a_wallet_is_the_wallets_own() {
        for (words, own) in [(OTHER_WORDS, false), (WORDS, true)] {
            let (store, vault) = vault_with(None);
            let at = place(&store, vault);
            let view = view_with(store);
            let cx = view.ctx();
            let mut state = started(&view);
            let wallet = wallet_answer(add_wallet(&mut state, &cx, 1, wallet_of(words))).ok();
            assert!(wallet.is_some(), "the wallet is loaded");
            let fp = key_of("");
            let change = Change::LoadVaultKey(LoadVaultKey {
                vault,
                record: at,
                fingerprint: fp,
                wallet,
            });
            let answer = loaded(&mut state, &cx, 2, change);
            if own {
                assert_eq!(answer.ok(), Some(fp));
                assert_eq!(state.keys().len(), 1);
            } else {
                assert!(matches!(answer, Err(VaultKeyRefusal::Gone)));
                assert_eq!(state.keys().len(), 0, "another key is not held");
            }
        }
    }

    /// Invariant: A vault key is not loaded with a stick attached, before the self-test has passed, or from a record that is not there; each says why and leaves the keys as they were.
    /// Regression: The load runs past the places keys may not load, or a place that is not a key record loads another.
    /// Owner: app
    #[test]
    fn a_vault_key_is_refused_where_keys_may_not_load() {
        let (store, vault) = vault_with(None);
        let at = place(&store, vault);
        let fp = key_of("");
        let view = view_with(store);
        let cx = view.ctx();

        let with_stick = TestView::device()
            .with_selftest_passed()
            .with_stick_attached()
            .with_vaults(Box::new(Shelf(vault_with(None).0)));
        let cx_stick = with_stick.ctx();
        let mut state = started(&with_stick);
        assert!(matches!(
            loaded(&mut state, &cx_stick, 1, ask(vault, at, fp)),
            Err(VaultKeyRefusal::Keys(Refusal::StickAttached(_)))
        ));
        assert_eq!(state.keys().len(), 0);

        let early = TestView::device().with_vaults(Box::new(Shelf(vault_with(None).0)));
        let cx_early = early.ctx();
        let mut state = started(&early);
        assert!(matches!(
            loaded(&mut state, &cx_early, 1, ask(vault, at, fp)),
            Err(VaultKeyRefusal::SelfTest)
        ));
        assert_eq!(state.keys().len(), 0);

        let mut state = started(&view);
        assert!(matches!(
            loaded(&mut state, &cx, 1, ask(vault, at + 5, fp)),
            Err(VaultKeyRefusal::Gone)
        ));
        assert_eq!(state.keys().len(), 0);
    }

    /// Invariant: A vault key whose vault was closed or edited while the job waited is not loaded and is answered gone, as the vault's own Load drops such a result; with the vault as it was the same job loads.
    /// Regression: A key made from a record that was edited or closed since the load began joins the session.
    /// Owner: app
    #[test]
    fn a_vault_key_is_dropped_when_its_vault_changed_or_closed_while_the_job_waited() {
        // As opened from its file, with no change of its own yet: a vault that is not open has
        // that same version, so only its absence tells it is closed.
        let (store, vault) = reopened(vault_with(None));
        assert_eq!(store.version(vault), OpenVaults::default().version(vault));
        let at = place(&store, vault);
        let fp = key_of("");
        let view = view_with(store);
        let cx = view.ctx();
        let waiting = |n: u32| {
            let mut state = started(&view);
            let mut fx = give(&mut state, &cx, n, ask(vault, at, fp));
            let (_, msg) = work(fx.jobs.remove(0));
            (state, msg)
        };

        let (mut state, msg) = waiting(1);
        let mut same = seen(Session::update(&mut state, msg, &cx));
        assert_eq!(answer(&mut same).ok(), Some(fp));

        // The vault as it is once a record was put in it, and a session with no vault open.
        let (edited, same_id) = vault_with(None);
        assert_eq!(same_id, vault);
        for (n, now) in [(2, edited), (3, OpenVaults::default())] {
            let (mut state, msg) = waiting(n);
            let mut late = seen(Session::update(&mut state, msg, &view_with(now).ctx()));
            assert!(matches!(answer(&mut late), Err(VaultKeyRefusal::Gone)));
            assert_eq!(state.keys().len(), 0);
        }
    }

    /// Invariant: A key worked out for the session before it answered a move does not join it after: a vault's key and the key of a passphrase are each refused as moving when their job ends, and a vault's key asked for after the move is refused with no job.
    /// Regression: The move was looked for only when the key was asked for, so a job out at the move put a key into the session the lock was about to drop.
    /// Owner: app
    #[test]
    fn a_key_worked_out_before_a_move_does_not_join_after_it() {
        use faraday_bip::keys::Network;
        let (store, vault) = vault_with(None);
        let at = place(&store, vault);
        let view = view_with(store);
        let cx = view.ctx();
        let moves = |state: &mut State| {
            let fx = follow(state, &cx, 8, Network::Testnet);
            assert!(follow_answer(&fx).is_ok(), "the session moves");
        };

        let mut state = started(&view);
        let mut fx = give(&mut state, &cx, 1, ask(vault, at, key_of("")));
        moves(&mut state);
        let (_, msg) = work(fx.jobs.remove(0));
        let mut late = seen(Session::update(&mut state, msg, &cx));
        assert!(matches!(answer(&mut late), Err(VaultKeyRefusal::Moving)));
        assert_eq!(state.keys().len(), 0);
        let mut asked = give(&mut state, &cx, 9, ask(vault, at, key_of("")));
        assert!(
            asked.jobs.is_empty(),
            "one asked after the move starts no job"
        );
        assert!(matches!(answer(&mut asked), Err(VaultKeyRefusal::Moving)));

        // The passphrase's key: the key it is made of was removed meanwhile, so the session moves.
        let mut state = started(&view);
        let loaded = add_words(&mut state, &cx, 1);
        let key = loaded_fingerprint(&state);
        let mut fx = give(
            &mut state,
            &cx,
            2,
            Change::WithPassphrase(session::WithPassphrase {
                key,
                passphrase: SecretText::of("TREZOR"),
                then: session::PassphraseThen::Add,
            }),
        );
        let _ = give(
            &mut state,
            &cx,
            3,
            Change::RemoveKey(session::RemoveKey(loaded)),
        );
        moves(&mut state);
        let (_, msg) = work(fx.jobs.remove(0));
        assert!(matches!(
            only_done(seen(Session::update(&mut state, msg, &cx))),
            session::Done::WithPassphrase(Err(Refusal::Moving))
        ));
        assert_eq!(state.keys().len(), 0);
    }

    /// Invariant: A lock that comes while a vault key is loading answers the load stopped, and the key the job works out afterwards is dropped: the session holds none.
    /// Regression: The late result of a load joins the keys after a lock, leaving a key in a session that was wiped.
    /// Owner: app
    #[test]
    fn a_lock_mid_load_leaves_no_key() {
        let (store, vault) = vault_with(None);
        let at = place(&store, vault);
        let fp = key_of("");
        let view = view_with(store);
        let cx = view.ctx();
        let mut state = started(&view);
        let mut fx = give(&mut state, &cx, 1, ask(vault, at, fp));
        let (_, msg) = work(fx.jobs.remove(0));
        let mut stop = seen(Session::notice(&mut state, &Notice::LockStopped, &cx));
        assert!(matches!(answer(&mut stop), Err(VaultKeyRefusal::Stopped)));
        let late = seen(Session::update(&mut state, msg, &cx));
        assert!(late.dones.is_empty());
        assert_eq!(state.keys().len(), 0);
    }
}

mod set_records {
    use super::*;
    use faraday_bip::keys::Fingerprint;
    use faraday_kernel::session::{RecordRefusal, RecordSet, SetMade};
    use faraday_keys::slip39_set::{GroupFacts, SetFacts};
    use faraday_vault::slip39::{Group, Slip39Facts};
    use faraday_vault::xor::XorFacts;

    fn record(
        state: &mut State,
        cx: &Ctx<'_>,
        n: u32,
        key: Fingerprint,
        made: SetMade,
    ) -> Result<(), RecordRefusal> {
        let mut fx = give(state, cx, n, Change::RecordSet(RecordSet { key, made }));
        match fx.dones.pop() {
            Some((i, Done::Session(session::Done::RecordSet(answer)))) if i == id(n) => answer,
            _ => panic!("the record was not answered"),
        }
    }

    fn held(state: &State) -> Fingerprint {
        state.keys().all().next().expect("a key").fingerprint
    }

    fn facts(identifier: u16) -> Slip39Facts {
        Slip39Facts {
            identifier,
            exponent: 0,
            threshold: 1,
            groups: vec![Group {
                threshold: 2,
                count: 3,
                made: 0b111,
            }],
        }
    }

    fn typed(identifier: u16) -> Box<SetFacts> {
        Box::new(SetFacts {
            identifier,
            extendable: false,
            iteration_exponent: 0,
            secret_len: 16,
            group_threshold: 1,
            group_count: 1,
            groups: vec![GroupFacts {
                index: 0,
                threshold: 2,
                members: vec![0, 1],
                quorum: true,
            }],
            recoverable: true,
        })
    }

    /// Invariant: A set Convert made and saved is recorded on the held key it was made of, as the key's Check or Convert page sees it; a second set of a kind, a key no longer held and facts the layout cannot hold are refused and record nothing.
    /// Regression: A saved set is recorded on no key, on a key that was not asked, over the set the key had, or a refusal still changes the record.
    /// Owner: app
    #[test]
    fn a_saved_set_is_recorded_on_its_key_and_refusals_record_nothing() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let _ = add_words(&mut state, &cx, 1);
        let fp = held(&state);
        let xor = XorFacts {
            parts: vec![[1; 4], [2; 4]],
        };
        assert_eq!(
            record(&mut state, &cx, 2, fp, SetMade::Xor(xor.clone())),
            Ok(())
        );
        assert_eq!(state.keys().all().next().unwrap().xor, Some(xor));
        let other = XorFacts {
            parts: vec![[3; 4], [4; 4]],
        };
        assert_eq!(
            record(&mut state, &cx, 3, fp, SetMade::Xor(other)),
            Err(RecordRefusal::Kept)
        );
        assert_eq!(
            record(
                &mut state,
                &cx,
                4,
                Fingerprint([9; 4]),
                SetMade::Slip39(facts(5))
            ),
            Err(RecordRefusal::NotHeld)
        );
        let mut unsound = facts(5);
        unsound.exponent = 99;
        assert_eq!(
            record(&mut state, &cx, 5, fp, SetMade::Slip39(unsound)),
            Err(RecordRefusal::Unsound)
        );
        assert!(state.keys().all().next().unwrap().slip39.is_none());
        assert_eq!(
            record(&mut state, &cx, 6, fp, SetMade::Slip39(facts(5))),
            Ok(())
        );
        assert_eq!(state.keys().all().next().unwrap().slip39, Some(facts(5)));
        assert_eq!(
            record(&mut state, &cx, 7, fp, SetMade::Slip39(facts(8))),
            Err(RecordRefusal::Kept)
        );
        assert_eq!(state.keys().all().next().unwrap().slip39, Some(facts(5)));
    }

    /// Invariant: A rotated SLIP-39 set replaces the record of the set it rotated, and is recorded nowhere when no held key records that set or the identifier did not change.
    /// Regression: A rotate leaves the old set recorded, replaces another key's set, or records a set that kept its identifier.
    /// Owner: app
    #[test]
    fn a_rotate_replaces_the_record_it_rotated() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let mut state = started(&view);
        let _ = add_words(&mut state, &cx, 1);
        let fp = held(&state);
        let rotated = |old, new| SetMade::Slip39Rotated {
            old: typed(old),
            new: facts(new),
        };
        assert_eq!(
            record(&mut state, &cx, 2, fp, rotated(5, 6)),
            Err(RecordRefusal::NotHeld)
        );
        assert_eq!(
            record(&mut state, &cx, 3, fp, SetMade::Slip39(facts(5))),
            Ok(())
        );
        assert_eq!(
            record(&mut state, &cx, 4, fp, rotated(5, 5)),
            Err(RecordRefusal::SameIdentifier)
        );
        assert_eq!(
            record(&mut state, &cx, 5, fp, rotated(7, 6)),
            Err(RecordRefusal::NotHeld)
        );
        // A set typed in with another member threshold is not the set recorded.
        let mut three = typed(5);
        three.groups[0].threshold = 3;
        let other = SetMade::Slip39Rotated {
            old: three,
            new: facts(6),
        };
        assert_eq!(
            record(&mut state, &cx, 7, fp, other),
            Err(RecordRefusal::NotHeld)
        );
        assert_eq!(record(&mut state, &cx, 6, fp, rotated(5, 6)), Ok(()));
        assert_eq!(state.keys().all().next().unwrap().slip39, Some(facts(6)));
    }
}

/// Invariant: Hex digits a scan read, in small letters or capitals, are plain text in Files, not marked as a secret and dropped at a lock as any text is, and the same digits a stick brought are a key's line, to be loaded or not.
/// Regression: A transaction id or a file's hash read by a scan was listed as a key with Load, and could not be kept as a note.
/// Owner: app
#[test]
fn scanned_hex_digits_are_text_and_no_key() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let small = "f4184fc596403b9d638783cf57adfe4c75c605f6356fbc91338530e9831e9e16";
    for txid in [small.to_owned(), small.to_uppercase()] {
        for (scanned, kind) in [
            (true, session::FileKind::Text),
            (false, session::FileKind::KeyLine),
        ] {
            let mut state = start(&mut Lockbox::empty(), &cx).0;
            let put = session::PutInbox {
                name: Text::of("scanned.txt"),
                bytes: faraday_port::bytes::Bytes::new(txid.as_bytes().to_vec()),
                scanned,
            };
            let _ = give(&mut state, &cx, 1, Change::PutInbox(put));
            let file = &state.inbox()[0];
            assert_eq!(file.kind, kind, "{txid}");
            assert_eq!(file.secret, !scanned, "{txid}");
            state.at_lock();
            assert!(state.inbox().is_empty());
        }
    }
}

/// A PSBT of the test vectors, read from its base64 and put in the Inbox: its handle.
fn psbt_in_inbox(state: &mut State, name: &str, text: &str) -> faraday_kernel::FileId {
    let c = faraday_app_test::test_compute();
    let Ok(psbt) = faraday_psbt::Psbt::parse_base64(c, text.trim()) else {
        panic!("the fixture does not read");
    };
    let bytes = faraday_port::bytes::Bytes::new(psbt.to_bytes());
    let mainnet = faraday_bip::keys::Network::Mainnet;
    state
        .files
        .put_inbox(c, mainnet, &Text::of(name), bytes, false)
        .file
}

/// Invariant: Each PSBT the session holds is one row of Waiting, fewest signatures first and a finished one's signatures counted, with Sign pressed on its own; a file waiting for the stick is a row of Home's band and not of a page's.
/// Regression: Two PSBTs drawn as one count, in the order they came, or without Sign, an Outbox file left out of Waiting, or a finished PSBT counted as unsigned and drawn first.
/// Owner: app
#[test]
fn each_waiting_psbt_is_a_row_with_sign_fewest_signatures_first() {
    use faraday_kernel::session::Read;
    let view = TestView::device()
        .with_selftest_passed()
        .with_display(1366, 768);
    let cx = view.ctx();
    let mut state = started(&view);
    let finished = psbt_in_inbox(
        &mut state,
        "finished.psbt",
        include_str!("../../../../tools/vectors/psbt/signer-core-final.psbt"),
    );
    let signed = psbt_in_inbox(
        &mut state,
        "signed.psbt",
        include_str!("../../../../tools/vectors/psbt/signer-core-signed.psbt"),
    );
    let bare = psbt_in_inbox(
        &mut state,
        "bare.psbt",
        include_str!("../../../../tools/vectors/psbt/demo-regtest.psbt"),
    );
    assert!(state.files.signatures_of(signed) > state.files.signatures_of(bare));
    let out = give(
        &mut state,
        &cx,
        1,
        put_change("note.txt", "for the stick", false),
    );
    assert!(matches!(only_done(out), session::Done::PutOutbox(Ok(_))));
    assert_eq!(state.outbox().len(), 1);
    let (signs, home_rows) = view.showing(|v, show| {
        let pane = <Session as faraday_present::Present>::present(&state, v, show);
        let pane = pane.into_pane();
        let signs: Vec<_> = pane
            .rows()
            .filter_map(|r| r.button.as_ref().map(|(_, o)| o.clone()))
            .collect();
        let home = pane.rows().filter(|r| r.home).count();
        (signs, home)
    });
    assert!(
        signs
            == [
                faraday_organisms::Offered::Yes(crate::Press::Sign(bare)),
                faraday_organisms::Offered::Yes(crate::Press::Sign(finished)),
                faraday_organisms::Offered::Yes(crate::Press::Sign(signed)),
            ]
    );
    assert_eq!(home_rows, 1, "the Outbox file is Home's alone");
    let hits = pane_hits(&state, &view);
    // The third row stands below the pane's first screen.
    for id in [bare, finished] {
        let press = crate::Press::Sign(id);
        assert!(pressing(&hits, &press) == Some(press));
    }
}

/// Invariant: A file said to be public is let into the Outbox only when a parse of the whole file says so: a SeedQR's picture, a seed after a PDF's or a sheet's header, a WIF after an EFI image's header, a private key after a PGP signature and raw seed bytes are refused as every public kind they could be said to be, while a node id's picture goes in, and a wallet's sheet goes in as the PDF the Outbox makes from its text, refused when the text holds a seed.
/// Regression: The Outbox checked a header alone for a picture, an EFI image, a PGP signature, an enrolment file and a wallet's files, so a SeedQR, a WIF or 32 raw seed bytes crossed a lock with no hold.
/// Owner: app
/// Over 0.1 s: the pictures are full codes, drawn and read back, and the sheet is made into its PDF.
#[test]
fn a_public_file_is_let_in_by_what_a_parse_of_it_reads_never_by_its_header() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    // The SeedQR of `PHRASE`: each word's index in four digits, "about" the fourth word.
    let digits = "0000".repeat(11) + "0003";
    let seedqr = code_picture(
        faraday_codec::qr::Payload::Numeric(digits.as_bytes()),
        "Seed",
    );
    let words24 = "abandon ".repeat(23) + "art";
    let with = |head: &[u8], tail: &str| {
        let mut b = head.to_vec();
        b.extend_from_slice(tail.as_bytes());
        b
    };
    let wif = "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn";
    let pgp = "-----BEGIN PGP SIGNATURE-----\n\niQ==\n=AAAA\n-----END PGP SIGNATURE-----\n\
               -----BEGIN PGP PRIVATE KEY BLOCK-----\n\nlQ==\n=AAAA\n-----END PGP PRIVATE KEY BLOCK-----\n";
    let refused: [(&str, Vec<u8>, &[PublicFile]); 6] = [
        (
            "seedqr.png",
            seedqr.expose().to_vec(),
            &[PublicFile::Picture, PublicFile::Wallet],
        ),
        ("boot.efi", with(b"MZ", wif), &[PublicFile::EfiImage]),
        ("key.asc", pgp.as_bytes().to_vec(), &[PublicFile::Gpg]),
        (
            "sheet.txt",
            with(b"faraday-sheet 1\n", &words24),
            &[PublicFile::Wallet, PublicFile::Sheet],
        ),
        (
            "sheet.pdf",
            with(b"%PDF-1.4\n", &words24),
            &[PublicFile::Wallet],
        ),
        ("db.esl", vec![7u8; 32], &[PublicFile::Enrolment]),
    ];
    let mut n = 1;
    for (name, bytes, kinds) in &refused {
        for kind in *kinds {
            let done = only_done(give(
                &mut state,
                &cx,
                n,
                Change::PutOutbox(session::PutOutbox {
                    name: Text::of(name),
                    bytes: faraday_port::bytes::Bytes::new(bytes.clone()),
                    admit: Admit::Public(*kind),
                }),
            ));
            n += 1;
            assert!(
                matches!(done, session::Done::PutOutbox(Err(Refusal::SecretNotHeld))),
                "{name} said to be {kind:?} was let in"
            );
        }
    }
    assert!(listed(&state).is_empty(), "nothing crafted went in");
    let sheet = String::from(
        "faraday-sheet 1\nkind: wallet\nname: Joint\nshape: 1 of 1\ndescriptor: \
         wpkh([73c5da0a/84'/0'/0']xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/0/*)\n",
    );
    let put = |name: &str, bytes: Vec<u8>, kind: PublicFile| {
        Change::PutOutbox(session::PutOutbox {
            name: Text::of(name),
            bytes: faraday_port::bytes::Bytes::new(bytes),
            admit: Admit::Public(kind),
        })
    };
    let done = only_done(give(
        &mut state,
        &cx,
        n,
        put(
            "joint-backup.pdf",
            sheet.clone().into_bytes(),
            PublicFile::Sheet,
        ),
    ));
    assert!(
        matches!(done, session::Done::PutOutbox(Ok(_))),
        "the clean sheet went in"
    );
    let done = only_done(give(
        &mut state,
        &cx,
        n + 1,
        put(
            "node.png",
            code_picture(
                faraday_codec::qr::Payload::Bytes(NODE_ID.as_bytes()),
                "Node",
            )
            .expose()
            .to_vec(),
            PublicFile::Picture,
        ),
    ));
    assert!(
        matches!(done, session::Done::PutOutbox(Ok(_))),
        "the node id's picture went in"
    );
    let done = only_done(give(
        &mut state,
        &cx,
        n + 2,
        put(
            "seed-backup.pdf",
            format!("{sheet}note: {words24}\n").into_bytes(),
            PublicFile::Sheet,
        ),
    ));
    assert!(
        matches!(done, session::Done::PutOutbox(Err(Refusal::SecretNotHeld))),
        "a sheet holding a seed was made into a PDF"
    );
    let out = state.outbox();
    assert_eq!(
        out.iter()
            .map(|f| (f.name.as_str(), f.kind, f.secret))
            .collect::<Vec<_>>(),
        [
            ("joint-backup.pdf", FileKind::Pdf, false),
            ("node.png", FileKind::Other, false),
        ],
        "the sheet waits as its PDF and the picture as it is, neither held"
    );
}

/// The headlines of the rows the pane draws marked Just scanned, for a landing of `what`.
fn scanned_rows(state: &State, view: &TestView, what: Option<session::Landed>) -> Vec<String> {
    view.showing(|v, show| {
        let landing = what.map(|what| session::Landing { what, serial: 1 });
        let pane =
            crate::present_with(state, v, show, None, landing, &Default::default()).into_pane();
        pane.rows()
            .filter(|r| r.scanned.is_some())
            .map(|r| r.head.as_str().to_string())
            .collect()
    })
}

/// Invariant: A landing names one row of the session pane, a key by its fingerprint or a wallet by its handle, and only that row is marked Just scanned, with that text at its end; a landing of a key or wallet the session does not hold, and no landing, mark none.
/// Regression: The mark was never filled, or marked every row of a kind, or a row by something other than the fingerprint or handle the landing names.
/// Owner: app
#[test]
fn a_landing_marks_the_one_row_it_names() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    add_words(&mut state, &cx, 1);
    let policy = own_wallet(&state);
    let wallet = wallet_answer(add_wallet(&mut state, &cx, 2, policy)).expect("the wallet is held");
    let fp = state
        .store
        .infos()
        .next()
        .map(|(_, k)| k.fingerprint)
        .expect("a key is held");
    let key_head = faraday_organisms::fp_text(fp.0).as_str().to_string();
    assert_eq!(
        scanned_rows(&state, &view, Some(session::Landed::Key(fp))),
        vec![key_head]
    );
    assert_eq!(
        scanned_rows(&state, &view, Some(session::Landed::Wallet(wallet))).len(),
        1
    );
    let other = faraday_bip::keys::Fingerprint([1, 2, 3, 4]);
    assert!(scanned_rows(&state, &view, Some(session::Landed::Key(other))).is_empty());
    assert!(scanned_rows(&state, &view, None).is_empty());
    view.showing(|v, show| {
        let landing = session::Landing {
            what: session::Landed::Key(fp),
            serial: 1,
        };
        let pane = crate::present_with(&state, v, show, None, Some(landing), &Default::default())
            .into_pane();
        let row = pane.rows().find(|r| r.scanned.is_some()).expect("a row");
        assert_eq!(
            row.trailing.as_str(),
            faraday_strings::EN.session_mark_just_scanned
        );
    });
}

/// Invariant: On the Pi's panel and a phone, where Home draws the compact box, the row of a key no wallet uses that a landing names is marked Just scanned in the box, and the box marks none for a landing of a key it does not list.
/// Regression: The compact box's rows were built apart from the pane's and carried no mark, so on those windows a scan landed on a Home that showed nothing new.
/// Owner: app
#[test]
fn the_compact_box_marks_the_row_a_landing_names() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_display(480, 640)
        .with_dpi(286);
    let cx = view.ctx();
    let mut state = started(&view);
    add_words(&mut state, &cx, 1);
    let fp = state
        .store
        .infos()
        .next()
        .map(|(_, k)| k.fingerprint)
        .expect("a key is held");
    let drawn = |what: session::Landed| {
        view.showing(|v, show| {
            let landing = session::Landing { what, serial: 1 };
            let pane =
                crate::present_with(&state, v, show, None, Some(landing), &Default::default())
                    .into_pane();
            faraday_app_test::texts_of((480, 640), |ui| {
                faraday_organisms::session_pane::draw_compact(&pane, ui, (0.0, 0.0, 400.0), None);
            })
        })
    };
    let texts = drawn(session::Landed::Key(fp));
    let at = texts
        .iter()
        .position(|t| t == faraday_strings::EN.session_mark_just_scanned)
        .expect("the key's row is marked");
    assert_eq!(texts[at + 1], faraday_organisms::fp_text(fp.0).as_str());
    let other = faraday_bip::keys::Fingerprint([1, 2, 3, 4]);
    assert!(
        !drawn(session::Landed::Key(other))
            .iter()
            .any(|t| t == faraday_strings::EN.session_mark_just_scanned)
    );
}

/// Invariant: In the pane's band a flow in progress that a job above already stands for is not listed again: a spend while a PSBT waits, making a wallet while a key's backup is not finished; any other flow is, and the small panel's box lists every one.
/// Regression: One spend stood twice in Waiting, with Sign and with Resume, or a flow left was listed nowhere.
/// Owner: app
#[test]
fn a_flow_a_job_stands_for_is_not_listed_again() {
    use faraday_kernel::session::{Going, Jobs, Resuming, Tab};
    let small = TestView::device()
        .with_selftest_passed()
        .with_display(480, 640)
        .with_dpi(286);
    let cx = small.ctx();
    let mut state = started(&small);
    let all = [Going::Spend, Going::Create, Going::Message];
    let jobs = Jobs {
        progress: all
            .iter()
            .map(|going| Resuming {
                going: *going,
                tab: Tab::Wallets,
                name: None,
            })
            .collect(),
        ..Jobs::default()
    };
    let wide = TestView::device()
        .with_selftest_passed()
        .with_display(1366, 768);
    let going = |press: &crate::Press| match press {
        crate::Press::Resume(going) => Some(*going),
        _ => None,
    };
    let band = |state: &State| {
        wide.showing(|v, show| {
            let pane = crate::present_with(state, v, show, None, None, &jobs).into_pane();
            pane.rows()
                .filter_map(|r| going(&r.press))
                .collect::<Vec<_>>()
        })
    };
    let in_box = |state: &State| {
        small.showing(|v, show| {
            let pane = crate::present_with(state, v, show, None, None, &jobs).into_pane();
            let hits = faraday_app_test::hits_of((480, 640), |ui| {
                let at = (0.0, 0.0, 400.0);
                faraday_organisms::session_pane::draw_compact(&pane, ui, at, None);
            });
            all.map(|g| hits.iter().any(|h| going(&h.press) == Some(g)))
        })
    };
    assert_eq!(band(&state), all);
    let key = add_words(&mut state, &cx, 1);
    let _ = give(&mut state, &cx, 2, Change::Hold(session::Hold(key)));
    let demo = include_str!("../../../../tools/vectors/psbt/demo-regtest.psbt");
    let _ = psbt_in_inbox(&mut state, "spend.psbt", demo);
    assert_eq!(band(&state), [Going::Message]);
    assert_eq!(in_box(&state), [true; 3]);
}
