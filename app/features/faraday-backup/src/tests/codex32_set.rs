//! The codex32 item's set actions (`docs/CODEX32.md` §9.7): Add a share, Replace and Rotate the
//! set, their strings typed into the item's field by its own key route, the draw a new set waits
//! for, and the plan a vault keeps what they make in. The strings are BIP 93's vector 2, as in
//! `tests_codex32.rs`.

use faraday_app_test::{TestView, changed, test_compute, with_show};
use faraday_bip::codex32::Codex32;
use faraday_kernel::session::{Change, Done, NoRandomness};
use faraday_kernel::shared::AnyChange;
use faraday_kernel::vaults::PlanRefusal;
use faraday_kernel::{Ctx, Done as Answer, FlowMsg};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_plan::Item;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_present::{FlowPress, ShowFlow};
use faraday_strings::EN;
use faraday_vault::codex32::State;

use crate::tests::{Held, Run, Seen, go_on, is_done, on, refused, tell};
use crate::tests_codex32::{
    A, C, D, SEED, SHARE_A, SHARE_C, SHARE_D, codex_run, draws, facts_of, held, held_keeping,
    held_with, index, offers, read_made, says, split_again, type_text,
};
use crate::tests_plan::saves;
use crate::{Mark, Own, Press, Refusal};

/// A device with one vault open, which keeps no plan yet: where the set's actions keep what they
/// make.
fn vault_view() -> TestView {
    TestView::device().with_vaults(Box::new(crate::tests_plan::empty_shelf()))
}

/// The strings typed into a set action, as a person types them.
fn type_strings(state: &mut Run, cx: &Ctx<'_>, strings: &[&str]) {
    for s in strings {
        type_text(state, cx, &s[3..]);
    }
}

/// `text` typed into the card's focused field, each key by the field's own route, as the runtime
/// sends a key the field takes.
fn type_on_field(state: &mut Run, cx: &Ctx<'_>, text: &str) {
    for ch in text.chars() {
        let typed = Typed {
            key: Key::Char(ch),
            by: KeyBy::Hardware,
        };
        let press = with_show(|show| {
            let blocks = state.inner().card(&cx.view, show).0;
            blocks.into_iter().find_map(|b| match b {
                Block::Field(f) if f.focused && matches!(f.offered, Offered::Yes(_)) => {
                    f.keys.press(typed)
                }
                _ => None,
            })
        });
        let Some(FlowPress::Own(press)) = press else {
            panic!("the card's field takes its keys by its own route")
        };
        let _ = tell(state, cx, Own::from(press));
    }
}

/// The one change `fx` asks, a draw, with how many bytes it asks and the answer to it as the
/// flow's own message.
fn draw_asked(
    mut fx: Seen,
) -> (
    usize,
    impl FnOnce(Result<Bytes, NoRandomness>) -> Own + use<>,
) {
    assert_eq!(fx.changes.len(), 1, "one change asked");
    let (any, reply) = changed(fx.changes.remove(0));
    let AnyChange::Session(Change::Draw(draw)) = any else {
        panic!("a draw asked")
    };
    (draw.n, move |got| {
        match reply(Answer::Session(Done::Draw(got))).0 {
            FlowMsg::Own(m) => m,
            _ => panic!("the flow's own message"),
        }
    })
}

/// Bytes a draw of `n` gives.
fn drawn_bytes(n: usize) -> Bytes {
    Bytes::new((0..n).map(|b| b as u8 ^ 0x5a).collect::<Vec<u8>>())
}

/// Rotate pressed, both old strings counted held and destroyed: the new set is to be chosen.
fn to_new_set(state: &mut Run, cx: &Ctx<'_>) {
    let _ = tell(state, cx, Own::SetRotate);
    let _ = go_on(state, cx);
    for j in [A, C] {
        assert!(!draws(state, cx, Press::SetMake));
        let _ = tell(state, cx, Own::SetDestroyed(j));
    }
    assert!(draws(state, cx, Press::SetMake));
}

/// The identifier of the plan's set.
fn set_name(state: &Run) -> [u8; 4] {
    let answers = state.inner().answers();
    answers.c32(0).expect("the seed's set").identifier
}

