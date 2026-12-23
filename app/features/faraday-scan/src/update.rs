use faraday_kernel::session::{Admit, FileKind, FileView, PublicFile, PutOutbox, ReadFile};
use faraday_kernel::settings::{Choice, Set};
use faraday_kernel::shared::HeldFiles;
use faraday_kernel::{
    Carried, Ctx, Effects, FactsChanged, Feature, FileId, Notice, Public, ScanFor, View,
};
use faraday_port::Order;
use faraday_port::ask::Clipboard;
use faraday_port::bytes::Bytes;
use faraday_port::camera;
use faraday_scan_part::{Around, Fed, Kind, VaultWay, Way, asked, loads_a_key};
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::qr::Fault;
use crate::{Beside, Msg, Out, Press, Scan, State};

/// What a scan took in: a code the decoder read, or the clipboard's text.
enum Input {
    Code(Bytes),
    Pasted(Bytes),
}

/// The scan asks the camera to come on, its stream named afresh by the answer; a stream it ran or
/// asked for before (`running`) is turned off first. `Out::Camera(true)` keeps the scan the
/// holder its parent records.
fn ask_camera(state: &mut State, running: bool, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let now_ms = cx.view.clock.now_ms;
    // The person's camera, where it is still listed; else the adapter's first.
    let camera = state
        .chosen
        .clone()
        .filter(|id| cx.view.facts.cameras.iter().any(|c| &c.id == id));
    let fx = if running {
        Effects::none().order(Order::CameraOff)
    } else {
        Effects::none()
    };
    state.stream = None;
    state.failed = None;
    state.silent = false;
    state.asked_ms = now_ms;
    state.drop_picture();
    let ticket = state.asking.begin();
    fx.ask(camera::On { camera }, ticket, |ticket, answer| {
        Msg::Answered(ticket, answer.map(|started| started.stream))
    })
    .out(Out::Camera(true))
}

/// Every end of the scan (Cancel, Type the words instead, a read taken, a sample, a way, the read
/// card shown): the camera it runs or asked for is turned off, and its parent told. Nothing where
/// it is off already.
fn camera_off(state: &mut State) -> Effects<Msg, Out> {
    // The picture the card takes the place of is not enlarged any more.
    state.enlarged = false;
    if !state.camera_on() {
        return Effects::none();
    }
    state.stream = None;
    state.asking.forget();
    state.drop_picture();
    Effects::none()
        .order(Order::CameraOff)
        .out(Out::Camera(false))
}

/// The scan's camera went off by itself (it did not start, its stream ended, another holder took
/// it): no order, the parent told, and the sheet goes on with Paste and Cancel.
fn camera_gone(state: &mut State, why: camera::Failure) -> Effects<Msg, Out> {
    if !state.open() || !state.camera_on() {
        return Effects::none();
    }
    camera_lost(state, why)
}

/// The same, for a camera known to have been the scan's until now.
fn camera_lost(state: &mut State, why: camera::Failure) -> Effects<Msg, Out> {
    if state.stream.take().is_some() {
        // The line about the last code read gives way to why the picture stopped.
        state.part.drop_line();
    }
    state.asking.forget();
    state.failed = Some(why);
    state.silent = false;
    state.drop_picture();
    Effects::none().out(Out::Camera(false))
}

/// A press on the `i`th camera listed: it is the scan's camera from now until the next lock, and
/// the camera that ran is turned off before the new one is asked (`docs/spec/02-port.md` §4.4),
/// so the answer is the new camera's own. A camera not listed (the list changed since it was
/// drawn) or the one already read changes nothing.
fn choose_camera(state: &mut State, i: usize, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let cameras = &cx.view.facts.cameras;
    let Some(info) = cameras.get(i).filter(|_| state.open()) else {
        return Effects::none();
    };
    if state.camera_at(cameras) == i && state.camera_on() {
        return Effects::none();
    }
    state.chosen = Some(info.id.clone());
    let running = state.camera_on();
    // The last camera's line is no line of this one's, whether it starts or not.
    state.part.drop_line();
    ask_camera(state, running, cx)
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
                    admit: Admit::Public(PublicFile::Picture),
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
        | Press::Sample(_)
        | Press::OwnCode
        | Press::Camera(_)
        | Press::Enlarge
        | Press::PutBack
        | Press::Room(_)
        | Press::Covered => return None,
    })
}

