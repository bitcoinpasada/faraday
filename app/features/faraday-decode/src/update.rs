use faraday_kernel::session::TakeFile;
use faraday_kernel::shared::{Changed, session};
use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, ScanFor, View};
use faraday_text::secret::SecretText;
use faraday_text_field::{Last, Msg as FieldMsg};

use crate::state::Shown;
use crate::tx::{self, AmountsFrom, Read, Refused, Source};
use crate::typed::{TYPED_MAX, Typed, Why};
use crate::{Decode, Msg, Out, Page, Press, State};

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

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Press(press) => press_of(state, press, cx),
            Msg::Field(m) => {
                let Some(t) = state.typed_mut() else {
                    return Effects::none();
                };
                let _ = faraday_text_field::update(t.field_mut(), m, cx);
                match t.after_field() {
                    // Enter is Next.
                    Last::Enter => next(state, cx, Source::Typed),
                    _ => Effects::none(),
                }
            }
            Msg::Pasted(text) => {
                paste(state, text, cx);
                Effects::none()
            }
            Msg::Scanned(text) => {
                state.close_result();
                state.open_typed();
                if paste(state, text, cx) {
                    next(state, cx, Source::Scanned)
                } else {
                    // The answer was empty or too large: the field says so, and so does a note.
                    match state.typed().and_then(Typed::refused) {
                        Some(why) => Effects::none().note(Said::Why(why)),
                        None => Effects::none(),
                    }
                }
            }
            Msg::File(id, back) => take(id, back),
            Msg::Taken(id, back, Ok(bytes)) => {
                // A file whose name cannot be found any more is gone.
                let Some(source) = file_name(cx, id).map(Source::File) else {
                    return Effects::none().note(Said::NoSuchFile);
                };
                match tx::read(cx.compute, bytes.expose(), false) {
                    Some(read) => show(state, cx, read, source, back),
                    None => Effects::none().note(Said::NotATransaction),
                }
            }
            Msg::Taken(_, _, Err(_)) => Effects::none().note(Said::NoSuchFile),
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            Notice::Left => state.left(),
            // A wallet loaded or dropped, or another network: what each output pays is looked up
            // again for the wallets the session holds now.
            Notice::Shared(Changed::Session(
                session::Changed::WalletCame(_)
                | session::Changed::WalletGone(_)
                | session::Changed::Network(_),
            )) => {
                if let Some(on) = state.shown_mut() {
                    tx::relook(
                        cx.compute,
                        &mut on.decoded,
                        cx.view.session.wallets(),
                        cx.view.mode.network,
                    );
                }
            }
            Notice::Hide | Notice::Shared(_) | Notice::Facts(_) | Notice::LockStopped => {}
        }
        Effects::none()
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Refusal> {
        None
    }
}

/// The clipboard's or a scan's text replaces the field's, the caret at its end. Nothing, or over
/// [`TYPED_MAX`], leaves what was typed and says why under the field. Returns whether it was
/// taken.
fn paste(state: &mut State, text: SecretText, cx: &Ctx<'_>) -> bool {
    let Some(t) = state.typed_mut() else {
        return false;
    };
    let why = if text.as_str().is_empty() {
        Some(Why::PastedNothing)
    } else if text.len() > TYPED_MAX {
        Some(Why::TooLarge)
    } else {
        None
    };
    t.refuse(why);
    if why.is_some() {
        return false;
    }
    let _ = faraday_text_field::update(t.field_mut(), FieldMsg::Fill(text), cx);
    true
}

/// Costs what `tx::read` and `show` cost: the field's text is read.
fn next(state: &mut State, cx: &Ctx<'_>, source: Source) -> Effects<Msg, Out> {
    let Some(t) = state.typed_mut() else {
        return Effects::none();
    };
    match t.next(cx.compute) {
        Some(read) => show(state, cx, read, source, Page::Decode),
        None => Effects::none().note(Said::Why(Why::NotATransaction)),
    }
}

/// A held file is asked for; its bytes come back as `Msg::Taken`.
fn take(id: faraday_kernel::FileId, back: Page) -> Effects<Msg, Out> {
    Effects::none().change(TakeFile(id), (id, back), |(id, back), done| {
        Msg::Taken(id, back, done)
    })
}

fn file_name(cx: &Ctx<'_>, id: faraday_kernel::FileId) -> Option<faraday_text::Text> {
    let s = cx.view.session;
    s.inbox()
        .iter()
        .chain(s.outbox())
        .find(|f| f.id == id)
        .map(|f| f.name.clone())
}

fn press_of(state: &mut State, press: Press, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match press {
        // From a result, Another is the field again, the text kept to be mended.
        Press::TypeIt | Press::Another => {
            state.close_result();
            state.open_typed();
            if let Some(t) = state.typed_mut() {
                let _ = faraday_text_field::update(t.field_mut(), FieldMsg::Focus, cx);
            }
            Effects::none()
        }
        Press::Field(p) => {
            if let Some(t) = state.typed_mut() {
                let _ = faraday_text_field::update(t.field_mut(), FieldMsg::Press(p), cx);
            }
            Effects::none()
        }
        Press::Clear => {
            if let Some(t) = state.typed_mut() {
                let _ = faraday_text_field::update(t.field_mut(), FieldMsg::Clear, cx);
                t.refuse(None);
            }
            Effects::none()
        }
        Press::Next => next(state, cx, Source::Typed),
        Press::Hex => {
            state.toggle_hex();
            Effects::none()
        }
        // Back goes to the page that opened Decode: the nonce check or the signer check that
        // sent the transaction here, or, for one chosen on Decode's own landing, the page that
        // opened Decode (as `main`'s landing).
        Press::Back => match state.close_result() {
            Some(Page::Decode) => Effects::none().out(Out::Leave),
            Some(page) => Effects::none().out(Out::Open(page)),
            None => Effects::none(),
        },
        Press::File(id) => take(id, Page::Decode),
        Press::Scan => Effects::none().out(Out::Scan(ScanFor::Psbt)),
    }
}

/// Costs what `tx::decode` costs. A PSBT is taken apart as it states its amounts; a finished
/// transaction has no amounts going in here (the Inbox's PSBTs are `tx::amounts_in`'s).
fn show(
    state: &mut State,
    cx: &Ctx<'_>,
    read: Read,
    source: Source,
    back: Page,
) -> Effects<Msg, Out> {
    let (tx, prevouts, from) = match read {
        Read::Psbt(p) => {
            let prevouts = tx::prevouts_of(&p);
            (
                p.unsigned_tx().clone(),
                prevouts,
                AmountsFrom::Psbt(source.clone()),
            )
        }
        Read::Transaction(tx) => {
            let (prevouts, from) = tx::amounts_in(&tx, &[]);
            (tx, prevouts, from)
        }
    };
    match tx::decode(
        cx.compute,
        &tx,
        &prevouts,
        cx.view.session.wallets(),
        cx.view.mode.network,
        source,
    ) {
        Ok(mut decoded) => {
            decoded.amounts_from = from;
            state.show(Shown::new(decoded, back));
            Effects::none()
        }
        Err(refused) => Effects::none().note(Said::Refused(refused)),
    }
}
