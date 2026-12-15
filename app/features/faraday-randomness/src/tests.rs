//! Add randomness's batches, camera and lock, by what a person does on the page.

use faraday_app_test::{Seen, TestView, asked, changed, seen};
use faraday_entropy::{DiceRolls, POINTER_KEYS_BATCH};
use faraday_kernel::session::{self, OwnSource};
use faraday_kernel::{AnyChange, AtLock, Notice, route};
use faraday_organisms::content::Block;
use faraday_port::Order;
use faraday_port::Text;
use faraday_port::ask::{Ask, AskId};
use faraday_port::camera::{CameraId, CameraInfo, Failure, Started};
use faraday_port::event::Key;

use crate::{Msg, Offers, Out, Press, Randomness, State};

fn cameras() -> Vec<CameraInfo> {
    vec![CameraInfo {
        id: CameraId(Text::of("cam")),
        name: Text::of("Camera"),
    }]
}

fn stream() -> AskId {
    AskId {
        generation: 0,
        n: 7,
    }
}

fn run(state: &mut State, view: &TestView, msg: Msg) -> Seen<Msg, Out> {
    seen(route::<Randomness>(state, msg, &view.ctx()))
}

fn press(state: &mut State, view: &TestView, p: Press) -> Seen<Msg, Out> {
    run(state, view, Msg::from(p))
}

fn typed(state: &mut State, view: &TestView, c: char) -> Seen<Msg, Out> {
    run(state, view, Msg::Key(Key::Char(c)))
}

fn left(state: &mut State, view: &TestView) -> Seen<Msg, Out> {
    seen(<Randomness as faraday_kernel::Feature>::notice(
        state,
        &Notice::Left,
        &view.ctx(),
    ))
}

/// What the session was given: each batch's source, count and commitment.
fn given(s: Seen<Msg, Out>) -> Vec<(OwnSource, u32, [u8; 32])> {
    s.changes
        .into_iter()
        .map(|c| match changed(c).0 {
            AnyChange::Session(session::Change::AddOwn(own)) => {
                (own.source, own.n, *own.commitment.expose())
            }
            _ => panic!("a change that is not a batch"),
        })
        .collect()
}

/// A frame with enough variation to be taken.
fn varied() -> faraday_port::bytes::Bytes {
    faraday_port::bytes::Bytes::new((0..=255u8).cycle().take(1024).collect())
}

/// A camera on, the stream answered and one frame delivered.
fn camera_on(state: &mut State, view: &TestView, luma: faraday_port::bytes::Bytes) {
    let _ = press(state, view, Press::Source(OwnSource::Camera));
    let _ = run(state, view, Msg::Camera(Ok(Started { stream: stream() })));
    let _ = run(
        state,
        view,
        Msg::Frame {
            stream: stream(),
            luma,
        },
    );
}

/// Invariant: Before a source is chosen no press but a source's does anything, no key is taken and nothing is added.
/// Regression: The pad is live before a source is pressed, so a roll or an Add collects or adds randomness nobody chose.
/// Owner: app
#[test]
fn nothing_is_collected_before_a_source_is_chosen() {
    let view = TestView::device();
    let mut state = State::new(Offers::default());
    for p in [
        Press::Roll(3),
        Press::Flip(true),
        Press::Add,
        Press::Frame,
        Press::Typing(false),
    ] {
        let s = press(&mut state, &view, p);
        assert!(s.changes.is_empty() && s.asks.is_empty() && s.orders.is_empty());
    }
    // Neither Typing nor the Camera's Frame took effect: no mode changed and no note was made.
    assert!(state.page.typing_or(true) && state.page.note().is_none());
    let s = typed(&mut state, &view, '4');
    assert!(s.changes.is_empty());
    assert!(!state.holds().typed);

    // Once Dice is chosen the same roll counts.
    let _ = press(&mut state, &view, Press::Source(OwnSource::Dice));
    let _ = press(&mut state, &view, Press::Roll(3));
    assert!(state.holds().typed);
}

