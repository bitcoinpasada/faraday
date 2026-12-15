//! The codex32 item's set actions (`docs/CODEX32.md` §9.7) by the card's own controls: Add a
//! share, Replace and Rotate the set, their strings typed into the item's field by its own key
//! route, the draw a new set waits for, and the plan a vault keeps what they make in. The strings
//! are BIP 93's vector 2, as in `tests_codex32.rs`.

use faraday_app_test::{seen, test_compute, with_show};
use faraday_bip::codex32::Codex32;
use faraday_kernel::session::{NoRandomness, Read};
use faraday_kernel::{Ctx, StepFlow};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_present::{FlowPress, ShowFlow};
use faraday_strings::EN;
use faraday_vault::codex32::{SetFacts, State};

use crate::codex32::set::{Note, SetStep};
use crate::tests::{Seen, on};
use crate::tests_codex32::{
    A, C, SEED, SHARE_A, SHARE_C, draw_asked, held, held_with, lines, made_at, on_codex, set_of,
    vault_view,
};
use crate::tests_plan::saves;
use crate::{BackUp, Differs, Found, Own, Refusal};

/// The press the card draws on its button whose label starts with `label`, offered or refused.
fn pressed(flow: &BackUp, cx: &Ctx<'_>, label: &str) -> Own {
    with_show(|show| {
        flow.card(&cx.view, show)
            .0
            .into_iter()
            .find_map(|b| match b {
                Block::Buttons(list) => list
                    .into_iter()
                    .find(|b| b.label.as_str().starts_with(label))
                    .and_then(|b| match b.offered {
                        Offered::Yes(FlowPress::Own(p))
                        | Offered::Refused(FlowPress::Own(p), _) => Some(Own::from(p)),
                        _ => None,
                    }),
                _ => None,
            })
    })
    .expect("the card draws the button")
}

/// The button whose label starts with `label` pressed, as the runner sends a drawn press: the
/// gate's refusal, or what the flow did with it.
fn tap(flow: &mut BackUp, cx: &Ctx<'_>, label: &str) -> Result<Seen, Refusal> {
    let own = pressed(flow, cx, label);
    match flow.refuses(&own, &cx.view) {
        Some(r) => Err(r),
        None => Ok(seen(flow.own(own, cx))),
    }
}

/// The card's field, focused: whether a press on it is offered, and the press its own route makes
/// of `key`, as the runtime sends a key the field takes.
fn field(flow: &BackUp, cx: &Ctx<'_>, key: Key) -> (bool, Option<Own>) {
    with_show(|show| {
        flow.card(&cx.view, show)
            .0
            .into_iter()
            .find_map(|b| match b {
                Block::Field(f) if f.focused => Some((
                    matches!(f.offered, Offered::Yes(_)),
                    f.keys
                        .press(Typed {
                            key,
                            by: KeyBy::Hardware,
                        })
                        .and_then(|p| match p {
                            FlowPress::Own(p) => Some(Own::from(p)),
                            _ => None,
                        }),
                )),
                _ => None,
            })
    })
    .expect("the card draws a focused field")
}

/// `text` typed into the card's field, past `ms1`, each key by the field's own route.
fn type_on_field(flow: &mut BackUp, cx: &Ctx<'_>, text: &str) {
    for ch in text.chars() {
        let (offered, press) = field(flow, cx, Key::Char(ch));
        assert!(offered, "the field is offered, not drawn dimmed");
        let press = press.expect("the field takes its keys by its own route");
        assert!(flow.refuses(&press, &cx.view).is_none());
        let _ = flow.own(press, cx);
    }
}

fn type_strings(flow: &mut BackUp, cx: &Ctx<'_>, strings: &[&str]) {
    for s in strings {
        type_on_field(flow, cx, &s[3..]);
    }
}

fn index(c: u8) -> usize {
    faraday_plan::codex32::index_of(c).expect("an index")
}

/// Rotate pressed, both old strings counted held and destroyed: the new set's scheme.
fn to_scheme(flow: &mut BackUp, cx: &Ctx<'_>) {
    assert!(tap(flow, cx, EN.c32_rotate).is_ok());
    let _ = flow.own(Own::SetCounted, cx);
    for j in [A, C] {
        let _ = flow.own(Own::SetDestroyed(j), cx);
    }
    assert_eq!(*set_of(flow), SetStep::Scheme(2, 2));
}

