//! The making on Make a new wallet's Keys card as F282 draws it: the count first, dice that name
//! the words, Words so far behind the card's reveal, Make again, Add a passphrase, the filled
//! button named for the kind and the other ways behind Other ways. Every press is one the card
//! draws.

use super::*;
use faraday_key_making::{Press as P, Way};
use faraday_organisms::{Offered, RevealForm};
use faraday_port::event::Key;

/// A press the open card draws, sent through the flow's gate.
fn tap(f: &mut MakeWallet, tv: &TestView, s: &Session, p: Press) {
    assert!(
        drawn_presses(f, tv, s).contains(&p),
        "the card draws the press"
    );
    let _ = press(f, &cx(tv, s), p);
}

/// A single key backed up as words, its Keys card opened for slot 0.
fn single_card(tv: &TestView, s: &Session) -> MakeWallet {
    let mut f = MakeWallet::new();
    tap(&mut f, tv, s, Press::Kind(NewKind::NativeSegwit.index()));
    tap(&mut f, tv, s, Press::Backup(Form::Words.code()));
    f
}

/// The count row as drawn: its counts' presses and the one chosen.
fn count_row(f: &MakeWallet, tv: &TestView, s: &Session) -> Option<(Vec<Press>, Option<usize>)> {
    let c = cx(tv, s);
    faraday_app_test::with_show(|show| {
        f.card(&c.view, show).0.into_iter().find_map(|b| match b {
            Block::Segmented(row) => {
                let presses: Vec<Press> = row
                    .segments
                    .items
                    .into_iter()
                    .filter_map(|(_, p)| match p {
                        FlowPress::Own(p @ Press::Making(P::Words(_))) => Some(p),
                        _ => None,
                    })
                    .collect();
                (!presses.is_empty()).then_some((presses, row.segments.chosen))
            }
            _ => None,
        })
    })
}

/// The masked reveal drawn under the pad (Words so far): whether it is open and its values as
/// drawn.
fn so_far(f: &MakeWallet, tv: &TestView, s: &Session) -> Option<(bool, Vec<String>)> {
    let c = cx(tv, s);
    faraday_app_test::with_show(|show| {
        let blocks = f.card(&c.view, show).0;
        // The words the open working draws, each in its row.
        let mut words: Vec<String> = blocks
            .iter()
            .filter_map(|b| match b {
                Block::Part(faraday_organisms::content::Organism::DiceRows(m)) => Some(
                    m.rows
                        .iter()
                        .filter_map(|r| r.word.as_ref().map(|w| w.word.as_str().to_string()))
                        .collect::<Vec<_>>(),
                ),
                _ => None,
            })
            .flatten()
            .collect();
        blocks.into_iter().find_map(|b| match b {
            Block::Reveal(r) if matches!(r.form(), RevealForm::Masked { .. }) => {
                words.extend(r.rows().map(|(_, v)| v.to_string()));
                Some((r.open(), core::mem::take(&mut words)))
            }
            _ => None,
        })
    })
}

/// The label the card draws on the press `p`.
fn label_of(f: &MakeWallet, tv: &TestView, s: &Session, p: &Press) -> Option<String> {
    let c = cx(tv, s);
    faraday_app_test::with_show(|show| {
        f.card(&c.view, show).0.into_iter().find_map(|b| match b {
            Block::Buttons(list) => list.into_iter().find_map(|b| match &b.offered {
                Offered::Yes(FlowPress::Own(q)) | Offered::Refused(FlowPress::Own(q), _)
                    if q == p =>
                {
                    Some(b.label.as_str().to_string())
                }
                _ => None,
            }),
            _ => None,
        })
    })
}

/// The drawn Show pressed: the gate it asks the device check under.
fn show_drawn(f: &mut MakeWallet, tv: &TestView, s: &Session) -> faraday_kernel::Gate {
    assert!(drawn_presses(f, tv, s).contains(&Press::Making(P::Show)));
    show_asked(f, &cx(tv, s))
}

fn progress(f: &MakeWallet) -> (usize, usize) {
    f.card.as_ref().map_or((0, 0), |k| k.making.progress())
}

