use faraday_kernel::{
    AtLock, Carried, CodeOf, Ctx, Effects, End, Feature, FlowMsg, FrameSheet, Notice, Public,
    Route, ScanFor, StepFlow, Then, Top, View, route,
};
use faraday_make_stick::{MakeStick, Making, Own, Step};

use crate::{Msg, Out, Page, Press, Starter, State, Tool};

/// Why a message is refused before `update` sees it: a child's own refusal.
#[derive(Public)]
pub enum Refusal {
    /// Home's refusal.
    Home(<faraday_starter_home::StarterHome as Feature>::Refusal),
    /// Install's refusal.
    Install(<faraday_install::Install as Feature>::Refusal),
    /// Start's refusal.
    Start(<faraday_starter_start::StarterStart as Feature>::Refusal),
    /// Blank templates' refusal.
    Templates(<faraday_print_templates::PrintTemplates as Feature>::Refusal),
    /// The make flow's refusal.
    Make(<MakeStick as Feature>::Refusal),
    /// Transfer's refusal.
    Transfer(<faraday_transfer::Transfer as Feature>::Refusal),
}

/// What Home asks of the area.
fn home_out(out: faraday_starter_home::Out) -> Route<Msg, Out> {
    use faraday_starter_home::Out as H;
    match out {
        H::Make => Route::To(Msg::Begin(Making::Stick)),
        // Start this computer from the stick and its restarts are the start feature's: its page
        // and its sheet.
        H::Start | H::SecureBootBack => Route::To(Msg::ShowStart),
        // The restart asks once, on the Restart sheet over Home.
        H::Restart(to) => Route::To(Msg::Start(faraday_starter_start::Msg::Ask(match to {
            faraday_starter_home::RestartTo::Firmware => faraday_starter_start::RestartTo::Firmware,
            faraday_starter_home::RestartTo::Stick => faraday_starter_start::RestartTo::Stick,
        }))),
        H::LetThroughAsk(id) => {
            Route::To(Msg::Start(faraday_starter_start::Msg::AskLetThrough(id)))
        }
        H::Guide(id) => Route::To(Msg::ShowGuide(id)),
        H::Rescued => Route::To(Msg::Start(faraday_starter_start::Msg::Rescued)),
        H::Appearance => Route::To(Msg::Show(Page::Appearance)),
        H::About => Route::To(Msg::Show(Page::About)),
        H::Update => Route::To(Msg::Update),
        H::RemoveEntry => Route::To(Msg::Install(faraday_install::Msg::RemoveEntry)),
        // Faraday Demo runs inside the Starter as its own lock scope (F126).
        H::Demo => Route::Up(Out::Open(Page::Demo)),
    }
}

/// What Start tells the area: Home hears what was let through and a restart that failed.
fn start_out(out: faraday_starter_start::Out) -> Route<Msg, Out> {
    use faraday_starter_start::Out as S;
    match out {
        S::LetThrough(id) => Route::To(Msg::Home(faraday_starter_home::Msg::LetThrough(id))),
        S::RestartFailed => Route::To(Msg::Home(faraday_starter_home::Msg::StickRestartFailed)),
        S::Front(sheet) => Route::Up(Out::Front(sheet)),
        S::TakeOut(sheet) => Route::Up(Out::TakeOut(sheet)),
        S::BitLockerOn(on) => Route::To(Msg::Home(faraday_starter_home::Msg::BitLockerOn(on))),
        S::Guide(id) => Route::To(Msg::ShowGuide(id)),
        S::Rescued => Route::To(Msg::Home(faraday_starter_home::Msg::Rescued)),
    }
}

fn install_out(out: faraday_install::Out) -> Route<Msg, Out> {
    match out {
        faraday_install::Out::Open(page) => Route::Up(Out::Open(Page::Install(page))),
    }
}

fn appearance_out(out: faraday_starter_appearance::Out) -> Route<Msg, Out> {
    match out {
        faraday_starter_appearance::Out::Open(page) => Route::To(Msg::Show(match page {
            faraday_starter_appearance::Page::Appearance => Page::Appearance,
            faraday_starter_appearance::Page::About => Page::About,
        })),
    }
}

fn templates_out(out: faraday_print_templates::Out) -> Route<Msg, Out> {
    match out {
        faraday_print_templates::Out::Open(page) => Route::Up(Out::Open(Page::Templates(page))),
    }
}

