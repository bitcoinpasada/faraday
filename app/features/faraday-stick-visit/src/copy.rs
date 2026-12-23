//! Copy in: the ticked stick files are read into the Inbox. A picture's codes are read by the disk
//! process; SeedQR or secret codes in one come in only on the person's own tick.

use faraday_intake::seedqr_words;
use faraday_kernel::session::{Arrival, FileKind, PutInbox, RemoveFile};
use faraday_kernel::{Ctx, Effects, ScanFor};
use faraday_port::Failure;
use faraday_port::bytes::Bytes;
use faraday_port::storage::{Codes, Read, ReadCodes, StickId};
use faraday_scan_part::{Fed, Why as Refused};
use faraday_text::Text;

use crate::arrive::Fx;
use crate::msg::{Kept, Putting};
use crate::state::{Ask, Logged, Reading, Signing, State, TextAsk, Why};
use crate::{Msg, Out};

/// What a failure is, as the person is told.
pub(crate) fn why(failure: &Failure) -> Why {
    match failure {
        Failure::NoRoom => Why::NoRoom,
        Failure::ReadOnly => Why::ReadOnly,
        Failure::TooLarge => Why::TooLarge,
        Failure::Gone => Why::Gone,
        Failure::Unsupported
        | Failure::Unavailable
        | Failure::Busy
        | Failure::Silent
        | Failure::NotFat
        | Failure::Malformed
        | Failure::Empty
        | Failure::Declined
        | Failure::Adapter
        | Failure::LeftBehind(_)
        | Failure::Os(_) => Why::Other,
    }
}

fn is_picture(name: &str) -> bool {
    name.len() > 4 && name[name.len() - 4..].eq_ignore_ascii_case(".png")
}

/// The ticked files of `on`, the stick shown, are asked for, one by one, a picture for its codes. A
/// file of it already being read is not asked again: its answer is for this press too. Nothing is
/// asked where another stick is shown by now: the ticks are that one's.
pub(crate) fn copy(state: &mut State, on: &StickId, load: bool, cx: &Ctx<'_>) -> Fx {
    let Some(stick) = crate::ticks::shown(state, on, cx) else {
        return Effects::none();
    };
    state.ticket = state.ticket.wrapping_add(1);
    let mut fx = Effects::none();
    let names: Vec<Text> = state.inn.clone();
    for name in names {
        let Some((_, size)) = stick.files.iter().find(|(n, _)| *n == name) else {
            continue;
        };
        // A file that is not read is unticked, as it cannot come in.
        if crate::ticks::unread_why(stick, &name, *size).is_some() {
            state.inn.retain(|n| *n != name);
            continue;
        }
        let own = state.inn_own.contains(&name);
        let ask = Ask {
            ticket: state.ticket,
            stick: stick.id.clone(),
            name: name.clone(),
        };
        let asked = |r: &&mut Reading| r.ask.stick == ask.stick && r.ask.name == ask.name;
        if let Some(r) = state.reading.iter_mut().find(asked) {
            r.own |= own;
            r.load |= load;
            continue;
        }
        state.reading.push(Reading {
            ask: ask.clone(),
            own,
            load,
            unticked: false,
        });
        fx = if is_picture(&name) {
            fx.ask(
                ReadCodes {
                    stick: stick.id.clone(),
                    name,
                },
                ask,
                |ask, codes| Msg::Codes { ask, codes },
            )
        } else {
            fx.ask(
                Read {
                    stick: stick.id.clone(),
                    name,
                },
                ask,
                |ask, bytes| Msg::Read { ask, bytes },
            )
        };
    }
    fx
}

/// Import and load: the ticked files are copied, and the keys and wallets among them load once
/// the stick is pulled. One PSBT ticked alone is Import and sign: it loads nothing, and its
/// review opens once the Inbox holds it (`put_answer`); a visit from Add a key signs nothing.
pub(crate) fn copy_load(state: &mut State, on: &StickId, cx: &Ctx<'_>) -> Fx {
    let Some(stick) = crate::ticks::shown(state, on, cx) else {
        return Effects::none();
    };
    let sign = crate::ticks::sign_one(&state.inn)
        .filter(|_| !state.for_key)
        .map(|name| Signing {
            stick: stick.id.clone(),
            name: name.clone(),
            from: crate::arrive::identity(stick),
        });
    let fx = copy(state, on, sign.is_none(), cx);
    state.sign = sign;
    fx
}

