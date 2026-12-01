//! Add randomness's messages (`main`'s `fresh.rs:775-863`, `fresh/page.rs:305-345`).

use faraday_kernel::session::{self, OwnSource};
use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, View};
use faraday_port::Order;
use faraday_port::bytes::EntropyBytes;
use faraday_port::camera;
use faraday_port::event::Key;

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
            Msg::Press(press) => pressed(state, press),
            Msg::Key(key) => typed(state, &key, cx),
            Msg::Frame { stream, luma } => {
                // Only the stream the `Started` answer named is the holder's.
                if state.stream == Stream::On(stream) {
                    state.page.camera_frame(luma);
                }
                Effects::none()
            }
            Msg::Camera(answer) => camera_answered(state, answer),
            Msg::Added => Effects::none(),
        }
    }

    /// The page is not shown: Pointer and keys' last events are added as the page goes, the
    /// batches not added are wiped and the camera is off.
    fn notice(state: &mut State, notice: &Notice<'_>, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            Notice::Left => {
                let fx = add(state.page.flush());
                state.page = crate::own::Own::unchosen();
                state.done = false;
                fx.and(sync_camera(state))
            }
            // Nothing of the batch is on a screen that a hide would take off.
            Notice::Hide | Notice::Shared(_) | Notice::Facts(_) | Notice::LockStopped => {
                Effects::none()
            }
        }
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Press(Press::Source(OwnSource::Camera))
                if view.facts.cameras.is_empty() && !state.page.wants_camera() =>
            {
                Some(Refusal::NoCamera)
            }
            Msg::Press(Press::Source(OwnSource::PointerKeys)) if !state.offers.pointer_keys => {
                Some(Refusal::NoPointerKeys)
            }
            Msg::Press(_) | Msg::Key(_) | Msg::Frame { .. } | Msg::Camera(_) | Msg::Added => None,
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

fn pressed(state: &mut State, press: Press) -> Effects<Msg, Out> {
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