/// Invariant: A dice batch goes to the session once, with its source, its count and its commitment, and the page then holds none of it.
/// Regression: Add sends the rolls twice, sends a wrong count or commitment, or leaves the rolls on the page.
/// Owner: app
#[test]
fn a_dice_batch_is_added_once_and_then_gone() {
    let view = TestView::device();
    let mut state = State::new(Offers::default());
    let _ = press(&mut state, &view, Press::Source(OwnSource::Dice));
    for f in [1, 6, 3] {
        let _ = press(&mut state, &view, Press::Roll(f));
    }
    let mut rolls = DiceRolls::new();
    for f in [1, 6, 3] {
        rolls.push(f);
    }

    let batches = given(press(&mut state, &view, Press::Add));
    assert_eq!(batches, vec![(OwnSource::Dice, 3, rolls.commitment())]);
    assert!(state.done && !state.holds().typed);

    // A second Add holds nothing: the session is given nothing.
    let again = press(&mut state, &view, Press::Add);
    assert!(again.changes.is_empty());
}

/// Invariant: Keys type the rolls, flips and cards of the source chosen, and Backspace takes the last back.
/// Regression: A typed key stands for the wrong face, or Backspace does not take an entry back.
/// Owner: app
#[test]
fn typed_keys_make_the_entries_of_the_chosen_source() {
    let view = TestView::device();
    let mut state = State::new(Offers::default());
    let _ = press(&mut state, &view, Press::Source(OwnSource::Dice));
    for c in ['2', '9', '0', '5'] {
        let _ = typed(&mut state, &view, c);
    }
    let _ = run(&mut state, &view, Msg::Key(Key::Backspace));
    let mut rolls = DiceRolls::new();
    rolls.push(2);
    let enter = run(&mut state, &view, Msg::Key(Key::Enter));
    assert_eq!(given(enter), vec![(OwnSource::Dice, 1, rolls.commitment())]);
}

/// Invariant: A card already drawn from the deck is refused and not counted twice.
/// Regression: The same card is taken twice into one batch.
/// Owner: app
#[test]
fn a_card_drawn_twice_is_counted_once() {
    let view = TestView::device();
    let mut state = State::new(Offers::default());
    let _ = press(&mut state, &view, Press::Source(OwnSource::Cards));
    for _ in 0..2 {
        let _ = press(&mut state, &view, Press::Rank(0));
        let _ = press(&mut state, &view, Press::Suit(0));
    }
    assert_eq!(state.page.batch_len(), 1);
    assert!(state.page.note().is_some());
    let batches = given(press(&mut state, &view, Press::Add));
    assert_eq!(batches.len(), 1);
    assert_eq!((batches[0].0, batches[0].1), (OwnSource::Cards, 1));
}

/// Invariant: The camera turns on only when Camera is pressed as the source, turns off when another source is chosen or the page is left, and the frame is gone with it.
/// Regression: The camera runs unasked, stays on after the source changes, or its last frame stays held.
/// Owner: app
#[test]
fn the_camera_runs_only_while_camera_is_the_source() {
    let view = TestView::device().with_cameras(cameras());
    let mut state = State::new(Offers::default());

    // Dice chosen: no camera.
    let dice = press(&mut state, &view, Press::Source(OwnSource::Dice));
    assert!(dice.asks.is_empty() && dice.outs.is_empty());

    let on = press(&mut state, &view, Press::Source(OwnSource::Camera));
    assert!(matches!(on.outs.as_slice(), [Out::Camera(true)]));
    let [ask] = <[_; 1]>::try_from(on.asks).unwrap_or_else(|_| panic!("one ask"));
    assert!(matches!(asked(ask).0, Ask::Camera(_)));
    let _ = run(
        &mut state,
        &view,
        Msg::Camera(Ok(Started { stream: stream() })),
    );
    let _ = run(
        &mut state,
        &view,
        Msg::Frame {
            stream: stream(),
            luma: varied(),
        },
    );
    assert!(state.holds().typed);

    let off = press(&mut state, &view, Press::Source(OwnSource::Coins));
    assert!(matches!(off.orders.as_slice(), [Order::CameraOff]));
    assert!(matches!(off.outs.as_slice(), [Out::Camera(false)]));
    assert!(!state.holds().typed);

    // Back on, then the page is left.
    camera_on(&mut state, &view, varied());
    let gone = left(&mut state, &view);
    assert!(matches!(gone.orders.as_slice(), [Order::CameraOff]));
    assert!(matches!(gone.outs.as_slice(), [Out::Camera(false)]));
    assert!(!state.holds().typed && !state.page.chosen());
}