/// Invariant: The card opens on 12 words · 24 words with neither chosen, no pad, no Make the words and no Other ways; a roll, a hex digit or a digit typed on a keyboard is refused until a count is pressed; a count pressed is chosen and draws the dice pad, with the rolls the dice that name the words need for it (70 at 12 words, 140 at 24), Make the words and Other ways.
/// Regression: The card opens on a pad with 12 words already chosen, so the person never chooses the count, or a digit typed before a count is taken as a roll.
/// Owner: app
#[test]
fn the_card_asks_the_count_before_its_pad() {
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    let mut f = single_card(&tv, &s);
    let (counts, chosen) = count_row(&f, &tv, &s).expect("the count row");
    assert!(counts.len() == 2, "two counts");
    assert!(counts[0] == Press::Making(P::Words(12)));
    assert!(counts[1] == Press::Making(P::Words(24)));
    assert_eq!(chosen, None, "neither count is chosen");
    let drawn = drawn_presses(&f, &tv, &s);
    for (i, p) in [
        Press::Making(P::Roll(1)),
        Press::Making(P::Finish),
        Press::OtherWays,
    ]
    .iter()
    .enumerate()
    {
        assert!(!drawn.contains(p), "press {i} waits for a count");
    }
    assert!(refused(&f, &c, Press::Making(P::Roll(1))).is_some());
    assert!(refused(&f, &c, Press::Making(P::Hex('0'))).is_some());
    assert!(refused(&f, &c, Press::Making(P::Words(18))).is_some());
    let _ = StepFlow::own(&mut f, Own::Key(Key::Char('3')), &c);
    assert!(
        !f.card.as_ref().is_some_and(|k| k.making.entered_any()),
        "a digit typed before a count is no roll"
    );
    tap(&mut f, &tv, &s, Press::Making(P::Words(24)));
    // The pad's keys are Buttons; a wide window starts on Typed.
    tap(&mut f, &tv, &s, Press::Making(P::Typing(false)));
    assert_eq!(count_row(&f, &tv, &s).map(|r| r.1), Some(Some(1)));
    // The dice that name the words: five four-faced rolls and a coin roll per word, and for the
    // last word only the faces that cover its kept bits (two at 24 words, four at 12).
    assert_eq!(progress(&f), (0, 140), "24 words take 140 rolls");
    let drawn = drawn_presses(&f, &tv, &s);
    for (i, p) in [
        Press::Making(P::Roll(1)),
        Press::Making(P::Finish),
        Press::OtherWays,
    ]
    .iter()
    .enumerate()
    {
        assert!(
            drawn.contains(p),
            "press {i} is drawn once a count is chosen"
        );
    }
    tap(&mut f, &tv, &s, Press::Making(P::Words(12)));
    tap(&mut f, &tv, &s, Press::Making(P::Typing(false)));
    assert_eq!(progress(&f), (0, 70), "12 words take 70 rolls");
    let _ = StepFlow::own(&mut f, Own::Key(Key::Char('3')), &c);
    assert_eq!(
        progress(&f),
        (1, 70),
        "typed after a count, a digit is a roll"
    );
}

/// Invariant: Another count pressed after rolls drops them, with no question; the count already chosen pressed again keeps them.
/// Regression: Rolls made for 12 words are kept under 24, so the words are made from rolls the person counted for another length, or pressing the chosen count again throws the rolls away.
/// Owner: app
#[test]
fn another_count_drops_the_rolls_and_the_same_count_keeps_them() {
    let (tv, s) = (view(), Session::of(&[]));
    let mut f = single_card(&tv, &s);
    tap(&mut f, &tv, &s, Press::Making(P::Words(12)));
    // The pad's keys are Buttons; a wide window starts on Typed.
    tap(&mut f, &tv, &s, Press::Making(P::Typing(false)));
    for face in [1, 2, 3] {
        tap(&mut f, &tv, &s, Press::Making(P::Roll(face)));
    }
    assert_eq!(progress(&f).0, 3);
    tap(&mut f, &tv, &s, Press::Making(P::Words(12)));
    tap(&mut f, &tv, &s, Press::Making(P::Typing(false)));
    assert_eq!(progress(&f).0, 3, "the same count keeps the rolls");
    let at_12 = progress(&f).1;
    tap(&mut f, &tv, &s, Press::Making(P::Words(24)));
    let (have, need) = progress(&f);
    assert_eq!(have, 0, "another count drops them");
    assert!(need > at_12);
}

