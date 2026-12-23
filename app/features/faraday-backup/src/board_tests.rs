//! The backup board, by what a person arranging a wallet's plan would notice.

use faraday_app_test::{Hit, TestView, hit_at, hits_of, test_compute, with_show};
use faraday_bip::keys::Network;
use faraday_kernel::{AtLock, Ctx, StepFlow, WalletId};
use faraday_keys::Keys;
use faraday_organisms::content::{Block, Organism};
use faraday_plan::codex32::SECRET;
use faraday_plan::{Answers, At, Edit, What};
use faraday_present::{FlowPress, ShowFlow};
use faraday_text::Text;
use faraday_vault::codex32::{SetFacts, State};

use crate::board::menu::Verb;
use crate::board::{BoardPress, BoardState, Chip, Ready, Thing, Zone, things_of};
use crate::tests::{Held, Run, begun_run, go_on, held, on, stopped, tell, wallet_of};
use crate::{Out, Own, PlanNow, Press, Refusal, Step};

/// Presses `p` on the board, and how many lines it said. Past the lock the wallet's flow takes the
/// change it is sent.
fn press(state: &mut Run, cx: &Ctx<'_>, p: BoardPress) -> usize {
    let fx = tell(state, cx, Own::Board(p));
    for out in fx.outs {
        if let Out::PlanChanged { to, .. } = out {
            the_flow_keeps(state, cx, *to);
        }
    }
    fx.notes.len()
}

/// The wallet's flow says its plan is `answers`.
fn the_flow_keeps(state: &mut Run, cx: &Ctx<'_>, answers: Answers) {
    let wallet = cx.view.session.wallet(WalletId::minted(0));
    let now = PlanNow {
        checksum: Text::of(wallet.expect("the wallet").policy.checksum()),
        shape: state.inner().kept_shape().clone(),
        answers,
    };
    let _ = tell(state, cx, Own::PlanNow(Box::new(now)));
}

/// The backup is past its lock, its flow's plan the one shown, or is so no more.
fn lock(state: &mut Run, cx: &Ctx<'_>, past: bool) {
    let _ = tell(state, cx, Own::PastLock(past));
    if past {
        let its = state.inner().answers().clone();
        the_flow_keeps(state, cx, its);
    }
}

/// Presses each of `list` in turn, none of which says a line.
fn presses<const N: usize>(state: &mut Run, cx: &Ctx<'_>, list: [BoardPress; N]) {
    for p in list {
        assert_eq!(press(state, cx, p), 0, "{p:?}");
    }
}

/// A backup begun with the board opened for changes.
fn opened(cx: &Ctx<'_>) -> Run {
    let mut state = begun_run(cx);
    presses(&mut state, cx, [BoardPress::Customize]);
    state
}

const PAPER: Zone = Zone::Paper(0);
const SEED: Thing = Thing::Seed(0);

/// The press that picks `t` up from the list.
fn pick(t: Thing) -> BoardPress {
    BoardPress::Chip(Chip::List(t))
}

type Hits = Vec<Hit<FlowPress<Step, Press>>>;

/// The controls the plan stage draws for the board on a window `size` pixels, the board `width`
/// wide, in the order they are drawn.
fn frame(cx: &Ctx<'_>, state: &Run, size: (u16, u16), width: f32) -> Hits {
    with_show(|show| {
        let blocks = state.inner().card(&cx.view, show).0;
        hits_of(size, |ui| {
            for b in &blocks {
                if let Block::Part(Organism::Board(m)) = b {
                    faraday_organisms::board::draw(m, ui, (16.0, 16.0, width));
                }
            }
        })
    })
}

/// The narrow column of a small window.
fn narrow(cx: &Ctx<'_>, state: &Run) -> Hits {
    frame(cx, state, (480, 4000), 448.0)
}

/// A wide window: the list beside the places.
fn wide(cx: &Ctx<'_>, state: &Run) -> Hits {
    frame(cx, state, (1400, 1600), 1360.0)
}

fn wanted(p: BoardPress) -> FlowPress<Step, Press> {
    FlowPress::Own(Press::Board(Box::new(p)))
}

