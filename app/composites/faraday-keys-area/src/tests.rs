//! What the keys area does with a child that is not built, and what it routes to the ones that are.

use faraday_app_test::{TestView, seen};
use faraday_forms::Form;
use faraday_kernel::{AtLock, Carried, Ending, Feature, FlowMsg, Notice, Route};
use faraday_key_making::{Press as Making, Way};
use faraday_keygen::{Own, Press as KeyPress, STARTS, Step};
use faraday_port::event::Key;

use faraday_kernel::session::OwnSource;
use faraday_organisms::content::Block;
use faraday_randomness::Press;
use faraday_strings::EN;

use crate::update::{add_key_out, keygen_out};
use crate::{Body, Keys, Msg, Out, Page, body};

/// Invariant: A message to a child of the keys area that is not built is answered with nothing, so a press or a stray message never reaches a stub's `todo!()`.
/// Regression: the composite routed every message to its child, and a message to New key panicked in its stub update.
/// Owner: app
#[test]
fn a_message_to_a_child_that_is_not_built_does_nothing() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let fx = Keys::update(&mut state, Msg::Krux(FlowMsg::Forward), &cx);
    assert!(seen(fx).order.is_empty());
    assert!(Keys::refuses(&state, &Msg::Krux(FlowMsg::Forward), &cx.view).is_none());
}

/// Invariant: A message to New key reaches it through the keys area and changes what it draws, and a lock wipes what was entered.
/// Regression: The keys area leaves New key's line at `false`, so presses on its cards do nothing and the entries are not wiped by a lock.
/// Owner: app
#[test]
fn a_message_reaches_new_key_and_a_lock_wipes_it() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    assert_eq!(state.keygen.inner().at_step(), Step::Start);
    let own = |own| Msg::KeyGen(FlowMsg::Own(own));
    let _ = Keys::update(
        &mut state,
        own(Own::Press(KeyPress::Start(STARTS[0].index()))),
        &cx,
    );
    assert_eq!(state.keygen.inner().at_step(), Step::Length);
    let making = |p| own(Own::Press(KeyPress::Making(p)));
    let _ = Keys::update(&mut state, making(Making::Words(12)), &cx);
    let _ = Keys::update(&mut state, making(Making::Way(Way::Coins.index())), &cx);
    let _ = Keys::update(&mut state, Msg::KeyGen(FlowMsg::Forward), &cx);
    let _ = Keys::update(&mut state, making(Making::Flip(false)), &cx);
    assert!(state.keygen.inner().making().entered_any());
    AtLock::at_lock(&mut state);
    assert!(!state.keygen.inner().making().entered_any());
}

/// Invariant: A notice to the keys area reaches only the children that are built, so a hide, a leave or a change of what the session holds does not reach a stub's `todo!()`.
/// Regression: the composite broadcast every notice to all its children, and the first notice the device sent to the area panicked.
/// Owner: app
#[test]
fn a_notice_reaches_no_child_that_is_not_built() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    for notice in [Notice::Left, Notice::Hide, Notice::LockStopped] {
        assert!(
            seen(Keys::notice(&mut state, &notice, &cx))
                .order
                .is_empty()
        );
    }
}

/// Invariant: A message for Add a key reaches it and changes what its page draws.
/// Regression: The composite leaves Add a key marked as not built, so a key typed on its page is dropped and the page stays empty.
/// Owner: app
#[test]
fn a_message_reaches_add_a_key() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    assert!(!state.add_key.typed());
    let _ = Keys::update(
        &mut state,
        Msg::AddKey(faraday_add_key::Msg::Key(Key::Char('a'))),
        &cx,
    );
    assert!(state.add_key.typed());
}

/// Invariant: A lock wipes what was typed on Add a key.
/// Regression: The composite's lock does not reach Add a key, so the next person reads a key's words typed there.
/// Owner: app
#[test]
fn a_lock_wipes_add_a_key() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let _ = Keys::update(
        &mut state,
        Msg::AddKey(faraday_add_key::Msg::Key(Key::Char('a'))),
        &cx,
    );
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.holds().any());
    assert!(!state.add_key.typed());
}

