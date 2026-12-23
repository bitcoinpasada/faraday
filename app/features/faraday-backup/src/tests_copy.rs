//! The copy item's body, by what a person copying a seed by hand would notice: the seed shown
//! behind the device check and gone once the item is left or the device locks, and Check my copy
//! typed back, naming the first word that differs and marking the item done on a match.

use faraday_app_test::TestView;
use faraday_kernel::{AtLock, Ctx, FlowMsg};
use faraday_plan::Item;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_present::FlowPress;
use faraday_strings::EN;

use crate::board::{BoardPress, Thing, Zone};
use crate::tests::{Pressing, Run, drawn, held, on, press_bar, press_drawn};
use crate::{Out, Own, Press};

/// The test seed's word, twenty-four times over.
const WORD: &str = "bacon";

/// A backup of the test wallet with its checklist made, the templates' item passed by its own
/// Done, so the copy item is the card open.
fn on_the_copy(cx: &Ctx<'_>) -> Run {
    on_the_copy_with(cx, &[])
}

/// As [`on_the_copy`], the board's `presses` pressed on the plan first.
fn on_the_copy_with(cx: &Ctx<'_>, presses: &[BoardPress]) -> Run {
    let mut state = plan_with(cx, presses);
    let _ = press_drawn(&mut state, cx, false, Pressing::continue_hit());
    let _ = press_drawn(&mut state, cx, false, own(Press::Open(Item::Templates)));
    let _ = press_drawn(&mut state, cx, false, Pressing::continue_hit());
    assert_eq!(state.inner().open_copy(), Some(crate::copy::Of::Words(0)));
    state
}

/// A backup of the test wallet on its plan, the board's `presses` pressed.
fn plan_with(cx: &Ctx<'_>, presses: &[BoardPress]) -> Run {
    use faraday_kernel::Feature;
    let (mut state, _) =
        <crate::BackUp as Feature>::start(&mut faraday_kernel::Carried::empty(), cx);
    let begin = FlowMsg::Own(Own::Begin {
        wallet: faraday_kernel::WalletId::minted(0),
        from: crate::From::Wallet,
    });
    let _ = <crate::BackUp as Feature>::update(&mut state, begin, cx);
    for p in presses {
        let _ = press_drawn(&mut state, cx, false, board(*p));
    }
    state
}

fn own(p: Press) -> Pressing {
    FlowPress::Own(p)
}

fn board(p: BoardPress) -> Pressing {
    own(Press::Board(Box::new(p)))
}

/// The plan's presses that copy the test seed as words and as a SeedQR at its one place.
const WITH_SEEDQR: [BoardPress; 2] = [
    BoardPress::Customize,
    BoardPress::Form(Zone::Paper(0), Thing::Seed(0), 1),
];

/// Whether the page draws the SeedQR's grid to copy by hand.
fn grid_drawn(state: &Run, cx: &Ctx<'_>) -> bool {
    drawn(state, cx, false)
        .1
        .contains(&own(Press::CopyRows(true)))
}

/// Whether the page draws the seed's word.
fn seed_drawn(state: &Run, cx: &Ctx<'_>) -> bool {
    drawn(state, cx, false).0.iter().any(|t| t == WORD)
}

/// The device check's answer to `gate`, as the wallets area routes it to the backup.
pub(crate) fn answer(state: &mut Run, cx: &Ctx<'_>, gate: faraday_kernel::Gate) {
    let answer = faraday_kernel::reveal::Answer::cleared(gate);
    let _ = faraday_kernel::route::<crate::BackUp>(state, FlowMsg::Own(Own::Revealed(answer)), cx);
}

/// `p` (Show the seed, Show the passphrase or Show the SeedQR) pressed, and the device check's
/// answer to its ask.
fn show_by(state: &mut Run, cx: &Ctx<'_>, p: Press) {
    let fx = press_drawn(state, cx, false, own(p));
    let gate = match fx.outs.as_slice() {
        [Out::Reveal(gate)] => *gate,
        _ => panic!("Show asks the device check"),
    };
    answer(state, cx, gate);
}

/// Show the seed pressed, and the device check's answer to it.
fn show(state: &mut Run, cx: &Ctx<'_>) {
    show_by(state, cx, Press::CopyShow);
}

/// One key typed into the check, from the computer's keyboard.
fn key(state: &mut Run, cx: &Ctx<'_>, key: Key) {
    let _ = press_bar(
        state,
        cx,
        own(Press::CopyKey(Typed {
            key,
            by: KeyBy::Hardware,
        })),
    );
}

fn typed(state: &mut Run, cx: &Ctx<'_>, text: &str) {
    for ch in text.chars() {
        key(state, cx, Key::Char(ch));
    }
}