/// Whether `hits` has a control that sends `p`.
fn has(hits: &Hits, p: BoardPress) -> bool {
    hits.iter().any(|h| h.press == wanted(p))
}

/// Presses the control the board draws for `p`.
fn tap(state: &mut Run, cx: &Ctx<'_>, p: BoardPress) {
    assert!(
        has(&wide(cx, state), p),
        "the board draws no control for {p:?}"
    );
    presses(state, cx, [p]);
}

/// What the plan keeps at `at`.
fn holds(state: &Run, at: At) -> Vec<What> {
    let flow = state.inner();
    faraday_plan::holds_at(&faraday_plan::stored_map(flow.shape(), flow.answers()), at)
}

/// Whether the plan keeps `t` at `at`.
fn keeps(state: &Run, at: At, t: Thing) -> bool {
    holds(state, at)
        .into_iter()
        .flat_map(things_of)
        .any(|x| x == t)
}

/// How many sticks the first place is drawn with, the empty ones among them.
fn sticks(state: &Run) -> usize {
    let view = state.inner().view().expect("a board");
    view.places[0].sticks.len()
}

/// Invariant: The board shows the placement and takes no change until Customize backup: a press on + stick adds nothing, and after Customize it adds an empty stick.
/// Regression: The board took drops and + stick presses before Customize backup, so a plan chosen as it stood was edited by a stray press.
/// Owner: app
#[test]
fn the_board_takes_no_change_until_customize_backup() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = begun_run(&cx);
    let stick = BoardPress::Zone(Zone::NewStick(0));
    presses(&mut state, &cx, [stick]);
    assert_eq!(sticks(&state), 0);
    presses(&mut state, &cx, [BoardPress::Customize, stick]);
    assert_eq!(sticks(&state), 1);
}

/// Invariant: A chip is picked up only where it can go: a seed whose key is not here is not picked up, and nothing is placed from it.
/// Regression: A cosigner's seed, whose key is not loaded, was picked up and placed on paper, a copy of words nobody here has.
/// Owner: app
#[test]
fn a_seed_whose_key_is_not_here_is_not_picked_up() {
    let view = TestView::device();
    for here in [false, true] {
        let held = held("Spending", here, 0);
        let cx = on(&view, &held);
        let mut state = opened(&cx);
        let off = BoardPress::Off(PAPER, SEED);
        presses(&mut state, &cx, [off, pick(SEED), BoardPress::Zone(PAPER)]);
        assert_eq!(keeps(&state, At::Place(0), SEED), here);
    }
}

/// Invariant: A press on a placed chip's x takes the chip off its box and one on a list chip then a box places it, each a control the board draws; a seed taken off its last box is kept nowhere, and the checklist waits for it.
/// Regression: The board's drawn model carried no presses, so the screen showed a plan with no way to open or change it.
/// Owner: app
#[test]
fn a_chip_taken_off_or_placed_changes_the_plan() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = begun_run(&cx);
    tap(&mut state, &cx, BoardPress::Customize);
    assert!(keeps(&state, At::Place(0), SEED));
    tap(&mut state, &cx, BoardPress::Off(PAPER, SEED));
    assert!(!keeps(&state, At::Place(0), SEED));
    assert!(matches!(
        stopped(&state, &cx),
        Some(Refusal::KeptNowhere(_))
    ));
    // Held from the list and put on the paper, it is back.
    tap(&mut state, &cx, pick(SEED));
    tap(&mut state, &cx, BoardPress::Zone(PAPER));
    assert!(keeps(&state, At::Place(0), SEED));
    assert!(stopped(&state, &cx).is_none());
}

/// Invariant: The last form of a chip on a zone stays on, and a form toggled on adds that form.
/// Regression: Turning off the only form of a seed on paper took the seed off the paper by a toggle, with no x pressed.
/// Owner: app
#[test]
fn the_last_form_of_a_chip_stays_on() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = opened(&cx);
    let forms = |state: &Run| {
        [What::words(0), What::seed_qr(0)].map(|w| holds(state, At::Place(0)).contains(&w))
    };
    assert_eq!(forms(&state), [true, false]);
    for (form, now) in [(0, [true, false]), (1, [true, true]), (0, [false, true])] {
        presses(&mut state, &cx, [BoardPress::Form(PAPER, SEED, form)]);
        assert_eq!(forms(&state), now);
    }
}