/// Invariant: Add a share takes the set's strings on the item's own field, each key by the field's route, and Make share makes the set's share at the next index the set has not used and keeps it in the plan the vault keeps, even while the checklist's first save has not come back.
/// Regression: The item's fields were drawn dimmed with their keys left to the page, and a share made before the first save came back changed the plan without saving it, so the vault never kept the new share's index.
/// Owner: app
#[test]
fn a_share_is_added_from_its_own_field_and_kept_in_the_vault() {
    let view = vault_view();
    let held = held();
    let cx = on(&view, &held);
    let mut state = codex_run(&cx);
    assert!(offers(&state, &cx, Press::SetAdd));
    let _ = tell(&mut state, &cx, Own::SetAdd);
    for s in [SHARE_A, SHARE_C] {
        assert!(!draws(&state, &cx, Press::SetMake), "too few strings");
        type_on_field(&mut state, &cx, &s[3..]);
    }
    assert!(offers(&state, &cx, Press::SetMake));
    let fx = tell(&mut state, &cx, Own::SetMake);
    assert!(saves(fx.changes).is_empty(), "the first save is still out");
    assert_eq!(read_made(&mut state, &cx, D).as_deref(), Some(SHARE_D));
    // The checklist's save answered: the plan with the new share goes after it.
    let sent = saves(tell(&mut state, &cx, Own::PlanSaved(Ok(()))).changes);
    assert_eq!(sent.len(), 1);
    let kept = sent[0].answers.c32(0).expect("the set");
    assert!(kept.indices.contains(&D));
}

/// Invariant: Replace makes the lost share again at its own index, and the new paper is to be checked though the old one was.
/// Regression: The share made again kept the check of the paper it replaces, so the item read done with the new paper never typed back.
/// Owner: app
#[test]
fn a_share_replaced_is_made_at_its_index_and_checked_anew() {
    let view = vault_view();
    let held = held();
    let cx = on(&view, &held);
    let mut state = codex_run(&cx);
    for (j, s) in [(A, SHARE_A), (C, SHARE_C)] {
        let _ = tell(&mut state, &cx, Own::OpenString(j));
        type_strings(&mut state, &cx, &[s]);
        let _ = go_on(&mut state, &cx);
    }
    assert!(is_done(&state, Item::Codex32(0)));
    let _ = tell(&mut state, &cx, Own::SetReplace(C));
    type_strings(&mut state, &cx, &[SHARE_A, SHARE_D]);
    let _ = tell(&mut state, &cx, Own::SetMake);
    assert_eq!(read_made(&mut state, &cx, C).as_deref(), Some(SHARE_C));
    assert!(!is_done(&state, Item::Codex32(0)));
}

/// Invariant: With no vault open, Add a share, Replace, Rotate and Make are drawn refused with the one reason and their presses do nothing; a vault closed after the strings are typed leaves Make share making nothing until one is open again.
/// Regression: The set's actions were offered with no vault, so a share made was kept nowhere past the lock and could outlive a later rotation as a string of the old set.
/// Owner: app
#[test]
fn the_set_actions_need_a_vault_to_keep_what_they_make() {
    let open = vault_view();
    let none = TestView::device();
    let held = held();
    let with = on(&open, &held);
    let without = on(&none, &held);
    let mut state = codex_run(&with);
    let needs = |state: &mut Run, press: Press| {
        let drawn_refused =
            draws(state, &without, press.clone()) && !offers(state, &without, press.clone());
        let why = refused(state, &without, || Own::from(press.clone()));
        drawn_refused && matches!(why, Some(Refusal::SetNeedsVault))
    };
    assert!(needs(&mut state, Press::SetAdd));
    assert!(needs(&mut state, Press::SetRotate));
    let _ = tell(&mut state, &without, Own::OpenString(C));
    assert!(needs(&mut state, Press::SetReplace(C)));
    assert!(offers(&state, &with, Press::SetReplace(C)));
    // Offered with a vault open; the vault closed once the strings are typed.
    let _ = tell(&mut state, &with, Own::StringList);
    let _ = tell(&mut state, &with, Own::SetAdd);
    type_strings(&mut state, &with, &[SHARE_A, SHARE_C]);
    assert!(needs(&mut state, Press::SetMake));
    assert!(offers(&state, &with, Press::SetMake));
    let _ = tell(&mut state, &with, Own::SetMake);
    assert!(read_made(&mut state, &with, D).is_some());
}