/// Invariant: The copy item's seed is masked until the device check answers Show the seed's own ask (no other answer opens it), and is gone when the item is left by Back, at Hide the seed, at the idle warning's Hide and at a lock.
/// Regression: The seed was drawn at the press with no device check, opened on another ask's answer, or stayed in the backup's state after its item was closed, the idle warning or the device locked.
/// Owner: app
#[test]
fn the_seed_shows_after_the_device_check_and_goes_when_the_item_is_left_or_locked() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = on_the_copy(&cx);
    let fx = press_drawn(&mut state, &cx, false, own(Press::CopyShow));
    let [Out::Reveal(gate)] = fx.outs.as_slice() else {
        panic!("Show the seed asks the device check");
    };
    let gate = *gate;
    assert!(
        !seed_drawn(&state, &cx),
        "nothing shows before the check clears it"
    );
    let (texts, _) = drawn(&state, &cx, false);
    assert!(
        texts.iter().any(|t| t.contains('\u{2022}')),
        "the words are masked while shut: {texts:?}"
    );
    // The codex32 item's part's answer, or another gate's, opens nothing.
    answer(&mut state, &cx, faraday_kernel::Gate::app(gate.get() | 1));
    answer(
        &mut state,
        &cx,
        faraday_kernel::Gate::app(gate.get().wrapping_add(8)),
    );
    assert!(
        !seed_drawn(&state, &cx),
        "only the ask's own answer opens it"
    );
    answer(&mut state, &cx, gate);
    assert!(seed_drawn(&state, &cx), "the cleared press shows the seed");
    assert!(
        AtLock::holds(&state).typed,
        "the seed on show is a secret held"
    );

    // Hide the seed: the same button.
    let _ = press_drawn(&mut state, &cx, false, own(Press::CopyShow));
    assert!(!seed_drawn(&state, &cx), "Hide the seed hides it");
    assert!(!AtLock::holds(&state).typed, "and keeps nothing of it");

    // Back leaves the item: open again, nothing is on show.
    show(&mut state, &cx);
    assert!(seed_drawn(&state, &cx));
    let _ = press_bar(&mut state, &cx, FlowPress::Back);
    assert!(
        !AtLock::holds(&state).typed,
        "leaving the item drops the seed"
    );
    let _ = press_drawn(&mut state, &cx, false, own(Press::Open(Item::Copy(0))));
    assert!(
        !seed_drawn(&state, &cx),
        "the item opens again with the seed hidden"
    );

    // The idle warning's Hide.
    show(&mut state, &cx);
    assert!(seed_drawn(&state, &cx));
    AtLock::hide(&mut state);
    assert!(!seed_drawn(&state, &cx), "the idle warning hides the seed");
    assert!(!AtLock::holds(&state).typed, "and keeps nothing of it");

    // A lock.
    show(&mut state, &cx);
    assert!(seed_drawn(&state, &cx));
    AtLock::at_lock(&mut state);
    assert!(!AtLock::holds(&state).typed, "a lock drops the seed");
}

/// Invariant: A lock while Show the seed waits for the device check drops the ask: its answer, coming after the lock, shows nothing and leaves nothing held.
/// Regression: The device check's answer to an ask made before a lock opened the seed after it.
/// Owner: app
#[test]
fn an_answer_after_a_lock_shows_nothing() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = on_the_copy(&cx);
    let fx = press_drawn(&mut state, &cx, false, own(Press::CopyShow));
    let [Out::Reveal(gate)] = fx.outs.as_slice() else {
        panic!("Show the seed asks the device check");
    };
    let gate = *gate;
    AtLock::at_lock(&mut state);
    answer(&mut state, &cx, gate);
    assert!(
        !AtLock::holds(&state).typed,
        "nothing is held after the lock"
    );
    assert!(!seed_drawn(&state, &cx), "the late answer shows nothing");
}

/// Invariant: Check my copy hides the seed and takes the words typed back; a copy that differs names the first word that differs and leaves the item to do, and the matching copy, its last word taken by Enter, marks the item done.
/// Regression: The copy item had no check, so Continue could not pass it, or a copy was marked done without its words being compared with the seed.
/// Owner: app
#[test]
fn check_my_copy_names_the_word_that_differs_and_a_match_marks_the_item_done() {
    check_my_copy(TestView::device());
}

/// Invariant: In Faraday Demo, Check my copy names the first word that differs and the matching copy marks the item done, as on the device.
/// Regression: The copy check was wired for the device's view alone, so Demo's copy item could not be passed.
/// Owner: app
#[test]
fn check_my_copy_works_the_same_in_demo() {
    check_my_copy(TestView::demo());
}

fn check_my_copy(view: TestView) {
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = on_the_copy(&cx);
    show(&mut state, &cx);
    assert!(seed_drawn(&state, &cx));
    // The foot is Check my copy, the item's next action.
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.item_action_check_my));
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    assert!(!seed_drawn(&state, &cx), "the check hides the seed");

    let wrong = format!("{} about ", [WORD; 23].join(" "));
    typed(&mut state, &cx, &wrong);
    let (texts, _) = drawn(&state, &cx, false);
    assert!(
        texts.iter().any(|t| t == "Word 24 differs from the seed"),
        "the first word that differs is named: {texts:?}"
    );
    assert!(
        !state.inner().rows()[1].done,
        "a copy that differs is not done"
    );

    // The words before it stay: the last is typed again and taken by Enter.
    typed(&mut state, &cx, WORD);
    key(&mut state, &cx, Key::Enter);
    assert!(
        state.inner().rows()[1].done,
        "the matching copy marks the item done"
    );
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.copy_check_your_copy));
    assert!(
        !AtLock::holds(&state).typed,
        "nothing typed is kept after the match"
    );
}

