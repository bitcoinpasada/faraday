//! A file in Faraday and on the stick shown, the same file (`same`): the disk process hashes the
//! stick's file, and Faraday compares it with its own copy.

use faraday_kernel::session::{FileView, TakeFile};
use faraday_kernel::{Ctx, Effects};
use faraday_port::storage::{Hash, Sha256};

use crate::Msg;
use crate::arrive::{Fx, holds_secret, is_settings};
use crate::state::{Ask, Send, State, Then};

/// The files Faraday holds, both boxes, by name.
fn held<'a>(cx: &'a Ctx<'_>) -> impl Iterator<Item = (&'a FileView, bool)> {
    let session = cx.view.session;
    session
        .outbox()
        .iter()
        .map(|f| (f, false))
        .chain(session.inbox().iter().map(|f| (f, true)))
}

/// Asks the disk process to hash each file of the stick shown that Faraday holds a file of the
/// same name for, once. Nothing is asked while a secret is held, or before the boot stick's first
/// look has settled.
pub(crate) fn ask(state: &mut State, cx: &Ctx<'_>) -> Fx {
    // Files the import has not listed yet are not read (F130).
    let first_look = !state.looked
        && cx
            .view
            .facts
            .sticks
            .listed
            .iter()
            .any(|s| s.boot && s.files.iter().any(|(n, _)| !is_settings(n)));
    if holds_secret(cx) || first_look {
        return Effects::none();
    }
    let Some(stick) = cx.view.facts.sticks.listed.get(state.shown) else {
        return Effects::none();
    };
    let mut fx = Effects::none();
    for (name, size) in &stick.files {
        let known = state
            .same
            .find(&stick.id, name)
            .is_some_and(|m| m.size == *size);
        let has = held(cx).any(|(f, _)| f.name.eq_ignore_ascii_case(name));
        if is_settings(name) || known || !has || !state.same.ask(&stick.id, name, *size) {
            continue;
        }
        fx = fx.ask(
            Hash {
                stick: stick.id.clone(),
                name: name.clone(),
            },
            Ask {
                ticket: state.same_ticket,
                stick: stick.id.clone(),
                name: name.clone(),
            },
            |ask, answer| Msg::Hashed {
                ask,
                sha: answer.ok(),
            },
        );
    }
    fx
}

/// The disk process hashed `name` on a stick: if a file of Faraday's has the same bytes, the two
/// are marked the same. A failed read is asked again at the next listing; an answer for a file
/// not asked is dropped.
pub(crate) fn hashed(state: &mut State, ask: &Ask, sha: Option<Sha256>, cx: &Ctx<'_>) -> Fx {
    if ask.ticket != state.same_ticket {
        return Effects::none();
    }
    let Some(size) = state.same.asked_size(&ask.stick, &ask.name) else {
        return Effects::none();
    };
    let Some(sha) = sha else {
        state.same.unask(&ask.stick, &ask.name);
        return Effects::none();
    };
    let mut fx = Effects::none();
    for (file, inbox) in held(cx).filter(|(f, _)| f.name.eq_ignore_ascii_case(&ask.name)) {
        let send = Send {
            ask: Ask {
                ticket: state.same_ticket,
                stick: ask.stick.clone(),
                name: ask.name.clone(),
            },
            id: file.id,
            inbox,
            then: Then::Compare { sha, size },
        };
        fx = fx.change(TakeFile(file.id), send, |send, done| Msg::Took {
            send,
            bytes: done.ok(),
        });
    }
    fx
}
