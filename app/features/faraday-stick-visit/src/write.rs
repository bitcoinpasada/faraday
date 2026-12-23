//! Write out: the ticked Outbox files and Inbox copies go to the stick. Each file's bytes are taken
//! from the session, hashed, written whole in one ask and, once written, an Outbox file leaves the
//! Outbox by `MarkWritten` (the session refuses unless its bytes are those written).

use faraday_kernel::session::{FileKind, FileView, MarkWritten, TakeFile};
use faraday_kernel::{Ctx, Effects, FileId};
use faraday_port::bytes::Bytes;
use faraday_port::storage::{OnTaken, Sha256, StickId, StickInfo, Write, Written};
use faraday_text::Text;

use crate::arrive::{Fx, SETTINGS_FILE, identity};
use crate::copy::why;
use crate::names::free_name;
use crate::state::{
    Answer, Ask, Logged, NameTaken, PlanTo, Send, Sending, Sent, Sheet, State, Taken, Then, Why,
};
use crate::wait::WriteWait;
use crate::{Msg, Out, Wrote};

/// The first line of a settings file, by which the disk process writes it over the settings
/// file (`faraday-files`' `write_file`): the settings owner's `HEADER` begins with it.
const SETTINGS_HEADER: &str = "faraday-settings ";

/// The stick shown, when one is.
fn shown<'a>(state: &State, cx: &'a Ctx<'_>) -> Option<&'a StickInfo> {
    cx.view.facts.sticks.listed.get(state.shown)
}

/// The stick `id`, while it is in.
fn listed<'a>(id: &StickId, cx: &'a Ctx<'_>) -> Option<&'a StickInfo> {
    cx.view.facts.sticks.listed.iter().find(|s| s.id == *id)
}

/// A file of this name in the box, as FAT compares names.
fn file<'a>(cx: &'a Ctx<'_>, name: &str, inbox: bool) -> Option<&'a FileView> {
    let list = if inbox {
        cx.view.session.inbox()
    } else {
        cx.view.session.outbox()
    };
    list.iter()
        .find(|f| faraday_fat::same_name(f.name.as_str(), name))
}

/// The files the visit's Write sends: each chosen Outbox file, then each chosen Inbox file, with
/// whether it came from the Inbox. A take-away's `scope` (`State::scope`) limits it to its own
/// names and no Inbox file. A file already on its way to the stick `to` is not sent again: its
/// second copy would go beside the first.
fn files<'a>(state: &State, to: &StickId, cx: &'a Ctx<'_>) -> Vec<(&'a FileView, bool)> {
    let scope = state.scope.as_deref();
    let on_its_way =
        |f: &FileView| (state.sending.iter()).any(|s| s.id == f.id && s.ask.stick == *to);
    let out = cx
        .view
        .session
        .outbox()
        .iter()
        .filter(|f| state.out.contains(&f.name))
        .filter(|f| scope.is_none_or(|s| s.contains(&f.name)))
        // Nor is a signed message written while its key waits for its backup.
        .filter(|f| !crate::ticks::message_held(&cx.view, f))
        .map(|f| (f, false));
    let inbox = cx
        .view
        .session
        .inbox()
        .iter()
        .filter(|_| scope.is_none())
        .filter(|f| state.from_inbox.contains(&f.name))
        .map(|f| (f, true));
    out.chain(inbox).filter(|(f, _)| !on_its_way(f)).collect()
}

/// The files the write would write whose names are taken on `stick`, each with the name Keep both
/// writes it under. A vault is not listed: the disk process asks about its name.
fn taken_rows(state: &State, stick: &StickInfo, cx: &Ctx<'_>) -> Vec<Taken> {
    let mut names: Vec<Text> = stick.files.iter().map(|(n, _)| n.clone()).collect();
    let mut rows = Vec::new();
    for (f, _) in files(state, &stick.id, cx) {
        let on = stick
            .files
            .iter()
            .any(|(n, _)| faraday_fat::same_name(n, &f.name));
        if !on || f.kind == FileKind::Vault {
            continue;
        }
        let keep_as = free_name(&names, &f.name);
        names.push(keep_as.clone());
        rows.push(Taken {
            name: f.name.clone(),
            keep_as,
        });
    }
    rows
}

