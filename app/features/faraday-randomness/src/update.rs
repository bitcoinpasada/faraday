//! Add randomness's messages (`main`'s `fresh.rs:775-863`, `fresh/page.rs:305-345`).

use faraday_kernel::session::{self, OwnSource};
use faraday_kernel::session::{Draw, NoRandomness};
use faraday_kernel::settings::MotionStyle;
use faraday_kernel::{Carried, Ctx, Effects, FactsChanged, Feature, Notice, Public, View};
use faraday_port::Order;
use faraday_port::bytes::{Bytes, EntropyBytes};
use faraday_port::camera;
use faraday_port::event::Key;

use crate::dice::{Pad, Pressed};
use crate::own::{Act, Batch};
use crate::state::Stream;
use crate::{Msg, Offers, Out, Press, Randomness, State};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// Camera is a source only where a camera is found.
    NoCamera,
    /// Pointer and keys is a source only where the product offers them.
    NoPointerKeys,
    /// The roller is offered only where the product offers it (Faraday Demo's Practice).
    NoRoller,
}

impl Feature for Randomness {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::new(Offers::default()), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            // A press that carries a roll reaches `Msg` only as `Typed`.
            Msg::Press(press) if press.secret() => Effects::none(),
            Msg::Press(press) | Msg::Typed(press) => pressed(state, press, cx),
            Msg::Key(key) if state.dice.is_open() => dice_key(state, &key, cx),
            Msg::Key(key) => typed(state, &key, cx),
            Msg::Frame { stream, luma } => {
                // Only the stream the `Started` answer named is the holder's.
                if state.stream == Stream::On(stream) {
                    state.page.camera_frame(luma);
                }
                Effects::none()
            }
            Msg::Camera(answer) => camera_answered(state, answer),
            Msg::Ended { stream } if state.stream == Stream::On(stream) => camera_gone(state),
            Msg::Ended { .. } => Effects::none(),
            Msg::Taken => match state.stream {
                Stream::Starting | Stream::On(_) => camera_gone(state),
                Stream::Off => Effects::none(),
            },
            Msg::Added => Effects::none(),
            Msg::Drew(answer) => drew(state, answer, cx),
        }
    }

    /// The page is not shown: Pointer and keys' last events are added as the page goes, the
    /// batches not added are wiped and the camera is off.
    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            Notice::Left => {
                let fx = add(state.page.flush());
                state.page = crate::own::Own::unchosen();
                state.done = false;
                state.dice.close();
                state.focus = None;
                fx.and(sync_camera(state))
            }
            // The one die tumbles and lands as time goes on.
            Notice::Facts(FactsChanged::Time) => {
                let landed = state.dice.tick(cx.view.clock.now_ms, reduced(cx));
                let fx = ask_draw(state);
                if landed { fx.shown() } else { fx }
            }
            // Nothing of the batch is on a screen that a hide would take off.
            Notice::Facts(
                FactsChanged::Sticks
                | FactsChanged::Display
                | FactsChanged::Cameras
                | FactsChanged::Downloads
                | FactsChanged::System,
            )
            | Notice::Hide
            | Notice::Shared(_) => Effects::none(),
            // The runtime turned the stream off as the lock began (R17): a stream that ran is
            // asked for again; one still starting has its answer given back.
            Notice::LockStopped => {
                if matches!(state.stream, Stream::On(_)) {
                    state.stream = Stream::Off;
                }
                sync_camera(state)
            }
        }
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Press(Press::Source(OwnSource::Camera))
                if state.offers.no_camera
                    || (view.facts.cameras.is_empty() && !state.page.wants_camera()) =>
            {
                Some(Refusal::NoCamera)
            }
            Msg::Press(Press::Source(OwnSource::PointerKeys)) if !state.offers.pointer_keys => {
                Some(Refusal::NoPointerKeys)
            }
            Msg::Press(Press::Dice(Pad::Roller(_))) if !state.roller_offered(view) => {
                Some(Refusal::NoRoller)
            }
            Msg::Press(_)
            | Msg::Typed(_)
            | Msg::Key(_)
            | Msg::Frame { .. }
            | Msg::Camera(_)
            | Msg::Ended { .. }
            | Msg::Taken
            | Msg::Added
            | Msg::Drew(_) => None,
        }
    }
}

/// A batch to the session's accumulator, when there is one.
fn add(batch: Option<Batch>) -> Effects<Msg, Out> {
    match batch {
        Some((source, commitment, n)) => Effects::none().change(
            session::AddOwn {
                source,
                n,
                commitment: EntropyBytes::new(commitment),
            },
            0u8,
            |_, ()| Msg::Added,
        ),
        None => Effects::none(),
    }
}

fn pressed(state: &mut State, press: Press, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let act = match press {
        Press::Source(s) => Act::Source(s),
        Press::Roll(f) => Act::Roll(f),
        Press::Flip(h) => Act::Flip(h),
        Press::Rank(r) => Act::Rank(r),
        Press::Suit(s) => Act::Suit(s),
        Press::Frame => Act::Frame,
        Press::Typing(t) => Act::Typing(t),
        Press::Undo => Act::Undo,
        Press::Clear => Act::Clear,
        Press::Add => Act::Add,
        Press::Another => {
            state.done = false;
            return Effects::none();
        }
        Press::Back => return Effects::none().out(Out::Left),
        Press::DiceOpen(tag) => {
            let done = state.dice.start(tag);
            return dice_done(state, done, cx);
        }
        Press::Dice(pad) => {
            let done = state.dice.press(pad, cx.view.clock.now_ms, reduced(cx));
            return dice_done(state, done, cx);
        }
    };
    acted(state, act)
}