/// Load sample PSBT: the scan ends with the sample as what it read, which goes to the card that
/// asked as a scan's answer does: a base64 PSBT as its text, a binary one as a PSBT's code.
/// Nothing happens where no sample is offered.
fn sample(state: &mut State, elsewhere: bool, view: &View<'_>) -> Effects<Msg, Out> {
    let Some(bytes) = state.sample(elsewhere, view) else {
        return Effects::none();
    };
    let off = camera_off(state);
    state.end();
    let read = match core::str::from_utf8(bytes) {
        Ok(text) => Out::Read(faraday_scan_part::Kind::Psbt, SecretText::of(text.trim())),
        Err(_) => Out::Code(faraday_scan_part::Kind::Psbt, Bytes::new(bytes.to_vec())),
    };
    off.out(read)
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
        | Press::OwnCode
        | Press::Camera(_)
        | Press::Enlarge
        | Press::PutBack
        | Press::Room(_)
        | Press::Covered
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
    if press == Press::OwnCode {
        if !state.own_code(&cx.view) {
            return Effects::none();
        }
        let off = camera_off(state);
        state.end();
        return off.out(Out::OwnCode);
    }
    match press {
        Press::Camera(i) => return choose_camera(state, i, cx),
        Press::Enlarge => {
            state.enlarged = state.open() && state.part.card().is_none();
            return Effects::none();
        }
        Press::PutBack => {
            state.enlarged = false;
            return Effects::none();
        }
        Press::Room(room) => {
            state.room = room;
            // The pane is gone from the page: the scan goes on in the sheet.
            state.pane &= room;
            return Effects::none();
        }
        // Another sheet came over the page the scan stands beside: the scan ends as Cancel does.
        Press::Covered if state.in_pane() => return pressed(state, Press::Cancel, cx),
        Press::Covered => return Effects::none(),
        _ => {}
    }
    let Some(own) = own else {
        let fx = camera_off(state);
        state.end();
        return if press == Press::WordsInstead {
            fx.out(Out::TypeWords)
        } else {
            fx.out(Out::Closed)
        };
    };
    let _ = faraday_scan_part::update(&mut state.part, own.into(), cx);
    if let Some(gone) = state.part.take_gone() {
        // The card stands until the flow the way leads to says it took the code. A press while one
        // is asked already asks nothing.
        if state.offering.live() {
            return Effects::none();
        }
        let ticket = state.offering.begin();
        return Effects::none().out(Out::Way(ticket, gone));
    }
    if state.part.take_again() && state.open() {
        // Scan again: the card is gone, the camera comes on, its stream is named afresh.
        state.offering.forget();
        let running = state.camera_on();
        let _ = faraday_scan_part::update(&mut state.part, faraday_scan_part::Msg::Begin, cx);
        return ask_camera(state, running, cx);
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
    Waits(Text, faraday_port::values::Medium),
    /// The Outbox would not take the code's picture.
    NotKept,
    /// The signed message's key waits for its backup, so its file is shown as no code.
    WaitsBackup,
}

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// A way that loads a key, or Scan again, while a stick is in: the stick comes out first.
    StickIn,
    /// Add to {vault} where the vault is open to read only.
    ReadOnly,
}