/// Invariant: Check my copy, where the seed's words are typed back, carries the caution against a real one once on an online product, and not on the device.
/// Regression: The line was drawn under no field that takes a secret (main 24a4901f7).
/// Owner: app
#[test]
fn check_my_copy_cautions_on_an_online_product_alone() {
    for (view, times) in [(TestView::demo(), 1), (TestView::device(), 0)] {
        let held = held("Spending", true, 0);
        let cx = on(&view, &held);
        let mut state = on_the_copy(&cx);
        show(&mut state, &cx);
        let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
        let (texts, _) = drawn(&state, &cx, false);
        assert_eq!(
            texts.join(" ").matches(EN.never_real_seed).count(),
            times,
            "{texts:?}"
        );
    }
}

/// Invariant: Where the plan copies the seed as a SeedQR, the copy item offers Standard and Compact SeedQR and draws the grid to copy only once the device check answers Show the SeedQR, masked till then; Hide the SeedQR, leaving the item and a lock each take the grid away.
/// Regression: The SeedQR, which is the seed, was drawn before the device check, or stayed in the backup's state after it was hidden, the item left or the device locked.
/// Owner: app
#[test]
fn the_seedqr_grid_shows_after_the_device_check_and_goes_when_hidden_left_or_locked() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = on_the_copy_with(&cx, &WITH_SEEDQR);
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.backup_compact_seedqr));
    assert!(!grid_drawn(&state, &cx), "no grid before the device check");
    let fx = press_drawn(&mut state, &cx, false, own(Press::CopySeedQr));
    let [Out::Reveal(gate)] = fx.outs.as_slice() else {
        panic!("Show the SeedQR asks the device check");
    };
    let gate = *gate;
    assert!(!grid_drawn(&state, &cx), "nothing shows before the answer");
    answer(&mut state, &cx, gate);
    assert!(grid_drawn(&state, &cx), "the answered press draws the grid");
    assert!(
        !seed_drawn(&state, &cx),
        "Show the SeedQR shows the code alone, not the words"
    );
    // Compact makes the code again; still drawn.
    let _ = press_drawn(&mut state, &cx, false, own(Press::CopyCompact(true)));
    assert!(grid_drawn(&state, &cx));

    // Hide the SeedQR: the same button.
    let _ = press_drawn(&mut state, &cx, false, own(Press::CopySeedQr));
    assert!(
        !grid_drawn(&state, &cx),
        "Hide the SeedQR takes the grid away"
    );
    assert!(!AtLock::holds(&state).typed, "and keeps nothing of it");

    // Back leaves the item.
    show_by(&mut state, &cx, Press::CopySeedQr);
    assert!(grid_drawn(&state, &cx));
    let _ = press_bar(&mut state, &cx, FlowPress::Back);
    assert!(
        !AtLock::holds(&state).typed,
        "leaving the item drops the grid"
    );
    let _ = press_drawn(&mut state, &cx, false, own(Press::Open(Item::Copy(0))));
    assert!(!grid_drawn(&state, &cx));

    // A lock.
    show_by(&mut state, &cx, Press::CopySeedQr);
    assert!(grid_drawn(&state, &cx));
    AtLock::at_lock(&mut state);
    assert!(!AtLock::holds(&state).typed, "a lock drops the grid");
}

/// The test seed's words as a Standard SeedQR reads them: four digits a word.
fn seedqr_digits(word: &str) -> String {
    let n = faraday_bip::bip39::Language::English
        .index_of(word)
        .expect("an English word");
    format!("{n:04}").repeat(24)
}

/// A scan of the drawn SeedQR, read as the camera gives it, routed as the composite routes it.
fn scanned(state: &mut Run, cx: &Ctx<'_>, digits: &str) {
    let fx = press_drawn(state, cx, false, own(Press::CopyScan));
    assert!(
        matches!(fx.outs.as_slice(), [Out::Scan(_)]),
        "Scan my copy opens the camera"
    );
    let text = faraday_text::secret::SecretText::of(digits);
    let _ =
        faraday_kernel::route::<crate::BackUp>(state, FlowMsg::Own(Own::StringScanned(text)), cx);
}

/// A scan of the drawn SeedQR whose code is no text, its bytes as the camera gives them, routed
/// as the wallets area routes a binary code to the backup.
fn scanned_code(state: &mut Run, cx: &Ctx<'_>, bytes: Vec<u8>) {
    let fx = press_drawn(state, cx, false, own(Press::CopyScan));
    assert!(
        matches!(fx.outs.as_slice(), [Out::Scan(_)]),
        "Scan my copy opens the camera"
    );
    let code = faraday_port::bytes::Bytes::new(bytes);
    let _ = faraday_kernel::route::<crate::BackUp>(state, FlowMsg::Own(Own::CodeScanned(code)), cx);
}

