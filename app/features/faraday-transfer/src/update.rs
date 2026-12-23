use faraday_crypto::Zeroizing;
use faraday_kernel::session::FileKind;
use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Plain, Public, Then, View};
use faraday_port::ask::Clipboard;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_port::host::{Open, Openable, Read, Save};
use faraday_qr::envelope::MAX_FILE;
use faraday_scan_part::{Receive, Whole};
use faraday_secrets::Exposure;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::state::{HOLD, NotSent, base_name};
use crate::{Msg, Out, Press, State, Transfer};

/// Why a message is refused before `update` sees it.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// This computer opens no folder for the app.
    NoOpen,
    /// The text is empty, or its check refuses it: it is not shown as a code.
    NotShown,
}

impl Feature for Transfer {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Field(m) => field(state, m, cx),
            // The keyboard's paste is the Paste button's.
            Msg::Typed(typed) if typed.key == Key::Paste => paste(state, cx),
            Msg::Typed(typed) => field(state, faraday_text_field::Msg::Key(typed.key), cx),
            Msg::Press(Press::Clear) => {
                state.paste_ends();
                field(state, faraday_text_field::Msg::Clear, cx)
            }
            Msg::Press(Press::Show) => Effects::none().out(Out::ShowText(Text::of(
                state.text().secret().as_str().trim(),
            ))),
            Msg::Press(Press::OpenFolder) => {
                Effects::none().ask(Open(Openable::Downloads), (), |(), r| {
                    Msg::Opened(r.is_ok())
                })
            }
            Msg::Press(Press::Paste) => paste(state, cx),
            // A clipboard that gave nothing, and an answer not waited for, change nothing.
            Msg::Pasted(ticket, answer) => match answer {
                Ok(text) if state.pasted(ticket) && !text.as_str().is_empty() => {
                    let text = SecretText::of(head(text.as_str(), HOLD));
                    field(state, faraday_text_field::Msg::Fill(text), cx)
                }
                _ => Effects::none(),
            },
            Msg::Press(Press::Send(i)) => pick(state, i, cx),
            Msg::Press(Press::Receive) => {
                state.receive_begins();
                Effects::none().out(Out::Receive)
            }
            Msg::Dropped(path, size) => begin(state, path, size),
            Msg::Read(path, answer) => read(state, path, answer, cx),
            Msg::Received(whole) => received(state, whole, cx),
            Msg::Saved(of, result) => Effects::none().out(Out::Said(state.saved_as(of, result))),
            Msg::Held => match state.take_held() {
                Some(held) => {
                    let (name, data) = held.into_file();
                    save(state, name, data, true)
                }
                None => Effects::none(),
            },
            Msg::Declined => {
                drop(state.take_held());
                Effects::none()
            }
            // The field's presses reach `update` as the field's own messages (`From<Press>`).
            Msg::Press(Press::Field(_) | Press::Typing(_)) | Msg::Opened(_) => Effects::none(),
        }
    }

    /// Leaving Transfer drops a paste and a file not answered yet, and wipes a received secret not
    /// saved; the text is kept until a lock (A13).
    fn notice(state: &mut State, notice: &Notice<'_>, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            Notice::Left => {
                state.left();
                Effects::none()
            }
            Notice::Hide | Notice::Shared(_) | Notice::Facts(_) | Notice::LockStopped => {
                Effects::none()
            }
        }
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Press(Press::OpenFolder) if !view.facts.abilities.opens => Some(Refusal::NoOpen),
            Msg::Press(Press::Show) if !state.sendable() => Some(Refusal::NotShown),
            _ => None,
        }
    }
}

/// Paste: the clipboard is asked for, where the computer gives the app one.
fn paste(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if !cx.view.facts.abilities.clipboard {
        return Effects::none();
    }
    let ticket = state.paste_begins();
    Effects::none().ask(Clipboard, ticket, Msg::Pasted)
}

/// The start of `text`, at most `most` bytes of it: a longer paste is seen to be too long, as what
/// the field holds is over what Send text shows.
fn head(text: &str, most: usize) -> &str {
    let mut cut = text.len().min(most);
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    text.get(..cut).unwrap_or_default()
}

/// File `i` of the Downloads list is read to be shown as codes.
fn pick(state: &mut State, i: usize, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(downloads) = cx.view.facts.downloads.as_ref() else {
        return Effects::none();
    };
    let Some((name, size)) = downloads.files.get(i) else {
        return Effects::none();
    };
    let mut path = Text::of(downloads.dir.trim_end_matches('/'));
    path.push_str("/");
    path.push_str(name.as_str());
    begin(state, path, *size)
}