/// Invariant: Camera is refused where no camera is found, and a frame of a stream the holder was not told of is not taken.
/// Regression: The camera source opens with no camera, or another stream's picture is taken as Add randomness's.
/// Owner: app
#[test]
fn the_camera_needs_a_camera_and_its_own_stream() {
    let bare = TestView::device();
    let mut state = State::new(Offers::default());
    let s = press(&mut state, &bare, Press::Source(OwnSource::Camera));
    assert_eq!(s.refused.len(), 1);
    assert!(s.asks.is_empty() && s.outs.is_empty() && !state.page.chosen());

    let view = TestView::device().with_cameras(cameras());
    let _ = press(&mut state, &view, Press::Source(OwnSource::Camera));
    let _ = run(
        &mut state,
        &view,
        Msg::Camera(Ok(Started { stream: stream() })),
    );
    let other = AskId {
        generation: 0,
        n: 8,
    };
    let _ = run(
        &mut state,
        &view,
        Msg::Frame {
            stream: other,
            luma: varied(),
        },
    );
    let s = press(&mut state, &view, Press::Frame);
    assert!(s.changes.is_empty());
    assert_eq!(
        state.page.note().map(|n| n.words()),
        Some(faraday_strings::EN.keygen_no_camera_picture)
    );
}

/// Invariant: A camera frame is added at once as one entry when it varies enough, and refused when it does not.
/// Regression: A flat frame is added, or a good frame is added with no source or count.
/// Owner: app
#[test]
fn a_camera_frame_is_added_only_with_enough_variation() {
    let view = TestView::device().with_cameras(cameras());
    let mut state = State::new(Offers::default());
    camera_on(
        &mut state,
        &view,
        faraday_port::bytes::Bytes::new(vec![7; 1024]),
    );
    let flat = press(&mut state, &view, Press::Frame);
    assert!(flat.changes.is_empty());
    assert!(state.page.note().is_some());

    let _ = run(
        &mut state,
        &view,
        Msg::Frame {
            stream: stream(),
            luma: varied(),
        },
    );
    let batches = given(press(&mut state, &view, Press::Frame));
    assert_eq!(batches.len(), 1);
    assert_eq!((batches[0].0, batches[0].1), (OwnSource::Camera, 1));
}

/// Invariant: A camera that fails to start is not left on, and an answer that comes after the source changed turns the stream off.
/// Regression: The holder keeps a camera flag for a stream that never ran, or leaves a late stream running.
/// Owner: app
#[test]
fn a_late_or_failed_camera_answer_leaves_the_camera_off() {
    let view = TestView::device().with_cameras(cameras());
    let mut state = State::new(Offers::default());
    let _ = press(&mut state, &view, Press::Source(OwnSource::Camera));
    let failed = run(&mut state, &view, Msg::Camera(Err(Failure::InUse)));
    assert!(matches!(failed.outs.as_slice(), [Out::Camera(false)]));
    let _ = press(&mut state, &view, Press::Source(OwnSource::Camera));
    let _ = press(&mut state, &view, Press::Source(OwnSource::Dice));
    let late = run(
        &mut state,
        &view,
        Msg::Camera(Ok(Started { stream: stream() })),
    );
    assert!(matches!(late.orders.as_slice(), [Order::CameraOff]));
}