/// Invariant: After the lock paper and files stay as made: a chip on them is not picked up, taken off or toggled, a press on them says why, and the plan is as it was.
/// Regression: A flow past its lock let a paper copy it had already written be taken off the plan.
/// Owner: app
#[test]
fn after_the_lock_paper_and_files_stay_as_made() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = opened(&cx);
    lock(&mut state, &cx, true);
    let before = state.inner().answers().clone();
    let off = BoardPress::Off(PAPER, SEED);
    for p in [
        off,
        BoardPress::Chip(Chip::Placed(PAPER, SEED)),
        BoardPress::Form(PAPER, SEED, 1),
        BoardPress::Zone(PAPER),
    ] {
        assert_eq!(press(&mut state, &cx, p), 1, "{p:?}");
        assert_eq!(*state.inner().answers(), before);
    }
    // Unlocked again, the same press takes the copy off.
    lock(&mut state, &cx, false);
    presses(&mut state, &cx, [off]);
    assert!(!keeps(&state, At::Place(0), SEED));
}

/// Invariant: After the lock a ready plan, partial descriptions, the watch-only software and its x are refused with the line about the lock, and the plan is as it was.
/// Regression: A ready plan chosen after the lock replaced the placement whose paper and files were already written.
/// Owner: app
#[test]
fn after_the_lock_a_ready_plan_and_the_software_are_refused() {
    let view = TestView::device();
    let held = held("Savings", true, 0);
    let cx = on(&view, &held);
    for p in [
        BoardPress::Plan(Ready::PaperAndVault),
        BoardPress::Partials,
        BoardPress::Software,
        BoardPress::RemoveSoftware,
        pick(Thing::Software),
    ] {
        let mut state = opened(&cx);
        // The software is there to take off, or not there to put on.
        match p {
            BoardPress::RemoveSoftware => presses(&mut state, &cx, [pick(Thing::Software)]),
            _ => presses(&mut state, &cx, [BoardPress::RemoveSoftware]),
        }
        let before = state.inner().answers().clone();
        lock(&mut state, &cx, true);
        assert_eq!(press(&mut state, &cx, p), 1, "{p:?}");
        assert_eq!(*state.inner().answers(), before, "{p:?}");
        // Before the lock the same press changes the plan.
        lock(&mut state, &cx, false);
        presses(&mut state, &cx, [p]);
        assert_ne!(*state.inner().answers(), before, "{p:?}");
    }
}

/// Invariant: After the lock only the last place is taken off.
/// Regression: A place before another was taken off after the lock and renumbered sticks already written and named.
/// Owner: app
#[test]
fn after_the_lock_only_the_last_place_goes() {
    let view = TestView::device();
    let held = held("Savings", true, 0);
    let cx = on(&view, &held);
    let mut state = opened(&cx);
    lock(&mut state, &cx, true);
    for (place, left) in [(0, 3), (1, 3), (2, 2)] {
        let twice = [
            BoardPress::RemovePlace(place),
            BoardPress::RemovePlaceSure(place),
        ];
        presses(&mut state, &cx, twice);
        assert_eq!(state.inner().answers().places, left);
    }
}

/// Invariant: After the lock a stick that carries a file stays, refused with the line about the lock, and one that carries a vault alone goes.
/// Regression: A stick whose file was already written was taken off the plan after the lock, so the plan no longer named a stick the person has.
/// Owner: app
#[test]
fn after_the_lock_a_stick_goes_only_with_a_vault_alone() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    for (file, said, left) in [(true, 1, 1), (false, 0, 0)] {
        let mut state = begun_run(&cx);
        let plan = BoardPress::Plan(Ready::PaperAndVault);
        presses(&mut state, &cx, [plan, BoardPress::Customize]);
        if file {
            let files = BoardPress::Zone(Zone::Files(0, 0));
            presses(&mut state, &cx, [pick(Thing::Whole), files]);
        }
        lock(&mut state, &cx, true);
        let remove = BoardPress::RemoveStick(0, 0);
        assert_eq!(press(&mut state, &cx, remove), said);
        assert_eq!(sticks(&state), left);
    }
}