/// What the make flow tells the area: its page, its end, the Start page from Done, and the end of
/// the Starter once a write ends that the window's close waited for.
fn make_out(out: faraday_make_stick::Out) -> Route<Msg, Out> {
    use faraday_make_stick::Out as M;
    match out {
        M::Open(page) => Route::Up(Out::Open(Page::Make(page))),
        M::Leave(ending) => Route::Up(Out::Leave(ending)),
        M::Start => Route::To(Msg::ShowStart),
        M::Quit => Route::Up(Out::Top(Top::End(End::Quit))),
    }
}

fn guide_out(out: faraday_starter_guide::Out) -> Route<Msg, Out> {
    use faraday_starter_guide::Out as G;
    match out {
        G::Front(sheet) => Route::Up(Out::Front(sheet)),
        G::TakeOut(sheet) => Route::Up(Out::TakeOut(sheet)),
    }
}

/// What Transfer asks: a file sent shown as codes, the scan Receive reads by and its line, and the
/// question before a received secret is saved.
fn transfer_out(out: faraday_transfer::Out) -> Route<Msg, Out> {
    use faraday_transfer::Out as T;
    Route::To(match out {
        T::Show {
            name,
            source,
            secret,
        } => Msg::Scan(faraday_scan::Msg::Show(faraday_scan::QrShow::file(
            name, source, secret,
        ))),
        T::ShowText(text) => Msg::Scan(faraday_scan::Msg::Show(faraday_scan::QrShow::public(
            CodeOf::SentText,
            text,
        ))),
        T::Receive => Msg::Scan(faraday_scan::Msg::Ask(ScanFor::Transfer)),
        T::Said(line) => Msg::Scan(faraday_scan::Msg::Say(line)),
        T::Hold(plain) => Msg::Secrets(faraday_secrets::Msg::AskPlain(plain)),
    })
}

/// The scan turns the camera on and off, and each whole file it reads is Transfer's.
fn scan_out(out: faraday_scan::Out) -> Route<Msg, Out> {
    use faraday_scan::Out as S;
    match out {
        S::Camera(on) => Route::Up(Out::Camera(on)),
        S::Received(whole) => Route::To(Msg::Transfer(faraday_transfer::Msg::Received(whole))),
        S::Hide => Route::Up(Out::Top(Top::Hide)),
        S::Late => Route::To(Msg::CameraLate),
        // quiet: no press: Receive's scan reads files whole, offers no way over and no words, and
        // the page under it is there once it is closed.
        S::Read(..) | S::Code(..) | S::TypeWords | S::Closed | S::Way(..) => Route::Drop,
        // quiet: no press: the sample is offered on a Krux code's copy alone, which nothing here scans.
        S::OwnCode => Route::Drop,
        // quiet: no press: Receive takes every whole code as a file, so none is asked a card for.
        S::Card(..) => Route::Drop,
    }
}

/// The sheet before a received secret is saved tells its owner nothing by an out.
fn secrets_out(out: faraday_kernel::Never) -> Route<Msg, Out> {
    match out {}
}

/// A message of the question before a received secret is saved: Transfer saves the file once the
/// hold is held to its end, and drops it, wiped, at any other answer.
fn secrets(state: &mut State, msg: faraday_secrets::Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    use faraday_secrets::Finished;
    let fx = faraday_secrets::update(&mut state.secrets, msg, cx).lift(Msg::Secrets, secrets_out);
    let told = match state.secrets.take_finished() {
        None => return fx,
        Some(Finished::Held(Then::Transfer)) => faraday_transfer::Msg::Held,
        Some(_) => faraday_transfer::Msg::Declined,
    };
    fx.then(Msg::Transfer(told))
}