/// The bytes of a hex string.
fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|k| u8::from_str_radix(&s[k..k + 2], 16).expect("hex"))
        .collect()
}

/// The test seed's Compact SeedQR: the 256 bits of entropy of "bacon" twenty-four times (BIP-39
/// word 138, eleven bits a word, the checksum's last byte dropped), worked out from the BIP-39
/// word list outside Faraday. No UTF-8, so the scan gives it up as a code, not text.
const BACON_COMPACT: &str = "1142284508a1142284508a1142284508a1142284508a1142284508a114228450";

/// The Compact SeedQR of "zebra" twenty-four times (word 2047), another seed's.
const ZEBRA_COMPACT: &str = "ff9ff3fe7fcff9ff3fe7fcff9ff3fe7fcff9ff3fe7fcff9ff3fe7fcff9ff3fe7";

/// Invariant: A drawn Compact SeedQR, whose code is no text, is checked by Scan my copy as a Standard one is: another seed's is said to be another seed's, names no word and counts as a scan without a match, and the seed's own matches.
/// Regression: The Compact SeedQR's bytes reached the backup as lossy text or not at all, so a correctly drawn Compact SeedQR never matched and the item could only be passed by Keep the words only; or another seed's SeedQR was said to be this one with its first word wrong (main e09382590).
/// Owner: app
#[test]
fn a_compact_seedqr_copy_matches_its_scan() {
    let view = TestView::device().with_cameras(vec![camera()]);
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = on_the_copy_with(&cx, &WITH_SEEDQR);
    let _ = press_drawn(&mut state, &cx, false, own(Press::CopyCompact(true)));
    scanned_code(&mut state, &cx, hex(ZEBRA_COMPACT));
    let (texts, _) = drawn(&state, &cx, false);
    assert!(
        texts.iter().any(|t| t == EN.read_another_seed)
            && !texts.iter().any(|t| t == "Word 1 differs from the seed"),
        "{texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "1 scans without a match"),
        "{texts:?}"
    );
    scanned_code(&mut state, &cx, hex(BACON_COMPACT));
    let (_, hits) = drawn(&state, &cx, false);
    assert!(
        !hits.contains(&own(Press::CopyScan)),
        "the Compact SeedQR matched: its scan is not asked again"
    );
    // The words typed back too: both forms matched, the item is done.
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    typed(&mut state, &cx, &[WORD; 24].join(" "));
    key(&mut state, &cx, Key::Enter);
    assert!(state.inner().rows()[1].done);
}

/// Invariant: A copy item done is done by what the current plan asks: once Change the plan adds a SeedQR copy of a seed whose words were checked, Copy seed by hand is to do again until the SeedQR's scan matches; before it, the words typed back are the whole check, with no scan asked though a camera is listed.
/// Regression: The copy item kept the done mark of the plan it was checked under, so a SeedQR added later was never scanned or checked; or Check my copy opened the camera for a seed kept as words alone (main e38cf0e17).
/// Owner: app
#[test]
fn a_seedqr_the_plan_adds_after_the_words_matched_is_still_to_check() {
    let view = TestView::device().with_cameras(vec![camera()]);
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = on_the_copy(&cx);
    assert!(!drawn(&state, &cx, false).1.contains(&own(Press::CopyScan)));
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    typed(&mut state, &cx, &[WORD; 24].join(" "));
    key(&mut state, &cx, Key::Enter);
    assert!(state.inner().rows()[1].done, "the words matched");

    // Change the plan: the seed's place keeps its SeedQR too; Make the checklist.
    let _ = press_bar(&mut state, &cx, FlowPress::Back);
    let _ = press_drawn(&mut state, &cx, false, own(Press::ChangePlan));
    for p in WITH_SEEDQR {
        let _ = press_drawn(&mut state, &cx, false, board(p));
    }
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    let row = state.inner().rows()[1].clone();
    assert_eq!(row.item, Item::Copy(0));
    assert!(!row.done, "the SeedQR the plan added is not checked yet");

    let _ = press_drawn(&mut state, &cx, false, own(Press::Open(Item::Copy(0))));
    scanned(&mut state, &cx, &seedqr_digits(WORD));
    assert!(
        state.inner().rows()[1].done,
        "its scan matched: every form is checked"
    );
}

/// The passphrase of the first test seed's key in [`with_passphrase`].
const PASS: &str = "copied on paper";