/// Invariant: Words so far stand under the pad masked; Show asks the device check under its own key and they show only once it answers; the next roll hides them; the words made open only under their own key, never on the answer to a Words-so-far ask.
/// Regression: Words so far are drawn in the clear on the card, a roll leaves them on screen, or an answer to the Words-so-far ask shows the whole key once its words are made.
/// Owner: app
#[test]
fn words_so_far_stand_behind_the_cards_reveal() {
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    let mut f = single_card(&tv, &s);
    tap(&mut f, &tv, &s, Press::Making(P::Words(12)));
    // The pad's keys are Buttons; a wide window starts on Typed.
    tap(&mut f, &tv, &s, Press::Making(P::Typing(false)));
    while f
        .card
        .as_ref()
        .is_some_and(|k| k.making.words_so_far().is_empty())
    {
        tap(&mut f, &tv, &s, Press::Making(P::Roll(2)));
    }
    let first = f
        .card
        .as_ref()
        .and_then(|k| k.making.words_so_far().first().copied())
        .unwrap_or_default();
    let (open, values) = so_far(&f, &tv, &s).expect("Words so far are drawn");
    assert!(!open && !values.iter().any(|v| v == first), "masked");
    let gate = show_drawn(&mut f, &tv, &s);
    assert!(
        so_far(&f, &tv, &s).is_some_and(|(open, _)| !open),
        "masked until the device check answers"
    );
    cleared(&mut f, &c, gate);
    let (open, values) = so_far(&f, &tv, &s).expect("Words so far");
    assert!(open && values.iter().any(|v| v == first), "shown");
    tap(&mut f, &tv, &s, Press::Making(P::Roll(2)));
    assert!(
        so_far(&f, &tv, &s).is_some_and(|(open, _)| !open),
        "the next roll hides them"
    );
    // A Words-so-far ask still out when the words are made opens nothing.
    let gate = show_drawn(&mut f, &tv, &s);
    while !f.card.as_ref().is_some_and(|k| k.making.ready()) {
        let _ = press(&mut f, &c, Press::Making(P::Roll(2)));
    }
    tap(&mut f, &tv, &s, Press::Making(P::Finish));
    cleared(&mut f, &c, gate);
    assert!(
        f.word(0, &view().ctx().view).is_none(),
        "the so-far answer shows no word made"
    );
    assert!(
        !f.reveal.is_open(crate::state::Shows::SoFar),
        "nor leaves the words so far open over the words made"
    );
    let gate = show_asked(&mut f, &c);
    cleared(&mut f, &c, gate);
    assert!(
        f.word(0, &view().ctx().view).is_some(),
        "the words made open under their own key"
    );
}

/// Invariant: Make again over the words made drops the words and the passphrase typed and closes the pair; the count and the way stay, so the pad is back without the count pressed again.
/// Regression: Make again keeps the passphrase of the words it dropped, or sends the person back to the count.
/// Owner: app
#[test]
fn make_again_drops_the_words_and_the_pair_and_keeps_the_count() {
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    let mut f = card_with_words(&c, 7);
    tap(&mut f, &tv, &s, Press::AddPassphrase);
    let _ = press(
        &mut f,
        &c,
        Press::PassKey(faraday_port::event::Typed {
            key: Key::Char('p'),
            by: faraday_port::event::KeyBy::Screen,
        }),
    );
    assert!(f.card.as_ref().is_some_and(|k| k.making.pass().holds_any()));
    tap(&mut f, &tv, &s, Press::MakeAgain);
    let card = f.card.as_ref().expect("the card stays");
    assert!(!card.making.made(), "the words are gone");
    assert!(!card.making.pass().holds_any(), "the passphrase is gone");
    assert_eq!(card.making.words(), 12);
    assert_eq!(card.making.way(), Way::Device);
    assert_eq!(count_row(&f, &tv, &s).map(|r| r.1), Some(Some(0)));
    let drawn = drawn_presses(&f, &tv, &s);
    assert!(drawn.contains(&Press::Making(P::Draw)), "the pad is back");
    assert!(
        !drawn.contains(&Press::AddPassphrase),
        "no pair before words"
    );
    make_words(&mut f, &c, 9);
    assert!(
        !drawn_presses(&f, &tv, &s)
            .iter()
            .any(|p| matches!(p, Press::Pass(_))),
        "the pair is closed again"
    );
}