/// The read this answer is for, which ends with it: none where it is not waited for (answered
/// already, or its stick went, whatever came in its place). The file's tick goes, on its own stick.
fn asked(state: &mut State, ask: &Ask, cx: &Ctx<'_>) -> Option<Reading> {
    let at = state.reading.iter().position(|r| r.ask == *ask)?;
    let shown = cx.view.facts.sticks.listed.get(state.shown);
    if shown.is_some_and(|s| s.id == ask.stick) {
        state.inn.retain(|n| *n != ask.name);
        state.inn_own.retain(|n| *n != ask.name);
    }
    Some(state.reading.remove(at))
}

/// The Inbox is asked to hold the file, as the session names it; its answer says what became of it.
fn put(read: &Reading, bytes: Bytes) -> Fx {
    put_as(read, read.ask.name.clone(), bytes, Putting::File)
}

/// The Inbox is asked to hold `bytes` under `name`, what the stick's file `read` gave as `from`.
fn put_as(read: &Reading, name: Text, bytes: Bytes, from: Putting) -> Fx {
    let size = bytes.expose().len() as u64;
    Effects::none().change(
        PutInbox {
            name,
            bytes,
            scanned: false,
        },
        (read.ask.clone(), read.own, read.load, size, from),
        |(ask, own, load, size, from), done| Msg::Put {
            ask,
            own,
            load,
            size,
            from,
            kept: done.ok().map(|a| Kept {
                file: a.file,
                name: a.name,
                new: a.how != Arrival::Already,
            }),
        },
    )
}

/// The Inbox's answer to a file put there. A file that reads as a secret and was not ticked by
/// the person is taken out again. The same file is marked the same as the stick's only under its
/// own name.
pub(crate) fn put_answer(
    state: &mut State,
    read: &Reading,
    size: u64,
    from: Putting,
    kept: Option<Kept>,
    cx: &Ctx<'_>,
) -> Fx {
    let (ask, own) = (&read.ask, read.own);
    let Some(kept) = kept else {
        state
            .log
            .push(Logged::NotRead(ask.name.clone(), Why::Other));
        return Effects::none();
    };
    let secret = cx
        .view
        .session
        .inbox()
        .iter()
        .any(|f| f.id == kept.file && f.secret);
    // A picture's codes said what it holds before it was put: one held as a secret only because
    // nothing can be said of it (no code, a part, text) came in as a file, and stays.
    if from == Putting::Picture {
        if kept.new && kept.name != ask.name {
            state
                .log
                .push(Logged::KeptAs(ask.name.clone(), kept.name.clone()));
        }
        if kept.name == ask.name {
            state.same.alike(&ask.stick, &ask.name, size, kept.file);
        }
        return Effects::none();
    }
    // A copy leaves the file on the stick: one the Inbox reads as a secret joins the stick's
    // notice, whether it stays in the Inbox or is taken out again.
    if secret {
        crate::left::on(state, cx, &ask.stick, &ask.name);
    }
    if from != Putting::File {
        return read_from_picture(state, read, secret, from, &kept, cx);
    }
    if !own && kept.new && secret {
        state.log.push(Logged::NotCopied(ask.name.clone()));
        return Effects::none().change(RemoveFile(kept.file), (), |(), _done| Msg::Marked);
    }
    // The Inbox held a different file of the name: this one is kept beside it, and said so.
    if kept.new && kept.name != ask.name {
        state
            .log
            .push(Logged::KeptAs(ask.name.clone(), kept.name.clone()));
    }
    if kept.name == ask.name {
        state.same.alike(&ask.stick, &ask.name, size, kept.file);
    }
    // A file Import and load copied loads at the pull, whatever name the Inbox kept it under; a
    // secret only on the person's own tick, as for a new file, though the Inbox already held it.
    if read.load && (own || !secret) && !state.load_after.contains(&kept.file) {
        state.load_after.push(kept.file);
    }
    // Import and sign: the one PSBT it copied, of the stick it was pressed on, is in, and the
    // Inbox reads it as one: its review opens on it, once.
    let psbt = cx
        .view
        .session
        .inbox()
        .iter()
        .any(|f| f.id == kept.file && f.kind == FileKind::Psbt);
    let this = |s: &mut Signing| psbt && s.stick == ask.stick && s.name == ask.name;
    if let Some(sign) = state.sign.take_if(this) {
        return Effects::none().out(Out::Sign(kept.file, sign.from));
    }
    Effects::none()
}