/// Invariant: Pointer and keys is refused where the product does not offer it; where it is, keys typed on it are batched and added when the source is left, the page is left or a batch fills.
/// Regression: The source opens where none is offered, or the events typed are lost on leaving.
/// Owner: app
#[test]
fn pointer_and_keys_is_offered_by_the_product_and_flushed_on_leaving() {
    let view = TestView::device();
    let mut none = State::new(Offers::default());
    let s = press(&mut none, &view, Press::Source(OwnSource::PointerKeys));
    assert_eq!(s.refused.len(), 1);
    assert!(!none.page.chosen());

    let offers = Offers {
        pointer_keys: true,
        roller: false,
    };
    let mut state = State::new(offers);
    let _ = press(&mut state, &view, Press::Source(OwnSource::PointerKeys));
    for c in ['a', 'b', 'c'] {
        assert!(typed(&mut state, &view, c).changes.is_empty());
    }
    // Leaving the source adds the three events.
    let batches = given(press(&mut state, &view, Press::Source(OwnSource::Dice)));
    assert_eq!(batches.len(), 1);
    assert_eq!((batches[0].0, batches[0].1), (OwnSource::PointerKeys, 3));

    // A full batch is added as it fills; the page being left adds the rest.
    let _ = press(&mut state, &view, Press::Source(OwnSource::PointerKeys));
    let mut filled = 0;
    for _ in 0..POINTER_KEYS_BATCH {
        filled += given(typed(&mut state, &view, 'x')).len();
    }
    assert_eq!(filled, 1);
    let _ = typed(&mut state, &view, 'y');
    let batches = given(left(&mut state, &view));
    assert_eq!(
        batches.iter().map(|b| (b.0, b.1)).collect::<Vec<_>>(),
        vec![(OwnSource::PointerKeys, 1)]
    );
}

/// Invariant: Leaving the page drops the batch not yet added without adding it, and the page opens again with no source chosen.
/// Regression: Entries entered and never added are kept or added when the page is left.
/// Owner: app
#[test]
fn leaving_drops_what_was_not_added() {
    let view = TestView::device();
    let mut state = State::new(Offers::default());
    let _ = press(&mut state, &view, Press::Source(OwnSource::Coins));
    let _ = press(&mut state, &view, Press::Flip(true));
    let gone = left(&mut state, &view);
    assert!(gone.changes.is_empty());
    assert!(!state.holds().typed && !state.page.chosen());
}

/// Invariant: A lock wipes every batch not yet added, the camera's last frame and the source chosen, and adds nothing.
/// Regression: A lock leaves the entries, the frame or the pointer events held, or adds them on its way.
/// Owner: app
#[test]
fn a_lock_wipes_every_held_batch() {
    let view = TestView::device().with_cameras(cameras());
    let offers = Offers {
        pointer_keys: true,
        roller: false,
    };
    // The entries of each source, one at a time, then pointer events and a frame.
    for source in [OwnSource::Dice, OwnSource::Coins, OwnSource::Cards] {
        let mut state = State::new(offers);
        let _ = press(&mut state, &view, Press::Source(source));
        let _ = press(&mut state, &view, Press::Roll(2));
        let _ = press(&mut state, &view, Press::Flip(false));
        let _ = press(&mut state, &view, Press::Rank(3));
        let _ = press(&mut state, &view, Press::Suit(1));
        assert!(state.holds().typed);
        state.at_lock();
        assert!(!state.holds().typed && !state.page.chosen());
        assert!(press(&mut state, &view, Press::Add).changes.is_empty());
    }
    let mut state = State::new(offers);
    let _ = press(&mut state, &view, Press::Source(OwnSource::PointerKeys));
    let _ = typed(&mut state, &view, 'k');
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.holds().typed);
    assert!(left(&mut state, &view).changes.is_empty());

    camera_on(&mut state, &view, varied());
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.holds().typed && !state.page.chosen());
    assert!(!state.done);
}

/// A camera fact of `stream`, as the holder's parent gives it.
fn fact(fact: faraday_port::event::CameraFact) -> Msg {
    Msg::camera(fact).expect("a fact of the holder's")
}