/// Invariant: The passphrase pair is not drawn and takes no press or key before Add a passphrase; pressed, both fields are drawn and Add a passphrase is not; a passphrase typed keeps Cancel asking.
/// Regression: The pair stands open under every key made, or a key typed reaches it before the person asked for a passphrase.
/// Owner: app
#[test]
fn the_pair_opens_with_add_a_passphrase() {
    use faraday_pass_field::{Press as Pp, Which};
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    let mut f = card_with_words(&c, 7);
    let pairs = |f: &MakeWallet| {
        faraday_app_test::with_show(|show| {
            f.card(&c.view, show)
                .0
                .iter()
                .filter(|b| matches!(b, Block::Pass(_)))
                .count()
        })
    };
    let typed = Press::PassKey(faraday_port::event::Typed {
        key: Key::Char('p'),
        by: faraday_port::event::KeyBy::Screen,
    });
    assert_eq!(pairs(&f), 0);
    assert!(refused(&f, &c, Press::Pass(Pp::Box(Which::First))).is_some());
    assert!(refused(&f, &c, typed.clone()).is_some());
    let _ = StepFlow::own(&mut f, Own::from(typed.clone()), &c);
    assert!(!f.card.as_ref().is_some_and(|k| k.making.pass().holds_any()));
    tap(&mut f, &tv, &s, Press::AddPassphrase);
    assert_eq!(pairs(&f), 2);
    assert!(!drawn_presses(&f, &tv, &s).contains(&Press::AddPassphrase));
    tap(&mut f, &tv, &s, Press::Pass(Pp::Box(Which::First)));
    let _ = press(&mut f, &c, typed);
    assert!(f.card.as_ref().is_some_and(|k| k.making.pass().holds_any()));
    assert!(asks(&f), "Cancel asks over a typed passphrase");
}

/// Invariant: The card's filled button reads Make the wallet on a single key and Lock in on a multisig's slot.
/// Regression: A single key's card reads Lock in, though its press makes the wallet at once.
/// Owner: app
#[test]
fn the_filled_button_is_named_for_the_kind() {
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let en = &faraday_strings::EN;
    let single = card_with_words(&c, 7);
    assert_eq!(
        label_of(&single, &tv, &s, &Press::Lock).as_deref(),
        Some(en.create_make_the_wallet_button)
    );
    let mut multi = on_the_card(&tv, &s);
    make_words(&mut multi, &c, 7);
    assert_eq!(
        label_of(&multi, &tv, &s, &Press::Lock).as_deref(),
        Some(en.create_lock_button)
    );
}

/// Invariant: Other ways is drawn once a count is chosen and opens the making's ways on the card; the Hex way chosen there draws the hex pad; the multisig's Key 2 opens the same making with no count chosen.
/// Regression: The other ways are unreachable from the card, so a slot's key can be made only from dice, or a second slot's card keeps the first one's count.
/// Owner: app
#[test]
fn other_ways_opens_the_ways_on_the_card() {
    let (tv, s) = (view(), Session::of(&[0]));
    let mut f = on_the_card(&tv, &s);
    tap(&mut f, &tv, &s, Press::OtherWays);
    tap(&mut f, &tv, &s, Press::Making(P::Way(Way::Hex.index())));
    let drawn = drawn_presses(&f, &tv, &s);
    assert!(drawn.contains(&Press::Making(P::Hex('a'))));
    assert!(!drawn.contains(&Press::OtherWays), "pressed once");
    // Someone else later puts Key 1's making away.
    tap(&mut f, &tv, &s, Press::SlotLater(0));
    tap(&mut f, &tv, &s, Press::KeyOnCard(1));
    assert_eq!(count_row(&f, &tv, &s).map(|r| r.1), Some(None));
    assert!(!drawn_presses(&f, &tv, &s).contains(&Press::OtherWays));
}