/// A two-key wallet (2 of 2) over the first test seed with the passphrase [`PASS`] and the second
/// with none, both loaded: the plan puts the passphrase on paper apart from its seed.
fn with_passphrase() -> crate::tests::Held {
    use faraday_bip::bitcoin::bip32::DerivationPath;
    use faraday_kernel::session::{WalletSource, WalletView};
    let c = faraday_app_test::test_compute();
    let mut keys = faraday_keys::Keys::on(faraday_bip::keys::Network::Testnet, true);
    let seeds = faraday_testkit::test_seeds();
    let fp0 = keys
        .add_words_with(c, seeds[0].words, PASS, seeds[0].name, None)
        .expect("a key");
    let fp1 = keys
        .add_words(c, seeds[1].words, seeds[1].name, None)
        .expect("a key");
    let path: DerivationPath = "m/48'/1'/0'/2'".parse().expect("a path");
    let x0 = keys.xpub_at(c, 0, &path).expect("an xpub");
    let x1 = keys.xpub_at(c, 1, &path).expect("an xpub");
    let descriptor = format!(
        "wsh(sortedmulti(2,[{fp0}/48h/1h/0h/2h]{x0}/<0;1>/*,[{fp1}/48h/1h/0h/2h]{x1}/<0;1>/*))"
    );
    let policy = faraday_bip::policy::WalletPolicy::parse_any(c, &descriptor).expect("a wallet");
    crate::tests::Held::of(
        keys,
        vec![WalletView {
            id: faraday_kernel::WalletId::minted(0),
            name: faraday_text::Text::of("Joint"),
            policy,
            source: WalletSource::Made,
            checked: true,
            network: faraday_bip::keys::Network::Testnet,
            ticks: Vec::new(),
        }],
    )
}

/// A backup of [`with_passphrase`]'s wallet, its first seed's words checked by drawn presses,
/// with its passphrase's item open.
fn on_the_passphrase(cx: &Ctx<'_>) -> Run {
    let mut state = on_the_copy(cx);
    let _ = press_drawn(&mut state, cx, false, Pressing::continue_hit());
    typed(&mut state, cx, &[WORD; 24].join(" "));
    key(&mut state, cx, Key::Enter);
    let _ = press_bar(&mut state, cx, FlowPress::Back);
    let _ = press_drawn(&mut state, cx, false, own(Press::Open(Item::Passphrase(0))));
    assert_eq!(
        state.inner().open_copy(),
        Some(crate::copy::Of::Passphrase(0))
    );
    state
}

/// Whether the page draws the passphrase.
fn pass_drawn(state: &Run, cx: &Ctx<'_>) -> bool {
    drawn(state, cx, false).0.iter().any(|t| t == PASS)
}

fn done(state: &Run, item: Item) -> bool {
    state
        .inner()
        .rows()
        .iter()
        .any(|r| r.item == item && r.done)
}

/// Invariant: The passphrase on paper shows only once the device check answers Show the passphrase, and goes at Back and at a lock; one typed back that differs is refused, wiped and leaves the item to do.
/// Regression: The passphrase was shown without the device check or kept after the item closed or the device locked, or a wrong passphrase marked the item done or stayed typed in the backup's state.
/// Owner: app
#[test]
fn the_passphrase_shows_after_the_device_check_and_a_wrong_one_is_refused() {
    let view = TestView::device();
    let held = with_passphrase();
    let cx = on(&view, &held);
    let mut state = on_the_passphrase(&cx);
    let fx = press_drawn(&mut state, &cx, false, own(Press::CopyShow));
    let [Out::Reveal(gate)] = fx.outs.as_slice() else {
        panic!("Show the passphrase asks the device check");
    };
    let gate = *gate;
    assert!(!pass_drawn(&state, &cx), "nothing shows before the answer");
    answer(&mut state, &cx, gate);
    assert!(pass_drawn(&state, &cx), "the answered press shows it");

    // Back leaves the item and drops it.
    let _ = press_bar(&mut state, &cx, FlowPress::Back);
    assert!(!AtLock::holds(&state).typed, "leaving the item drops it");
    let _ = press_drawn(
        &mut state,
        &cx,
        false,
        own(Press::Open(Item::Passphrase(0))),
    );
    assert!(!pass_drawn(&state, &cx));

    // A passphrase that differs, compared by Check my copy's Continue.
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    typed(&mut state, &cx, "copied on papers");
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    let (texts, _) = drawn(&state, &cx, false);
    assert!(
        texts.iter().any(|t| t == EN.copy_check_passphrase_differs),
        "{texts:?}"
    );
    assert!(
        !done(&state, Item::Passphrase(0)),
        "a wrong one is not done"
    );
    assert!(
        !AtLock::holds(&state).typed,
        "the wrong passphrase is wiped"
    );

    // A lock with it on show.
    show(&mut state, &cx);
    assert!(pass_drawn(&state, &cx));
    AtLock::at_lock(&mut state);
    assert!(!AtLock::holds(&state).typed, "a lock drops the passphrase");
}

/// Invariant: The passphrase typed back that matches marks its item done, compared by Check my copy's Continue and by Enter alike, and nothing typed is kept.
/// Regression: The passphrase's item could not be passed, or was passed by one of the two ways to compare only.
/// Owner: app
#[test]
fn the_passphrase_typed_back_marks_its_item_done_by_continue_or_enter() {
    let view = TestView::device();
    let held = with_passphrase();
    let cx = on(&view, &held);
    for by_enter in [false, true] {
        let mut state = on_the_passphrase(&cx);
        let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
        typed(&mut state, &cx, PASS);
        if by_enter {
            key(&mut state, &cx, Key::Enter);
        } else {
            let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
        }
        assert!(
            done(&state, Item::Passphrase(0)),
            "the matching passphrase marks the item done (Enter: {by_enter})"
        );
        assert!(!AtLock::holds(&state).typed, "nothing typed is kept");
    }
}