/// The visit's Write to the stick `to`: the sheet first when a file's name is taken and the choice decides what
/// becomes of it; otherwise written at once. A process that is not clean asks to lock first, as
/// the disk process would refuse the write.
pub(crate) fn ask(state: &mut State, to: &StickId, cx: &Ctx<'_>, scope: Option<Vec<Text>>) -> Fx {
    if !cx.view.facts.clean {
        state.expect.clear();
        state.sheet = Some(Sheet::WriteOut);
        return Effects::none();
    }
    let Some(stick) = listed(to, cx) else {
        state.expect.clear();
        return Effects::none();
    };
    state.scope = scope;
    let rows = taken_rows(state, stick, cx);
    if rows.is_empty() {
        return send(state, to, cx, false);
    }
    state.taken = rows;
    state.taken_on = Some(to.clone());
    state.sheet = Some(Sheet::Taken);
    Effects::none()
}

/// The Already on the stick sheet goes unanswered, and the write it asked about is given up.
pub(crate) fn close_taken(state: &mut State) {
    if state.sheet == Some(Sheet::Taken) {
        state.sheet = None;
    }
    state.taken.clear();
    state.taken_on = None;
    give_up(state);
}

/// Replace or Keep both, with the sheet that asks, on the stick it asks about and no other,
/// whichever is shown: a second press on its last frame has nothing left to answer, nor has one
/// drawn for the sheet of another stick.
pub(crate) fn answer_taken(state: &mut State, to: &StickId, cx: &Ctx<'_>, replace: bool) -> Fx {
    if state.sheet != Some(Sheet::Taken) || state.taken_on.as_ref() != Some(to) {
        return Effects::none();
    }
    state.sheet = None;
    send(state, to, cx, replace)
}

/// Sends every chosen file to the stick `to`: its bytes are asked of the session first. Nothing is
/// sent where that stick is not in.
fn send(state: &mut State, to: &StickId, cx: &Ctx<'_>, replace: bool) -> Fx {
    state.taken_on = None;
    if !cx.view.facts.clean {
        state.taken.clear();
        state.scope = None;
        state.expect.clear();
        state.sheet = Some(Sheet::WriteOut);
        return Effects::none();
    }
    if state.sheet == Some(Sheet::Taken) {
        state.sheet = None;
    }
    let taken: Vec<Text> = std::mem::take(&mut state.taken)
        .into_iter()
        .map(|t| t.name)
        .collect();
    let expect = std::mem::take(&mut state.expect);
    let Some(stick) = listed(to, cx) else {
        state.scope = None;
        return Effects::none();
    };
    let id = stick.id.clone();
    state.log.clear();
    state.wrote.clear();
    state.write_ticket = state.write_ticket.wrapping_add(1);
    state.write_by_flow = state.scope.is_some();
    let mut fx = Effects::none();
    for (f, inbox) in files(state, to, cx) {
        let vault = f.kind == FileKind::Vault;
        // A vault goes over the same vault on the stick only from the Outbox: a copy from Files
        // that the session did not write could be older than what the stick holds.
        let over = if vault {
            !inbox
        } else {
            replace && taken.contains(&f.name)
        };
        fx = fx.and(take(Send {
            ask: Ask {
                ticket: state.write_ticket,
                stick: id.clone(),
                name: f.name.clone(),
            },
            id: f.id,
            inbox,
            then: Then::Write {
                replace: over,
                vault,
                expect: expect.iter().find(|(n, _)| *n == f.name).map(|(_, h)| *h),
            },
        }));
    }
    // The settings file, where its row stands and is ticked, and never by a take-away's write:
    // its text is the parent's to give (the settings owner holds it).
    state.settings_write = None;
    if state.scope.is_none() && state.settings_for(&cx.view, Some(stick)) {
        state.settings_write = Some(Ask {
            ticket: state.write_ticket,
            stick: id.clone(),
            name: Text::of(SETTINGS_FILE),
        });
        fx = fx.out(Out::Settings);
    }
    state.scope = None;
    fx
}