/// Invariant: Enter on the card is Make the words: refused while entries are still to come, it makes them once the last is in.
/// Regression: Enter typed on the card does nothing, so a person entering hex on a keyboard must reach for the screen to make the words.
/// Owner: app
#[test]
fn enter_makes_the_words_once_the_entries_are_in() {
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let mut f = on_the_card(&tv, &s);
    tap(&mut f, &tv, &s, Press::OtherWays);
    tap(&mut f, &tv, &s, Press::Making(P::Way(Way::Hex.index())));
    let _ = StepFlow::own(&mut f, Own::Key(Key::Enter), &c);
    assert!(!f.card.as_ref().is_some_and(|k| k.making.made()));
    for _ in 0..32 {
        let _ = StepFlow::own(&mut f, Own::Key(Key::Char('0')), &c);
    }
    let _ = StepFlow::own(&mut f, Own::Key(Key::Enter), &c);
    assert!(f.card.as_ref().is_some_and(|k| k.making.made()));
}

type Run = faraday_kernel::Flow<MakeWallet>;

/// The flow as the runner holds it, on Kind.
fn run(tv: &TestView, s: &Session) -> Run {
    use faraday_kernel::{Carried, Feature};
    <MakeWallet as Feature>::start(&mut Carried::empty(), &cx(tv, s)).0
}

/// A message routed through the flow as the runner routes it.
fn send(flow: &mut Run, tv: &TestView, s: &Session, m: FlowMsg<Step, Own>) {
    let _ = faraday_kernel::route::<MakeWallet>(flow, m, &cx(tv, s));
}

/// A press the screen draws, routed through the flow.
#[track_caller]
fn run_tap(flow: &mut Run, tv: &TestView, s: &Session, p: Press) {
    assert!(
        drawn_presses(flow.inner(), tv, s).contains(&p),
        "the screen draws the press"
    );
    send(flow, tv, s, FlowMsg::Own(Own::from(p)));
}

/// The drawn live Continue, pressed.
fn run_on(flow: &mut Run, tv: &TestView, s: &Session) {
    let p = live_continue(flow.inner(), tv, s).expect("a live Continue is drawn");
    send(flow, tv, s, p.into());
}

/// The container's Back, pressed.
fn run_back(flow: &mut Run, tv: &TestView, s: &Session) {
    send(flow, tv, s, FlowPress::<Step, Press>::Back.into());
}

/// A 2-of-3 multisig on Keys, Keys 1 and 2 left for later, the card open on Key 3 with a count
/// chosen.
fn card_on_key_3(tv: &TestView, s: &Session) -> Run {
    let mut flow = run(tv, s);
    run_tap(&mut flow, tv, s, Press::MoreKinds);
    run_tap(&mut flow, tv, s, Press::Kind(NewKind::Multi.index()));
    assert_eq!(flow.inner().draft.slots.len(), 3, "a 2-of-3");
    run_on(&mut flow, tv, s);
    assert_eq!(flow.inner().at, Step::Keys);
    run_tap(&mut flow, tv, s, Press::SlotLater(0));
    run_tap(&mut flow, tv, s, Press::SlotLater(1));
    run_tap(&mut flow, tv, s, Press::KeyOnCard(2));
    run_tap(&mut flow, tv, s, Press::Making(P::Words(12)));
    run_tap(&mut flow, tv, s, Press::Making(P::Typing(false)));
    flow
}

