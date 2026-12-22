//! The making on Make a new wallet's Keys card standing in place of New key with no press (F282,
//! Where): on a single key backed up as words, and on a multisig's Key 1 while no slot holds a key
//! made here. Every press is one the card draws.

use super::run::{Run, begun, card, onward};
use super::vault_key::{about, on_keys, shelf, vault_pressed};
use super::*;
use crate::draft::Source;
use faraday_key_making::{Press as P, Way};
use faraday_port::event::Key;

/// A press the card draws, sent through the flow's gate.
#[track_caller]
fn tap(f: &mut MakeWallet, tv: &TestView, s: &Session, p: Press) -> Fx {
    assert!(
        drawn_presses(f, tv, s).contains(&p),
        "the card draws the press"
    );
    press(f, &cx(tv, s), p)
}

/// The count row as drawn: the count chosen, if any. None when no count row is drawn.
fn count_row(f: &MakeWallet, tv: &TestView, s: &Session) -> Option<Option<usize>> {
    let c = cx(tv, s);
    faraday_app_test::with_show(|show| {
        f.card(&c.view, show).0.into_iter().find_map(|b| match b {
            Block::Segmented(row)
                if row
                    .segments
                    .items
                    .iter()
                    .any(|(_, p)| matches!(p, FlowPress::Own(Press::Making(P::Words(_))))) =>
            {
                Some(row.segments.chosen)
            }
            _ => None,
        })
    })
}

/// Whether the step's pick draws a held key's row, and the place in the card's blocks of the
/// count row: the template draws the pick before the card's blocks.
fn held_row_and_count(
    f: &MakeWallet,
    tv: &TestView,
    s: &Session,
) -> (Option<usize>, Option<usize>) {
    let c = cx(tv, s);
    faraday_app_test::with_show(|show| {
        let held = faraday_present::pick_of(f, StepFlow::at(f), &c.view, show).and_then(|pick| {
            pick.groups().iter().flat_map(|g| g.rows()).position(|r| {
                matches!(
                    r.offered(),
                    faraday_organisms::Offered::Yes(FlowPress::Own(Press::SlotHere(..)))
                )
            })
        });
        let count = f.card(&c.view, show).0.iter().position(|b| {
            matches!(b, Block::Segmented(row) if row.segments.items.iter().any(|(_, p)| {
                matches!(p, FlowPress::Own(Press::Making(P::Words(_))))
            }))
        });
        (held, count)
    })
}