/// A new scan starts afresh: the last one's parts, card and stream are gone, and its camera, if it
/// ran, is turned off before it is asked again.
fn begin(state: &mut State, ask: ScanFor, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let running = state.camera_on();
    let room = state.room;
    state.end();
    state.ask = Some(ask);
    // The sidebar's Scan stands in the pane where the last frame stood it and there is no camera
    // to choose between (`main`'s `pane_seen`).
    state.pane = room && ask == ScanFor::Home && cx.view.facts.cameras.len() <= 1;
    ask_camera(state, running, cx)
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
            Msg::Ask(ask) => begin(state, ask, cx),
            Msg::Held(ask, kind, code, beside) => {
                // The card stands where a picture would, and no camera is asked for it.
                let off = camera_off(state);
                state.end();
                state.ask = Some(ask);
                let around = around(kind, code.expose(), beside, cx);
                state
                    .part
                    .show_held(cx.compute, kind, code.expose(), around);
                off
            }
            Msg::Card(ticket, whole, beside) => {
                if state.carding.take(ticket) {
                    let around = around(whole.kind(), whole.bytes(), beside, cx);
                    state.part.show(cx.compute, whole, around);
                }
                Effects::none()
            }
            // The one way a card goes by a way over: its flow has the code, so the scan is done
            // with and nothing of what it read stays in the state.
            Msg::WayTaken(ticket) => {
                if !state.offering.take(ticket) {
                    return Effects::none();
                }
                let off = camera_off(state);
                state.end();
                off
            }
            // The card stands, to be tried again.
            Msg::WayRefused(ticket) => {
                let _ = state.offering.take(ticket);
                Effects::none()
            }
            Msg::Refused(ask, why) => {
                let fx = begin(state, ask, cx);
                state.part.refuse_loaded(why);
                fx
            }
            Msg::Say(line) if state.open() => {
                state.part.say(line);
                Effects::none()
            }
            Msg::Say(_) => Effects::none(),
            Msg::PaneLeft if state.in_pane() => pressed(state, Press::Cancel, cx),
            Msg::PaneLeft => Effects::none(),
            Msg::Read(kind, text) => {
                let off = camera_off(state);
                state.end();
                off.out(Out::Read(kind, text))
            }
            // An answer to an ask before the one the scan waits on is no word on this one's camera.
            Msg::Answered(ticket, answer) => {
                let live = state.asking.take(ticket);
                match answer {
                    Ok(stream) if live => {
                        state.stream = Some(stream);
                        Effects::none()
                    }
                    Err(why) if live => camera_lost(state, why),
                    // The camera that came on late runs for nobody here, unless the scan has asked
                    // for it again since: the order that ended the late ask turned that one off.
                    Ok(_) if !state.camera_on() => Effects::none().out(Out::Late),
                    Ok(_) | Err(_) => Effects::none(),
                }
            }
            Msg::Unstarted(why) => camera_gone(state, why),
            Msg::Ended { stream, why } => {
                if state.stream == Some(stream) {
                    camera_gone(state, why)
                } else {
                    Effects::none()
                }
            }
            // The newest frame is the picture; one of another stream, or after the scan ended or
            // a card took the picture's place, wipes as it drops.
            Msg::Frame { stream, frame } => {
                if state.open() && state.stream == Some(stream) {
                    state.take_frame(frame);
                }
                Effects::none()
            }
            Msg::Code { stream, code } => {
                let Some(ask) = state.ask.filter(|_| state.stream == Some(stream)) else {
                    return Effects::none();
                };
                code_read(state, ask, Input::Code(code), cx)
            }
            Msg::Pass { stream, seen } => {
                if state.open() && state.stream == Some(stream) {
                    let pass = faraday_scan_part::Msg::Pass {
                        read: seen.read,
                        whole: seen.whole,
                        // `as` saturates: a module wider than the field holds is the widest it
                        // says.
                        module_tenths: (seen.module_px * 10.0) as u16,
                    };
                    let _ = faraday_scan_part::update(&mut state.part, pass, cx);
                    state.take_seen(seen, cx.view.clock.now_ms);
                }
                Effects::none()
            }
            // A code coming on the screen takes every other secret off it first; the sheet
            // comes up after the hide, so the hide leaves a secret's own code on show.
            Msg::Show(show) => Effects::none().out(Out::Hide).then(Msg::Shown(show)),
            Msg::Shown(show) => match crate::QrView::open(cx, show) {
                Ok(view) => {
                    state.qr = Some(view);
                    Effects::none()
                }
                Err(e) => Effects::none().note(Said::Cannot(e.into())),
            },
            Msg::File(id) => {
                match outbox_file(&cx.view, id) {
                    // A signed message is no code while its key waits for its backup.
                    Some(f) if message_waits(f, &cx.view.facts.held_files) => {
                        Effects::none().note(Said::WaitsBackup)
                    }
                    Some(_) => {
                        let ticket = state.reading.begin();
                        Effects::none().change(ReadFile(id), (ticket, id), |(ticket, id), done| {
                            Msg::FileRead(ticket, id, done.ok())
                        })
                    }
                    None => Effects::none(),
                }
            }
            // A late answer, or a file that went, shows nothing.
            Msg::FileRead(ticket, id, got) => {
                if !state.reading.take(ticket) {
                    return Effects::none();
                }
                match (outbox_file(&cx.view, id), got) {
                    (Some(f), Some(bytes)) => {
                        Effects::none().then(Msg::Show(crate::QrShow::waiting(f, &bytes)))
                    }
                    _ => Effects::none(),
                }
            }
            Msg::Saved => Effects::none(),
            // The picture waits for the stick.
            Msg::Written(name, true) => {
                Effects::none().note(Said::Waits(name, cx.view.facts.medium))
            }
            Msg::Written(_, false) => Effects::none().note(Said::NotKept),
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

    /// A lock that stopped: the runtime turned the stream off as the lock began (R17), so a scan
    /// whose stream ran asks the camera again; one still starting has its answer held and given
    /// back by the runtime.
    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            Notice::LockStopped if state.open() && state.stream.is_some() => {
                ask_camera(state, false, cx)
            }
            // The camera was asked and has sent no frame for `NO_PICTURE_MS`: the picture's line
            // says so. A new wall second shows nothing else, so this is the one that asks to be
            // drawn.
            Notice::Facts(FactsChanged::Time) if state.goes_silent(cx.view.clock.now_ms) => {
                state.silent = true;
                Effects::none().shown()
            }
            // A code seen and not read for `POOR_PICTURE_MS`: the line says how to hold it, drawn
            // once even where no frame comes to draw it.
            Notice::Facts(FactsChanged::Time) if state.hint_due(cx.view.clock.now_ms) => {
                Effects::none().shown()
            }
            _ => Effects::none(),
        }
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        let Msg::Press(press) = msg else { return None };
        let facts = view.facts;
        match press {
            Press::Go(i) => {
                let card = state.part.card()?;
                let way = card.ways().get(*i)?;
                if let Way::AddTo(vault, _) = way
                    && view.vaults.open().read_only(*vault).is_some()
                {
                    return Some(Refusal::ReadOnly);
                }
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
            | Press::OwnCode
            | Press::Camera(_)
            | Press::Enlarge
            | Press::PutBack
            | Press::Room(_)
            | Press::Covered
            | Press::QrFormat(_)
            | Press::QrPart(_)
            | Press::QrSpeed(_)
            | Press::QrDone
            | Press::QrPng => None,
        }
    }
}