/// Invariant: A frame fact of the page's stream is its newest frame, a frame of another stream is not; the end of another stream changes nothing, and the end of its own, or the camera taken by another holder, turns its camera off with no order and its frame gone; a lock that stops asks the camera again for a stream that ran.
/// Regression: Nothing gave Add randomness the camera's frames or its end, so a stream that ended or was taken left the page waiting on a camera that sent nothing.
/// Owner: app
#[test]
fn the_camera_facts_of_its_own_stream_reach_the_page_and_its_end_turns_it_off() {
    use faraday_port::camera::CameraFrame;
    use faraday_port::event::CameraFact;
    let view = TestView::device().with_cameras(cameras());
    let frame = |stream| CameraFact::Frame {
        stream,
        frame: CameraFrame {
            width: 32,
            height: 32,
            luma: varied(),
            chroma: None,
        },
    };
    let other = AskId {
        generation: 0,
        n: 8,
    };
    let mut state = State::new(Offers::default());
    let _ = press(&mut state, &view, Press::Source(OwnSource::Camera));
    let _ = run(
        &mut state,
        &view,
        Msg::Camera(Ok(Started { stream: stream() })),
    );
    let _ = run(&mut state, &view, fact(frame(other)));
    assert!(!state.page.frame_live(), "another stream's frame was taken");
    let _ = run(&mut state, &view, fact(frame(stream())));
    assert!(state.page.frame_live(), "its own frame was not taken");
    let ended = |stream| CameraFact::Ended {
        stream,
        why: Failure::Unavailable,
    };
    let s = run(&mut state, &view, fact(ended(other)));
    assert!(s.outs.is_empty() && state.page.frame_live());
    let s = run(&mut state, &view, fact(ended(stream())));
    assert!(matches!(s.outs.as_slice(), [Out::Camera(false)]));
    assert!(s.orders.is_empty(), "the stream ended by itself");
    assert!(!state.page.frame_live());

    let mut state = State::new(Offers::default());
    let _ = press(&mut state, &view, Press::Source(OwnSource::Camera));
    let _ = run(
        &mut state,
        &view,
        Msg::Camera(Ok(Started { stream: stream() })),
    );
    let again = seen(<Randomness as faraday_kernel::Feature>::notice(
        &mut state,
        &Notice::LockStopped,
        &view.ctx(),
    ));
    assert_eq!(
        again.asks.len(),
        1,
        "a lock that stopped asks the camera again"
    );
    let s = run(&mut state, &view, Msg::Taken);
    assert!(matches!(s.outs.as_slice(), [Out::Camera(false)]));
    assert!(s.orders.is_empty(), "the new holder's stream runs");
}

/// The faces that take a press on Dice, and whether the box the rolls are typed into is drawn.
fn dice_drawn(state: &State, view: &TestView) -> (usize, bool) {
    view.showing(|v, show| {
        let model = <Randomness as faraday_present::Present>::present(state, v, show);
        let mut drawn = (0, false);
        for b in &model.0.0 {
            match b {
                Block::Pad(faraday_organisms::PadModel::Dice { faces, .. }) => {
                    drawn.0 = faces.len();
                }
                Block::Field(_) => drawn.1 = true,
                _ => {}
            }
        }
        drawn
    })
}

/// Invariant: Add randomness's dice open on the six faces in a window of one column and on the typed box in a wider one, and the person's own choice of Typed or Buttons stands over either.
/// Regression: The dice opened on Typed on every display, so on the Pi's panel the on-screen keyboard stood over the pad (main a8fd9ad8e).
/// Owner: app
#[test]
fn dice_open_on_buttons_in_one_column_and_on_typed_in_a_wider_window() {
    let pi = TestView::device().with_display(480, 640).with_dpi(286);
    let wide = TestView::device().with_display(1280, 800).with_dpi(160);
    for (view, typed) in [(pi, false), (wide, true)] {
        let mut state = State::new(Offers::default());
        let _ = press(&mut state, &view, Press::Source(OwnSource::Dice));
        let expected = |typed| if typed { (0, true) } else { (6, false) };
        assert_eq!(dice_drawn(&state, &view), expected(typed));
        let _ = press(&mut state, &view, Press::Typing(!typed));
        assert_eq!(dice_drawn(&state, &view), expected(!typed));
    }
}