/// Invariant: Add a share takes the set's strings on the item's own field, each key by the field's route, and Make share makes the share at the next index and keeps it in the plan the vault keeps, even while the checklist's first save has not come back.
/// Regression: The item's fields were drawn dimmed with their keys left to the page, and a share made before the first save came back changed the plan without saving it, so the vault never kept the new share's index.
/// Owner: app
#[test]
fn a_share_is_added_from_its_own_field_and_kept_in_the_vault() {
    let view = vault_view();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    let d = index(b'd');
    assert!(tap(&mut flow, &cx, EN.c32_add_a_share).is_ok());
    assert_eq!(*set_of(&flow), SetStep::Typing(d));
    type_strings(&mut flow, &cx, &[SHARE_A, SHARE_C]);
    let make = EN.c32_make_share.split('{').next().unwrap_or("");
    let fx = tap(&mut flow, &cx, make).expect("Make share is offered");
    assert!(saves(fx.changes).is_empty(), "the first save is still out");
    let made = made_at(&flow, d).expect("the share made");
    let share = Codex32::parse(&made).expect("a codex32 string");
    let a = Codex32::parse(SHARE_A).expect("share a");
    assert_eq!(
        held.keys().codex32_rebuilds(test_compute(), 0, &[a, share]),
        Some(true)
    );
    // The checklist's save answered: the plan with the new share goes after it.
    let sent = saves(seen(flow.own(Own::PlanSaved(Ok(())), &cx)).changes);
    assert_eq!(sent.len(), 1);
    assert!(
        sent[0]
            .answers
            .c32(0)
            .is_some_and(|f| f.indices.contains(&d))
    );
}

/// Invariant: With no vault open, Add a share, Replace, Rotate and Make are drawn refused with the one reason, the gate refuses their presses and beneath it none starts or makes anything; a vault closed after the strings are typed leaves Make share making nothing until one is open again.
/// Regression: The set's actions were refused for good while nothing typed or drew; offered with no vault, a share made would be kept nowhere past the lock, and could outlive a later rotation as a string of the old set.
/// Owner: app
#[test]
fn the_set_actions_need_a_vault_to_keep_what_they_make() {
    let open = vault_view();
    let none = faraday_app_test::TestView::device();
    let held = held(SEED);
    let with = on(&open, &held);
    let without = on(&none, &held);
    let mut flow = on_codex(&with);
    for label in [EN.c32_add_a_share, EN.c32_rotate] {
        assert!(matches!(
            tap(&mut flow, &without, label),
            Err(Refusal::SetNeedsVault)
        ));
    }
    let replace = EN.c32_replace.split('{').next().unwrap_or("");
    let _ = flow.own(Own::OpenString(C), &without);
    assert!(matches!(
        tap(&mut flow, &without, replace),
        Err(Refusal::SetNeedsVault)
    ));
    let _ = flow.own(Own::StringList, &without);
    for start in [Own::SetAdd, Own::SetRotate, Own::SetReplace(C)] {
        let _ = flow.own(start, &without);
        assert_eq!(*set_of(&flow), SetStep::None);
    }
    // Offered with a vault open; the vault closed once the strings are typed.
    assert!(tap(&mut flow, &with, EN.c32_add_a_share).is_ok());
    type_strings(&mut flow, &with, &[SHARE_A, SHARE_C]);
    let make = EN.c32_make_share.split('{').next().unwrap_or("");
    assert!(matches!(
        tap(&mut flow, &without, make),
        Err(Refusal::SetNeedsVault)
    ));
    let d = index(b'd');
    let _ = flow.own(Own::SetMake, &without);
    assert_eq!(made_at(&flow, d), None);
    assert!(flow.c32_form(0).is_some_and(|f| !f.indices.contains(&d)));
    assert!(tap(&mut flow, &with, make).is_ok());
    assert!(made_at(&flow, d).is_some());
}

/// Invariant: Make the new set asks one draw under a ticket: an answer to an earlier ask makes nothing, no randomness says so and leaves the old set whole, and the draw last asked makes the new set, kept in the vault's plan with the old identifier rotated away.
/// Regression: The draw had no sender and no ticket, so a late answer to an earlier Make, or one after the page was left, could have made a set the person no longer asked for.
/// Owner: app
#[test]
fn a_new_set_is_made_only_from_the_draw_its_make_asked() {
    let view = vault_view();
    let held = held(SEED);
    let cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    to_scheme(&mut flow, &cx);
    type_on_field(&mut flow, &cx, "cash");
    let asked = faraday_keys::codex32_random_len(2);
    let full = || Bytes::new((0..asked).map(|b| b as u8 ^ 0x5a).collect::<Vec<u8>>());
    let make = |flow: &mut BackUp| {
        let label = match flow.codex().item(0).and_then(|s| s.asked()) {
            Some(_) => EN.waiting_for_randomness,
            None => EN.c32_make_new_set,
        };
        draw_asked(tap(flow, &cx, label).expect("Make the new set is offered"))
    };
    let (n, stale) = make(&mut flow);
    assert_eq!(n, asked);
    let (_, live) = make(&mut flow);
    let old = flow.c32_form(0).expect("the old set");
    let _ = flow.own(stale(Ok(full())), &cx);
    assert_eq!(flow.c32_form(0).as_ref(), Some(&old));
    assert_eq!(*set_of(&flow), SetStep::Scheme(2, 2));
    let _ = flow.own(live(Err(NoRandomness::System)), &cx);
    assert_eq!(flow.c32_form(0).as_ref(), Some(&old));
    assert_eq!(
        flow.codex().item(0).and_then(|s| s.note().cloned()),
        Some(Note::NoRandomness)
    );
    let (_, last) = make(&mut flow);
    let fx = seen(flow.own(last(Ok(full())), &cx));
    assert!(saves(fx.changes).is_empty(), "the first save is still out");
    let form = flow.c32_form(0).expect("the new set");
    assert_eq!((form.k, form.identifier), (2, *b"cash"));
    let sent = saves(seen(flow.own(Own::PlanSaved(Ok(())), &cx)).changes);
    assert_eq!(sent.len(), 1);
    assert!(
        sent[0]
            .answers
            .c32(0)
            .is_some_and(|f| f.identifier == *b"cash")
    );
    assert!(sent[0].answers.rotated_id(0, *b"name"));
}

