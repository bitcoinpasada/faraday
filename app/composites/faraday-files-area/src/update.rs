use faraday_kernel::session::FileView;
use faraday_kernel::shared::session::{RemoveFile, RenameFile};
use faraday_kernel::shared::{Changed, session};
use faraday_kernel::{
    Carried, Ctx, Effects, Feature, FileId, Notice, Public, Ticket, Underway, View,
};
use faraday_port::event::Key;
use faraday_strings::EN;
use faraday_text::Text;

use crate::names;
use crate::rename;
use crate::state::Renaming;
use crate::{Files, FilesPress, Msg, Out, State};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// The file the press is for is not held any more, or is not one of the kind the press is
    /// for (a press drawn before the file left; Rename of a file that is not waiting for the
    /// stick): `main`'s menu refused when the file at the place was another.
    Gone,
    /// The session did not remove the file, and why in words.
    NotRemoved(Text),
}

/// The file `id` of the Inbox or the Outbox, whichever holds it.
pub(crate) fn held<'a>(view: &View<'a>, id: FileId) -> Option<(bool, &'a FileView)> {
    let out = view.session.outbox().iter().find(|f| f.id == id);
    out.map(|f| (true, f))
        .or_else(|| view.session.inbox().iter().find(|f| f.id == id).map(|f| (false, f)))
}

impl Feature for Files {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::start(carried, cx), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            // The children are stubs: nothing reaches their `todo!()`; the ticket that builds
            // one routes its messages here.
            Msg::BootImport(_) | Msg::StickVisit(_) | Msg::Zeroing(_) => Effects::none(),
            Msg::Press(press) => Self::update(state, Msg::from(press), cx),
            Msg::File(press) => file(state, press, cx),
            Msg::Key(key) => typed(state, key, cx),
            Msg::Renamed(ticket, answer) => renamed(state, ticket, answer),
            Msg::Removed(Ok(())) => Effects::none(),
            Msg::Removed(Err(why)) => Effects::none().note(Refusal::NotRemoved(why)),
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            // Another page is shown or a lock is under way: nothing of the popups stays, and a
            // rename answered later is dropped.
            Notice::Left => state.menus.close(),
            Notice::Hide | Notice::LockStopped => {}
            Notice::Shared(Changed::Session(session::Changed::FileGone(id))) => {
                if state.menus.is_for(*id) {
                    state.menus.close();
                }
            }
            Notice::Shared(
                Changed::Session(
                    session::Changed::KeyCame(_)
                    | session::Changed::KeyGone(_)
                    | session::Changed::WalletCame(_)
                    | session::Changed::WalletGone(_)
                    | session::Changed::FileCame(_)
                    | session::Changed::HeldReleased(_)
                    | session::Changed::Network(_),
                )
                | Changed::Vaults(_)
                | Changed::Settings(_),
            )
            | Notice::Facts(_) => {}
        }
        Effects::none()
    }

    fn refuses(_state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Press(crate::Press::Files(press)) | Msg::File(press) => match press {
                FilesPress::Menu(id) | FilesPress::Details(id) | FilesPress::Remove(id) => {
                    held(view, *id).is_none().then_some(Refusal::Gone)
                }
                // Only a file waiting for the stick has Rename in its menu.
                FilesPress::Rename(id) => {
                    (!held(view, *id).is_some_and(|(out, _)| out)).then_some(Refusal::Gone)
                }
                FilesPress::Close | FilesPress::Field | FilesPress::RenameGo => None,
            },
            Msg::BootImport(_)
            | Msg::StickVisit(_)
            | Msg::Zeroing(_)
            | Msg::Press(_)
            | Msg::Key(_)
            | Msg::Renamed(..)
            | Msg::Removed(_) => None,
        }
    }
}

/// A press on the Files page.
fn file(state: &mut State, press: FilesPress, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let menus = &mut state.menus;
    match press {
        FilesPress::Menu(id) => {
            menus.close();
            menus.menu = Some(id);
        }
        FilesPress::Close => menus.close(),
        FilesPress::Rename(id) => {
            let Some((true, file)) = held(&cx.view, id) else {
                return Effects::none();
            };
            let (stem, ext) = names::split(file.name.as_str());
            let (stem, ext) = (Text::of(stem), Text::of(ext));
            menus.close();
            menus.rename = Some(Renaming {
                file: id,
                stem,
                ext,
                refused: None,
                underway: Underway,
            });
        }
        FilesPress::Field => {}
        FilesPress::RenameGo => return rename_go(state, cx),
        FilesPress::Details(id) => {
            menus.close();
            menus.details = Some(id);
        }
        FilesPress::Remove(id) => {
            menus.close();
            return Effects::none().change(
                RemoveFile(id),
                0u8,
                |_, done| {
                    Msg::Removed(done.map_err(|r| {
                        r.file_text()
                            .unwrap_or_else(|| Text::of(EN.wallet_no_such_file))
                    }))
                },
            );
        }
    }
    Effects::none()
}

/// The popup's Rename: the name checked, then asked of the session under a new ticket. A name
/// that is not used, or is the file's own, does nothing and the popup stays.
fn rename_go(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(r) = state.menus.rename.as_ref() else {
        return Effects::none();
    };
    let file = r.file;
    let Ok(Some(to)) = rename::check(r, cx.view.session.outbox()) else {
        return Effects::none();
    };
    let ticket = state.menus.waiting.begin();
    Effects::none().change(
        RenameFile { file, name: to },
        ticket,
        |ticket, done| {
            Msg::Renamed(
                ticket,
                done.map_err(|r| {
                    r.file_text()
                        .unwrap_or_else(|| Text::of(EN.wallet_no_such_file))
                }),
            )
        },
    )
}

/// The session's answer to a rename: only the one the popup asked last is taken.
fn renamed(state: &mut State, ticket: Ticket, answer: Result<(), Text>) -> Effects<Msg, Out> {
    if !state.menus.waiting.take(ticket) {
        return Effects::none();
    }
    match answer {
        Ok(()) => state.menus.rename = None,
        Err(words) => {
            if let Some(r) = state.menus.rename.as_mut() {
                r.refused = Some(words);
            }
        }
    }
    Effects::none()
}

/// A key while the Rename popup is up: its characters go into the name, Enter renames, Escape
/// closes. With no popup, a key is none of this page's.
fn typed(state: &mut State, key: Key, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if state.menus.rename.is_none() {
        return Effects::none();
    }
    match key {
        Key::Enter => return rename_go(state, cx),
        Key::Escape => state.menus.close(),
        Key::Char(c) => edit(state, |s| s.push(c)),
        Key::Backspace => edit(state, |s| {
            s.pop();
        }),
        Key::Delete
        | Key::Up
        | Key::Down
        | Key::Left
        | Key::Right
        | Key::Tab
        | Key::BackTab
        | Key::Home
        | Key::End
        | Key::PageUp
        | Key::PageDown
        | Key::SelectAll
        | Key::Paste => {}
    }
    Effects::none()
}

/// Changes the typed name; the session's words for the last try go with it.
fn edit(state: &mut State, f: impl FnOnce(&mut Text)) {
    let Some(r) = state.menus.rename.as_mut() else {
        return;
    };
    f(&mut r.stem);
    r.refused = None;
}