/// Invariant: Strings of an older set of the same name, which rebuild the key between them, make no share beside the strings the key has: the card says so and the step stays.
/// Regression: The new share was of the older set, so it goes with none of the strings in use.
/// Owner: app
#[test]
fn strings_of_an_older_set_make_no_share() {
    let older = split_again(*b"name");
    let view = vault_view();
    let facts = facts_of(&b"acde".map(|x| (x, State::Made)));
    let held = held_keeping(SEED, facts, &[SHARE_A, SHARE_C]);
    let cx = on(&view, &held);
    let mut state = codex_run(&cx);
    let _ = tell(&mut state, &cx, Own::SetAdd);
    type_strings(&mut state, &cx, &[&older(b'd'), &older(b'e')]);
    assert!(offers(&state, &cx, Press::SetMake));
    let _ = tell(&mut state, &cx, Own::SetMake);
    assert!(says(&state, &cx, EN.c32_set_not_this_seed));
    assert!(offers(&state, &cx, Press::SetMake));
}

/// Invariant: Make share is drawn refused, and its press refused, where a vault keeps the wallet's plan for the other key order; with no such plan it is offered.
/// Regression: Make share was refused only through the checklist's gate, so the key order's refusal was never drawn on the card and the press went through over the other order's plan (main 5e729c7e7).
/// Owner: app
#[test]
fn make_share_is_drawn_refused_over_a_plan_of_the_other_key_order() {
    let view = vault_view();
    let held = held();
    let cx = on(&view, &held);
    let mut state = codex_run(&cx);
    let _ = tell(&mut state, &cx, Own::SetAdd);
    type_strings(&mut state, &cx, &[SHARE_A, SHARE_C]);
    assert!(offers(&state, &cx, Press::SetMake));
    // A vault's plan for the other key order is found by a save that was refused.
    let found = Own::PlanSaved(Err(PlanRefusal::OtherOrder));
    let _ = tell(&mut state, &cx, found);
    assert!(draws(&state, &cx, Press::SetMake) && !offers(&state, &cx, Press::SetMake));
    assert!(matches!(
        refused(&mut state, &cx, || Own::SetMake),
        Some(Refusal::OtherKeyOrder)
    ));
}

/// Invariant: With the backup's past-lock flag on (nothing turns it on yet), Add a share, Replace and Rotate do not start and Make makes nothing, and the card says the backup is past its lock.
/// Regression: A share made past the lock changed the plan the flow keeps until its writes are done.
/// Owner: app
#[test]
fn past_a_flows_lock_no_string_is_made() {
    let view = vault_view();
    let held = held();
    let cx = on(&view, &held);
    let mut state = codex_run(&cx);
    let _ = tell(&mut state, &cx, Own::SetAdd);
    type_strings(&mut state, &cx, &[SHARE_A, SHARE_C]);
    let _ = tell(&mut state, &cx, Own::PastLock(true));
    let _ = tell(&mut state, &cx, Own::SetMake);
    assert!(says(&state, &cx, EN.backup_flow_past_lock));
    assert!(draws(&state, &cx, Press::SetMake), "the step stays");
    let _ = tell(&mut state, &cx, Own::SetLeave);
    for start in [Own::SetAdd, Own::SetRotate, Own::SetReplace(C)] {
        let _ = tell(&mut state, &cx, start);
        assert!(!draws(&state, &cx, Press::SetLeave));
        assert!(says(&state, &cx, EN.backup_flow_past_lock));
    }
}

