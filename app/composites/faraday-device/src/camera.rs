//! The camera's holder (06 §6.2): which child holds the camera, recorded from the children's
//! `Out::Camera`, and the camera's facts sent to that child alone.

use faraday_kernel::{Ctx, Effects, Feature, Public};
use faraday_port::event::CameraFact;

use crate::{Device, Msg, Out, State};

/// The children of the device composite that turn the camera on.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum CameraChild {
    /// The scan feature: a page's Scan.
    Scan,
    /// The keys area: Add randomness's camera.
    Keys,
}

/// A child turned the camera on or off. One child holds it at a time: one that turns it on while
/// another holds it takes it, and the other is told its camera is gone; an off from a child that
/// does not hold it (a late one, or one taken from) changes nothing. While any child holds it the
/// stick visit holds a stick back, and the parent hears only a change.
pub(crate) fn held(
    state: &mut State,
    child: CameraChild,
    on: bool,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let before = state.camera.is_some();
    let taken = match state.camera {
        Some(old) if on && old != child => Some(old),
        _ => None,
    };
    if on {
        state.camera = Some(child);
    } else if state.camera == Some(child) {
        state.camera = None;
    } else {
        return Effects::none();
    }
    let fx = match taken {
        Some(old) => <Device as Feature>::update(state, taken_from(old), cx),
        None => Effects::none(),
    };
    let now = state.camera.is_some();
    if now == before {
        return fx;
    }
    fx.out(Out::Camera(now))
        .then(Msg::Files(faraday_files_area::Msg::camera(now)))
}

/// A camera that came on for an ask ended since: the order goes out only while no child holds the
/// camera, as it would end the holder's stream too.
pub(crate) fn late(state: &State) -> Effects<Msg, Out> {
    if state.camera.is_some() {
        return Effects::none();
    }
    Effects::none().order(faraday_port::Order::CameraOff)
}

/// What the child the camera was taken from is told: its camera is off, with no order.
fn taken_from(child: CameraChild) -> Msg {
    match child {
        CameraChild::Scan => Msg::Scan(faraday_scan::Msg::Unstarted(
            faraday_port::camera::Failure::InUse,
        )),
        CameraChild::Keys => Msg::Keys(faraday_keys_area::Msg::CameraTaken),
    }
}

/// A camera fact goes to the child that holds the camera, and to no other; with none holding it,
/// it is dropped (a frame wipes as it drops).
pub(crate) fn fact(state: &mut State, fact: CameraFact, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let msg = match state.camera {
        Some(CameraChild::Scan) => faraday_scan::Msg::camera(fact).map(Msg::Scan),
        Some(CameraChild::Keys) => Some(Msg::Keys(faraday_keys_area::Msg::CameraFact(fact))),
        None => None,
    };
    match msg {
        Some(msg) => <Device as Feature>::update(state, msg, cx),
        None => Effects::none(),
    }
}