/// The settings file's text, given for the last Write, which asked for it: written whole over the
/// settings file of the stick that Write was for, once. Nothing is written for text no Write
/// waits for (none asked, or the one that asked is answered or followed by another), for a stick
/// no longer listed, from a process that is not clean, or for text that is not a settings file
/// (the disk process writes the settings over the settings only for its own first line).
pub(crate) fn settings_text(state: &mut State, text: &str, cx: &Ctx<'_>) -> Fx {
    let last = state.write_ticket;
    let Some(ask) = state.settings_write.take_if(|a| a.ticket == last) else {
        return Effects::none();
    };
    if listed(&ask.stick, cx).is_none()
        || !cx.view.facts.clean
        || !text.starts_with(SETTINGS_HEADER)
    {
        state.log.push(Logged::Given(ask.name));
        return Effects::none();
    }
    let bytes = Bytes::new(text.as_bytes().to_vec());
    let sha = Sha256(faraday_crypto::sha256_whole(cx.compute, bytes.expose()));
    Effects::none().ask(
        Write {
            stick: ask.stick.clone(),
            name: ask.name.clone(),
            bytes,
            copies: Vec::new(),
            replace: true,
            renamed: false,
            on_taken: OnTaken::Beside,
        },
        (ask, sha),
        |(ask, sha), answer| Msg::SettingsWritten {
            ask,
            sha,
            how: match answer {
                Ok(Written::Wrote { wrote_as }) => Wrote::As(wrote_as),
                Ok(Written::NameTaken { on_stick, sha }) => Wrote::Taken { on_stick, sha },
                Err(failure) => Wrote::Failed(why(&failure)),
            },
        },
    )
}

/// The settings file's write answered, whichever Write followed it: a row of the write's receipt
/// and a line of its log, and the row unticked once written.
pub(crate) fn settings_written(
    state: &mut State,
    ask: &Ask,
    sha: &Sha256,
    how: Wrote,
    cx: &Ctx<'_>,
) -> Fx {
    match how {
        Wrote::As(wrote_as) => {
            crate::receipt::add(state, ask, Some(*sha), (false, None), cx);
            state.settings = None;
            state.log.push(Logged::Wrote {
                name: ask.name.clone(),
                wrote_as,
            });
            // The boot stick now holds the settings as they are: the owner stops offering the
            // file's row. A file on any other stick says nothing of the boot stick's.
            if listed(&ask.stick, cx).is_some_and(|s| s.boot) {
                return Effects::none().out(Out::SettingsWritten);
            }
        }
        // The disk process writes the settings over the settings; a name taken is no write.
        Wrote::Taken { .. } => {
            crate::receipt::add(state, ask, Some(*sha), (false, Some(Why::Other)), cx);
            state
                .log
                .push(Logged::NotWritten(ask.name.clone(), Why::Other));
        }
        Wrote::Failed(why) => {
            crate::receipt::add(state, ask, Some(*sha), (false, Some(why)), cx);
            state.log.push(Logged::NotWritten(ask.name.clone(), why));
        }
    }
    Effects::none()
}

/// Asks the session for the bytes of one file.
pub(crate) fn take(send: Send) -> Fx {
    let id = send.id;
    Effects::none().change(TakeFile(id), send, |send, done| Msg::Took {
        send,
        bytes: done.ok(),
    })
}

