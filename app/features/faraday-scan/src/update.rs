use faraday_kernel::session::{Consent, PutOutbox};
use faraday_kernel::settings::{Choice, Set};
use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, ScanFor, View};
use faraday_port::ask::Clipboard;
use faraday_port::bytes::Bytes;
use faraday_scan_part::{Around, Fed, asked, loads_a_key};
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::qr::Fault;
use crate::{Msg, Out, Press, Scan, State};

/// What a scan took in: a code the decoder read, or the clipboard's text.
enum Input {
    Code(Bytes),
    Pasted(Bytes),
}

/// Paste: where the shell has a clipboard and the scan is not a copy check, the clipboard is
/// asked for; its answer comes back with this ticket.
fn paste(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if !cx.view.facts.abilities.clipboard || !state.pastes() {
        return Effects::none();
    }
    let ticket = state.pasting.begin();
    Effects::none().ask(Clipboard, ticket, Msg::Pasted)
}

/// A press on the Qr sheet: the view changes, or is put away. `None` for a press of the scan
/// sheet. A press with no view on show does nothing.
fn qr_pressed(state: &mut State, press: &Press, cx: &Ctx<'_>) -> Option<Effects<Msg, Out>> {
    let remade = |r: Result<(), faraday_qr::send::Error>| match r {
        Ok(()) => Effects::none(),
        Err(e) => Effects::none().note(Said::Cannot(e.into())),
    };
    Some(match press {
        Press::QrFormat(i) => remade(state.qr.as_mut().map_or(Ok(()), |q| q.format(cx, *i))),
        Press::QrPart(i) => remade(state.qr.as_mut().map_or(Ok(()), |q| q.part_size(cx, *i))),
        Press::QrSpeed(i) => {
            let ms = state
                .qr
                .as_mut()
                .and_then(|q| q.speed(*i, cx.view.clock.now_ms));
            match ms {
                Some(ms) => {
                    Effects::none().change(Set(Choice::QrFrame(ms)), (), |(), _| Msg::Saved)
                }
                None => Effects::none(),
            }
        }
        Press::QrDone => {
            state.qr = None;
            Effects::none()
        }
        // Public content, so the file goes out with no hold (`docs/QR.md` §7.1).
        Press::QrPng => match state.qr.as_ref().and_then(|q| q.png(cx)) {
            Some((name, bytes)) => Effects::none().change(
                PutOutbox {
                    name: name.clone(),
                    bytes,
                    secret: Consent::none(),
                },
                name,
                |name, done| Msg::Written(name, done.is_ok()),
            ),
            None => Effects::none(),
        },
        Press::Eye
        | Press::Go(_)
        | Press::Again
        | Press::Cancel
        | Press::WordsInstead
        | Press::Paste
        | Press::Sample(_) => return None,
    })
}

/// Load sample PSBT: the scan ends with the sample as what it read, which goes to the card that
/// asked as a scan's answer does: a base64 PSBT as its text, a binary one as a PSBT's code.
/// Nothing happens where no sample is offered.
fn sample(state: &mut State, elsewhere: bool, view: &View<'_>) -> Effects<Msg, Out> {
    let Some(bytes) = state.sample(elsewhere, view) else {
        return Effects::none();
    };
    state.end();
    let read = match core::str::from_utf8(bytes) {
        Ok(text) => Out::Read(SecretText::of(text.trim())),
        Err(_) => Out::Code(faraday_scan_part::Kind::Psbt, Bytes::new(bytes.to_vec())),
    };
    Effects::none().out(Out::Camera(false)).out(read)
}

/// One press on the sheet. The part decides the eye, a way over and Scan again; what the part
/// gives up (a way taken, a scan to begin again) leaves here.
fn pressed(state: &mut State, press: Press, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if let Some(fx) = qr_pressed(state, &press, cx) {
        return fx;
    }
    let own = match press {
        Press::Eye => Some(faraday_scan_part::Press::Eye),
        Press::Go(i) => Some(faraday_scan_part::Press::Go(i)),
        Press::Again => Some(faraday_scan_part::Press::Again),
        Press::Cancel
        | Press::WordsInstead
        | Press::Paste
        | Press::Sample(_)
        | Press::QrFormat(_)
        | Press::QrPart(_)
        | Press::QrSpeed(_)
        | Press::QrDone
        | Press::QrPng => None,
    };
    if press == Press::Paste {
        return paste(state, cx);
    }
    if let Press::Sample(elsewhere) = press {
        return sample(state, elsewhere, &cx.view);
    }
    let Some(own) = own else {
        state.end();
        let fx = Effects::none().out(Out::Camera(false));
        return if press == Press::WordsInstead {
            fx.out(Out::TypeWords)
        } else {
            fx.out(Out::Closed)
        };
    };
    let _ = faraday_scan_part::update(&mut state.part, own.into(), cx);
    if let Some(gone) = state.part.take_gone() {
        // The way over is taken and the scan is done with: the code goes with it, and nothing of
        // the share the part held stays in the state.
        state.end();
        return Effects::none().out(Out::Way(gone));
    }
    if state.part.take_again() && state.open() {
        // Scan again: the card is gone, the camera comes on, its stream is named afresh.
        state.stream = None;
        let _ = faraday_scan_part::update(&mut state.part, faraday_scan_part::Msg::Begin, cx);
        return Effects::none().out(Out::Camera(true));
    }
    Effects::none()
}

/// What a note tells the person.
#[derive(Public)]
pub enum Said {
    /// The sender made no codes of it.
    Cannot(Fault),
    /// The clipboard held nothing: said for the note's own time, then gone (`main`'s
    /// `NOTE_FLASH_MS`).
    NothingToPaste,
    /// The code's picture, by its file's name, waits in the Outbox for the stick, or for the card
    /// or stick where the medium is an SD card.
    Waits(Text, bool),
}

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// A way that loads a key, or Scan again, while a stick is in: the stick comes out first.
    StickIn,
}