/// Invariant: Rotating a set counts the strings out of reach, the lost and the exposed: while fewer than the threshold may be in other hands the held strings are to be destroyed before a new set is made, and from the threshold on rotating goes no further.
/// Regression: The count was `>` the threshold, so a set whose threshold of strings was already lost was offered a rotation that left its coins as open as before.
/// Owner: app
#[test]
fn rotating_is_not_enough_once_the_threshold_of_strings_may_be_out() {
    let view = vault_view();
    let held = held();
    let cx = on(&view, &held);
    let mut state = codex_run(&cx);
    // The held strings to destroy, once the old ones are marked.
    let counted = |state: &mut Run, marks: &[(usize, Mark)]| {
        let _ = tell(state, &cx, Own::SetLeave);
        let _ = tell(state, &cx, Own::SetRotate);
        for &(j, mark) in marks {
            let _ = tell(state, &cx, Own::SetMark { j, mark });
        }
        let _ = go_on(state, &cx);
        [A, C].map(|j| offers(state, &cx, Press::SetDestroyed(j)))
    };
    let both = [(A, Mark::Lost), (C, Mark::Exposed)];
    assert_eq!(counted(&mut state, &both), [false; 2]);
    assert!(!draws(&state, &cx, Press::SetMake));
    assert_eq!(counted(&mut state, &both[..1]), [false, true]);
    assert!(!draws(&state, &cx, Press::SetMake));
    // The last held string destroyed, the new set is chosen.
    let _ = tell(&mut state, &cx, Own::SetDestroyed(C));
    assert!(offers(&state, &cx, Press::SetMake));
}

/// Invariant: A new set is made under a new name and from a draw as long as asked: the old set's name asks no draw, a draw too short makes nothing, and the strings made of a whole one rebuild the key.
/// Regression: A rotation was made under the old identifier, so the new strings were taken for the old set's.
/// Owner: app
#[test]
fn a_rotated_set_is_made_under_a_new_identifier_from_a_full_draw() {
    let view = vault_view();
    let held = held();
    let cx = on(&view, &held);
    let mut state = codex_run(&cx);
    to_new_set(&mut state, &cx);
    type_text(&mut state, &cx, "name");
    assert!(tell(&mut state, &cx, Own::SetMake).changes.is_empty());
    assert!(says(&state, &cx, EN.c32_set_identifier_old));
    for _ in 0..4 {
        let _ = tell(&mut state, &cx, Own::StringKey(Key::Backspace));
    }
    type_text(&mut state, &cx, "cash");
    let (n, answer) = draw_asked(tell(&mut state, &cx, Own::SetMake));
    let _ = tell(&mut state, &cx, answer(Ok(drawn_bytes(n - 1))));
    assert_eq!(set_name(&state), *b"name");
    assert!(says(&state, &cx, EN.no_randomness));
    let (n, answer) = draw_asked(tell(&mut state, &cx, Own::SetMake));
    let _ = tell(&mut state, &cx, answer(Ok(drawn_bytes(n))));
    assert_eq!(set_name(&state), *b"cash");
    let made = [A, C].map(|j| {
        let string = read_made(&mut state, &cx, j).expect("a string made");
        Codex32::parse(&string).expect("a codex32 string")
    });
    assert!(made.iter().all(|s| s.identifier() == *b"cash"));
    assert_eq!(
        held.keys_ref().codex32_rebuilds(test_compute(), 0, &made),
        Some(true)
    );
}

/// Invariant: Make the new set asks one draw under a ticket: an answer to an earlier ask makes nothing, no randomness says so and leaves the old set whole, and the draw last asked makes the new set, kept in the vault's plan with the old identifier rotated away.
/// Regression: The draw had no sender and no ticket, so a late answer to an earlier Make, or one after the page was left, could have made a set the person no longer asked for.
/// Owner: app
#[test]
fn a_new_set_is_made_only_from_the_draw_its_make_asked() {
    let view = vault_view();
    let held = held();
    let cx = on(&view, &held);
    let mut state = codex_run(&cx);
    to_new_set(&mut state, &cx);
    type_on_field(&mut state, &cx, "cash");
    let make = |state: &mut Run| draw_asked(tell(state, &cx, Own::SetMake));
    let (n, stale) = make(&mut state);
    let (_, live) = make(&mut state);
    let _ = tell(&mut state, &cx, stale(Ok(drawn_bytes(n))));
    assert_eq!(set_name(&state), *b"name");
    let _ = tell(&mut state, &cx, live(Err(NoRandomness::System)));
    assert_eq!(set_name(&state), *b"name");
    assert!(says(&state, &cx, EN.no_randomness));
    let (_, last) = make(&mut state);
    let fx = tell(&mut state, &cx, last(Ok(drawn_bytes(n))));
    assert!(saves(fx.changes).is_empty(), "the first save is still out");
    let sent = saves(tell(&mut state, &cx, Own::PlanSaved(Ok(()))).changes);
    assert_eq!(sent.len(), 1);
    let kept = sent[0].answers.c32(0).expect("the set");
    assert_eq!(kept.identifier, *b"cash");
    assert!(sent[0].answers.rotated_id(0, *b"name"));
}

