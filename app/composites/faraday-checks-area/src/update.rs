use faraday_kernel::session::FileKind;
use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, Tool, View};

use crate::state::Menu;
use crate::{Checks, Msg, Out, Page, Press, State};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// Check a signed message with no message file and no sample.
    CopySigned,
}

impl Feature for Checks {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::start(carried, cx), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            // The seed checks' own messages are routed with the feature (its own ticket).
            Msg::SeedChecks(_) => todo!(),
            Msg::Press(press) => press_on(state, press),
        }
    }

    /// A page of the area was left: the menu is put away.
    fn notice(state: &mut State, notice: &Notice<'_>, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        if matches!(notice, Notice::Left) {
            state.set_menu(Menu::Shut);
        }
        Effects::none()
    }

    fn refuses(_state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Press(Press::Check(Tool::CheckMessage)) if copy_signed(view) => {
                Some(Refusal::CopySigned)
            }
            Msg::Press(Press::Check(_)) | Msg::Press(Press::Backup) => None,
            // A press of the menu after it was put away is dropped, not refused.
            Msg::Press(Press::Form(_) | Press::Other | Press::Cancel) => None,
            Msg::Press(Press::SeedChecks(_)) | Msg::SeedChecks(_) => None,
        }
    }
}

/// Check a signed message with no message file and no sample to paste: it has nothing to check.
fn copy_signed(view: &View<'_>) -> bool {
    !view
        .session
        .inbox()
        .iter()
        .any(|f| f.kind == FileKind::Message)
        && view.mode.samples.is_none()
}

/// What a press on the Check page or its menu does.
fn press_on(state: &mut State, press: Press) -> Effects<Msg, Out> {
    match press {
        Press::Check(Tool::SeedCheck) => Effects::none().out(Out::Open(Page::SeedCheck)),
        Press::Check(Tool::MultisigCheck) => Effects::none().out(Out::Open(Page::MultisigCheck)),
        Press::Check(tool) => Effects::none().out(Out::Go(tool)),
        Press::Backup => {
            state.set_menu(Menu::Up);
            Effects::none()
        }
        // The menu is shut: a press of it that comes late does nothing.
        Press::Other if state.menu() == Menu::Shut => Effects::none(),
        Press::Other => {
            state.set_menu(if state.menu() == Menu::Up {
                Menu::Other
            } else {
                Menu::Up
            });
            Effects::none()
        }
        Press::Form(_) | Press::Cancel if state.menu() == Menu::Shut => Effects::none(),
        Press::Form(form) => {
            state.set_menu(Menu::Shut);
            Effects::none().out(Out::Go(form.tool()))
        }
        Press::Cancel => {
            state.set_menu(Menu::Shut);
            Effects::none()
        }
        Press::SeedChecks(_) => todo!(),
    }
}