/// Invariant: A card whose slot the key count no longer reaches is put away with its making: after Keys −1 under a card on Key 3, nothing of its words or passphrase is held, digits and Enter typed at Keys change nothing, and Keys +1 draws Key 3 empty.
/// Regression: The card's words and passphrase stay held under no drawn slot, take keys typed at Keys and come back under Key 3 when the count is raised again.
/// Owner: app
#[test]
fn fewer_keys_put_away_the_card_on_a_slot_that_goes() {
    use faraday_key_making::Msg as M;
    use faraday_pass_field::{Press as Pp, Which};
    let (tv, s) = (view(), Session::of(&[0]));
    let mut flow = card_on_key_3(&tv, &s);
    run_tap(&mut flow, &tv, &s, Press::OtherWays);
    run_tap(
        &mut flow,
        &tv,
        &s,
        Press::Making(P::Way(Way::Device.index())),
    );
    run_tap(&mut flow, &tv, &s, Press::Making(P::Draw));
    let drawn = M::Drawn(Ok(faraday_port::bytes::Bytes::new(vec![7; 32])));
    send(&mut flow, &tv, &s, FlowMsg::Own(Own::Making(drawn)));
    run_tap(&mut flow, &tv, &s, Press::Making(P::Finish));
    run_tap(&mut flow, &tv, &s, Press::AddPassphrase);
    run_tap(&mut flow, &tv, &s, Press::Pass(Pp::Box(Which::First)));
    let typed = Press::PassKey(faraday_port::event::Typed {
        key: Key::Char('p'),
        by: faraday_port::event::KeyBy::Screen,
    });
    send(&mut flow, &tv, &s, FlowMsg::Own(Own::from(typed)));
    assert!(
        flow.inner()
            .card
            .as_ref()
            .is_some_and(|k| k.making.made() && k.making.pass().holds_any()),
        "words made and a passphrase typed on Key 3"
    );
    run_back(&mut flow, &tv, &s);
    assert_eq!(flow.inner().at, Step::Quorum);
    run_tap(&mut flow, &tv, &s, Press::N(-1));
    assert!(flow.inner().card.is_none(), "no card past the last slot");
    run_on(&mut flow, &tv, &s);
    assert_eq!(flow.inner().at, Step::Keys);
    for key in [Key::Char('3'), Key::Char('1'), Key::Enter] {
        send(&mut flow, &tv, &s, FlowMsg::Own(Own::Key(key)));
    }
    assert!(
        flow.inner().card.is_none(),
        "keys typed at Keys feed no card"
    );
    run_back(&mut flow, &tv, &s);
    run_tap(&mut flow, &tv, &s, Press::N(1));
    run_on(&mut flow, &tv, &s);
    assert!(
        flow.inner().card.is_none(),
        "Key 3 comes back with no making"
    );
    assert!(drawn_presses(flow.inner(), &tv, &s).contains(&Press::KeyOnCard(2)));
}

/// Invariant: A single key's kind chosen under a card on a multisig's Key 3 puts the card away with its making.
/// Regression: The card's rolls stay held under a slot the single key's wallet does not have.
/// Owner: app
#[test]
fn a_single_kind_puts_away_the_card_on_a_slot_that_goes() {
    let (tv, s) = (view(), Session::of(&[0]));
    let mut flow = card_on_key_3(&tv, &s);
    run_tap(&mut flow, &tv, &s, Press::Making(P::Roll(1)));
    assert!(
        flow.inner()
            .card
            .as_ref()
            .is_some_and(|k| k.making.entered_any())
    );
    run_back(&mut flow, &tv, &s);
    run_back(&mut flow, &tv, &s);
    assert_eq!(flow.inner().at, Step::Kind);
    run_tap(
        &mut flow,
        &tv,
        &s,
        Press::Kind(NewKind::NativeSegwit.index()),
    );
    assert!(
        flow.inner().card.is_none(),
        "no card past the single key's slot"
    );
}

/// A single key backed up as words, the flow on Keys with its card open on 12 words and one roll
/// in.
fn single_on_rolls(tv: &TestView, s: &Session) -> Run {
    let mut flow = run(tv, s);
    run_tap(&mut flow, tv, s, Press::Kind(NewKind::NativeSegwit.index()));
    run_tap(&mut flow, tv, s, Press::Backup(Form::Words.code()));
    assert_eq!(flow.inner().at, Step::Keys);
    run_tap(&mut flow, tv, s, Press::Making(P::Words(12)));
    run_tap(&mut flow, tv, s, Press::Making(P::Typing(false)));
    run_tap(&mut flow, tv, s, Press::Making(P::Roll(2)));
    assert!(
        flow.inner()
            .card
            .as_ref()
            .is_some_and(|k| k.making.entered_any())
    );
    flow
}