/// Invariant: Choosing Make codex32 shares in New key opens the worksheet over the page, a character typed reaches it, and a lock closes it and wipes what it held.
/// Regression: The keys area leaves the worksheet unbuilt or never begins it, so the choice opens nothing and typed characters or a finished set survive a lock.
/// Owner: app
#[test]
fn a_message_reaches_the_codex32_worksheet_and_a_lock_wipes_it() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    assert!(!state.codex_shares.open());
    // The choice on New key's Start card, as the person presses it, and what it sends on.
    let mut waiting = vec![Msg::KeyGen(FlowMsg::Own(Own::Press(KeyPress::Start(
        STARTS[1].index(),
    ))))];
    while let Some(msg) = waiting.pop() {
        waiting.extend(seen(Keys::update(&mut state, msg, &cx)).thens);
    }
    assert!(state.codex_shares.open());
    let _ = Keys::update(
        &mut state,
        Msg::CodexShares(faraday_codex_shares::Press::Next.into()),
        &cx,
    );
    let _ = Keys::update(
        &mut state,
        Msg::CodexShares(faraday_codex_shares::Msg::Key(Key::Char('a'))),
        &cx,
    );
    assert_eq!(state.codex_shares.make().identifier().as_str(), "a");
    state.at_lock();
    assert_eq!(state.codex_shares.make().identifier().as_str(), "");
    assert!(!state.codex_shares.open());
}

/// Invariant: Continue on the Entropy card's Type shares by hand closes the worksheet and opens Add a key.
/// Regression: The hand-over is dropped by the keys area, so the way is drawn and its Continue shows nothing.
/// Owner: app
#[test]
fn type_shares_by_hand_opens_add_a_key_and_closes_the_worksheet() {
    use faraday_codex_shares::Press as Sheet;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let mut opened = false;
    let mut waiting = vec![Msg::OpenCodex32];
    waiting.extend([Sheet::Next.into()].map(Msg::CodexShares));
    for c in "name".chars() {
        waiting.push(Msg::CodexShares(faraday_codex_shares::Msg::Key(Key::Char(
            c,
        ))));
    }
    waiting.extend([Sheet::Next, Sheet::Way(2), Sheet::Next].map(|p| Msg::CodexShares(p.into())));
    waiting.reverse();
    while let Some(msg) = waiting.pop() {
        let fx = seen(Keys::update(&mut state, msg, &cx));
        opened |= fx.outs.iter().any(|o| matches!(o, Out::Open(Page::Entry)));
        waiting.extend(fx.thens);
    }
    assert!(opened);
    assert!(!state.codex_shares.open());
}

/// The labels of the sources the Add randomness page draws as chosen, and whether it draws Add.
fn randomness_drawn(state: &crate::State, view: &TestView) -> (Vec<String>, bool) {
    view.showing(|view, show| {
        let Body::Randomness(model) = body(state, Page::Randomness, view, show) else {
            panic!("not the Randomness body");
        };
        let mut chosen = Vec::new();
        let mut add = false;
        for block in &model.0.0 {
            if let Block::Buttons(items) = block {
                for item in items {
                    if item.chosen {
                        chosen.push(item.label.as_str().to_owned());
                    }
                    add |= item.label.as_str() == EN.own_add;
                }
            }
        }
        (chosen, add)
    })
}

fn randomness(state: &mut crate::State, view: &TestView, press: faraday_randomness::Press) {
    let _ = seen(Keys::update(
        state,
        Msg::Press(crate::Press::Randomness(press)),
        &view.ctx(),
    ));
}

/// Invariant: A press on the Add randomness page reaches the randomness child and changes what the page draws: the source pressed is drawn as chosen and a roll makes Add appear.
/// Regression: The randomness child was listed as not built, so its page drew the same whatever was pressed.
/// Owner: app
#[test]
fn a_press_on_add_randomness_changes_the_page() {
    let view = TestView::device();
    let mut state = Keys::start(&mut Carried::empty(), &view.ctx()).0;
    assert_eq!(randomness_drawn(&state, &view), (Vec::new(), false));
    randomness(&mut state, &view, Press::Source(OwnSource::Dice));
    randomness(&mut state, &view, Press::Typing(false));
    randomness(&mut state, &view, Press::Roll(3));
    assert_eq!(
        randomness_drawn(&state, &view),
        (
            vec![EN.own_source_dice.to_owned(), EN.keygen_buttons.to_owned()],
            true
        )
    );
}