/// The bytes of a file this feature asked for. An answer of another write is dropped.
pub(crate) fn took(state: &mut State, send: Send, bytes: Option<Bytes>, cx: &Ctx<'_>) -> Fx {
    let Some(bytes) = bytes else {
        // A hash of the plan cannot come: nothing is kept, and a spend's lock goes on.
        return if matches!(send.then, Then::Plan) && send.ask.ticket == state.plan_ticket {
            plan_over(state, None)
        } else {
            Effects::none()
        };
    };
    let sha = Sha256(faraday_crypto::sha256_whole(cx.compute, bytes.expose()));
    let ask = &send.ask;
    match send.then {
        Then::Compare { sha: theirs, size } => {
            if ask.ticket == state.same_ticket
                && bytes.expose().len() as u64 == size
                && sha == theirs
            {
                state.same.alike(&ask.stick, &ask.name, size, send.id);
            }
            Effects::none()
        }
        Then::Write {
            replace,
            vault,
            expect,
        } => {
            // A kept write's file is written only when its name and its SHA-256 both match.
            if ask.ticket != state.write_ticket || expect.is_some_and(|kept| sha.0 != kept) {
                return Effects::none();
            }
            // A vault from Files goes over the same vault only when this session has it.
            let replace = replace || (vault && send.inbox && this_sessions(state, cx, &sha));
            let on_taken = if vault { OnTaken::Ask } else { OnTaken::Beside };
            go(state, cx, &send, bytes, sha, replace, on_taken)
        }
        Then::Plan => planned(state, &send, sha, cx),
        Then::Again { sent, on_taken } => {
            // A copy from Files goes over a vault on the stick only when this session has it
            // (it may be older). The bytes must still be those the first send had.
            if sha != sent {
                state.log.push(Logged::Given(ask.name.clone()));
                return Effects::none();
            }
            let on_taken = match on_taken {
                Answer::Over(over) => OnTaken::Over(over),
                Answer::Beside => OnTaken::Beside,
            };
            let replace = !send.inbox || this_sessions(state, cx, &sha);
            go(state, cx, &send, bytes, sha, replace, on_taken)
        }
    }
}

/// Whether a vault file of Files, whose bytes hash to `sha`, is one this session unlocked or
/// wrote: the vault owner has seen its hash as a copy of an open vault, or the last write of the
/// visit put these bytes on a stick (a take-away's write does not count). A copy that is neither
/// could be older than what a stick holds (`main`'s `vault_is_this_sessions`).
fn this_sessions(state: &State, cx: &Ctx<'_>, sha: &Sha256) -> bool {
    cx.view.vaults.made_or_unlocked(&sha.0)
        || state.receipt.as_ref().is_some_and(|r| {
            !r.by_flow
                && r.files
                    .iter()
                    .any(|f| f.sha.as_ref() == Some(sha) && f.failed.is_none())
        })
}

/// The write itself: whole bytes, one ask.
fn go(
    state: &mut State,
    cx: &Ctx<'_>,
    send: &Send,
    bytes: Bytes,
    sha: Sha256,
    replace: bool,
    on_taken: OnTaken,
) -> Fx {
    let ask = &send.ask;
    // The vault's own line goes with the write, so that the disk process takes a copy of the
    // same vault on the stick for it and refuses one that is not this session's (`main`'s
    // `vault_copies`, sent with every write).
    let vault = faraday_codec::vault_file::is_vault_file(bytes.expose());
    let copies = if vault {
        cx.view
            .vaults
            .vault_copies(&sha.0)
            .into_iter()
            .map(Sha256)
            .collect()
    } else {
        Vec::new()
    };
    let held = if send.inbox {
        cx.view.session.inbox()
    } else {
        cx.view.session.outbox()
    };
    let file = held.iter().find(|f| f.id == send.id);
    state.sending.push(Sending {
        ask: ask.clone(),
        id: send.id,
        by_flow: state.write_by_flow,
        inbox: send.inbox,
        sha,
        size: bytes.expose().len() as u64,
        vault,
        // One no longer listed is not known to be none.
        secret: file.is_none_or(|f| f.secret),
    });
    Effects::none().ask(
        Write {
            stick: ask.stick.clone(),
            name: ask.name.clone(),
            bytes,
            copies,
            replace,
            renamed: !send.inbox && state.renamed.contains(&ask.name),
            on_taken,
        },
        Sent {
            ask: ask.clone(),
            file: send.id,
        },
        |sent, answer| Msg::Wrote {
            sent,
            how: match answer {
                Ok(Written::Wrote { wrote_as }) => Wrote::As(wrote_as),
                Ok(Written::NameTaken { on_stick, sha }) => Wrote::Taken { on_stick, sha },
                Err(failure) => Wrote::Failed(why(&failure)),
            },
        },
    )
}