/// Whether the file is a signed message whose key waits for its backup.
pub(crate) fn message_waits(f: &FileView, held: &HeldFiles) -> bool {
    f.kind == FileKind::Message && held.holds(f.name.as_str())
}

/// The file of the Outbox with this handle.
fn outbox_file<'v>(view: &View<'v>, id: FileId) -> Option<&'v FileView> {
    view.session.outbox().iter().find(|f| f.id == id)
}

/// Costs, for a GPG file, a read of its certificate, and for a seed what [`key`] costs. What the card's ways over `code` depend on:
/// what the parent said (`beside`), the vault open or, with none, the first vault file held, and
/// whether a GPG key's restore opens from it (never in Practice, which restores none).
fn around(kind: Kind, code: &[u8], beside: Beside, cx: &Ctx<'_>) -> Around {
    let view = &cx.view;
    let open = view.vaults.current();
    let vault = match open {
        Some(id) => VaultWay::AddTo(id, named(view.vaults.name_of(id))),
        None => match faraday_present::vault_keys::locked(view)
            .1
            .into_iter()
            .next()
        {
            Some(locked) => VaultWay::Unlock(locked.file, named(Some(&locked.name))),
            None => VaultWay::Make,
        },
    };
    Around {
        vault,
        vault_open: open.is_some(),
        key: key(kind, code, cx),
        spends_from: beside.spends_from,
        same_spend: beside.same_spend,
        signs_messages: beside.signs_messages,
        // A seed check's own scans take a key line themselves (`asked`), so none is carded there.
        seed_check: false,
        gpg_restorable: kind == Kind::Gpg
            && !view.mode.practice
            && faraday_paperkey::RestoreFrom::read(code).is_ok(),
    }
}