/// Invariant: A lock wipes the rolls the person had entered on Add randomness: the page is drawn with no source chosen and no batch to add.
/// Regression: The composite kept the randomness child's state across a lock and the batch was still there afterwards.
/// Owner: app
#[test]
fn a_lock_wipes_what_add_randomness_held() {
    let view = TestView::device();
    let mut state = Keys::start(&mut Carried::empty(), &view.ctx()).0;
    randomness(&mut state, &view, Press::Source(OwnSource::Dice));
    randomness(&mut state, &view, Press::Typing(false));
    randomness(&mut state, &view, Press::Roll(3));
    assert!(randomness_drawn(&state, &view).1);
    faraday_kernel::AtLock::at_lock(&mut state);
    assert_eq!(randomness_drawn(&state, &view), (Vec::new(), false));
}

/// Invariant: Add randomness offers no Camera source while the keys area routes no camera frames to it, whether or not a camera is attached, and a press of it is refused.
/// Regression: The camera was offered, so the person turned it on and no picture ever reached the page.
/// Owner: app
#[test]
fn add_randomness_offers_no_camera_where_frames_are_not_routed() {
    use faraday_port::camera::{CameraId, CameraInfo};
    let view = TestView::device().with_cameras(vec![CameraInfo {
        id: CameraId(faraday_port::Text::of("cam")),
        name: faraday_port::Text::of("Camera"),
    }]);
    let state = Keys::start(&mut Carried::empty(), &view.ctx()).0;
    let labels: Vec<String> = view.showing(|view, show| {
        let Body::Randomness(model) = body(&state, Page::Randomness, view, show) else {
            panic!("not the Randomness body");
        };
        model
            .0
            .0
            .iter()
            .filter_map(|b| match b {
                Block::Buttons(items) => Some(
                    items
                        .iter()
                        .map(|i| i.label.as_str().to_owned())
                        .collect::<Vec<_>>(),
                ),
                _ => None,
            })
            .flatten()
            .collect()
    });
    assert!(labels.iter().any(|l| l == EN.own_source_dice));
    assert!(!labels.iter().any(|l| l == EN.own_source_camera));
    let press = Msg::from(crate::Press::Randomness(Press::Source(OwnSource::Camera)));
    assert!(Keys::refuses(&state, &press, &view.ctx().view).is_some());
}

const ABANDON: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about ";

/// Invariant: A key added on Add a key, or its words taken as given where the seed is loaded already, ends the page, and the form clears with it.
/// Regression: The composite dropped Add a key's `Out::Added`, so after a key was added the page stayed on Add a key, and words of a seed loaded already vanished with nothing said.
/// Owner: app
#[test]
fn a_key_added_on_add_a_key_ends_the_page() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    for c in ABANDON.chars() {
        let _ = Keys::update(
            &mut state,
            Msg::AddKey(faraday_add_key::Msg::Key(Key::Char(c))),
            &cx,
        );
    }
    let sent = Keys::update(
        &mut state,
        Msg::AddKey(faraday_add_key::Msg::Key(Key::Enter)),
        &cx,
    );
    assert_eq!(seen(sent).changes.len(), 1, "the key is sent");
    let loaded = faraday_bip::keys::Fingerprint([1, 2, 3, 4]);
    let fx = Keys::update(
        &mut state,
        Msg::AddKey(faraday_add_key::Msg::Added(Err(
            faraday_keys::Refusal::Duplicate(loaded),
        ))),
        &cx,
    );
    assert!(matches!(
        seen(fx).outs.as_slice(),
        [Out::Leave(Ending::Finished)]
    ));
    assert!(!state.add_key.typed());
}

/// Invariant: New key's choice of a key already held opens Add a key on that form, and a form the page does not draw is not opened.
/// Regression: The composite dropped New key's `Out::AddKey`, so the choice did nothing.
/// Owner: app
#[test]
fn a_key_already_held_opens_add_a_key_on_its_form() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    assert_eq!(state.add_key.form(), Form::Words);
    let Route::To(msg) = keygen_out(faraday_keygen::Out::AddKey(Form::Slip39.code())) else {
        panic!("the choice is not routed");
    };
    let fx = Keys::update(&mut state, msg, &cx);
    assert!(matches!(seen(fx).outs.as_slice(), [Out::Open(Page::Entry)]));
    assert_eq!(state.add_key.form(), Form::Slip39);
    assert!(matches!(
        add_key_out(faraday_add_key::Out::Added(faraday_add_key::Added {
            fingerprint: faraday_bip::keys::Fingerprint([0; 4]),
            key: None,
        })),
        Route::Up(Out::Leave(Ending::Finished))
    ));
}