impl Feature for Scan {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Ask(ask) => {
                // A new scan starts afresh: the last one's parts, card and stream are gone.
                state.end();
                state.ask = Some(ask);
                Effects::none().out(Out::Camera(true))
            }
            Msg::Read(text) => {
                state.end();
                Effects::none().out(Out::Camera(false)).out(Out::Read(text))
            }
            Msg::Streaming(stream) => {
                if state.open() {
                    state.stream = Some(stream);
                }
                Effects::none()
            }
            Msg::Code { stream, code } => {
                let Some(ask) = state.ask.filter(|_| state.stream == Some(stream)) else {
                    return Effects::none();
                };
                code_read(state, ask, Input::Code(code), cx)
            }
            Msg::Pass {
                stream,
                read,
                whole,
                module_tenths,
            } => {
                if state.open() && state.stream == Some(stream) {
                    let pass = faraday_scan_part::Msg::Pass {
                        read,
                        whole,
                        module_tenths,
                    };
                    let _ = faraday_scan_part::update(&mut state.part, pass, cx);
                }
                Effects::none()
            }
            Msg::Show(show) => match crate::QrView::open(cx, show) {
                Ok(view) => {
                    state.qr = Some(view);
                    Effects::none()
                }
                Err(e) => Effects::none().note(Said::Cannot(e.into())),
            },
            Msg::Saved => Effects::none(),
            // The picture waits for the stick; a put the Outbox refused has no words yet.
            Msg::Written(name, true) => Effects::none().note(Said::Waits(
                name,
                cx.view.facts.medium == faraday_port::values::Medium::SdCard,
            )),
            Msg::Written(_, false) => Effects::none(),
            Msg::Press(press) => pressed(state, press, cx),
            Msg::Pasted(ticket, answer) => {
                // A late answer, or one of a scan that has ended, is dropped.
                let Some(ask) = state.ask.filter(|_| state.pasting.take(ticket)) else {
                    return Effects::none();
                };
                // A clipboard that gave nothing is a clipboard with nothing in it.
                let text = answer.map_or_else(
                    |_| Bytes::new(Vec::new()),
                    |t| Bytes::new(t.as_str().as_bytes().to_vec()),
                );
                let fx = code_read(state, ask, Input::Pasted(text), cx);
                // The line under the picture does not keep it: the note is said once.
                if state.part.take_nothing_to_paste() {
                    return fx.note(Said::NothingToPaste);
                }
                fx
            }
        }
    }

    fn notice(_state: &mut State, _notice: &Notice<'_>, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        Effects::none()
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        let Msg::Press(press) = msg else { return None };
        let facts = view.facts;
        match press {
            Press::Go(i) => {
                let card = state.part.card()?;
                let way = card.ways().get(*i)?;
                (way.loads_a_key() && !facts.may_load_keys()).then_some(Refusal::StickIn)
            }
            Press::Again => {
                (state.part.card().is_some() && facts.stick_in()).then_some(Refusal::StickIn)
            }
            Press::Eye
            | Press::Cancel
            | Press::WordsInstead
            | Press::Paste
            | Press::Sample(_)
            | Press::QrFormat(_)
            | Press::QrPart(_)
            | Press::QrSpeed(_)
            | Press::QrDone
            | Press::QrPng => None,
        }
    }
}

/// One code of the scan's stream: the part puts it together and says what it is; a whole code
/// the ask takes goes to the parent as text and the camera goes off, one it does not take is
/// shown as the read card with the camera off, and a part or a refusal leaves the camera on
/// with the line the part keeps.
fn code_read(state: &mut State, ask: ScanFor, input: Input, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let msg = match input {
        Input::Code(code) => faraday_scan_part::Msg::Code { code, ask },
        Input::Pasted(text) => faraday_scan_part::Msg::Paste { text, ask },
    };
    let _ = faraday_scan_part::update(&mut state.part, msg, cx);
    match state.part.take_fed() {
        Some(Fed::Whole(whole)) if loads_a_key(ask, whole.kind()) && cx.view.facts.stick_in() => {
            // A key does not load with a stick in, and the camera stays on to try again.
            drop(whole);
            state.part.refuse_stick();
            Effects::none()
        }
        Some(Fed::Whole(whole)) => {
            // Sign a message signs the code's own bytes, not the text filed for it.
            let own = (ask == ScanFor::Message)
                .then(|| Bytes::new(state.part.scanned_own(whole.bytes())));
            let text = core::str::from_utf8(
                own.as_ref()
                    .map_or(whole.bytes(), |b| b.expose().as_slice()),
            )
            .ok()
            .map(SecretText::of);
            match text {
                Some(text) if asked(ask, whole.kind()) => {
                    state.end();
                    Effects::none().out(Out::Camera(false)).out(Out::Read(text))
                }
                // A code that is no UTF-8 (a raw Krux code, a binary PSBT) goes up as its bytes.
                None if asked(ask, whole.kind()) => {
                    let (kind, bytes) = (whole.kind(), Bytes::new(whole.bytes().to_vec()));
                    state.end();
                    Effects::none()
                        .out(Out::Camera(false))
                        .out(Out::Code(kind, bytes))
                }
                _ => {
                    // The read card stands in place of the picture; the camera goes off.
                    state.part.show(cx.compute, whole, &Around::none());
                    Effects::none().out(Out::Camera(false))
                }
            }
        }
        Some(Fed::Waiting | Fed::Refused(_)) | None => Effects::none(),
    }
}