/// The file at `path`, `size` bytes long, is read once the computer has it; one over what the
/// envelope carries, or an empty one, is refused unread.
fn begin(state: &mut State, path: Text, size: u64) -> Effects<Msg, Out> {
    if size > MAX_FILE as u64 {
        state.not_sent(NotSent::Larger);
        return Effects::none();
    }
    if size == 0 {
        state.not_sent(NotSent::Empty(Text::of(base_name(path.as_str()))));
        return Effects::none();
    }
    state.read_begins(path.clone());
    Effects::none().ask(Read { path: path.clone() }, path, Msg::Read)
}

/// Costs a classification of the file and the codes' encoding. The computer's answer to the read:
/// a file not asked for is dropped, and one too long, or that did not read, says so; else it is
/// shown as the codes of what it is.
fn read(
    state: &mut State,
    path: Text,
    answer: Result<Bytes, faraday_port::Failure>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    if !state.read_answers(&path) {
        return Effects::none();
    }
    let name = Text::of(base_name(path.as_str()));
    let bytes = match answer {
        Ok(bytes) => bytes,
        Err(why) => {
            state.not_sent(NotSent::Unread(name, why));
            return Effects::none();
        }
    };
    if bytes.expose().len() > MAX_FILE {
        state.not_sent(NotSent::Larger);
        return Effects::none();
    }
    let kind = faraday_scan_part::classify(cx.compute, name.as_str(), bytes.expose());
    let secret = holds_secret(cx, name.as_str(), bytes.expose(), kind);
    let source = crate::send::source(&name, bytes.expose(), kind);
    Effects::none().out(Out::Show {
        name,
        source,
        secret,
    })
}

/// Costs a classification of each other reading of the bytes and, for bytes of no kind a reader
/// names, a search of the plain text among them. Whether a file of `kind` holds a secret, in any
/// text form (`docs/SECURITY-MODEL.md`, "What counts as secret text").
fn holds_secret(cx: &Ctx<'_>, name: &str, bytes: &[u8], kind: FileKind) -> bool {
    faraday_secrets::exposure(kind) == Exposure::Secret
        || faraday_secrets::reads_otherwise_as_secret(cx.compute, name, bytes)
        || kind == FileKind::Other && faraday_secrets::plain_among_holds_secret(cx.compute, bytes)
}

/// Costs a SHA-256 of the file, a classification and what [`holds_secret`] costs. One whole file Receive's scan read: one the
/// camera read again is said again and not saved twice; a secret waits for its hold (F129);
/// any other goes to the computer to save in Downloads.
fn received(state: &mut State, whole: Whole, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    // The question on the screen is about one file; the code is still before the camera after it.
    if state.holding() {
        return Effects::none();
    }
    let flagged = whole.secret();
    let (named, ext, data) = whole.into_file();
    // A finished transaction is kept as text.
    let ext = if ext == "txn" { "txt" } else { ext };
    let digest = {
        let mut whole = Zeroizing::new(Vec::new());
        whole.extend_from_slice(named.as_ref().map_or(&[][..], |n| n.as_bytes()));
        whole.push(0);
        whole.extend_from_slice(ext.as_bytes());
        whole.push(0);
        whole.extend_from_slice(&data);
        faraday_crypto::sha256_whole(cx.compute, &whole)
    };
    if state.took_before(digest) {
        // Already taken: the line says so again.
        return match state.said().cloned() {
            Some(line) => Effects::none().out(Out::Said(line)),
            None => Effects::none(),
        };
    }
    let name = match named {
        Some(n) => n,
        None => {
            let n = state.next_received();
            faraday_text::text!("received-{n}.{ext}")
        }
    };
    let kind = faraday_scan_part::classify(cx.compute, name.as_str(), &data);
    let secret = flagged || holds_secret(cx, name.as_str(), &data, kind);
    let data = Bytes::new(data.to_vec());
    if secret {
        let on = cx
            .view
            .facts
            .downloads
            .as_ref()
            .map_or_else(Text::new, |d| d.dir.clone());
        state.hold(name.clone(), data);
        return Effects::none().out(Out::Hold(Plain {
            name,
            on,
            keep: Text::new(),
            then: Then::Transfer,
        }));
    }
    save(state, name, data, false)
}

/// File `name` to the computer, to save in Downloads; `secret` when it holds one.
fn save(state: &mut State, name: Text, data: Bytes, secret: bool) -> Effects<Msg, Out> {
    let of = state.taken(secret);
    let line = state.says(Receive::Saving(name.clone()));
    Effects::none()
        .out(Out::Said(line))
        .ask(Save { name, bytes: data }, of, Msg::Saved)
}

/// Costs the text check. A message for the field: the part takes it; where it can change the
/// text (a key, Clear, a fill), the text's check is worked out again.
fn field(state: &mut State, m: faraday_text_field::Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let retext = matches!(
        m,
        faraday_text_field::Msg::Key(_)
            | faraday_text_field::Msg::Clear
            | faraday_text_field::Msg::Fill(_)
    );
    let _ = faraday_text_field::update(state.text_mut(), m, cx);
    if retext {
        state.changed(cx.compute);
    }
    Effects::none()
}