/// Invariant: Another backup form chosen under the card puts it away with its making: after Codex32 is chosen over words made from rolls and a passphrase typed, no card is open, nothing of the words or the passphrase is held, and New key on Keys asks for the codex32 worksheet instead of a card.
/// Regression: The words card stays live under a codex32 backup, and Make the wallet makes a single key from words though its backup is codex32 shares.
/// Owner: app
#[test]
fn another_backup_form_puts_away_the_card() {
    use faraday_pass_field::{Press as Pp, Which};
    let (tv, s) = (view(), Session::of(&[]));
    let mut flow = single_on_rolls(&tv, &s);
    while !flow.inner().card.as_ref().is_some_and(|k| k.making.ready()) {
        run_tap(&mut flow, &tv, &s, Press::Making(P::Roll(2)));
    }
    run_tap(&mut flow, &tv, &s, Press::Making(P::Finish));
    run_tap(&mut flow, &tv, &s, Press::AddPassphrase);
    run_tap(&mut flow, &tv, &s, Press::Pass(Pp::Box(Which::First)));
    let typed = Press::PassKey(faraday_port::event::Typed {
        key: Key::Char('p'),
        by: faraday_port::event::KeyBy::Screen,
    });
    send(&mut flow, &tv, &s, FlowMsg::Own(Own::from(typed)));
    assert!(
        flow.inner()
            .card
            .as_ref()
            .is_some_and(|k| k.making.made() && k.making.pass().holds_any()),
        "words made and a passphrase typed"
    );
    run_back(&mut flow, &tv, &s);
    assert_eq!(flow.inner().at, Step::BackupForm);
    run_tap(&mut flow, &tv, &s, Press::Backup(Form::Codex32.code()));
    assert_eq!(flow.inner().at, Step::Keys);
    assert!(flow.inner().card.is_none(), "no card under codex32");
    assert!(
        refused(flow.inner(), &cx(&tv, &s), Press::KeyOnCard(0)).is_none(),
        "New key asks for the worksheet"
    );
}

/// Invariant: Another kind chosen under the card on a slot that stays puts it away with its rolls, and a kind that keeps a single key backed up as words stands a fresh making there, no count chosen and nothing rolled; the kind already ticked, pressed again, keeps the card and its rolls.
/// Regression: Native SegWit changed to Taproot keeps the rolls entered for the old kind's key, or the default taken by pressing it again drops them.
/// Owner: app
#[test]
fn another_kind_puts_away_the_card_and_the_same_kind_keeps_it() {
    let (tv, s) = (view(), Session::of(&[]));
    let mut flow = single_on_rolls(&tv, &s);
    run_back(&mut flow, &tv, &s);
    run_back(&mut flow, &tv, &s);
    assert_eq!(flow.inner().at, Step::Kind);
    run_tap(
        &mut flow,
        &tv,
        &s,
        Press::Kind(NewKind::NativeSegwit.index()),
    );
    run_tap(&mut flow, &tv, &s, Press::Backup(Form::Words.code()));
    assert_eq!(flow.inner().at, Step::Keys);
    assert!(
        flow.inner()
            .card
            .as_ref()
            .is_some_and(|k| k.slot == 0 && k.making.entered_any()),
        "the same kind and form keep the card and its rolls"
    );
    run_back(&mut flow, &tv, &s);
    run_back(&mut flow, &tv, &s);
    run_tap(&mut flow, &tv, &s, Press::MoreKinds);
    run_tap(&mut flow, &tv, &s, Press::Kind(NewKind::Taproot.index()));
    assert_eq!(flow.inner().draft.slots.len(), 1, "the slot stays");
    assert!(
        !flow
            .inner()
            .card
            .as_ref()
            .is_some_and(|k| k.making.entered_any()),
        "another kind drops the rolls"
    );
    run_tap(&mut flow, &tv, &s, Press::Backup(Form::Words.code()));
    assert_eq!(flow.inner().at, Step::Keys);
    assert_eq!(
        count_row(flow.inner(), &tv, &s).map(|r| r.1),
        Some(None),
        "a fresh making, no count chosen"
    );
    assert_eq!(progress(flow.inner()).0, 0, "nothing rolled");
}
