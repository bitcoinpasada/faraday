use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, View};
use faraday_port::Text;
use faraday_port::system::{Install as InstallAsk, RemoveBootEntry, Uninstall};
use faraday_strings::{EN, fill};

use crate::reason::reason_text;
use crate::state::Doing;
use crate::{Install, Msg, Out, Press, State};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// Something already runs on the computer.
    Busy,
}

impl Feature for Install {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (
            State {
                doing: None,
                asking: false,
                done: None,
                line: None,
            },
            Effects::none(),
        )
    }

    fn update(state: &mut State, msg: Msg, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Press(Press::Install) | Msg::Install => {
                state.doing = Some(Doing::Installing);
                state.done = None;
                state.line = None;
                Effects::none().ask(InstallAsk, (), |(), r| Msg::Installed(r))
            }
            Msg::Press(Press::Uninstall) => {
                state.asking = true;
                Effects::none()
            }
            Msg::Press(Press::Cancel) => {
                state.asking = false;
                Effects::none()
            }
            Msg::Press(Press::UninstallSure) => {
                state.asking = false;
                state.doing = Some(Doing::Uninstalling);
                state.line = None;
                Effects::none().ask(Uninstall, (), |(), r| Msg::Uninstalled(r))
            }
            Msg::RemoveEntry => {
                state.doing = Some(Doing::Removing);
                state.line = None;
                Effects::none().ask(RemoveBootEntry, (), |(), r| Msg::EntryRemoved(r))
            }
            Msg::Installed(r) => {
                state.doing = None;
                match r {
                    Ok(path) => state.done = Some(path),
                    Err(why) => state.line = Some(Text::of(&reason_text(&why))),
                }
                Effects::none()
            }
            Msg::Uninstalled(r) => {
                state.doing = None;
                state.done = None;
                state.line = match r {
                    Ok(u) => u
                        .boot_entry_kept
                        .map(|why| Text::of(&fill(EN.starter_entry_kept, &[&reason_text(&why)]))),
                    Err(why) => Some(Text::of(&reason_text(&why))),
                };
                Effects::none()
            }
            Msg::EntryRemoved(r) => {
                state.doing = None;
                state.line = r.err().map(|why| Text::of(&reason_text(&why)));
                Effects::none()
            }
        }
    }

    fn notice(_state: &mut State, _notice: &Notice<'_>, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        Effects::none()
    }

    /// One change to the computer at a time.
    fn refuses(state: &State, msg: &Msg, _view: &View<'_>) -> Option<Refusal> {
        let changes = matches!(
            msg,
            Msg::Install
                | Msg::RemoveEntry
                | Msg::Press(Press::Install | Press::Uninstall | Press::UninstallSure)
        );
        (changes && state.doing.is_some()).then_some(Refusal::Busy)
    }
}