/// The label the card draws on the press `p`.
fn label_of(f: &MakeWallet, tv: &TestView, s: &Session, p: &Press) -> Option<String> {
    let c = cx(tv, s);
    faraday_app_test::with_show(|show| {
        f.card(&c.view, show).0.into_iter().find_map(|b| match b {
            Block::Buttons(list) => list.into_iter().find_map(|b| match &b.offered {
                faraday_organisms::Offered::Yes(FlowPress::Own(q))
                | faraday_organisms::Offered::Refused(FlowPress::Own(q), _)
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

fn entered(f: &MakeWallet) -> bool {
    f.card.as_ref().is_some_and(|k| k.making.entered_any())
}

/// A 2-of-2 multisig on Keys through its drawn Kind and N. Quorum's Continue is checked drawn
/// and live, then moved on by the flow's own `forward`: `run::onward` sends through the runner,
/// which owns its flow, and these tests hold the bare flow.
fn multi_on_keys(tv: &TestView, s: &Session) -> MakeWallet {
    let mut f = MakeWallet::past_vault();
    let _ = tap(&mut f, tv, s, Press::Kind(NewKind::Multi.index()));
    let _ = tap(&mut f, tv, s, Press::N(-1));
    assert!(
        live_continue(&f, tv, s).is_some(),
        "Quorum draws a live Continue"
    );
    let _ = forward(&mut f, &cx(tv, s)).expect("Quorum moves on");
    assert_eq!(f.at, Step::Keys);
    f
}

/// Key 1's making locked in from the hex pad under Other ways, and the session's answer: the
/// key it added is the session's key at place 0.
fn lock_in_key_1(f: &mut MakeWallet, tv: &TestView, s: &Session) {
    let _ = tap(f, tv, s, Press::Making(P::Words(12)));
    let _ = tap(f, tv, s, Press::Making(P::Typing(false)));
    let _ = tap(f, tv, s, Press::OtherWays);
    let _ = tap(f, tv, s, Press::Making(P::Way(Way::Hex.index())));
    for _ in 0..32 {
        let _ = tap(f, tv, s, Press::Making(P::Hex('0')));
    }
    let _ = tap(f, tv, s, Press::Making(P::Finish));
    let c = cx(tv, s);
    let mut fx = tap(f, tv, s, Press::Lock);
    let _ = answer(
        f,
        &c,
        &mut fx,
        session_done(Done::AddKey(Ok(s.id(0)))),
        |_| {},
    );
    assert_eq!(
        f.draft.slots[0],
        Source::Here(s.fp(0)),
        "Key 1 holds the key"
    );
}

/// Invariant: A single key backed up as words stands its making on the slot when Keys opens, with no press: the count row with neither count chosen, no New key and no Change, both refused; a key the session holds is the step's pick, drawn before the making.
/// Regression: Keys opens on New key and the person must press it to make the key, or the making in place can be put away by a Change that leaves the slot with nothing to make its key.
/// Owner: app
#[test]
fn a_single_keys_slot_holds_the_making_when_keys_opens() {
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    let _ = tap(&mut f, &tv, &s, Press::Kind(NewKind::NativeSegwit.index()));
    let _ = tap(&mut f, &tv, &s, Press::Backup(Form::Words.code()));
    assert_eq!(f.at, Step::Keys);
    assert_eq!(
        count_row(&f, &tv, &s),
        Some(None),
        "the count, neither chosen"
    );
    let drawn = drawn_presses(&f, &tv, &s);
    assert!(!drawn.contains(&Press::KeyOnCard(0)), "no New key");
    assert!(!drawn.contains(&Press::CardAway), "no Change");
    assert!(refused(&f, &c, Press::KeyOnCard(0)).is_some());
    assert!(refused(&f, &c, Press::CardAway).is_some());
    // A key the session holds: its row stands above the making.
    let (held, count) = held_row_and_count(&f, &tv, &s);
    let (held, count) = (
        held.expect("the held key's row"),
        count.expect("the count row"),
    );
    let _ = (held, count);
}

/// Invariant: A multisig's Key 1 stands its making in place with Scan its xpub, Type or paste an xpub and Someone else later after it; once Key 1 holds a key, Key 2 draws Scan its xpub and New words and no making, and New words opens Key 2's card with no count chosen and with Change, which puts it away without a making on Key 1.
/// Regression: The making stands on every empty slot, or Key 2 reads New key, or a card opened by New words has no way back.
/// Owner: app
#[test]
fn a_multisigs_key_1_holds_the_making_and_the_next_slot_offers_new_words() {
    let en = &faraday_strings::EN;
    let (tv, s) = (view(), Session::of(&[0]));
    let mut f = multi_on_keys(&tv, &s);
    assert_eq!(count_row(&f, &tv, &s), Some(None), "Key 1's making");
    let drawn = drawn_presses(&f, &tv, &s);
    for (i, p) in [Press::Scan(0), Press::XpubOpen(0), Press::SlotLater(0)]
        .iter()
        .enumerate()
    {
        assert!(drawn.contains(p), "way {i} is drawn after the making");
    }
    assert!(!drawn.contains(&Press::KeyOnCard(0)));
    lock_in_key_1(&mut f, &tv, &s);
    assert_eq!(f.draft.pick_open(), Some(1));
    assert_eq!(count_row(&f, &tv, &s), None, "no making on Key 2");
    let drawn = drawn_presses(&f, &tv, &s);
    assert!(drawn.contains(&Press::Scan(1)));
    assert_eq!(
        label_of(&f, &tv, &s, &Press::KeyOnCard(1)).as_deref(),
        Some(en.create_new_words)
    );
    let _ = tap(&mut f, &tv, &s, Press::KeyOnCard(1));
    assert_eq!(count_row(&f, &tv, &s), Some(None), "Key 2's card, no count");
    assert!(
        drawn_presses(&f, &tv, &s).contains(&Press::CardAway),
        "with Change"
    );
    let _ = tap(&mut f, &tv, &s, Press::CardAway);
    assert!(f.card.is_none(), "Key 1 holds a key: no making");
}

/// Invariant: Key 1 makes in place only while no slot holds a key made here (one the session holds until its backup): such a key in Key 2 leaves Key 1 with Scan its xpub and New words; a key not held so leaves Key 1 making; Key 2 cleared brings the making back.
/// Regression: Every multisig's Key 1 is made in place, even beside a key just made that waits for its backup, or the making never returns once Key 2 is emptied.
/// Owner: app
#[test]
fn key_1_makes_in_place_only_while_no_slot_holds_a_key_made_here() {
    for made_here in [true, false] {
        let s = if made_here {
            Session::of(&[0]).kept_until_backup(&[0])
        } else {
            Session::of(&[0])
        };
        let tv = view();
        let mut f = multi_on_keys(&tv, &s);
        assert_eq!(count_row(&f, &tv, &s), Some(None), "Key 1's making");
        // Key 2 has no row while it is empty: its key is taken as the first empty slot's would
        // be, by opening it.
        let _ = press(&mut f, &cx(&tv, &s), Press::SlotPick(1));
        let _ = tap(&mut f, &tv, &s, Press::SlotHere(1, s.fp(0)));
        assert_eq!(f.draft.pick_open(), Some(0));
        let drawn = drawn_presses(&f, &tv, &s);
        if made_here {
            assert_eq!(
                count_row(&f, &tv, &s),
                None,
                "no making beside a key made here"
            );
            assert!(drawn.contains(&Press::Scan(0)));
            assert!(drawn.contains(&Press::KeyOnCard(0)), "New words on Key 1");
        } else {
            assert_eq!(count_row(&f, &tv, &s), Some(None), "Key 1 makes in place");
            assert!(!drawn.contains(&Press::KeyOnCard(0)));
        }
        let _ = tap(&mut f, &tv, &s, Press::SlotPick(1));
        let _ = tap(&mut f, &tv, &s, Press::SlotClear(1));
        assert_eq!(count_row(&f, &tv, &s), Some(None), "the making is back");
    }
}

/// Invariant: A making stands only on the slot drawn: on a multisig, Key 1 left for later, New words on Key 2 with rolls, then Change on Key 1 (Discard on its question) and Clear put Key 2's making away wiped and stand a fresh one on Key 1, and digits typed and Enter make nothing on Key 2.
/// Regression: Key 2's card is kept with its rolls under a slot no longer drawn, Key 1 has no making in place, and keys typed go on making Key 2's words out of sight.
/// Owner: app
#[test]
fn a_making_on_a_slot_no_longer_drawn_is_put_away_and_key_1_stands_its_own() {
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    let mut f = multi_on_keys(&tv, &s);
    let _ = tap(&mut f, &tv, &s, Press::SlotLater(0));
    let _ = tap(&mut f, &tv, &s, Press::KeyOnCard(1));
    let _ = tap(&mut f, &tv, &s, Press::Making(P::Words(12)));
    let _ = tap(&mut f, &tv, &s, Press::Making(P::Typing(false)));
    for _ in 0..3 {
        let _ = tap(&mut f, &tv, &s, Press::Making(P::Roll(2)));
    }
    assert!(entered(&f), "Key 2's making holds the rolls");
    let _ = tap(&mut f, &tv, &s, Press::SlotPick(0));
    // Key 1 opened over the rolls asks first; Discard opens it.
    let _ = tap(&mut f, &tv, &s, Press::MakingDiscard);
    let _ = tap(&mut f, &tv, &s, Press::SlotClear(0));
    assert_eq!(f.draft.pick_open(), Some(0), "Key 1 is the slot drawn");
    assert_eq!(
        count_row(&f, &tv, &s),
        Some(None),
        "Key 1's making in place"
    );
    assert!(
        f.card.as_ref().is_some_and(|k| k.slot == 0),
        "no card stands on Key 2"
    );
    assert!(!entered(&f), "the making on Key 1 is fresh");
    for k in [Key::Char('3'), Key::Char('5'), Key::Enter] {
        let _ = seen(StepFlow::own(&mut f, Own::Key(k), &c));
    }
    assert!(!entered(&f), "the keys typed make nothing");
    assert_eq!(f.draft.slots[1], Source::Empty, "Key 2 is still empty");
    assert!(
        f.card
            .as_ref()
            .is_some_and(|k| k.slot == 0 && !k.making.made())
    );
}

/// Invariant: A slot filled another way puts away the making on it, and the slot emptied again stands a fresh one: Someone else later and its Clear, a cosigner's xpub typed and followed, and a vault key, whose load out stands no making, its Gone answer a fresh one and its Ok answer the key.
/// Regression: The making stays under a slot that holds a cosigner or a vault key, so its rolls stand under a key they never make, or the slot emptied again has nothing to make its key.
/// Owner: app
#[test]
fn a_slot_filled_another_way_puts_away_its_making_and_an_emptied_one_brings_it_back() {
    use faraday_kernel::session::VaultKeyRefusal;
    // Someone else later, then its Clear.
    let (tv, s) = (view(), Session::of(&[0]));
    let mut f = multi_on_keys(&tv, &s);
    let _ = tap(&mut f, &tv, &s, Press::Making(P::Words(12)));
    let _ = tap(&mut f, &tv, &s, Press::Making(P::Typing(false)));
    let _ = tap(&mut f, &tv, &s, Press::Making(P::Roll(2)));
    let _ = tap(&mut f, &tv, &s, Press::SlotLater(0));
    assert!(f.card.is_none(), "the making is put away");
    let _ = tap(&mut f, &tv, &s, Press::SlotPick(0));
    let _ = tap(&mut f, &tv, &s, Press::SlotClear(0));
    assert_eq!(count_row(&f, &tv, &s), Some(None), "a fresh making");
    assert!(!entered(&f));
    // A cosigner's xpub typed into Key 1's field and followed.
    let text = Session::of(&[1]).text(0, NewKind::Multi, 0);
    let c = cx(&tv, &s);
    let _ = tap(&mut f, &tv, &s, Press::Making(P::Words(12)));
    let _ = tap(&mut f, &tv, &s, Press::Making(P::Typing(false)));
    let _ = tap(&mut f, &tv, &s, Press::XpubOpen(0));
    for ch in text.as_str().chars() {
        let _ = seen(StepFlow::own(&mut f, Own::Key(Key::Char(ch)), &c));
    }
    let mut fx = seen(StepFlow::own(&mut f, Own::Key(Key::Enter), &c));
    let _ = answer(
        &mut f,
        &c,
        &mut fx,
        session_done(Done::Follow(Ok(Followed::Same))),
        |_| {},
    );
    assert_eq!(f.draft.slots[0], Source::Cosigner(text));
    assert!(f.card.is_none(), "the cosigner's key puts the making away");
    // A vault key pressed over rolls: the making goes and the load is out.
    let tv = view().with_vaults(Box::new(shelf()));
    let ses = Session::of(&[0, 1]);
    let c = cx(&tv, &ses);
    for gone in [true, false] {
        let mut r = on_keys(&tv, &ses);
        let _ = card(&mut r, &tv, &ses, Press::Making(P::Words(12)));
        let _ = card(&mut r, &tv, &ses, Press::Making(P::Typing(false)));
        let _ = card(&mut r, &tv, &ses, Press::Making(P::Roll(1)));
        let answer = vault_pressed(&mut r, &tv, &ses);
        assert!(r.inner().card.is_none(), "no making while the load is out");
        let given = if gone {
            Err(VaultKeyRefusal::Gone)
        } else {
            Ok(about())
        };
        let (msg, _) = answer(session_done(Done::LoadVaultKey(given)));
        let _ = seen(faraday_kernel::route::<MakeWallet>(&mut r, msg, &c));
        if gone {
            assert_eq!(
                count_row(r.inner(), &tv, &ses),
                Some(None),
                "a fresh making"
            );
            assert!(!entered(r.inner()));
        } else {
            assert_eq!(r.inner().draft.slots[0], Source::Here(about()));
            assert!(r.inner().card.is_none(), "the key, no card");
        }
    }
}

/// Invariant: The making placed before Keys takes no press off Keys: at Quorum a count, a roll and Other ways are refused; on Keys the count is offered; Back over rolls asks, and once Go back is answered no card stands and no roll, count or Other ways is taken at Quorum.
/// Regression: A roll or a count sent at Quorum changes a making the person cannot see.
/// Owner: app
#[test]
fn the_card_takes_presses_only_at_keys() {
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    let mut r: Run = begun(&c);
    let _ = card(&mut r, &tv, &s, Press::Kind(NewKind::Multi.index()));
    assert_eq!(r.inner().at, Step::Quorum);
    assert!(r.inner().card.is_some(), "the making is placed");
    for (i, p) in [
        Press::Making(P::Words(12)),
        Press::Making(P::Roll(1)),
        Press::OtherWays,
    ]
    .into_iter()
    .enumerate()
    {
        assert!(
            refused(r.inner(), &c, p).is_some(),
            "press {i} is refused at Quorum"
        );
    }
    let _ = onward(&mut r, &tv, &s);
    assert_eq!(r.inner().at, Step::Keys);
    assert!(refused(r.inner(), &c, Press::Making(P::Words(12))).is_none());
    let _ = card(&mut r, &tv, &s, Press::Making(P::Words(12)));
    let _ = card(&mut r, &tv, &s, Press::Making(P::Typing(false)));
    let _ = card(&mut r, &tv, &s, Press::Making(P::Roll(1)));
    assert!(
        refused(r.inner(), &c, Press::OtherWays).is_none(),
        "Other ways at Keys"
    );
    let _ = super::run::send(&mut r, &c, FlowPress::Back);
    assert!(r.clearing().is_some(), "Back asks before the rolls go");
    let _ = super::run::send(&mut r, &c, FlowPress::ClearSure);
    assert_eq!(r.inner().at, Step::Quorum);
    assert!(r.inner().card.is_none(), "Go back put the making away");
    for (i, p) in [
        Press::Making(P::Roll(2)),
        Press::Making(P::Words(24)),
        Press::OtherWays,
    ]
    .into_iter()
    .enumerate()
    {
        assert!(
            refused(r.inner(), &c, p).is_some(),
            "press {i} is refused after Back"
        );
    }
}

/// Invariant: Key 1's typed-xpub field and its making take keys one at a time, the one pressed last: a digit typed into the open field is no roll, and after Escape it is one; the field opened draws the passphrase pair unfocused, and the pair's box pressed closes the field and takes the keys typed.
/// Regression: A digit typed into a cosigner's xpub is also taken as a roll, or the passphrase and the xpub field both stand focused, so keys go to one the person did not press.
/// Owner: app
#[test]
fn the_xpub_field_and_the_making_on_key_1_take_keys_one_at_a_time() {
    use faraday_pass_field::{Press as Pp, Which};
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    let progress = |f: &MakeWallet| f.card.as_ref().map_or(0, |k| k.making.progress().0);
    let mut f = multi_on_keys(&tv, &s);
    let _ = tap(&mut f, &tv, &s, Press::Making(P::Words(12)));
    let _ = tap(&mut f, &tv, &s, Press::Making(P::Typing(false)));
    let _ = tap(&mut f, &tv, &s, Press::Making(P::Roll(1)));
    assert_eq!(progress(&f), 1);
    let _ = tap(&mut f, &tv, &s, Press::XpubOpen(0));
    let _ = StepFlow::own(&mut f, Own::Key(Key::Char('3')), &c);
    assert_eq!(progress(&f), 1, "a digit typed into the field is no roll");
    let _ = StepFlow::own(&mut f, Own::Key(Key::Escape), &c);
    assert!(f.draft.xpub_slot.is_none());
    let _ = StepFlow::own(&mut f, Own::Key(Key::Char('3')), &c);
    assert_eq!(progress(&f), 2, "after Escape a digit is a roll");
    // Words made, the passphrase pair pressed, then the field.
    let mut f = multi_on_keys(&tv, &s);
    make_words(&mut f, &c, 7);
    let _ = tap(&mut f, &tv, &s, Press::AddPassphrase);
    let _ = tap(&mut f, &tv, &s, Press::Pass(Pp::Box(Which::First)));
    let focused = |f: &MakeWallet| {
        faraday_app_test::with_show(|show| {
            f.card(&c.view, show)
                .0
                .iter()
                .filter(|b| matches!(b, Block::Pass(m) if m.focused))
                .count()
        })
    };
    assert_eq!(focused(&f), 1);
    let _ = tap(&mut f, &tv, &s, Press::XpubOpen(0));
    assert_eq!(focused(&f), 0, "the pair gives up the keys to the field");
    let _ = tap(&mut f, &tv, &s, Press::Pass(Pp::Box(Which::First)));
    assert!(f.draft.xpub_slot.is_none(), "the field is gone");
    assert_eq!(focused(&f), 1);
    let typed = Press::PassKey(faraday_port::event::Typed {
        key: Key::Char('p'),
        by: faraday_port::event::KeyBy::Screen,
    });
    let _ = press(&mut f, &c, typed);
    assert!(
        f.card.as_ref().is_some_and(|k| k.making.pass().holds_any()),
        "the key reaches the pair"
    );
}

/// Invariant: A page left with a count and rolls on the making in place keeps them until a lock; the creation ended by the person stands a fresh making on slot 0 again: no count, no entries and nothing typed held.
/// Regression: The rolls were gone when the person came back to the creation, or a cancelled creation left the slot with nothing to make its key or with the rolls the person gave up.
/// Owner: app
#[test]
fn a_page_left_keeps_the_making_in_place_and_a_discard_leaves_it_fresh() {
    let (tv, s) = (view(), Session::of(&[]));
    let mut f = MakeWallet::past_vault();
    let _ = tap(&mut f, &tv, &s, Press::Kind(NewKind::NativeSegwit.index()));
    let _ = tap(&mut f, &tv, &s, Press::Backup(Form::Words.code()));
    let _ = tap(&mut f, &tv, &s, Press::Making(P::Words(12)));
    let _ = tap(&mut f, &tv, &s, Press::Making(P::Typing(false)));
    let _ = tap(&mut f, &tv, &s, Press::Making(P::Roll(3)));
    assert!(entered(&f) && AtLock::holds(&f).typed);
    let _ = faraday_app_test::left(&mut f, &tv.ctx());
    assert!(
        entered(&f) && AtLock::holds(&f).typed,
        "kept while the page is left"
    );
    let _ = faraday_app_test::discarded(&mut f);
    assert!(
        f.card
            .as_ref()
            .is_some_and(|k| k.slot == 0 && k.in_place && !k.length && !k.making.entered_any()),
        "a fresh making stands"
    );
    assert_eq!(count_row(&f, &tv, &s), Some(None));
    assert!(!AtLock::holds(&f).typed, "nothing typed is held");
}

/// Invariant: A cosigner of another network offered over Key 1's making with a roll in is a loss to ask about: the move names no keys kept nowhere as the flow's to carry.
/// Regression: A move carries the draft over rolls the person entered, dropping them without the lock sheet naming them.
/// Owner: app
#[test]
fn a_cosigner_of_another_network_over_rolls_is_not_carried() {
    let other = Session::of(&[2]);
    let text = other.text(0, NewKind::Multi, 0);
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let mut f = multi_on_keys(&tv, &s);
    let _ = tap(&mut f, &tv, &s, Press::Making(P::Words(12)));
    let _ = tap(&mut f, &tv, &s, Press::Making(P::Typing(false)));
    let _ = tap(&mut f, &tv, &s, Press::Making(P::Roll(1)));
    let mut fx = seen(StepFlow::own(&mut f, Own::Offered(0, text), &c));
    let (change, _) = changed(fx.changes.remove(0));
    assert!(matches!(
        some_change(&change),
        session::Change::Follow(Follow(_, carries))
            if !carries.iter().any(|l| l == crate::state::KEYS_KEPT_NOWHERE)
    ));
}

/// Invariant: The field for a typed xpub stands only on the slot drawn, while that slot takes a cosigner's key: a held key pressed for the slot, a kind of one key chosen or fewer keys closes it with what was typed, and a digit typed after it is a roll of the making drawn.
/// Regression: The field stays open under a slot that is filled or gone, so the digits typed for the next slot's key go into it unseen and the making takes none.
/// Owner: app
#[test]
fn an_xpub_field_off_the_slot_drawn_takes_no_key() {
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let rolled = |f: &Run| f.inner().card.as_ref().map(|k| k.making.progress().0);
    let digit = |f: &mut Run| {
        let own = FlowMsg::Own(Own::Key(Key::Char('3')));
        let _ = seen(faraday_kernel::route::<MakeWallet>(f, own, &c));
    };
    for single in [false, true] {
        let mut f = begun(&c);
        let _ = card(&mut f, &tv, &s, Press::Kind(NewKind::Multi.index()));
        let _ = onward(&mut f, &tv, &s);
        let _ = card(&mut f, &tv, &s, Press::XpubOpen(0));
        if single {
            for _ in 0..2 {
                let _ = super::run::send(&mut f, &c, FlowPress::Back);
            }
            let kind = Press::Kind(NewKind::NativeSegwit.index());
            let _ = card(&mut f, &tv, &s, kind);
            let _ = card(&mut f, &tv, &s, Press::Backup(Form::Words.code()));
        } else {
            let _ = card(&mut f, &tv, &s, Press::SlotHere(0, s.fp(0)));
            let _ = card(&mut f, &tv, &s, Press::KeyOnCard(1));
        }
        let _ = card(&mut f, &tv, &s, Press::Making(P::Words(12)));
        let _ = card(&mut f, &tv, &s, Press::Making(P::Typing(false)));
        digit(&mut f);
        assert_eq!(rolled(&f), Some(1), "a single key: {single}");
    }
}