/// Invariant: An empty stick added by + stick is the board's, not the plan's: a chip dropped on it makes the place's next stick and takes one empty stick away, and a stick left unused goes when the board is left.
/// Regression: Empty sticks stayed on the board after Make the checklist and counted as sticks the plan had.
/// Owner: app
#[test]
fn an_empty_stick_is_the_boards_until_something_is_put_on_it() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = opened(&cx);
    let stick = BoardPress::Zone(Zone::NewStick(0));
    presses(&mut state, &cx, [stick, stick, stick]);
    presses(&mut state, &cx, [BoardPress::RemoveEmpty(0)]);
    assert_eq!(sticks(&state), 2);
    assert!(holds(&state, At::Stick(0, 0)).is_empty());
    let empty = BoardPress::Zone(Zone::Empty(0, 0));
    presses(&mut state, &cx, [pick(Thing::Whole), empty]);
    assert!(keeps(&state, At::Stick(0, 0), Thing::Whole));
    assert_eq!(sticks(&state), 2);
    // No checklist is made with a file on a stick: it comes off, and leaves the board's stick.
    let off = BoardPress::Off(Zone::Files(0, 0), Thing::Whole);
    presses(&mut state, &cx, [off]);
    assert!(sticks(&state) > 0);
    let _ = go_on(&mut state, &cx);
    assert_eq!(state.inner().at(), Step::Checklist);
    let _ = tell(&mut state, &cx, Own::ChangePlan);
    let _ = press(&mut state, &cx, BoardPress::LetGo);
    assert_eq!(sticks(&state), 0);
}

/// Invariant: A vault or a place that holds something asks before it goes, and is taken off by the Take off under its ask.
/// Regression: The x on a vault chip took off a vault holding the wallet's seed at the first press.
/// Owner: app
#[test]
fn a_vault_or_a_place_that_holds_something_asks_first() {
    let view = TestView::device();
    let one = held("Spending", true, 0);
    let cx = on(&view, &one);
    let mut state = begun_run(&cx);
    let plan = BoardPress::Plan(Ready::PaperAndVault);
    presses(&mut state, &cx, [plan, BoardPress::Customize]);
    let sure = BoardPress::RemoveVaultSure(0);
    assert!(!has(&wide(&cx, &state), sure));
    presses(&mut state, &cx, [BoardPress::RemoveVault(0)]);
    assert!(keeps(&state, At::Vault(0), SEED));
    tap(&mut state, &cx, sure);
    assert!(!keeps(&state, At::Vault(0), SEED));

    let three = held("Savings", true, 0);
    let cx = on(&view, &three);
    let mut state = opened(&cx);
    presses(&mut state, &cx, [BoardPress::RemovePlace(0)]);
    assert_eq!(state.inner().answers().places, 3);
    tap(&mut state, &cx, BoardPress::RemovePlaceSure(0));
    assert_eq!(state.inner().answers().places, 2);
}

/// Invariant: A seed put at a place that brings it to the number of seeds a spend takes asks on a sheet, with the plan as it was for Take it off; Keep it leaves the drop.
/// Regression: A seed dropped at a place of a 2-of-3 wallet that then held two seeds raised no question, so one place could spend alone without being told.
/// Owner: app
#[test]
fn a_drop_that_lets_a_place_spend_asks_and_take_it_off_undoes_it() {
    let view = TestView::device();
    let held = held("Savings", true, 0);
    let cx = on(&view, &held);
    let mut state = opened(&cx);
    let before = state.inner().answers().clone();
    let asks = |state: &Run| state.inner().board().sees.as_ref().is_some_and(|s| s.spend);
    for (answer, kept) in [(BoardPress::SeesUndo, false), (BoardPress::SeesKeep, true)] {
        let second = Thing::Seed(1);
        presses(&mut state, &cx, [pick(second), BoardPress::Zone(PAPER)]);
        assert!(asks(&state));
        presses(&mut state, &cx, [answer]);
        assert!(!asks(&state));
        assert_eq!(keeps(&state, At::Place(0), second), kept);
        assert_eq!(*state.inner().answers() == before, !kept);
    }
}