/// Invariant: A share index the key's set facts mark destroyed is never taken: Add a share skips it, and that index's string typed in neither counts towards the share nor is kept.
/// Regression: A destroyed index's codex32 string still proved, disproved or was kept, and a share added was made at the destroyed index, the very string the person destroyed (main 652d82420).
/// Owner: app
#[test]
fn a_destroyed_index_is_neither_taken_nor_made_again() {
    let view = vault_view();
    let held = held_with(
        SEED,
        SetFacts {
            threshold: 2,
            identifier: *b"name",
            length: 48,
            unknown: 0,
            strings: vec![
                (b'a', State::Made),
                (b'c', State::Made),
                (b'd', State::Destroyed),
            ],
        },
    );
    let cx = on(&view, &held);
    let (d, e) = (index(b'd'), index(b'e'));
    let parts = [
        Codex32::parse(SHARE_A).expect("share a"),
        Codex32::parse(SHARE_C).expect("share c"),
    ];
    let Ok(of_d) = held.keys().codex32_derive(
        test_compute(),
        0,
        &parts,
        b'd',
        faraday_keys::Reveal::PaperForm,
    ) else {
        panic!("share d of the set")
    };
    let of_d = of_d.as_str().to_owned();
    let mut flow = on_codex(&cx);
    assert!(tap(&mut flow, &cx, EN.c32_add_a_share).is_ok());
    assert_eq!(*set_of(&flow), SetStep::Typing(e));
    type_strings(&mut flow, &cx, &[SHARE_A, of_d.as_str()]);
    let item = flow.codex().item(0).expect("the item");
    assert_eq!(item.found(), Some(Found::Differs(Differs::Destroyed(d))));
    assert_eq!(item.all_held().len(), 1);
    let make = EN.c32_make_share.split('{').next().unwrap_or("");
    // With the destroyed index's string not counted, one share is too few: no Make share is drawn.
    let drawn = with_show(|show| {
        flow.card(&cx.view, show).0.into_iter().any(|b| {
            matches!(b, Block::Buttons(ref list)
                if list.iter().any(|x| x.label.as_str().starts_with(make)))
        })
    });
    assert!(!drawn, "Make share is drawn on one share");
    assert_eq!(made_at(&flow, e), None);
    // The card says the string typed is of the destroyed index and is not taken.
    let tail = EN.c32_string_destroyed.rsplit("{}").next().unwrap_or("");
    let said = lines(&flow, &cx);
    assert!(
        said.iter().any(|l| l.starts_with('D') && l.ends_with(tail)),
        "{said:?}"
    );
}

/// Invariant: Practice makes no string: Make share and Make the new set are drawn refused, and beneath the gate neither makes a share nor asks a draw.
/// Regression: Practice was refused only at the gate, so a Make that reached the flow another way made a share of a sample key's set, or asked the draw of a new one.
/// Owner: app
#[test]
fn practice_makes_no_share_and_asks_no_draw() {
    let view = vault_view();
    let held = held(SEED);
    let mut cx = on(&view, &held);
    let mut flow = on_codex(&cx);
    cx.view.mode.practice = true;
    assert!(tap(&mut flow, &cx, EN.c32_add_a_share).is_ok());
    type_strings(&mut flow, &cx, &[SHARE_A, SHARE_C]);
    let make = EN.c32_make_share.split('{').next().unwrap_or("");
    assert!(matches!(tap(&mut flow, &cx, make), Err(Refusal::Practice)));
    let fx = seen(flow.own(Own::SetMake, &cx));
    assert!(fx.changes.is_empty());
    assert_eq!(made_at(&flow, index(b'd')), None);
    let _ = flow.own(Own::SetLeave, &cx);
    to_scheme(&mut flow, &cx);
    type_on_field(&mut flow, &cx, "cash");
    assert!(matches!(
        tap(&mut flow, &cx, EN.c32_make_new_set),
        Err(Refusal::Practice)
    ));
    let fx = seen(flow.own(Own::SetMake, &cx));
    assert!(fx.changes.is_empty());
    assert_eq!(flow.codex().item(0).and_then(|s| s.asked()), None);
}