/// Invariant: When a key that arrives puts an undone copy item before the open one, the open item closes and the seed it showed leaves the backup's state.
/// Regression: The copy item closed by a key's arrival kept its seed on show in the backup's state, out of sight, until a lock.
/// Owner: app
#[test]
fn a_copy_item_a_new_key_closes_keeps_nothing_of_its_seed() {
    use faraday_kernel::Feature;
    use faraday_kernel::{Notice, session, shared};
    let view = TestView::device();
    let mut held = held("Savings", true, 0);
    // The first seed's key goes; the second's copy item is opened and its seed shown.
    let mut state = {
        let cx = on(&view, &held);
        let mut state = on_the_copy(&cx);
        let _ = press_bar(&mut state, &cx, FlowPress::Back);
        state
    };
    let first = faraday_testkit::test_seeds()[0];
    held.keys_mut().remove(0);
    {
        let cx = on(&view, &held);
        let gone =
            shared::Changed::Session(session::Changed::KeyGone(faraday_kernel::KeyId::minted(0)));
        let _ = <crate::BackUp as Feature>::notice(&mut state, &Notice::Shared(&gone), &cx);
        assert!(!state.inner().rows().iter().any(|r| r.item == Item::Copy(0)));
        let _ = press_drawn(&mut state, &cx, false, own(Press::Open(Item::Copy(1))));
        show(&mut state, &cx);
        assert!(drawn(&state, &cx, false).0.iter().any(|t| t == "zebra"));
        assert!(AtLock::holds(&state).typed);
    }
    // The first seed's key arrives again: its copy item comes before the open one.
    assert!(
        held.keys_mut()
            .add_words(
                faraday_app_test::test_compute(),
                first.words,
                first.name,
                None
            )
            .is_ok()
    );
    let cx = on(&view, &held);
    let came =
        shared::Changed::Session(session::Changed::KeyCame(faraday_kernel::KeyId::minted(0)));
    let _ = <crate::BackUp as Feature>::notice(&mut state, &Notice::Shared(&came), &cx);
    assert!(state.inner().rows().iter().any(|r| r.item == Item::Copy(0)));
    assert_eq!(state.inner().open_copy(), None, "the open item closed");
    assert!(
        !AtLock::holds(&state).typed,
        "nothing of the second seed is kept"
    );
}

/// Invariant: With a camera listed, a SeedQR copy is checked by Scan my copy: a scan whose words are no seed names the first word that differs and counts the scans without a match, and the item is done only once the typed words and the scan have both matched.
/// Regression: A seed copied as words and a SeedQR was marked done on its typed words alone, with the drawn SeedQR never checked.
/// Owner: app
#[test]
fn a_seedqr_copy_is_done_only_once_its_scan_matches_too() {
    let view = TestView::device().with_cameras(vec![camera()]);
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = on_the_copy_with(&cx, &WITH_SEEDQR);
    scanned(&mut state, &cx, &seedqr_digits("abandon"));
    let (texts, _) = drawn(&state, &cx, false);
    assert!(
        texts.iter().any(|t| t == "Word 1 differs from the seed"),
        "{texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "1 scans without a match"),
        "{texts:?}"
    );
    // The words typed back match, but the SeedQR is not checked yet.
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    typed(&mut state, &cx, &[WORD; 24].join(" "));
    key(&mut state, &cx, Key::Enter);
    assert!(
        !state.inner().rows()[1].done,
        "the SeedQR copy is still to check"
    );
    scanned(&mut state, &cx, &seedqr_digits(WORD));
    assert!(
        state.inner().rows()[1].done,
        "both forms matched: the item is done"
    );
    let (_, hits) = drawn(&state, &cx, false);
    assert!(
        !hits.contains(&own(Press::CopyScan)),
        "a matched scan is not offered again"
    );
}