/// Invariant: The read-only board offers the ready plans, marks the one it is, and offers none once it is opened for changes.
/// Regression: The ready plans stayed offered after Customize backup and a press on one replaced the placement just edited.
/// Owner: app
#[test]
fn the_ready_plans_are_offered_while_the_board_is_read_only() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = begun_run(&cx);
    let marked = |state: &Run| -> Vec<Ready> {
        let ready = &state.inner().view().expect("a board").ready;
        ready.iter().filter(|r| r.1).map(|r| r.0).collect()
    };
    for r in [Ready::TwoVaults, Ready::PaperOnly] {
        presses(&mut state, &cx, [BoardPress::Plan(r)]);
        assert_eq!(marked(&state), [r]);
    }
    let offered = |state: &Run| has(&wide(&cx, state), BoardPress::Plan(Ready::TwoVaults));
    assert!(offered(&state));
    presses(&mut state, &cx, [BoardPress::Customize]);
    assert!(!offered(&state));
}

/// The presses of the menu open on the board.
fn menu(state: &Run) -> Vec<BoardPress> {
    let menu = state.inner().board().menu.as_ref();
    menu.map(|m| m.presses()).unwrap_or_default()
}

/// Invariant: A Krux code is offered for a 12 or 24 word English seed held here, before the lock, and not after it, and is kept in the box chosen.
/// Regression: The Krux row was offered for a seed of 15 words, whose code cannot be made, and after the lock.
/// Owner: app
#[test]
fn the_krux_row_is_offered_only_for_a_12_or_24_word_english_seed_before_the_lock() {
    let view = TestView::device();
    let dots = BoardPress::Menu(Chip::List(SEED));
    let krux = BoardPress::MenuVerb(Verb::Kef);
    let fifteen = fifteen_words();
    let cx = on(&view, &fifteen);
    let mut state = opened(&cx);
    presses(&mut state, &cx, [dots]);
    assert!(!menu(&state).is_empty() && !menu(&state).contains(&krux));

    let twelve = held("Spending", true, 0);
    let cx = on(&view, &twelve);
    let mut state = opened(&cx);
    presses(&mut state, &cx, [dots]);
    assert!(menu(&state).contains(&krux));
    presses(&mut state, &cx, [krux, BoardPress::MenuTo(PAPER)]);
    assert!(keeps(&state, At::Place(0), Thing::Kef(0)));
    // After the lock the row is not there at all.
    lock(&mut state, &cx, true);
    presses(&mut state, &cx, [dots]);
    assert!(!menu(&state).contains(&krux));
}

/// The first key of 15 words and its single-key wallet.
fn fifteen_words() -> Held {
    let c = test_compute();
    let mut keys = Keys::on(Network::Testnet, true);
    let words = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon address";
    assert!(keys.add_words(c, words, "Fifteen", None).is_ok());
    let fp = keys.all().next().map(|k| k.fingerprint).expect("a key");
    let path = "m/84'/1'/0'".parse().expect("a path");
    let xpub = keys.xpub_at(c, 0, &path).expect("an xpub");
    let descriptor = format!("wpkh([{fp}/84h/1h/0h]{xpub}/<0;1>/*)");
    Held::of(
        keys,
        vec![wallet_of("Fifteen", &descriptor, Network::Testnet)],
    )
}

