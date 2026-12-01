use faraday_kernel::{
    Carried, Ctx, Effects, Ending, Feature, Message, Notice, Public, Route, View, route,
};

use crate::state::built;
use crate::{Msg, Out, Page, Signing, State};

/// Why a message is refused before `update` sees it: the child's own refusal.
#[derive(Public)]
pub enum Refusal {
    Decode(<faraday_decode::Decode as Feature>::Refusal),
}

/// What a child that is built does; a child that is not built does nothing.
fn when<M: Message, O: Message>(built: bool, fx: impl FnOnce() -> Effects<M, O>) -> Effects<M, O> {
    if built { fx() } else { Effects::none() }
}

/// What Decode asks of the composite.
fn decode_out(out: faraday_decode::Out) -> Route<Msg, Out> {
    use faraday_decode::Out as D;
    match out {
        D::Open(page) => Route::Up(Out::Open(match page {
            faraday_decode::Page::Decode => Page::Decode,
            faraday_decode::Page::NonceCheck => Page::NonceCheck,
            faraday_decode::Page::SignerCheck => Page::SignerCheck,
        })),
        D::Scan(scan) => Route::To(Msg::DecodeAsked(scan)),
        D::Leave => Route::Up(Out::Leave(Ending::Left)),
    }
}

impl Feature for Signing {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::start(carried, cx), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Spend(_) => when(built::SPEND, || todo!()),
            Msg::Decode(m) => when(built::DECODE, || {
                route::<faraday_decode::Decode>(&mut state.decode, m, cx)
                    .lift(Msg::Decode, decode_out)
            }),
            Msg::Messages(_) => when(built::MESSAGES, || todo!()),
            Msg::DecodeAsked(scan) => when(built::DECODE, || {
                state.decode_scan = true;
                Effects::none().out(Out::Scan(scan))
            }),
            // The answer goes to the child that asked, once; with none waiting it is dropped.
            Msg::Scanned(text) => {
                if built::DECODE && core::mem::take(&mut state.decode_scan) {
                    Self::update(state, Msg::Decode(faraday_decode::Msg::Scanned(text)), cx)
                } else {
                    Effects::none()
                }
            }
            Msg::Press(press) => Self::update(state, Msg::from(press), cx),
        }
    }

    /// Every notice goes to each child that is built, in order (03 A21).
    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        if matches!(notice, Notice::Left) {
            state.decode_scan = false;
        }
        let mut fx = Effects::none();
        fx = fx.and(when(built::SPEND, || todo!()));
        fx = fx.and(when(built::DECODE, || {
            <faraday_decode::Decode as Feature>::notice(&mut state.decode, notice, cx)
                .lift(Msg::Decode, decode_out)
        }));
        fx.and(when(built::MESSAGES, || todo!()))
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Decode(m) if built::DECODE => {
                faraday_decode::Decode::refuses(&state.decode, m, view).map(Refusal::Decode)
            }
            Msg::Spend(_)
            | Msg::Decode(_)
            | Msg::Messages(_)
            | Msg::Press(_)
            | Msg::DecodeAsked(_)
            | Msg::Scanned(_) => None,
        }
    }
}