/// The Inbox's answer to what a picture's codes held, put in Files: it is said with the name the Inbox gave it, and loads at the pull where it is a SeedQR's words
/// (whichever button copied it, as `main` loaded it) or what Import and load copied.
fn read_from_picture(
    state: &mut State,
    read: &Reading,
    secret: bool,
    from: Putting,
    kept: &Kept,
    cx: &Ctx<'_>,
) -> Fx {
    let ask = &read.ask;
    let load = match from {
        Putting::Words => {
            state
                .log
                .push(Logged::SeedQr(ask.name.clone(), kept.name.clone()));
            true
        }
        Putting::Read => {
            state
                .log
                .push(Logged::ReadInto(ask.name.clone(), kept.name.clone()));
            (read.own || !secret) && read.load
        }
        Putting::File | Putting::Picture => false,
    };
    if !load {
        return Effects::none();
    }
    // With the stick already out nothing waits for a pull: it loads as soon as keys may.
    if state.seen.is_empty() && !state.attached {
        if !state.load_waits.contains(&kept.file) {
            state.load_waits.push(kept.file);
        }
        return crate::arrive::load_waiting(state, cx);
    }
    if !state.load_after.contains(&kept.file) {
        state.load_after.push(kept.file);
    }
    Effects::none()
}

/// A file's bytes, or why not. An answer no longer waited for is dropped, and so is that of a file
/// the person has unticked since.
pub(crate) fn read(
    state: &mut State,
    ask: &Ask,
    bytes: Result<Bytes, Failure>,
    cx: &Ctx<'_>,
) -> Fx {
    let Some(read) = asked(state, ask, cx).filter(|r| !r.unticked) else {
        return Effects::none();
    };
    match bytes {
        // A vault read: the vault owner keeps the stick its bytes are on (`main`'s `vault-from`).
        Ok(bytes) if faraday_codec::vault_file::is_vault_file(bytes.expose()) => {
            let sha = faraday_crypto::sha256_whole(cx.compute, bytes.expose());
            crate::on_stick::told(&ask.stick, sha, cx).and(put(&read, bytes))
        }
        Ok(bytes) => put(&read, bytes),
        Err(failure) => {
            state
                .log
                .push(Logged::NotRead(ask.name.clone(), why(&failure)));
            Effects::none()
        }
    }
}