/// Invariant: A share has no Copy to in its menu, where a seed has one, and a choice that is not among the open menu's rows is not taken.
/// Regression: A share handed out by Faraday was copied by hand to a second place, leaving two places with the same share.
/// Owner: app
#[test]
fn a_share_is_moved_but_not_copied() {
    let view = TestView::device();
    let held = held("Savings", true, 0);
    let cx = on(&view, &held);
    let mut state = opened(&cx);
    presses(&mut state, &cx, [BoardPress::Partials]);
    let mut here = holds(&state, At::Place(0)).into_iter().flat_map(things_of);
    let share = here.find(|t| matches!(t, Thing::Share(_)));
    let share = share.expect("a share at the first place");
    let copy = BoardPress::MenuVerb(Verb::Copy);
    for (thing, copied) in [(share, false), (SEED, true)] {
        let chip = Chip::Placed(PAPER, thing);
        presses(&mut state, &cx, [BoardPress::Menu(chip)]);
        assert!(menu(&state).contains(&BoardPress::MenuVerb(Verb::Move)));
        assert_eq!(menu(&state).contains(&copy), copied);
        let before = state.inner().answers().clone();
        let elsewhere = BoardPress::MenuTo(Zone::Paper(1));
        presses(&mut state, &cx, [elsewhere]);
        assert_eq!(*state.inner().answers(), before);
    }
    presses(
        &mut state,
        &cx,
        [BoardPress::Menu(Chip::Placed(PAPER, share)), copy],
    );
    assert!(menu(&state).contains(&BoardPress::MenuVerb(Verb::Move)));
}

/// Invariant: A vault takes a seed, and neither its Krux code nor a Seed XOR part, which go on paper: a vault keeps no such record.
/// Regression: A vault took a Seed XOR part and a Krux code, so the plan read them as kept where nothing would be written.
/// Owner: app
#[test]
fn a_vault_takes_a_seed_but_no_code_or_part_of_it() {
    let view = TestView::device();
    let held = held("Spending", true, 2);
    let cx = on(&view, &held);
    let mut state = begun_run(&cx);
    let plan = BoardPress::Plan(Ready::PaperAndVault);
    presses(&mut state, &cx, [plan, BoardPress::Customize]);
    let vault = Zone::Vault(0, 0, 0);
    presses(&mut state, &cx, [BoardPress::Off(vault, SEED)]);
    assert!(!keeps(&state, At::Vault(0), SEED));
    for (thing, sealed) in [
        (SEED, true),
        (Thing::Kef(0), false),
        (Thing::Part(0, 0), false),
    ] {
        presses(&mut state, &cx, [pick(thing), BoardPress::Zone(vault)]);
        assert_eq!(keeps(&state, At::Vault(0), thing), sealed, "{thing:?}");
        presses(&mut state, &cx, [pick(thing), BoardPress::Zone(PAPER)]);
        assert!(keeps(&state, At::Place(0), thing), "{thing:?}");
    }
}

/// Invariant: A codex32 set of the secret alone raises none of the warnings that count strings toward a threshold; a set of two strings at one place does.
/// Regression: A set with the secret alone was warned of as a place that keeps enough strings to be the seed.
/// Owner: app
#[test]
fn a_codex32_set_of_the_secret_alone_raises_no_count_warnings() {
    use crate::tests_codex32::{SEED as KEY, held_with};
    let view = TestView::device();
    for (threshold, strings, warned) in [(0, &b"s"[..], false), (2, &b"ac"[..], true)] {
        let facts = SetFacts {
            threshold,
            identifier: *b"w0za",
            length: 48,
            unknown: 0,
            strings: strings.iter().map(|&x| (x, State::Made)).collect(),
        };
        let held = held_with(KEY, facts);
        let state = begun_run(&on(&view, &held));
        let set = state.inner().answers().c32(0).expect("the set");
        assert_eq!(set.indices.contains(&SECRET), !warned);
        let lines = &state.inner().view().expect("a board").warnings;
        let of_the_set = |l: &str| l.to_lowercase().contains("w0za");
        assert_eq!(lines.iter().any(|l| of_the_set(l.as_str())), warned);
    }
}

