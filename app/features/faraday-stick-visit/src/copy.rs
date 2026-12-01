//! Copy in: the ticked stick files are read into the Inbox. A picture's codes are read by the disk
//! process; SeedQR or secret codes in one come in only on the person's own tick.

use faraday_codec::classify::is_compact_seedqr;
use faraday_intake::seedqr_words;
use faraday_kernel::{Ctx, Effects};
use faraday_port::Failure;
use faraday_port::bytes::Bytes;
use faraday_port::storage::{Codes, Read, ReadCodes};
use faraday_text::Text;

use crate::arrive::Fx;
use crate::state::{Ask, Logged, State, Why};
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

/// The ticked files of the stick shown are asked for, one by one, a picture for its codes. Only
/// the files not already being read.
pub(crate) fn copy(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let Some(stick) = cx.view.facts.sticks.listed.get(state.shown) else {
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
        if state.reading.contains(&name) {
            continue;
        }
        state.reading.push(name.clone());
        let ask = Ask {
            ticket: state.ticket,
            stick: stick.id.clone(),
            name: name.clone(),
        };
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

/// Whether this answer is for the batch asked last and a file still being read; the name's wait
/// ends with it.
fn asked(state: &mut State, ask: &Ask) -> bool {
    if ask.ticket != state.ticket || !state.reading.contains(&ask.name) {
        return false;
    }
    state.reading.retain(|n| *n != ask.name);
    true
}

/// A file's bytes, or why not. A stick no longer listed, or another batch, is dropped.
pub(crate) fn read(
    state: &mut State,
    ask: &Ask,
    bytes: Result<Bytes, Failure>,
    cx: &Ctx<'_>,
) -> Fx {
    if !asked(state, ask)
        || !cx
            .view
            .facts
            .sticks
            .listed
            .iter()
            .any(|s| s.id == ask.stick)
    {
        return Effects::none();
    }
    let own = state.inn_own.contains(&ask.name);
    state.inn.retain(|n| *n != ask.name);
    state.inn_own.retain(|n| *n != ask.name);
    match bytes {
        Ok(bytes) => {
            state
                .same
                .put(&ask.stick, &ask.name, bytes.expose().len() as u64, false);
            Effects::none().out(Out::Copied {
                name: ask.name.clone(),
                bytes,
                own,
            })
        }
        Err(failure) => {
            state
                .log
                .push(Logged::NotRead(ask.name.clone(), why(&failure)));
            Effects::none()
        }
    }
}

/// A picture's bytes and its codes. A picture holding a SeedQR comes in only on the person's own
/// tick: another is dropped, left listed.
pub(crate) fn codes(
    state: &mut State,
    ask: &Ask,
    codes: Result<Codes, Failure>,
    cx: &Ctx<'_>,
) -> Fx {
    if !asked(state, ask)
        || !cx
            .view
            .facts
            .sticks
            .listed
            .iter()
            .any(|s| s.id == ask.stick)
    {
        return Effects::none();
    }
    let own = state.inn_own.contains(&ask.name);
    state.inn.retain(|n| *n != ask.name);
    state.inn_own.retain(|n| *n != ask.name);
    match codes {
        Ok(read) => {
            let secret = read.codes.iter().any(|p| {
                let payload = p.expose();
                let compact_text =
                    is_compact_seedqr(payload) && core::str::from_utf8(payload).is_ok();
                !compact_text && seedqr_words(payload).is_some()
            });
            if secret && !own {
                state.log.push(Logged::NotCopied(ask.name.clone()));
                return Effects::none();
            }
            Effects::none().out(Out::Copied {
                name: ask.name.clone(),
                bytes: read.picture,
                own,
            })
        }
        Err(failure) => {
            state
                .log
                .push(Logged::NotRead(ask.name.clone(), why(&failure)));
            Effects::none()
        }
    }
}
