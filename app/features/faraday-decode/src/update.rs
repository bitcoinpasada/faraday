use faraday_kernel::{Carried, Ctx, Effects, Feature, FileId, Notice, Public, Route, View, route};

use crate::tx::{self, Read, Refused, Source};
use crate::typed::Why;
use crate::{Decode, DecodeFlow, Msg, NonceFlow, Out, SignerFlow, State};

/// Why a message is refused before `update` sees it. None is: what Decode cannot do it says
/// with a note (`Said`).
#[derive(Public)]
pub enum Refusal {}

/// What a note tells the person.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Said {
    /// The transaction is not decoded.
    Refused(Refused),
    /// The text typed or pasted is no PSBT or transaction.
    Why(Why),
    /// The file is no PSBT or transaction.
    NotATransaction,
    /// The file is gone.
    NoSuchFile,
}

impl Feature for Decode {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        let (flow, _) = <DecodeFlow as Feature>::start(carried, cx);
        let (signer, _) = <SignerFlow as Feature>::start(carried, cx);
        let (nonce, _) = <NonceFlow as Feature>::start(carried, cx);
        (
            State {
                flow,
                signer,
                nonce,
            },
            Effects::none(),
        )
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Flow(m) => route::<DecodeFlow>(&mut state.flow, m, cx).lift(Msg::Flow, Route::Up),
            Msg::Signer(m) => {
                route::<SignerFlow>(&mut state.signer, m, cx).lift(Msg::Signer, Route::Up)
            }
            Msg::Nonce(m) => {
                route::<NonceFlow>(&mut state.nonce, m, cx).lift(Msg::Nonce, Route::Up)
            }
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        <DecodeFlow as Feature>::notice(&mut state.flow, notice, cx)
            .lift(Msg::Flow, Route::Up)
            .and(
                <SignerFlow as Feature>::notice(&mut state.signer, notice, cx)
                    .lift(Msg::Signer, Route::Up),
            )
            .and(
                <NonceFlow as Feature>::notice(&mut state.nonce, notice, cx)
                    .lift(Msg::Nonce, Route::Up),
            )
    }

    /// The flow's own refusals are noted by `route` on the flow, so none is the feature's.
    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Refusal> {
        None
    }
}

pub(crate) fn file_name(cx: &Ctx<'_>, id: FileId) -> Option<faraday_text::Text> {
    let s = cx.view.session;
    s.inbox()
        .iter()
        .chain(s.outbox())
        .find(|f| f.id == id)
        .map(|f| f.name.clone())
}

/// A held file's bytes arrived: what they read as and the file's name, or what the note says. A
/// file whose name cannot be found any more is gone.
pub(crate) fn taken(cx: &Ctx<'_>, id: FileId, bytes: &[u8]) -> Result<(Read, Source), Said> {
    let source = file_name(cx, id)
        .map(Source::File)
        .ok_or(Said::NoSuchFile)?;
    let read = tx::read(cx.compute, bytes, false).ok_or(Said::NotATransaction)?;
    Ok((read, source))
}