/// Invariant: Partial descriptions are offered for a description that splits (a `sortedmulti`, and Taproot's `tr(NUMS, sortedmulti_a)`, whose sheets Restore rebuilds), not for a multisig that does not split (`multi`) or a single key, and not after the lock.
/// Regression: A Taproot multisig whose sheets rebuild it was not offered partial descriptions, though `main` splits it (main's wallet_backup::splits).
/// Owner: app
#[test]
fn partial_descriptions_are_offered_only_for_a_description_that_splits() {
    let view = TestView::device();
    let multi = "wsh(multi(2,[6738736c/48h/0h/0h/2h]xpub6FC1fXFP1GXLX5TKtcjHGT4q89SDRehkQLtbKJ2PzWcvbBHtyDsJPLtpLtkGqYNYZdVVAjRQ5kug9CsapegmmeRutpP7PW4u4wVF9JfkDhw/<0;1>/*,[b2b1f0cf/48h/0h/0h/2h]xpub6EWhjpPa6FqrcaPBuGBZRJVjzGJ1ZsMygRF26RwN932Vfkn1gyCiTbECVitBjRCkexEvetLdiqzTcYimmzYxyR1BZ79KNevgt61PDcukmC7/<0;1>/*))";
    let multi = Held::of(
        Keys::on(Network::Mainnet, true),
        vec![wallet_of("Multi", multi, Network::Mainnet)],
    );
    for (held, splits) in [
        (held("Spending", true, 0), false),
        (held("Savings", true, 0), true),
        (held("Taproot multisig", true, 0), true),
        (multi, false),
    ] {
        let cx = on(&view, &held);
        let mut state = begun_run(&cx);
        let offered = |state: &Run| {
            let board = state.inner().view().expect("a board");
            matches!(board.splits, Some(None))
        };
        assert_eq!(offered(&state), splits);
        lock(&mut state, &cx, true);
        assert!(!offered(&state));
    }
}

/// Invariant: A lock leaves nothing of the board: what is held, the menu, the empty sticks, the edits, the drawn board and the lock of the flow are gone.
/// Regression: A board's held chip and its edits survived a lock with the plan they were made to.
/// Owner: app
#[test]
fn a_lock_leaves_nothing_of_the_board() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let whole = Chip::List(Thing::Whole);
    type Stands = fn(&BoardState) -> bool;
    let last: [(BoardPress, Stands); 2] = [
        (BoardPress::Menu(whole), |b| b.menu.is_some()),
        (BoardPress::Chip(whole), |b| b.held.is_some()),
    ];
    for (p, stands) in last {
        let mut state = opened(&cx);
        let off = BoardPress::Off(PAPER, SEED);
        presses(
            &mut state,
            &cx,
            [BoardPress::Zone(Zone::NewStick(0)), off, p],
        );
        lock(&mut state, &cx, true);
        let flow = state.inner();
        assert!(stands(flow.board()) && sticks(&state) == 1);
        assert!(flow.past_lock() && !flow.edits().is_empty());
        state.at_lock();
        let flow = state.inner();
        assert_eq!(*flow.board(), BoardState::default());
        assert!(flow.edits().is_empty() && flow.added().is_none());
        assert!(flow.view().is_none() && !flow.past_lock());
        assert!(!state.holds().any());
    }
}

/// Invariant: On the drawn board, a press on a stick box outside the boxes in it keeps what is held on the stick as a file, and a press on the vault box seals it in the vault; the vault's box is not under the stick's.
/// Regression: The stick's box press was drawn after the vault's, so a press on a vault's empty space was taken by the stick and filed what a person meant to seal.
/// Owner: app
#[test]
fn a_press_on_the_stick_box_files_and_on_the_vault_box_seals() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = begun_run(&cx);
    let plan = BoardPress::Plan(Ready::PaperAndVault);
    presses(&mut state, &cx, [plan, BoardPress::Customize]);
    let hits = narrow(&cx, &state);
    let files = wanted(BoardPress::Zone(Zone::Files(0, 0)));
    let vault = wanted(BoardPress::Zone(Zone::Vault(0, 0, 0)));
    let boxes = |of: &FlowPress<Step, Press>| {
        let mine = hits.iter().filter(|h| h.press == *of).map(|h| h.rect);
        mine.max_by_key(|r| r.w * r.h).expect("the box is drawn")
    };
    let (stick, inside) = (boxes(&files), boxes(&vault));
    // The stick's own corner, in its head, files; the vault's foot, in its padding, seals.
    let at = |x, y| hit_at(&hits, x, y).map(|h| h.press.clone());
    assert!(at(stick.x + 1, stick.y + 1) == Some(files));
    let foot = (inside.x + inside.w / 2, inside.y + inside.h - 2);
    assert!(at(foot.0, foot.1) == Some(vault));
}