impl Feature for Starter {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        let started = State::start(carried, cx);
        (
            started.state,
            started
                .home
                .lift(Msg::Home, home_out)
                .and(started.install.lift(Msg::Install, install_out))
                .and(started.start.lift(Msg::Start, start_out))
                .and(started.make.lift(Msg::Make, make_out)),
        )
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Home(m) => route::<faraday_starter_home::StarterHome>(&mut state.home, m, cx)
                .lift(Msg::Home, home_out),
            Msg::Install(m) => route::<faraday_install::Install>(&mut state.install, m, cx)
                .lift(Msg::Install, install_out),
            Msg::Appearance(m) => {
                route::<faraday_starter_appearance::StarterAppearance>(&mut state.appearance, m, cx)
                    .lift(Msg::Appearance, appearance_out)
            }
            Msg::Templates(m) => {
                route::<faraday_print_templates::PrintTemplates>(&mut state.templates, m, cx)
                    .lift(Msg::Templates, templates_out)
            }
            Msg::Guide(m) => route::<faraday_starter_guide::StarterGuide>(&mut state.guide, m, cx)
                .lift(Msg::Guide, guide_out),
            Msg::Scan(m) => {
                route::<faraday_scan::Scan>(&mut state.scan, m, cx).lift(Msg::Scan, scan_out)
            }
            Msg::Transfer(m) => route::<faraday_transfer::Transfer>(&mut state.transfer, m, cx)
                .lift(Msg::Transfer, transfer_out),
            Msg::Start(m) => route::<faraday_starter_start::StarterStart>(&mut state.start, m, cx)
                .lift(Msg::Start, start_out),
            Msg::Make(m) => {
                let fx = route::<MakeStick>(&mut state.make, m, cx).lift(Msg::Make, make_out);
                fx.and(Self::update(state, Msg::Boot, cx))
            }
            // Home's row says what Make's stick card judged of the stick's boot partition.
            Msg::Boot => {
                let line = state.make.inner().boot_check().map(Into::into);
                Self::update(state, Msg::Home(faraday_starter_home::Msg::Boot(line)), cx)
            }
            // A write under way is shown, not begun again.
            Msg::Begin(making) => {
                let begun = if state.make.inner().running() {
                    Effects::none()
                } else {
                    Self::update(state, Msg::Make(FlowMsg::Own(Own::Begin(making))), cx)
                };
                begun.out(Out::Open(Page::Make(faraday_make_stick::Page::Make)))
            }
            // The frame's Back over the flow: a step back (refused while the write runs), and at
            // Done the flow ends.
            Msg::Back => {
                let msg = if StepFlow::at(state.make.inner()) == Step::Done {
                    FlowMsg::Cancel
                } else {
                    FlowMsg::Back
                };
                Self::update(state, Msg::Make(msg), cx)
            }
            Msg::Forward => match state.make.again() {
                Some(step) if step != Step::Confirm => {
                    Self::update(state, Msg::Make(FlowMsg::ForwardAgain), cx)
                }
                _ => Effects::none(),
            },
            Msg::Closing => Self::update(state, Msg::Make(FlowMsg::Own(Own::CloseAsked)), cx),
            Msg::Press(Press::Begin(making)) => Self::update(state, Msg::Begin(making), cx),
            Msg::Show(page) => show(state, page, cx),
            Msg::ShowStart => Effects::none().out(Out::Open(Page::Start)),
            // The Start page's BitLocker read is made again each time it is shown (§6.2).
            Msg::StartShown => {
                Self::update(state, Msg::Start(faraday_starter_start::Msg::Opened), cx)
            }
            Msg::StartLeft => <faraday_starter_start::StarterStart as Feature>::notice(
                &mut state.start,
                &Notice::Left,
                cx,
            )
            .lift(Msg::Start, start_out),
            Msg::Secrets(m) => secrets(state, m, cx),
            Msg::CameraLate => Effects::none().order(faraday_port::Order::CameraOff),
            Msg::CameraFact(fact) => match faraday_scan::Msg::camera(fact) {
                Some(m) => Self::update(state, Msg::Scan(m), cx),
                None => Effects::none(),
            },
            Msg::TransferLeft => {
                <faraday_secrets::State as AtLock>::at_lock(&mut state.secrets);
                <faraday_transfer::Transfer as Feature>::notice(
                    &mut state.transfer,
                    &Notice::Left,
                    cx,
                )
                .lift(Msg::Transfer, transfer_out)
                .then(Msg::Scan(faraday_scan::Press::QrDone.into()))
                .then(Msg::Scan(faraday_scan::Press::Cancel.into()))
            }
            // A page's link to a guide: the reading sheet opens over the page, at the guide the
            // link names where there is one.
            Msg::ShowGuide(place) => Self::update(
                state,
                Msg::Guide(faraday_starter_guide::Msg::Show(place)),
                cx,
            ),
            Msg::Update => Self::update(state, Msg::Install(faraday_install::Msg::Install), cx)
                .out(Out::Open(Page::Install(faraday_install::Page::Install))),
            Msg::Press(Press::Tool(Tool::Templates)) => Self::update(
                state,
                Msg::Templates(faraday_print_templates::Msg::Shown),
                cx,
            )
            .out(Out::Open(Page::Templates(
                faraday_print_templates::Page::Templates,
            ))),
            Msg::Press(Press::Tool(Tool::Transfer)) => {
                Effects::none().out(Out::Open(Page::Transfer))
            }
            Msg::Press(Press::Open(page)) => Effects::none().out(Out::Open(page)),
            // The Guide icon on the bar: the section its page named.
            Msg::Press(Press::Help(place)) => Self::update(state, Msg::ShowGuide(place), cx),
            Msg::Press(Press::Menu) => Effects::none().out(Out::Front(Some(FrameSheet::Menu))),
            Msg::Press(Press::Uninstall) => {
                Effects::none().out(Out::Open(Page::Install(faraday_install::Page::Install)))
            }
            Msg::Press(Press::RemoveEntry) => {
                Self::update(state, Msg::Install(faraday_install::Msg::RemoveEntry), cx)
                    .out(Out::Open(Page::Install(faraday_install::Page::Install)))
            }
            // Every other press is a child's, and `From<Press>` made it the child's message;
            // Back is the product's frame's, which takes it before it comes here.
            Msg::Press(_) => Effects::none(),
        }
    }

    /// Every notice goes to each child that is built, in order (03 A21).
    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        <faraday_starter_home::StarterHome as Feature>::notice(&mut state.home, notice, cx)
            .lift(Msg::Home, home_out)
            .and(
                <faraday_install::Install as Feature>::notice(&mut state.install, notice, cx)
                    .lift(Msg::Install, install_out),
            )
            .and(
                <faraday_starter_appearance::StarterAppearance as Feature>::notice(
                    &mut state.appearance,
                    notice,
                    cx,
                )
                .lift(Msg::Appearance, appearance_out),
            )
            .and(
                <faraday_starter_start::StarterStart as Feature>::notice(
                    &mut state.start,
                    notice,
                    cx,
                )
                .lift(Msg::Start, start_out),
            )
            .and(
                <faraday_print_templates::PrintTemplates as Feature>::notice(
                    &mut state.templates,
                    notice,
                    cx,
                )
                .lift(Msg::Templates, templates_out),
            )
            .and(
                <faraday_starter_guide::StarterGuide as Feature>::notice(
                    &mut state.guide,
                    notice,
                    cx,
                )
                .lift(Msg::Guide, guide_out),
            )
            .and(
                <faraday_transfer::Transfer as Feature>::notice(&mut state.transfer, notice, cx)
                    .lift(Msg::Transfer, transfer_out),
            )
            .and(
                <faraday_scan::Scan as Feature>::notice(&mut state.scan, notice, cx)
                    .lift(Msg::Scan, scan_out),
            )
            .and(
                <MakeStick as Feature>::notice(&mut state.make, notice, cx)
                    .lift(Msg::Make, make_out),
            )
            .and(Self::update(state, Msg::Boot, cx))
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Home(m) => {
                faraday_starter_home::StarterHome::refuses(&state.home, m, view).map(Refusal::Home)
            }
            Msg::Install(m) => {
                faraday_install::Install::refuses(&state.install, m, view).map(Refusal::Install)
            }
            Msg::Start(m) => faraday_starter_start::StarterStart::refuses(&state.start, m, view)
                .map(Refusal::Start),
            Msg::Templates(m) => {
                faraday_print_templates::PrintTemplates::refuses(&state.templates, m, view)
                    .map(Refusal::Templates)
            }
            Msg::Make(m) => {
                <MakeStick as Feature>::refuses(&state.make, m, view).map(Refusal::Make)
            }
            Msg::Transfer(m) => {
                faraday_transfer::Transfer::refuses(&state.transfer, m, view).map(Refusal::Transfer)
            }
            // The Pi card's button waits for its image.
            Msg::Press(Press::Begin(Making::PiCard))
                if !state.make.inner().card(Making::PiCard).ready =>
            {
                Some(Refusal::Make(faraday_kernel::FlowRefusal::Own(
                    faraday_make_stick::Refusal::NoImage(Making::PiCard),
                )))
            }
            _ => None,
        }
    }
}

/// Shows one of the area's pages: Appearance and About are one child's two pages, so it is told
/// which first.
fn show(state: &mut State, page: Page, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let child = match page {
        Page::Appearance => Some(faraday_starter_appearance::Page::Appearance),
        Page::About => Some(faraday_starter_appearance::Page::About),
        _ => None,
    };
    let fx = match child {
        Some(p) => Starter::update(
            state,
            Msg::Appearance(faraday_starter_appearance::Msg::Show(p)),
            cx,
        ),
        None => Effects::none(),
    };
    fx.out(Out::Open(page))
}