/// A write's answer, whichever Write sent the file: what is on the stick is there. One for a file
/// that is not on its way is dropped.
pub(crate) fn wrote(state: &mut State, sent: &Sent, how: Wrote, cx: &Ctx<'_>) -> Fx {
    let ask = &sent.ask;
    let Some(at) = state
        .sending
        .iter()
        .position(|s| s.ask == *ask && s.id == sent.file)
    else {
        return Effects::none();
    };
    let flight = state.sending.remove(at);
    match how {
        Wrote::As(wrote_as) => {
            crate::receipt::add(state, ask, flight.kept_sha(), (flight.by_flow, None), cx);
            // A secret written is left on the stick, named by the name the stick keeps it under;
            // a file that is none, written over a secret's name, takes that secret's place.
            if flight.secret {
                crate::left::on(state, cx, &ask.stick, &wrote_as);
            } else {
                crate::left::gone(state, &ask.stick, &wrote_as);
            }
            // A vault written: the vault owner keeps the stick its bytes are on.
            let told = if flight.vault {
                crate::on_stick::told(&ask.stick, flight.sha.0, cx)
            } else {
                Effects::none()
            }
            .out(Out::Wrote(ask.stick.clone(), wrote_as.clone()));
            // Written and read back: the same file in both places, under the name the stick
            // keeps it by (a Keep both's other name is another file).
            if faraday_fat::same_name(&wrote_as, &ask.name) {
                state
                    .same
                    .written(&ask.stick, &wrote_as, flight.size, flight.id);
            }
            state.wrote.push((ask.stick.clone(), wrote_as.clone()));
            // One write carries a rename, to the stick written: another keeps its own name.
            if !flight.inbox {
                state.renamed.retain(|n| *n != ask.name);
            }
            state.log.push(Logged::Wrote {
                name: ask.name.clone(),
                wrote_as,
            });
            if flight.inbox {
                // A copy from the Inbox stays there, for the next stick.
                state.from_inbox.retain(|n| *n != ask.name);
                told
            } else {
                state.out.retain(|n| *n != ask.name);
                told.change(
                    MarkWritten {
                        file: flight.id,
                        sha: flight.sha,
                    },
                    (),
                    |(), _done| Msg::Marked,
                )
            }
        }
        // Its stick went before the answer: there is nothing to ask about.
        Wrote::Taken { .. } if listed(&ask.stick, cx).is_none() => {
            state.log.push(Logged::Given(ask.name.clone()));
            Effects::none()
        }
        Wrote::Taken { on_stick, sha } => {
            // What the sheet says of the file is said only where the session has seen both the
            // bytes sent and the file as copies of two different vaults.
            let vaults = &cx.view.vaults;
            let other = match (
                vaults.vault_of_copy(&flight.sha.0),
                sha.as_ref().and_then(|s| vaults.vault_of_copy(&s.0)),
            ) {
                (Some((ours, _)), Some((theirs, name))) if ours != theirs => Some(name),
                _ => None,
            };
            state.names.push_back(NameTaken {
                stick: ask.stick.clone(),
                name: ask.name.clone(),
                on_stick,
                sha,
                sent: Some(flight.sha),
                id: flight.id,
                inbox: flight.inbox,
                beside: Text::new(),
                other,
            });
            refresh(state, cx);
            state.sheet = Some(Sheet::NameTaken);
            Effects::none()
        }
        Wrote::Failed(why) => {
            crate::receipt::add(
                state,
                ask,
                flight.kept_sha(),
                (flight.by_flow, Some(why)),
                cx,
            );
            state.log.push(Logged::NotWritten(ask.name.clone(), why));
            Effects::none()
        }
    }
}