/// Costs a PBKDF2 (a BIP-39 seed) or a codex32 parse, and a key derivation. The key a seed read
/// makes with no passphrase, by its fingerprint, as the seed sheet shows it (`main`'s
/// `read_key_fact`); `None` for any other kind.
fn key(kind: Kind, code: &[u8], cx: &Ctx<'_>) -> Option<Text> {
    let c = cx.compute;
    let fingerprint = if kind == Kind::Codex32Secret {
        let part = faraday_intake::codex32::read(core::str::from_utf8(code).ok()?.trim())?;
        let seed = faraday_keys::operations::codex32_seed(&[part]).ok()?;
        faraday_keys::identity::fingerprint_of_seed(c, &seed)?
    } else if kind.seed() {
        let words = faraday_intake::seed_in_code(c, code)?;
        faraday_keys::identity::fingerprint_of_words(c, &words, "").ok()?
    } else {
        return None;
    };
    Some(faraday_text::text!("{}", fingerprint))
}

/// A vault's name as a way over says it: its file's, without the extension.
fn named(name: Option<&Text>) -> Text {
    let name = name.map_or("", |n| n.as_str());
    Text::of(name.strip_suffix(".kdbx").unwrap_or(name))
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
        // Receive saves each whole file and goes on reading until Cancel.
        Some(Fed::Whole(whole)) if ask == ScanFor::Transfer => {
            Effects::none().out(Out::Received(whole))
        }
        Some(Fed::Whole(whole)) if loads_a_key(ask, whole.kind()) && cx.view.facts.stick_in() => {
            // A key does not load with a stick in, and the camera stays on to try again.
            drop(whole);
            state.part.refuse_stick();
            Effects::none()
        }
        Some(Fed::Whole(whole))
            if (matches!(
                ask,
                ScanFor::Home
                    | ScanFor::HomeForSlot
                    | ScanFor::CheckSeedQr { .. }
                    | ScanFor::GpgPublic
            ) || matches!(ask, ScanFor::SlotKey(_)) && whole.kind().secret())
                && !asked(ask, whole.kind()) =>
        {
            // So is a secret a key's slot does not take.
            // Home's Scan names a kind it has no destination for on its line, as Convert's
            // Check my copy names what is not its SeedQR's form and Restore a GPG key's Scan the
            // public key what is no GPG file, and the camera stays on for the
            // next code (`docs/SCANNING.md` §4.3).
            let kind = whole.kind();
            drop(whole);
            state.part.refuse_kind(kind);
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
                    let kind = whole.kind();
                    let off = camera_off(state);
                    state.end();
                    off.out(Out::Read(kind, text))
                }
                // A code that is no UTF-8 (a raw Krux code, a binary PSBT) goes up as its bytes.
                None if asked(ask, whole.kind()) => {
                    let (kind, bytes) = (whole.kind(), Bytes::new(whole.bytes().to_vec()));
                    let off = camera_off(state);
                    state.end();
                    off.out(Out::Code(kind, bytes))
                }
                _ => {
                    // The read card stands in place of the picture; the camera goes off.
                    let off = camera_off(state);
                    // A Paste asked for the picture is no answer to the card.
                    state.pasting.forget();
                    off.out(Out::Card(state.carding.begin(), whole))
                }
            }
        }
        Some(Fed::Waiting | Fed::Refused(_)) | None => Effects::none(),
    }
}