/// Invariant: In the narrow column the list of what can be placed stands behind Add: a chip of the list is drawn only once Add is pressed, and its way out brings the board back; on a wide window the list is drawn with the board.
/// Regression: The list was drawn under the places at every width and Add drew nothing, so the narrow column was a long scroll.
/// Owner: app
#[test]
fn the_narrow_column_keeps_the_list_behind_add() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = opened(&cx);
    // Whether the list, and the places, are drawn.
    let drawn = |hits: Hits| (has(&hits, pick(SEED)), has(&hits, BoardPress::Zone(PAPER)));
    assert_eq!(drawn(wide(&cx, &state)), (true, true));
    assert_eq!(drawn(narrow(&cx, &state)), (false, true));
    assert!(has(&narrow(&cx, &state), BoardPress::OpenList));
    presses(&mut state, &cx, [BoardPress::OpenList]);
    assert_eq!(drawn(narrow(&cx, &state)), (true, false));
    presses(&mut state, &cx, [BoardPress::CloseList]);
    assert_eq!(drawn(narrow(&cx, &state)), (false, true));
}

/// Invariant: A stick taken off the board takes the marks of what it held with it: the plan's next save drops each, a vault on it among them, but what its place still keeps.
/// Regression: The marks stayed with the place, so a stick added later read as checked on the day of the one taken off (main 4beab374e).
/// Owner: app
#[test]
fn a_stick_taken_off_takes_the_marks_of_what_it_held() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = begun_run(&cx);
    let plan = BoardPress::Plan(Ready::PaperAndVault);
    presses(&mut state, &cx, [plan, BoardPress::Customize]);
    let files = BoardPress::Zone(Zone::Files(0, 0));
    presses(&mut state, &cx, [pick(Thing::Whole), files]);
    let stick = At::Stick(0, 0);
    let mut had = holds(&state, stick);
    assert!(had.contains(&What::VaultStick(0)) && had.len() == 2);
    presses(&mut state, &cx, [BoardPress::RemoveStick(0, 0)]);
    let drops = state.inner().edits().iter().filter_map(|e| match e {
        Edit::Drop(at, w) if *at == stick => Some(*w),
        _ => None,
    });
    let mut dropped: Vec<What> = drops.collect();
    for list in [&mut had, &mut dropped] {
        list.sort_by_key(|w| format!("{w:?}"));
    }
    assert_eq!(dropped, had);
}

/// Invariant: A seed's Krux code stays in the plan a vault kept while the seed is not loaded.
/// Regression: A seed not here was read as one that cannot have a code, so its code dropped out of the plan after a lock and an unlock that did not load it (main d35ddc4ba).
/// Owner: app
#[test]
fn a_krux_code_stays_planned_while_its_seed_is_not_loaded() {
    let view = TestView::device();
    let loaded = held("Spending", true, 0);
    let cx = on(&view, &loaded);
    let mut state = opened(&cx);
    let krux = Thing::Kef(0);
    presses(&mut state, &cx, [pick(krux), BoardPress::Zone(PAPER)]);
    assert!(keeps(&state, At::Place(0), krux));
    let policy = &loaded.wallets_ref()[0].policy;
    let kept = crate::tests_plan::shelf(policy, state.inner().answers());
    let view = TestView::device().with_vaults(Box::new(kept));
    let gone = held("Spending", false, 0);
    let state = begun_run(&on(&view, &gone));
    assert!(keeps(&state, At::Place(0), krux));
}