/// The free names of the queue worked out again: beside what each stick lists and what this write
/// wrote there.
fn refresh(state: &mut State, cx: &Ctx<'_>) {
    for t in &mut state.names {
        let mut taken: Vec<Text> = listed(&t.stick, cx)
            .map(|s| s.files.iter().map(|(n, _)| n.clone()).collect())
            .unwrap_or_default();
        let here = state.wrote.iter().filter(|(on, _)| *on == t.stick);
        taken.extend(here.map(|(_, name)| name.clone()));
        t.beside = free_name(&taken, &t.name);
    }
}

/// The first name-taken entry answered with Save beside, or with Overwrite (held) where `over`:
/// the write is sent again, the bytes as the first send had them (their SHA-256 is checked when
/// they come). Overwrite is only with the SHA-256 of the file on the stick, else Beside. A press
/// drawn for another entry than the first, by its stick and its file, answers nothing.
pub(crate) fn answer_name(
    state: &mut State,
    (stick, file): (&StickId, FileId),
    over: bool,
    cx: &Ctx<'_>,
) -> Fx {
    let first = state.names.front();
    if !first.is_some_and(|t| t.stick == *stick && t.id == file) {
        return Effects::none();
    }
    if !cx.view.facts.clean {
        // Every entry is given up as Cancel gives it up.
        for t in std::mem::take(&mut state.names) {
            state.log.push(Logged::Given(t.name));
        }
        state.sheet = Some(Sheet::WriteOut);
        return Effects::none();
    }
    let Some(t) = state.names.pop_front() else {
        return Effects::none();
    };
    let on_taken = match (over, t.sha) {
        (true, Some(sha)) => Answer::Over(sha),
        _ => Answer::Beside,
    };
    let mut fx = Effects::none();
    // The file that was sent is found again by its handle in the box it came from; one that is
    // gone or changed is a cancel.
    let held = if t.inbox {
        cx.view.session.inbox()
    } else {
        cx.view.session.outbox()
    }
    .iter()
    .any(|f| f.id == t.id);
    match t.sent.filter(|_| held) {
        Some(sent) => {
            fx = fx.and(take(Send {
                ask: Ask {
                    ticket: state.write_ticket,
                    stick: t.stick.clone(),
                    name: t.name.clone(),
                },
                id: t.id,
                inbox: t.inbox,
                then: Then::Again { sent, on_taken },
            }));
        }
        None => state.log.push(Logged::Given(t.name.clone())),
    }
    next_name(state, cx);
    fx
}

/// Cancel on the name-taken sheet: nothing is written; the file stays For the stick.
pub(crate) fn cancel_name(state: &mut State, cx: &Ctx<'_>) {
    match state.names.pop_front() {
        Some(t) => state.log.push(Logged::Given(t.name)),
        None => state.sheet = None,
    }
    next_name(state, cx);
}

/// The next entry of the queue is shown, or the sheet closes.
fn next_name(state: &mut State, cx: &Ctx<'_>) {
    if state.names.is_empty() {
        if state.sheet == Some(Sheet::NameTaken) {
            state.sheet = None;
        }
    } else {
        refresh(state, cx);
        state.sheet = Some(Sheet::NameTaken);
    }
}

/// Entries for a stick no longer attached are cancelled: what is said of them.
pub(crate) fn pulled(state: &mut State, is_in: impl Fn(&StickId) -> bool) -> Vec<Logged> {
    let (kept, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut state.names)
        .into_iter()
        .partition(|t| is_in(&t.stick));
    state.names = kept.into();
    if state.names.is_empty() && state.sheet == Some(Sheet::NameTaken) {
        state.sheet = None;
    }
    gone.into_iter().map(|t| Logged::Given(t.name)).collect()
}