/// Invariant: A draw that comes back once the vault is closed, or in Practice, makes no new set: the old one stays whole.
/// Regression: Only the press was refused, so a vault closed while the draw was out left a new set whose name no vault kept, its old strings already destroyed.
/// Owner: app
#[test]
fn a_draw_that_comes_with_no_vault_open_makes_no_set() {
    let open = vault_view();
    let none = TestView::device();
    let held = held();
    let with = on(&open, &held);
    let mut practice = on(&open, &held);
    practice.view.mode.practice = true;
    let mut state = codex_run(&with);
    to_new_set(&mut state, &with);
    type_text(&mut state, &with, "cash");
    for (cx, made) in [
        (&on(&none, &held), *b"name"),
        (&practice, *b"name"),
        (&with, *b"cash"),
    ] {
        let (n, answer) = draw_asked(tell(&mut state, &with, Own::SetMake));
        let _ = tell(&mut state, cx, answer(Ok(drawn_bytes(n))));
        assert_eq!(set_name(&state), made);
    }
}

/// Invariant: A share index the key's set facts mark destroyed is never taken: Add a share skips it, and that index's string typed in does not count towards the share.
/// Regression: A destroyed index's codex32 string still proved, disproved or was kept, and a share added was made at the destroyed index, the very string the person destroyed (main 652d82420).
/// Owner: app
#[test]
fn a_destroyed_index_is_neither_taken_nor_made_again() {
    let view = vault_view();
    let destroyed: Held = held_with(
        SEED,
        facts_of(&[
            (b'a', State::Made),
            (b'c', State::Made),
            (b'd', State::Destroyed),
        ]),
    );
    let cx = on(&view, &destroyed);
    let mut state = codex_run(&cx);
    let _ = tell(&mut state, &cx, Own::SetAdd);
    type_strings(&mut state, &cx, &[SHARE_A, SHARE_D]);
    assert!(!draws(&state, &cx, Press::SetMake), "share D was counted");
    for _ in 3..SHARE_D.len() {
        let _ = tell(&mut state, &cx, Own::StringKey(Key::Backspace));
    }
    type_strings(&mut state, &cx, &[SHARE_C]);
    let _ = tell(&mut state, &cx, Own::SetMake);
    let e = index(b'e');
    assert!(read_made(&mut state, &cx, e).is_some());
    let set = state.inner().answers().c32(0).expect("the set").clone();
    assert_eq!(set.indices, [A, C, e]);
}

/// Invariant: Practice makes no string: Make share and Make the new set are drawn refused, and neither makes a share nor asks a draw.
/// Regression: Make the new set was not refused in Practice, so a sample key's set was split there.
/// Owner: app
#[test]
fn practice_makes_no_share_and_asks_no_draw() {
    let view = vault_view();
    let held = held();
    let mut cx = on(&view, &held);
    cx.view.mode.practice = true;
    let mut state = codex_run(&cx);
    let refuses = |state: &mut Run| {
        assert!(draws(state, &cx, Press::SetMake) && !offers(state, &cx, Press::SetMake));
        let why = refused(state, &cx, || Own::SetMake);
        matches!(why, Some(Refusal::Practice))
    };
    let _ = tell(&mut state, &cx, Own::SetAdd);
    type_strings(&mut state, &cx, &[SHARE_A, SHARE_C]);
    assert!(refuses(&mut state));
    let _ = tell(&mut state, &cx, Own::SetLeave);
    to_new_set(&mut state, &cx);
    type_text(&mut state, &cx, "cash");
    assert!(refuses(&mut state));
}