/// Invariant: The backup says a key's copy is checked (what lets Remove every key take the key at one press) only once every form the plan copies it in has matched: not with the copy shown, its check open, the words typed back wrong, or the words right while the plan's SeedQR is not scanned, and never of another key.
/// Regression: A key was said to have its copy checked as soon as its backup was opened or its words matched with the SeedQR still unread, so Remove every key took the last copy of it without asking.
/// Owner: app
#[test]
fn a_key_is_said_to_have_its_copy_checked_only_once_every_form_matched() {
    let view = TestView::device().with_cameras(vec![camera()]);
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let fps: Vec<_> = held.keys_ref().all().map(|k| k.fingerprint).collect();
    let said = |state: &Run| {
        let mut said = faraday_kernel::shared::Backups::none();
        AtLock::backups(state, &mut said);
        fps.iter().map(|fp| said.copied(*fp)).collect::<Vec<_>>()
    };
    let mut state = on_the_copy_with(&cx, &WITH_SEEDQR);
    assert_eq!(said(&state), [false; 3], "the item is open");
    show(&mut state, &cx);
    assert_eq!(said(&state), [false; 3], "the seed is shown");
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    let wrong = format!("{} about ", [WORD; 23].join(" "));
    typed(&mut state, &cx, &wrong);
    key(&mut state, &cx, Key::Enter);
    assert_eq!(said(&state), [false; 3], "the words typed back differ");
    typed(&mut state, &cx, WORD);
    key(&mut state, &cx, Key::Enter);
    assert!(state.inner().marks().typed.contains(&0));
    assert_eq!(said(&state), [false; 3], "the SeedQR is not scanned");
    scanned(&mut state, &cx, &seedqr_digits("abandon"));
    assert_eq!(said(&state), [false; 3], "another seed's SeedQR");
    scanned(&mut state, &cx, &seedqr_digits(WORD));
    assert_eq!(said(&state), [true, false, false]);
}

/// The seeds of `held`'s keys said to have their copy checked, in the keys' order.
fn said_checked(state: &Run, held: &crate::tests::Held) -> Vec<bool> {
    let mut said = faraday_kernel::shared::Backups::none();
    AtLock::backups(state, &mut said);
    let fps = held.keys_ref().all().map(|k| k.fingerprint);
    fps.map(|fp| said.copied(fp)).collect()
}

/// Invariant: A key with a passphrase is said to have its copy checked only once its words and its passphrase have both been typed back right; its words alone, or a passphrase that differs, leave it unchecked.
/// Regression: The words alone counted, so Remove every key took, unasked, a key whose passphrase was written down wrong or not at all, and the words left opened an empty wallet.
/// Owner: app
#[test]
fn a_key_with_a_passphrase_is_checked_only_once_the_passphrase_is_too() {
    let view = TestView::device();
    let held = with_passphrase();
    let cx = on(&view, &held);
    let mut state = on_the_passphrase(&cx);
    assert!(done(&state, Item::Copy(0)), "the words are checked");
    assert_eq!(said_checked(&state, &held), [false; 2], "the words alone");
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    typed(&mut state, &cx, "copied on papers");
    key(&mut state, &cx, Key::Enter);
    assert_eq!(
        said_checked(&state, &held),
        [false; 2],
        "another passphrase"
    );
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    typed(&mut state, &cx, PASS);
    key(&mut state, &cx, Key::Enter);
    assert_eq!(said_checked(&state, &held), [true, false]);
}

/// Invariant: A key whose passphrase the plan keeps in a vault and not on paper has no line to check it on, so its words typed back leave it unchecked.
/// Regression: A plan with no passphrase line read as one with nothing left to check, so the key went at one press with its passphrase never checked.
/// Owner: app
#[test]
fn a_passphrase_with_no_line_to_check_it_on_leaves_the_key_unchecked() {
    use crate::board::Chip;
    let view = TestView::device();
    let held = with_passphrase();
    let cx = on(&view, &held);
    let vault = Zone::Vault(0, 0, 0);
    let mut presses = vec![
        BoardPress::Plan(crate::board::Ready::PaperAndVault),
        BoardPress::Customize,
        BoardPress::Menu(Chip::List(Thing::Pass(0))),
        BoardPress::MenuTo(vault),
    ];
    let planned = plan_with(&cx, &presses);
    let (_, hits) = drawn(&planned, &cx, false);
    let off = (0..4)
        .map(|p| BoardPress::Off(Zone::Paper(p), Thing::Pass(0)))
        .filter(|p| hits.contains(&board(*p)));
    presses.extend(off);
    let mut state = on_the_copy_with(&cx, &presses);
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    typed(&mut state, &cx, &[WORD; 24].join(" "));
    key(&mut state, &cx, Key::Enter);
    assert!(done(&state, Item::Copy(0)), "the words are checked");
    let rows = state.inner().rows();
    assert!(!rows.iter().any(|r| r.item == Item::Passphrase(0)));
    assert_eq!(said_checked(&state, &held), [false; 2]);
}

/// Invariant: Keep the words only on a SeedQR copy's item takes the seed's SeedQR off the plan: the scan is no longer asked, and the typed words alone mark the item done.
/// Regression: A SeedQR copy that would not scan left the copy item with no way to be done.
/// Owner: app
#[test]
fn keep_the_words_only_drops_the_seedqr_check() {
    let view = TestView::device().with_cameras(vec![camera()]);
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = on_the_copy_with(&cx, &WITH_SEEDQR);
    for _ in 0..3 {
        scanned(&mut state, &cx, &seedqr_digits("abandon"));
    }
    let (texts, _) = drawn(&state, &cx, false);
    assert!(
        texts.iter().any(|t| t == "3 scans without a match"),
        "{texts:?}"
    );
    let _ = press_drawn(&mut state, &cx, false, own(Press::CopyKeepWords));
    let (_, hits) = drawn(&state, &cx, false);
    assert!(
        !hits.contains(&own(Press::CopyScan)),
        "no scan is asked once the words are kept"
    );
    assert!(
        !hits.contains(&own(Press::CopyCompact(true))),
        "the SeedQR block is gone"
    );
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    typed(&mut state, &cx, &[WORD; 24].join(" "));
    key(&mut state, &cx, Key::Enter);
    assert!(
        state.inner().rows()[1].done,
        "the words alone now mark the item done"
    );
}