/// "Lock and write" was pressed before the lock: the files For the stick are written to the stick
/// that came, and read back. Not clean: given up. A stick named and not in keeps the wait. A file
/// is sent only when it is still in the Outbox and no secret; its bytes' hash is checked when they
/// come, and a name taken on the stick asks on the Already on the stick sheet as any write does.
pub(crate) fn write_waiting(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let Some(wait) = state.write_waiting.take() else {
        return Effects::none();
    };
    if !cx.view.facts.clean || wait.names.len() != wait.hashes.len() {
        // Given up: the Lock sheet asks first.
        return Effects::none();
    }
    // The stick it named, wherever it is among those in; no other is written by itself, and none
    // named writes nothing.
    let Some(named) = &wait.stick else {
        return Effects::none();
    };
    let sticks = &cx.view.facts.sticks.listed;
    let Some(at) = sticks.iter().position(|s| identity(s) == *named) else {
        state.write_waiting = Some(wait);
        return Effects::none();
    };
    let kept: Vec<(Text, [u8; 32])> = wait
        .names
        .into_iter()
        .zip(wait.hashes)
        .filter(|(name, _)| file(cx, name, false).is_some_and(|f| !f.secret))
        .collect();
    if kept.is_empty() {
        return Effects::none();
    }
    // Shown only now that it has a file to write: with none, the page stays as it is.
    if at != state.shown {
        crate::ticks::show(state, cx, at);
    }
    let names: Vec<Text> = kept.iter().map(|(n, _)| n.clone()).collect();
    state.out = names.clone();
    state.from_inbox.clear();
    state.expect = kept;
    state.signed_end = wait.spend;
    ask(state, &sticks[at].id, cx, Some(names))
}

/// The take-away's Write to the stick shown (its page names none), with the names its flow offers now: those that wait in the Outbox are
/// ticked and written, and only these. A process that is not clean locks first, and the lock
/// keeps exactly these names (each with its hash) for the write that follows; with no stick shown
/// nothing waits.
pub(crate) fn take_write(state: &mut State, offered: &[Text], cx: &Ctx<'_>) -> Fx {
    // The take-away's rows are ticked by being its rows: a process that is not clean takes no
    // stick at its arrival, so no default tick was made for files put since.
    let chosen: Vec<&Text> = offered
        .iter()
        .filter(|n| file(cx, n, false).is_some())
        .collect();
    for n in &chosen {
        if !state.out.contains(*n) {
            state.out.push((*n).clone());
        }
    }
    // A held signed message does not wait through a lock either, and the take-away says why.
    let waits = chosen
        .iter()
        .any(|n| file(cx, n, false).is_some_and(|f| crate::ticks::message_held(&cx.view, f)));
    let names: Vec<Text> = chosen
        .into_iter()
        .filter(|n| file(cx, n, false).is_some_and(|f| !crate::ticks::message_held(&cx.view, f)))
        .cloned()
        .collect();
    if names.is_empty() {
        return if waits {
            Effects::none().note(crate::Refusal::MessageHeld)
        } else {
            Effects::none()
        };
    }
    if cx.view.facts.clean {
        let to = shown(state, cx).map(|s| s.id.clone());
        return to.map_or_else(Effects::none, |to| ask(state, &to, cx, Some(names)));
    }
    state.expect.clear();
    drop_wait(state);
    state.sheet = Some(Sheet::WriteOut);
    let Some(stick) = shown(state, cx) else {
        return Effects::none();
    };
    let to = PlanTo {
        stick: identity(stick),
        label: stick.label.clone(),
        spend: false,
    };
    plan(state, to, names, cx)
}