/// A press the page acts on: the batch it makes goes to the session, and the camera follows the
/// source chosen.
fn acted(state: &mut State, act: Act) -> Effects<Msg, Out> {
    let batch = state.page.act(act);
    // Add shows its result, with Done and Another.
    if act == Act::Add && batch.is_some() {
        state.done = true;
    }
    add(batch).and(sync_camera(state))
}

/// A key typed: Pointer and keys takes the keys that are its own; any other key adds what it
/// took, and then stands for the press it makes on the page.
fn typed(state: &mut State, key: &Key, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if state.page.takes_key(key) {
        return add(state.page.key_typed(key, cx.view.clock.now_ms));
    }
    let fx = add(state.page.flush());
    match state.page.key(key) {
        Some(act) => fx.and(acted(state, act)),
        None => fx,
    }
}

/// Camera on while Camera is the source chosen and only then; the one that goes off says so.
fn sync_camera(state: &mut State) -> Effects<Msg, Out> {
    match (state.page.wants_camera(), state.stream) {
        (true, Stream::Off) => {
            state.stream = Stream::Starting;
            Effects::none()
                .ask(camera::On { camera: None }, 0u8, |_, answer| {
                    Msg::Camera(answer)
                })
                .out(Out::Camera(true))
        }
        (false, Stream::Starting | Stream::On(_)) => {
            state.stream = Stream::Off;
            state.page.camera_off();
            Effects::none()
                .order(Order::CameraOff)
                .out(Out::Camera(false))
        }
        (true, Stream::Starting | Stream::On(_)) | (false, Stream::Off) => Effects::none(),
    }
}

fn camera_answered(
    state: &mut State,
    answer: Result<camera::Started, camera::Failure>,
) -> Effects<Msg, Out> {
    match (answer, state.stream) {
        (Ok(started), Stream::Starting) => {
            state.stream = Stream::On(started.stream);
            Effects::none()
        }
        // The page was left or the source changed before the answer: the stream is turned off.
        (Ok(_), Stream::Off | Stream::On(_)) => Effects::none().order(Order::CameraOff),
        (Err(_), Stream::Starting) => {
            state.stream = Stream::Off;
            state.page.camera_off();
            Effects::none().out(Out::Camera(false))
        }
        (Err(_), Stream::Off | Stream::On(_)) => Effects::none(),
    }
}

/// The camera went off by itself (its stream ended, or another holder took it): no order, and
/// the page's camera is off as when it did not start.
fn camera_gone(state: &mut State) -> Effects<Msg, Out> {
    state.stream = Stream::Off;
    state.page.camera_off();
    Effects::none().out(Out::Camera(false))
}

/// Whether Reduce motion is on: Off chosen, or in force where none was.
fn reduced(cx: &Ctx<'_>) -> bool {
    let external = cx.view.facts.display.external;
    cx.view.settings.appearance.motion_in_force(external) == MotionStyle::Off
}

/// What a press or a key on the dice entry did: the focus it moved to and, on Use, the words the
/// rolls made, which go to the host.
fn dice_done(state: &mut State, done: Pressed, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if let Some(focus) = done.focus {
        state.focus = focus;
    }
    let fx = match done.used {
        Some(used) => Effects::none().out(Out::Used {
            tag: used.tag,
            phrase: used.phrase,
            bits: used.bits,
            sim: used.sim,
        }),
        None => Effects::none(),
    };
    fx.and(ask_draw(state))
}

/// A key while the dice entry is open: it goes to the part that has the keys.
fn dice_key(state: &mut State, key: &Key, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(part) = state.focus else {
        return Effects::none();
    };
    let done = state.dice.key(part, key, cx.view.clock.now_ms, reduced(cx));
    dice_done(state, done, cx)
}

/// The roller's draw of 32 bytes, asked once while it waits for one.
fn ask_draw(state: &mut State) -> Effects<Msg, Out> {
    if state.drawing || !state.dice.roller().wants_draw() {
        return Effects::none();
    }
    state.drawing = true;
    Effects::none().change(
        Draw {
            what: "dice roller",
            n: 32,
        },
        0u8,
        |_, answer| Msg::Drew(answer),
    )
}

/// The session's answer: the roller takes it and lands what it was waiting to, or, with none to
/// give (no seed in a minute), stops where it is.
fn drew(state: &mut State, answer: Result<Bytes, NoRandomness>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    state.drawing = false;
    // An answer the roller no longer wants (the entry was closed or used meanwhile) is dropped.
    if !state.dice.roller().wants_draw() {
        return Effects::none();
    }
    match answer {
        Ok(bytes) => {
            state.dice.roller_mut().supply(bytes.expose());
            state.dice.tick(cx.view.clock.now_ms, reduced(cx));
        }
        Err(NoRandomness::System | NoRandomness::TooLong) => state.dice.roller_mut().stop(),
    }
    ask_draw(state)
}
