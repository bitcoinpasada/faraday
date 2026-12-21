use faraday_kernel::session::FileKind;
use faraday_kernel::{
    Carried, Ctx, Effects, Feature, Message, Notice, Public, Route, Tool, View, route,
};

use crate::rows::Backup;
use crate::state::Menu;
use crate::state::built;
use crate::{Checks, Msg, Out, Page, Press, State};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// Check a signed message with no message file and no sample.
    CopySigned,
    /// The seed checks' own refusal.
    SeedChecks(<faraday_seed_checks::SeedChecks as Feature>::Refusal),
}

/// What a child that is built does; a child that is not built does nothing.
fn when<M: Message, O: Message>(built: bool, fx: impl FnOnce() -> Effects<M, O>) -> Effects<M, O> {
    if built { fx() } else { Effects::none() }
}

/// What the seed checks ask of the composite.
fn seed_out(out: faraday_seed_checks::Out) -> Route<Msg, Out> {
    use faraday_seed_checks::Out as S;
    match out {
        S::Open(page) => Route::Up(Out::Open(match page {
            faraday_seed_checks::Page::SeedCheck => Page::SeedCheck,
            faraday_seed_checks::Page::MultisigCheck => Page::MultisigCheck,
        })),
        S::Scan(scan) => Route::To(Msg::SeedAsked(scan)),
        S::Krux(from) => Route::Up(Out::Krux(from)),
        S::Files => Route::Up(Out::Files),
        S::Stick => Route::Up(Out::Visit),
        S::Leave(ending) => Route::Up(Out::Leave(ending)),
        S::OpenWallet(id) => Route::Up(Out::OpenWallet(id)),
        S::Code(of, text) => Route::Up(Out::Code(of, text)),
        S::TickKey { wallet, key } => Route::Up(Out::TickKey { wallet, key }),
        S::Sample(ask) => Route::Up(Out::Sample(ask)),
        S::Ticked {
            wallet,
            from,
            ticks,
        } => Route::Up(Out::Ticked {
            wallet,
            from,
            ticks,
        }),
    }
}

impl Feature for Checks {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::start(carried, cx), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::SeedChecks(m) => when(built::SEED_CHECKS, || {
                route::<faraday_seed_checks::SeedChecks>(&mut state.seed_checks, m, cx)
                    .lift(Msg::SeedChecks, seed_out)
            }),
            Msg::SeedAsked(scan) => when(built::SEED_CHECKS, || {
                state.seed_scan = true;
                Effects::none().out(Out::Scan(scan))
            }),
            // The answer goes to the seed checks, once; with none waiting it is dropped.
            Msg::Scanned(text) => scanned(state, faraday_seed_checks::Own::Scanned(text), cx),
            Msg::ScannedCode(code) => {
                scanned(state, faraday_seed_checks::Own::ScannedCode(code), cx)
            }
            Msg::SeedOpened(words) => {
                let own = faraday_kernel::FlowMsg::Own(faraday_seed_checks::Own::Opened(words));
                Self::update(state, Msg::SeedChecks(own), cx)
            }
            Msg::SeedPartOpened(part) => {
                let own = faraday_kernel::FlowMsg::Own(faraday_seed_checks::Own::OpenedPart(part));
                Self::update(state, Msg::SeedChecks(own), cx)
            }
            Msg::TypeWords => {
                if built::SEED_CHECKS && core::mem::take(&mut state.seed_scan) {
                    Self::update(
                        state,
                        Msg::SeedChecks(faraday_seed_checks::Msg::Own(
                            faraday_seed_checks::Own::TypeWords,
                        )),
                        cx,
                    )
                } else {
                    Effects::none()
                }
            }
            Msg::Press(press) => press_on(state, press, cx),
            // A page of the area was left: each built child hears it, and then a hide, the one
            // place what a page left showed comes off the screen; what it holds stays (03 A13).
            Msg::Left => {
                Self::notice(state, &Notice::Left, cx).and(Self::notice(state, &Notice::Hide, cx))
            }
        }
    }

    /// Every notice goes to each child that is built, in order (03 A21).
    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        if matches!(notice, Notice::Left) {
            state.seed_scan = false;
            state.set_menu(Menu::Shut);
        }
        when(built::SEED_CHECKS, || {
            <faraday_seed_checks::SeedChecks as Feature>::notice(&mut state.seed_checks, notice, cx)
                .lift(Msg::SeedChecks, seed_out)
        })
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::SeedChecks(m) if built::SEED_CHECKS => {
                faraday_seed_checks::SeedChecks::refuses(&state.seed_checks, m, view)
                    .map(Refusal::SeedChecks)
            }
            Msg::Press(Press::Check(Tool::CheckMessage)) if copy_signed(view) => {
                Some(Refusal::CopySigned)
            }
            Msg::SeedChecks(_)
            | Msg::SeedAsked(_)
            | Msg::Scanned(_)
            | Msg::ScannedCode(_)
            | Msg::SeedOpened(_)
            | Msg::SeedPartOpened(_)
            | Msg::TypeWords
            | Msg::Left => None,
            // A press of the menu after it was put away is dropped, not refused.
            Msg::Press(_) => None,
        }
    }
}

/// A scan's answer goes to the seed checks once, while the scan they asked is out.
fn scanned(state: &mut State, read: faraday_seed_checks::Own, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if !built::SEED_CHECKS || !core::mem::take(&mut state.seed_scan) {
        return Effects::none();
    }
    Checks::update(
        state,
        Msg::SeedChecks(faraday_seed_checks::Msg::Own(read)),
        cx,
    )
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
fn press_on(state: &mut State, press: Press, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match press {
        // The flow begins afresh; its own `Out::Open` shows the page (the words are typed on the
        // card, not on an on-screen keyboard: that is the seed checks' Open line).
        Press::Check(Tool::SeedCheck) => Effects::none().then(Msg::begin(false)),
        Press::Check(Tool::MultisigCheck) => Effects::none().then(Msg::begin(true)),
        Press::Check(tool) => Effects::none().out(Out::Go(tool)),
        // The session answers a press on its pane's rows with nothing (04 §12.4).
        Press::Session(_) => Effects::none(),
        Press::Backup => {
            state.set_menu(Menu::Up);
            Effects::none()
        }
        // The menu is shut: a press of it that comes late does nothing.
        Press::Ways(_) | Press::Cancel if state.menu() == Menu::Shut => Effects::none(),
        Press::Ways(faraday_ways_in::Press::OtherForms) => {
            state.set_menu(if state.menu() == Menu::Up {
                Menu::Other
            } else {
                Menu::Up
            });
            Effects::none()
        }
        Press::Ways(way) => match Backup::pressed(&way) {
            Some(form) => {
                state.set_menu(Menu::Shut);
                Effects::none().out(match form.form() {
                    Some(f) => Out::AddKey(f.code()),
                    None => Out::Go(form.tool()),
                })
            }
            None => Effects::none(),
        },
        Press::Cancel => {
            state.set_menu(Menu::Shut);
            Effects::none()
        }
        // A press of the seed checks' page is their message.
        Press::SeedChecks(p) => Checks::update(state, Msg::SeedChecks(p.into()), cx),
    }
}