/// Finish's Lock and write (`main`'s `primary` and `spend_write_plan`): the spend's results still
/// in the Outbox wait for the stick that is in, else for the one the PSBT came from, and the lock
/// is asked once their hashes are kept; in a clean process too, for the write is the next one's.
/// With neither stick nothing is written by itself, and the lock is asked.
pub(crate) fn lock_write(
    state: &mut State,
    names: &[Text],
    from: Option<Text>,
    cx: &Ctx<'_>,
) -> Fx {
    give_up(state);
    let to = match shown(state, cx) {
        Some(stick) => PlanTo {
            stick: identity(stick),
            label: stick.label.clone(),
            spend: true,
        },
        None => match from {
            Some(stick) => PlanTo {
                stick,
                label: Text::new(),
                spend: true,
            },
            None => return Effects::none().out(Out::Lock),
        },
    };
    plan(state, to, names.to_vec(), cx)
}

/// Asks the hash of each file named that still waits in the Outbox, for the write to `to`. A
/// secret never waits through a lock: the next process would not write it.
fn plan(state: &mut State, to: PlanTo, names: Vec<Text>, cx: &Ctx<'_>) -> Fx {
    let files: Vec<(Text, FileId)> = names
        .into_iter()
        .filter_map(|n| {
            let f = file(cx, &n, false).filter(|f| !f.secret)?;
            Some((n, f.id))
        })
        .collect();
    state.plan_names = files.iter().map(|(n, _)| n.clone()).collect();
    state.plan_to = Some(to);
    if files.is_empty() {
        return plan_over(state, None);
    }
    let mut fx = Effects::none();
    for (name, id) in files {
        fx = fx.and(take(Send {
            ask: Ask {
                ticket: state.plan_ticket,
                // The stick is `plan_to`'s, which may not be in.
                stick: StickId(Text::new()),
                name,
            },
            id,
            inbox: false,
            then: Then::Plan,
        }));
    }
    fx
}

/// One file's hash for the "Lock and write" being planned; with every file's, the wait is kept
/// for the lock. An answer of another plan is dropped.
fn planned(state: &mut State, send: &Send, sha: Sha256, cx: &Ctx<'_>) -> Fx {
    let ask = &send.ask;
    if ask.ticket != state.plan_ticket
        || !state.plan_names.contains(&ask.name)
        || state.plan.iter().any(|(n, _)| *n == ask.name)
    {
        return Effects::none();
    }
    state.plan.push((ask.name.clone(), sha.0));
    if state.plan.len() < state.plan_names.len() {
        return Effects::none();
    }
    let hashes: Option<Vec<[u8; 32]>> = state
        .plan_names
        .iter()
        .map(|n| state.plan.iter().find(|(m, _)| m == n).map(|(_, h)| *h))
        .collect();
    let listed = &cx.view.facts.sticks.listed;
    let wait = state
        .plan_to
        .as_ref()
        // A take-away's write is for the stick it was pressed over, still in.
        .filter(|to| to.spend || listed.iter().any(|s| identity(s) == to.stick))
        .zip(hashes)
        .and_then(|(to, hashes)| {
            WriteWait {
                stick: Some(to.stick.clone()),
                label: to.label.clone(),
                spend: to.spend,
                names: state.plan_names.clone(),
                hashes,
            }
            .sound()
        });
    plan_over(state, wait)
}

/// The plan is over, its write kept for the lock or none: a spend's then asks the lock.
fn plan_over(state: &mut State, wait: Option<WriteWait>) -> Fx {
    let spend = state.plan_to.take().is_some_and(|to| to.spend);
    drop_wait(state);
    state.lock_to_write = wait;
    if spend {
        Effects::none().out(Out::Lock)
    } else {
        Effects::none()
    }
}

/// The write kept for a lock is dropped, and so are the hashes asked for it.
pub(crate) fn drop_wait(state: &mut State) {
    state.lock_to_write = None;
    state.plan_to = None;
    state.plan.clear();
    state.plan_ticket = state.plan_ticket.wrapping_add(1);
}

/// What a press that gives up the write waiting for a lock drops: the kept names, the hashes asked
/// for them (a late answer carries the old batch) and the Already on the stick sheet's hold on
/// the files.
pub(crate) fn give_up(state: &mut State) {
    drop_wait(state);
    state.scope = None;
    state.expect.clear();
}