/// A picture's bytes and its codes, read as the camera reads them (`main`'s `qr_read`): a SeedQR
/// comes in as its words, to load when the stick is pulled; any other code goes through the
/// visit's own scan, where a transfer in parts may span several pictures, and what comes whole is
/// put in Files named after the picture. The picture itself comes in too, as it came. A picture
/// whose codes hold a secret comes in only on the person's own tick: another is dropped, with all
/// its codes made, left listed. One the person has unticked since is dropped whatever it holds.
pub(crate) fn codes(
    state: &mut State,
    ask: &Ask,
    codes: Result<Codes, Failure>,
    cx: &Ctx<'_>,
) -> Fx {
    let Some(of) = asked(state, ask, cx) else {
        return Effects::none();
    };
    let own = of.own;
    let read = match codes {
        Ok(read) => read,
        Err(failure) => {
            if !of.unticked {
                state
                    .log
                    .push(Logged::NotRead(ask.name.clone(), why(&failure)));
            }
            return Effects::none();
        }
    };
    let seed = read.codes.iter().any(|p| {
        let payload = p.expose();
        !faraday_intake::is_compact_text(payload) && seedqr_words(payload).is_some()
    });
    // A picture of a seed's code stays on the stick, copied or not: the stick's notice names it.
    if seed {
        crate::left::on(state, cx, &ask.stick, &ask.name);
    }
    if seed && !own {
        state.log.push(Logged::NotCopied(ask.name.clone()));
        return Effects::none();
    }
    if of.unticked {
        return Effects::none();
    }
    if read.codes.is_empty() {
        state.log.push(Logged::NoCode(ask.name.clone()));
        return put_as(&of, ask.name.clone(), read.picture, Putting::Picture);
    }
    let stem = stem(&ask.name);
    let mut made: Vec<(Text, Bytes, Putting)> = Vec::new();
    let mut secret = false;
    let mut asked = false;
    for code in &read.codes {
        let payload = code.expose();
        // 16 or 32 bytes of text that read as a seed too: loaded only on the person's word, the
        // picture being a file until then.
        if faraday_intake::is_compact_text(payload) {
            state.asks.push(TextAsk {
                of: ask.clone(),
                code: Bytes::new(payload.clone()),
            });
            asked = true;
            continue;
        }
        if let Some(words) = seedqr_words(payload) {
            let name = Text::fill("{}-words.txt", &[stem]);
            made.push((name, Bytes::new(words.as_bytes().to_vec()), Putting::Words));
            continue;
        }
        let in_parts = state.pictures.in_parts();
        match state.pictures.feed(cx.compute, ScanFor::Any, payload) {
            Fed::Whole(whole) => {
                secret |= whole.kind().secret();
                let name = Text::fill("{}.{}", &[stem, whole.ext()]);
                made.push((name, Bytes::new(whole.bytes().to_vec()), Putting::Read));
                // A transfer in parts that has just come together ends the reading: what
                // follows is another.
                if in_parts {
                    break;
                }
            }
            // A secret the scan names and does not file: the picture holds it.
            Fed::Refused(Refused::Secret(_) | Refused::HoldsSecret) => secret = true,
            Fed::Waiting | Fed::Refused(_) => {}
        }
    }
    let note = state.pictures.note().cloned();
    // A code read whole leaves nothing in the scan; a transfer in parts stays for the next
    // picture.
    if !state.pictures.in_parts() {
        state.pictures = faraday_scan_part::State::new();
    }
    // As for a seed's: it stays on the stick, copied or not.
    if secret {
        crate::left::on(state, cx, &ask.stick, &ask.name);
    }
    if secret && !own {
        state.log.push(Logged::NotCopied(ask.name.clone()));
        state.asks.retain(|a| a.of != *ask);
        return Effects::none();
    }
    if made.is_empty() && !asked {
        state.log.push(Logged::Unread(ask.name.clone(), note));
    }
    let mut fx = Effects::none();
    for (name, bytes, from) in made {
        fx = fx.and(put_as(&of, name, bytes, from));
    }
    let name = ask.name.clone();
    fx.and(put_as(&of, name, read.picture, Putting::Picture))
}

/// The answer to the first code waiting (`main`'s `text_seed_answer`): Load puts its words in
/// Files, to load when the stick is pulled, or now with none in; Leave loads nothing, and the
/// picture stays the file it came in as.
pub(crate) fn text_answer(state: &mut State, load: bool) -> Fx {
    if state.asks.is_empty() {
        return Effects::none();
    }
    let TextAsk { of, code } = state.asks.remove(0);
    match seedqr_words(code.expose()).filter(|_| load) {
        Some(words) => {
            let name = Text::fill("{}-words.txt", &[stem(&of.name)]);
            let bytes = Bytes::new(words.as_bytes().to_vec());
            // The person's own word.
            let read = Reading {
                ask: of,
                own: true,
                load: true,
                unticked: false,
            };
            put_as(&read, name, bytes, Putting::Words)
        }
        None => {
            state.log.push(Logged::Left(of.name));
            Effects::none()
        }
    }
}

/// A file's name before its extension.
fn stem(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(s, _)| s)
}