fn camera() -> faraday_port::camera::CameraInfo {
    faraday_port::camera::CameraInfo {
        id: faraday_port::camera::CameraId(faraday_port::Text::of("cam")),
        name: faraday_port::Text::of("Camera"),
    }
}

/// Invariant: The Templates item names the blank templates to print from Faraday Starter, by form, word count and copy, so the person prints the right sheets before copying by hand.
/// Regression: The Templates item opened to a title and Done, with nothing saying what to print or where.
/// Owner: app
#[test]
fn the_templates_item_names_what_to_print_from_the_starter() {
    use faraday_kernel::Feature;
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let (mut state, _) =
        <crate::BackUp as Feature>::start(&mut faraday_kernel::Carried::empty(), &cx);
    let begin = FlowMsg::Own(Own::Begin {
        wallet: faraday_kernel::WalletId::minted(0),
        from: crate::From::Wallet,
    });
    let _ = <crate::BackUp as Feature>::update(&mut state, begin, &cx);
    for p in WITH_SEEDQR {
        let _ = press_drawn(&mut state, &cx, false, board(p));
    }
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    let _ = press_drawn(&mut state, &cx, false, own(Press::Open(Item::Templates)));
    let (texts, _) = drawn(&state, &cx, false);
    let line = "Print 1 from Faraday Starter: Blank templates, BIP-39 words, 24 words, Both";
    assert!(texts.iter().any(|t| t == line), "{texts:?}");
}

/// Invariant: A match of a seed whose words the plan keeps at more than one place asks Which copy was this?, one button a place, and the answer closes the question.
/// Regression: With two copies of the seed, a match did not say which copy it checked, so the other copy was taken for checked too.
/// Owner: app
#[test]
fn a_match_with_two_copies_asks_which_copy_it_was() {
    use crate::board::Chip;
    use crate::board::menu::Verb;
    let view = TestView::device();
    let held = held("Savings", true, 0);
    let cx = on(&view, &held);
    let mut state = on_the_copy_with(
        &cx,
        &[
            BoardPress::Customize,
            BoardPress::Menu(Chip::Placed(Zone::Paper(0), Thing::Seed(0))),
            BoardPress::MenuVerb(Verb::Copy),
            BoardPress::MenuTo(Zone::Paper(1)),
        ],
    );
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    typed(&mut state, &cx, &[WORD; 24].join(" "));
    key(&mut state, &cx, Key::Enter);
    let (texts, hits) = drawn(&state, &cx, false);
    assert!(
        texts.iter().any(|t| t == EN.copy_check_which_copy),
        "{texts:?}"
    );
    assert!(hits.contains(&own(Press::CopyWhich(0))));
    assert!(hits.contains(&own(Press::CopyWhich(1))));
    let _ = press_drawn(&mut state, &cx, false, own(Press::CopyWhich(1)));
    let (texts, _) = drawn(&state, &cx, false);
    assert!(!texts.iter().any(|t| t == EN.copy_check_which_copy));
}

/// Invariant: Showing the seed to copy works nothing out: the press that asks the device check and its answer, both routed as the wallets area routes them, count no costly work, the words being lent from the key the session holds.
/// Regression: The seed's words were made again from the key at the press or the answer, a costly call on the path of a press that shows a secret.
/// Owner: app
#[test]
fn showing_the_seed_to_copy_works_nothing_out() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = on_the_copy(&cx);
    faraday_app_test::forget_counts();
    show(&mut state, &cx);
    assert!(seed_drawn(&state, &cx), "the seed shows");
    assert_eq!(faraday_app_test::counted(), [], "nothing worked out");
}

/// Invariant: A word typed back in Check my copy leaves the page once it is taken, and the one being typed is drawn.
/// Regression: Each word of the seed typed back stood in the clear beside the next (main's `Cells::masked`).
/// Owner: app
#[test]
fn a_word_typed_back_leaves_the_page_once_taken() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = on_the_copy(&cx);
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    let drawn_word = |state: &Run, word: &str| {
        let (texts, _) = drawn(state, &cx, false);
        texts.iter().any(|t| t.contains(word))
    };
    // Neither word is the seed's; "zoo" is taken at its last letter.
    typed(&mut state, &cx, "zo");
    assert!(drawn_word(&state, "zo"), "the word being typed is drawn");
    typed(&mut state, &cx, "o");
    assert!(!drawn_word(&state, "zo"), "the word taken is not");
    typed(&mut state, &cx, "wr");
    assert!(!drawn_word(&state, "zo"), "nor beside the next");
    assert!(drawn_word(&state, "wr"), "which is drawn");
}
