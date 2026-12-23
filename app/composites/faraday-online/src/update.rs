use faraday_device::OskAct;
use faraday_kernel::{
    Carried, Ctx, Effects, Feature, Frame, FrameSheet, Notice, Public, Route, Top, View, route,
};
use faraday_strip::Strip;
use faraday_transfer::Transfer;

use crate::{Msg, Online, OnlineApp, Out, Page, Press};

/// The frame's name for the device composite as the camera's holder: the one child of the app
/// that turns the camera on.
const DEVICE: faraday_kernel::Holder = faraday_kernel::Holder(0);

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// The device composite refused it.
    Device(faraday_device::Refusal),
    /// The strip refused it: a sample off Practice, on Mainnet, with a stick in the way.
    Strip(faraday_strip::Refusal),
}

impl Feature for Online {
    type State = OnlineApp;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (OnlineApp, Effects<Msg, Out>) {
        OnlineApp::start(carried, cx)
    }

    fn update(state: &mut OnlineApp, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        tell_shown(state, &cx.view);
        let before = state.frame().nav().shown();
        let fx = match msg {
            Msg::Device(m) => {
                let (device, _, frame) = state.parts();
                // A mode asked on the mode sheet puts the sheet away before the Lock sheet
                // comes up.
                if matches!(
                    m,
                    faraday_device::Msg::Power(faraday_power::Msg::ModeLock(_))
                ) {
                    frame.take_menus();
                }
                route::<faraday_device::Device>(device, m, cx).lift(Msg::Device, device_out)
            }
            Msg::Strip(m) => {
                let (_, strip, _) = state.parts();
                route::<Strip>(strip, m, cx).lift(Msg::Strip, strip_out)
            }
            Msg::Transfer(m) => {
                route::<Transfer>(state.transfer_mut(), m, cx).lift(Msg::Transfer, transfer_out)
            }
            Msg::Away(sheet) => {
                take_out(state.parts().2, sheet);
                unhide(state.parts().2);
                Effects::none()
            }
            Msg::Front(sheet) => {
                cover(state.parts().2, sheet);
                if sheet.is_none() {
                    unhide(state.parts().2);
                }
                hide_under(sheet)
            }
            Msg::Open(page) => {
                state.parts().2.take_menus();
                // A Tools flow opened with nothing before it (a lock's restart brings it back
                // over the unseen Home): Tools stands behind it, so its Back leaves there.
                if let Page::Device(p) = page
                    && !state.parts().2.nav().can_back()
                    && let Some(from) = state.parts().0.begun_on(p)
                {
                    // quiet: the page left is the Home a restart starts on, which holds nothing to end.
                    let _ = state.parts().2.nav_mut().open(Page::Device(from));
                }
                let left = state.parts().2.nav_mut().open(page);
                if let Some(Page::Device(left)) = left {
                    state.parts().0.left_flow(left);
                }
                let fx = left_settings(left, state);
                match page {
                    // The vault owner opens its codes screen itself, behind the device check.
                    Page::Vaults(page @ faraday_kernel::vaults::Page::Codes) => {
                        fx.out(Top::VaultsShown(page))
                    }
                    // Vaults pressed on another page: the owner opens Make a new vault where
                    // there is no vault file to list.
                    Page::Vaults(page @ faraday_kernel::vaults::Page::Vaults) if left.is_some() => {
                        fx.out(Top::VaultsShown(page))
                    }
                    _ => fx,
                }
            }
            Msg::Camera(on) => {
                state.parts().2.hold_camera(on.then_some(DEVICE));
                Effects::none()
            }
            Msg::Row(row) => {
                state.press_row(row);
                Effects::none()
            }
            Msg::UnlockAndBack => {
                let shown = state.frame().nav().shown();
                state.unlock_from(shown);
                let vaults = Page::Vaults(faraday_kernel::vaults::Page::Vaults);
                Self::update(state, Msg::Open(vaults), cx)
            }
            // The vault open while a vault page is still shown: the page that asked is shown again.
            Msg::UnlockDone => match state.take_after_unlock() {
                Some(page) if matches!(state.frame().nav().shown(), Page::Vaults(_)) => {
                    shown_again(state, page, cx)
                }
                _ => Effects::none(),
            },
            Msg::SetTimeAndBack => {
                let shown = state.frame().nav().shown();
                state.set_time_from(shown);
                Self::update(
                    state,
                    Msg::Open(Page::Settings(faraday_kernel::settings::Page::Settings)),
                    cx,
                )
            }
            // Set the time done while Settings is still shown: the page that asked is shown
            // again, by the way back it was left by (F63).
            Msg::SetTimeDone => match state.take_after_set_time() {
                Some(page) if matches!(state.frame().nav().shown(), Page::Settings(_)) => {
                    shown_again(state, page, cx)
                }
                _ => Effects::none(),
            },
            // The first wallet a load added is shown: the Wallets page, then its card.
            Msg::ShowWallet(id) => {
                let open = <Online as Feature>::update(
                    state,
                    Msg::Open(Page::Device(faraday_device::Page::WALLETS)),
                    cx,
                );
                open.then(Msg::Device(faraday_device::Msg::Wallets(
                    faraday_wallets_area::Press::Wallets(faraday_wallets::Press::Open(id)).into(),
                )))
            }
            Msg::Visit { asked } => {
                let for_key = state.visit_begins(asked);
                let open = Msg::Open(Page::Device(faraday_device::Page::FILES));
                let fx = Self::update(state, open, cx);
                if for_key {
                    fx.then(Msg::Device(faraday_device::Msg::VisitForKey))
                } else {
                    fx
                }
            }
            Msg::KeyStands => {
                let open = Msg::Open(Page::Device(faraday_device::Page::WALLETS));
                Self::update(state, open, cx)
            }
            // The last stick went with Files still shown: the page the visit left is shown again,
            // else the vault sealed for the visit opens.
            Msg::Pulled(unlock) => {
                let on_files =
                    state.frame().nav().shown() == Page::Device(faraday_device::Page::FILES);
                match (state.take_after_visit(), unlock) {
                    (Some(page), _) => Self::update(state, Msg::Open(page), cx),
                    (None, Some((file, name))) if on_files => Effects::none().out(Top::VaultFile(
                        file,
                        name,
                        faraday_kernel::feature::VaultAsk::Unlock,
                    )),
                    _ => Effects::none(),
                }
            }
            Msg::Press(Press::Back) => back(state, cx),
            // Its Cancel is a row of the bar's menu on a compact window, which goes with it.
            Msg::Leave => {
                state.parts().2.take_menus();
                back(state, cx)
            }
            Msg::Press(Press::Forward) => {
                let left = state.parts().2.nav_mut().forward();
                left_settings(left, state)
            }
            Msg::Press(Press::Shift) => osk(state, OskAct::Shift),
            Msg::Press(Press::ShiftOff) => osk(state, OskAct::ShiftOff),
            Msg::Press(Press::Symbols) => osk(state, OskAct::Symbols),
            // Show and Hide are rows of the ⋮ too, which they put away (S17).
            Msg::Press(Press::KeyboardShow) => {
                state.parts().2.take_menus();
                osk(state, OskAct::Show)
            }
            Msg::Press(Press::KeyboardHide) => {
                state.parts().2.take_menus();
                osk(state, OskAct::Hide)
            }
            Msg::Press(Press::Keyboard) => osk(state, OskAct::Toggle),
            // The bar's menus, one at a time: a press on another button puts the standing one away.
            Msg::Press(
                press @ (Press::More | Press::PowerMenu | Press::ModeMenu | Press::StartMenu),
            ) => {
                let sheet = match press {
                    Press::More => FrameSheet::Menu,
                    Press::PowerMenu => FrameSheet::PowerMenu,
                    Press::StartMenu => FrameSheet::StartMenu,
                    _ => FrameSheet::ModeMenu,
                };
                let frame = state.parts().2;
                let was = frame.menu();
                frame.take_menus();
                if was != Some(sheet) {
                    cover(frame, Some(sheet));
                }
                hide_under(Some(sheet))
            }
            // A press on a destination goes to the tab's flow in progress while it has one (the
            // tab's press cycle, WORKSPACE §16).
            Msg::Press(Press::Open(page)) => {
                state.parts().2.take_menus();
                let to = tab_press(state, page, &cx.view);
                Self::update(state, Msg::Open(to), cx)
            }
            // Any other press puts the menu away first, then does what it says (06 §4.5). One
            // chosen from the strip's More (an aid of the sheet on show) or from the choices of the
            // computer's die closes that menu after it.
            Msg::Press(press) => {
                // A fact a page lays (the pane's scan ended by a menu) puts no menu away.
                if !press.is_laid() {
                    state.parts().2.take_menus();
                }
                use faraday_strip::Menu;
                let chosen = state
                    .strip()
                    .menu()
                    .filter(|m| matches!(m, Menu::More | Menu::Rolls))
                    .filter(|_| !matches!(press, Press::Strip(_)));
                let fx = Self::update(state, Msg::of_press(press), cx);
                if let Some(menu) = chosen {
                    fx.then(Msg::Strip(faraday_strip::Press::Menu(menu).into()))
                } else {
                    fx
                }
            }
        };
        // The page the message opened is the one shown now: Files shown is a stick's visit.
        tell_shown(state, &cx.view);
        // The keyboard brought up or put away by hand was so on the page left.
        if state.frame().nav().shown() != before {
            state.osk_mut().put_away();
        }
        // A page that keeps whether it is on screen is told when it is opened.
        let told = match state.frame().nav().shown() {
            now if now == before => None,
            Page::Device(page) => faraday_device::Msg::page_shown(&page),
            _ => None,
        };
        match told {
            Some(m) => fx.then(Msg::Device(m)),
            None => fx,
        }
    }

    /// Every notice goes to the device composite, which tells its children, to the strip and
    /// to Transfer.
    fn notice(state: &mut OnlineApp, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        tell_shown(state, &cx.view);
        let (device, strip, _) = state.parts();
        let fx = <faraday_device::Device as Feature>::notice(device, notice, cx)
            .lift(Msg::Device, device_out)
            .and(<Strip as Feature>::notice(strip, notice, cx).lift(Msg::Strip, strip_out));
        let fx = fx.and(
            <Transfer as Feature>::notice(state.transfer_mut(), notice, cx)
                .lift(Msg::Transfer, transfer_out),
        );
        if faraday_kernel::vaults::opened(notice) && state.unlock_waited() {
            fx.then(Msg::UnlockDone)
        } else {
            fx
        }
    }

    /// What the lock leaves the next build: the device composite's children carry (05 §7.4).
    fn carry(state: &mut OnlineApp, into: &mut Carried) {
        let (device, _, _) = state.parts();
        <faraday_device::Device as Feature>::carry(device, into);
    }

    fn refuses(state: &OnlineApp, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Device(m) => <faraday_device::Device as Feature>::refuses(state.device(), m, view)
                .map(Refusal::Device),
            Msg::Strip(m) => {
                <Strip as Feature>::refuses(state.strip(), m, view).map(Refusal::Strip)
            }
            // Transfer's own refusals are worded where it is routed (`route` refuses first).
            Msg::Press(press) if leaves(state, press) => {
                Some(Refusal::Device(faraday_device::Refusal::Stays))
            }
            Msg::Press(press) => match Msg::of_press(press.clone()) {
                Msg::Press(_) => None,
                other => Self::refuses(state, &other, view),
            },
            _ => None,
        }
    }
}

/// One of the on-screen keyboard's own keys, or its Show and Hide.
fn osk(state: &mut OnlineApp, act: OskAct) -> Effects<Msg, Out> {
    state.osk_mut().act(act);
    Effects::none()
}

/// Whether a press of the frame would lead away from a step that must not be left (a key being
/// made): another page, Back with no sheet to put away first, or Forward.
fn leaves(state: &OnlineApp, press: &Press) -> bool {
    let Page::Device(page) = state.frame().nav().shown() else {
        return false;
    };
    if !state.device().must_stay(page) {
        return false;
    }
    match press {
        Press::Open(to) => *to != Page::Device(page),
        Press::Back => state.frame().sheets().is_empty(),
        Press::Forward | Press::More => true,
        _ => false,
    }
}

/// Where a press on a destination goes (WORKSPACE §16): the flow last left while its tab holds
/// one in progress and the flow is not on screen, else the tab's own page.
fn tab_press(state: &OnlineApp, to: Page, view: &View<'_>) -> Page {
    use faraday_device::{Page as D, Tab};
    let Page::Device(dest) = to else {
        return to;
    };
    let tab = if dest == D::WALLETS {
        Tab::Wallets
    } else if dest == D::TOOLS {
        Tab::Tools
    } else {
        return to;
    };
    let shown = match state.frame().nav().shown() {
        Page::Device(page) => page,
        _ => D::Home,
    };
    state
        .device()
        .flow_of(tab, shown, view)
        .map_or(to, Page::Device)
}

/// A sheet that comes over the page takes every secret off the screen, and they stay off when it
/// is put away: Lock and its ask, Power, Restart, Uninstall, Devices, New input and the idle
/// warning. The menu and the guide leave a secret shown as it is: neither is a risk to it, and the
/// person comes back to it as they left it (F349).
fn hide_under(sheet: Option<FrameSheet>) -> Effects<Msg, Out> {
    match sheet {
        Some(sheet) if sheet.is_menu() => Effects::none(),
        None | Some(FrameSheet::Guide) => Effects::none(),
        Some(_) => Effects::none().out(Top::Hide),
    }
}

/// The device composite is told the page shown, so a stick that arrives over the backup flow does
/// not take the person away from it.
fn tell_shown(state: &mut OnlineApp, view: &faraday_kernel::View<'_>) {
    let page = match state.frame().nav().shown() {
        Page::Device(page) => page,
        _ => faraday_device::Page::Home,
    };
    state.parts().0.set_shown(&page, view);
}

/// A sheet comes up in its place of the stack. The Lock sheet and the Power sheet replace the
/// Devices sheet: the press that waited under it is dropped by the composite, and the sheet goes
/// from the stack so it does not come back empty when the Lock sheet is put away. A New input
/// sheet waits under it and stays.
fn cover(frame: &mut Frame<Page>, sheet: Option<FrameSheet>) {
    if matches!(
        sheet,
        Some(FrameSheet::Lock | FrameSheet::LockAsk | FrameSheet::Power)
    ) {
        take_out(frame, FrameSheet::Devices);
    }
    frame.front(sheet);
}

/// A menu left on top of the stack after what stood over it went is put away: a menu hidden
/// under another sheet does not come back (06 §4.5).
fn unhide(frame: &mut Frame<Page>) {
    frame.unhide_menu();
}

/// The sheet is taken out of the stack, whatever is over it; the others keep their places.
fn take_out(frame: &mut Frame<Page>, sheet: FrameSheet) {
    if !frame.sheets().contains(&sheet) {
        return;
    }
    let keep: Vec<FrameSheet> = frame
        .sheets()
        .iter()
        .copied()
        .filter(|s| *s != sheet)
        .collect();
    while !frame.sheets().is_empty() {
        frame.front(None);
    }
    for s in keep {
        frame.front(Some(s));
    }
}

/// Back goes first to the Samples sheet where it is open, then to the top sheet of the frame's
/// stack, then one page back (06 §4.3).
fn back(state: &mut OnlineApp, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    // With no sheet up, Back over an open row's details closes them: the page stays.
    if state.frame().sheets().is_empty() && !state.device().sweep_open() && state.close_row() {
        return Effects::none();
    }
    match state.frame().sheets().first() {
        // The power feature's own sheets: Away puts the sheet away in its state and tells the
        // frame.
        Some(FrameSheet::Lock | FrameSheet::LockAsk | FrameSheet::IdleWarn | FrameSheet::Power) => {
            <Online as Feature>::update(
                state,
                Msg::Device(faraday_device::Msg::Power(faraday_power::Msg::Press(
                    faraday_power::Press::Away,
                ))),
                cx,
            )
        }
        // The New input sheet stays until the device is decided: Back does nothing over it.
        Some(FrameSheet::NewInput) => Effects::none(),
        // The Devices sheet is put away, and the feature drops the press that waited under it.
        Some(FrameSheet::Devices) => {
            take_out(state.parts().2, FrameSheet::Devices);
            <Online as Feature>::update(state, Msg::Device(faraday_device::Msg::devices_away()), cx)
        }
        Some(_) => {
            state.parts().2.front(None);
            Effects::none()
        }
        // The Samples sheet is closed by Back, as its Not now does.
        None if state.strip().menu() == Some(faraday_strip::Menu::Samples) => {
            Effects::none().then(Msg::Strip(faraday_strip::Press::NotNow.into()))
        }
        // New key's worksheet goes back a card at a time; its first card's Back shows New key's
        // Start.
        None if matches!(state.frame().nav().shown(), Page::Device(p) if p.is_new_key())
            && state.device().keys().codex_shares().card_before().is_some() =>
        {
            Effects::none().then(Msg::Device(faraday_device::Msg::sheet_back()))
        }
        // Back over the open Sweep sheet closes it and erases its key: the page stays.
        None if state.device().sweep_open() => {
            Effects::none().then(Msg::Device(faraday_device::Msg::sweep_close()))
        }
        // Back over the open Secret out sheet is its Cancel: the page stays.
        None if state.device().secrets_open() => {
            Effects::none().then(Msg::Device(faraday_device::Msg::secrets_cancel()))
        }
        // Back over a Krux code's sheet is its Cancel: the page that asked stays.
        None if state.device().krux_sheet_open() => {
            Effects::none().then(Msg::Device(faraday_device::Msg::krux_sheet_cancel()))
        }
        // Back over the Secure Boot keys sheet takes it down: the record's page stays.
        None if state.device().secure_boot_open() => {
            Effects::none().then(Msg::Device(faraday_device::Msg::secure_boot_close()))
        }
        // Back from the worksheet's first card is the person's discard of the worksheet (A13),
        // which a page left otherwise keeps: New key's Start, whose next cards the worksheet's
        // are, shows again (`main`'s New key).
        None if matches!(state.frame().nav().shown(), Page::Device(p) if p.is_new_key())
            && state.device().keys().codex_shares().open() =>
        {
            Effects::none().then(Msg::Device(faraday_device::Msg::sheet_discard()))
        }
        // Below every sheet's arm, since a sheet stands over the page. Back over the correction of
        // a codex32 string gives the string back as typed: the page stays (`docs/CODEX32.md` §8.4).
        None if matches!(state.frame().nav().shown(), Page::Device(p) if p.is_add_key())
            && state.device().keys().add_key().correcting() =>
        {
            Effects::none().then(Msg::Device(faraday_device::Msg::correction_back()))
        }
        None => {
            let left = state.parts().2.nav_mut().back();
            if let Some(Page::Device(left)) = left {
                state.parts().0.left_flow(left);
            }
            left_settings(left, state)
        }
    }
}

/// `page`, left for another owner's page, shown again by the way back it was left by.
fn shown_again(state: &mut OnlineApp, page: Page, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    // What was gone to on the way comes off the trail, with what was opened from it.
    let nav = state.parts().2.nav_mut();
    let left = nav.return_to(page).or_else(|| nav.back());
    let fx = left_settings(left, state);
    if state.frame().nav().shown() == page {
        fx
    } else {
        fx.and(<Online as Feature>::update(state, Msg::Open(page), cx))
    }
}

/// A page left by the navigation: where it was the settings owner's, and the page shown now is
/// not, the owner is told, so what its screen held goes and the frame and the owner stay in step
/// (06 §4.4).
fn left_settings(left: Option<Page>, state: &mut OnlineApp) -> Effects<Msg, Out> {
    state.forget_after_unlock();
    // Settings left for another page than the one that asked for Set the time: the sign sheet
    // kept for the way back goes (F63).
    let kept = if state.forget_after_set_time() {
        Effects::none().out(Top::VaultsLeft)
    } else {
        Effects::none()
    };
    let shown = state.frame().nav().shown();
    // A page left for another: the Sweep sheet up over it (a carded key's Sweep way opens it over
    // whatever page is shown) goes off the screen with it, what it holds kept, and is up again
    // when that page is shown again (A13).
    let sweep = match left {
        Some(page) if page != shown => match state.sweep_page_changed(page) {
            Some(msg) => Effects::none().then(Msg::Device(msg)),
            None => Effects::none(),
        },
        _ => Effects::none(),
    };
    // A page left for another: the Secret out sheet it offered goes off the screen with it, its
    // secret kept, and is up again when that page is shown again (A13).
    let secrets = match left {
        Some(page) if page != shown => match state.secrets_page_changed(page) {
            Some(msg) => Effects::none().then(Msg::Device(msg)),
            None => Effects::none(),
        },
        _ => Effects::none(),
    };
    // The scan that stands in the session pane's place ends with the page beside it.
    let scan = match left {
        Some(page) if page != shown && state.device().scan_in_pane() => {
            Effects::none().then(Msg::Device(faraday_device::Msg::scan_pane_left()))
        }
        _ => Effects::none(),
    };
    let slot = match left {
        Some(page) if page != shown && state.visit_left(page) => {
            Effects::none().then(Msg::Device(faraday_device::Msg::SlotGone))
        }
        _ => Effects::none(),
    };
    // So does the Secure Boot keys sheet, up again when its vault page is.
    let sheet_waits = state.device().secure_boot_open();
    let secure_boot = match left {
        Some(page) if page != shown => match state.secure_boot_page_changed(page) {
            Some((msg, true)) => Effects::none().then(Msg::Device(msg)).out(Top::VaultsLeft),
            Some((msg, false)) => Effects::none().then(Msg::Device(msg)),
            None => Effects::none(),
        },
        _ => Effects::none(),
    };
    let fx = match left {
        Some(Page::Settings(_)) if !matches!(shown, Page::Settings(_)) => {
            Effects::none().out(Top::SettingsLeft)
        }
        // The record's page under the Secure Boot keys sheet stays as it is until the person is
        // back, or leaves for another page (`secure_boot_page_changed`).
        Some(Page::Vaults(_)) if sheet_waits => Effects::none(),
        Some(Page::Vaults(_)) if !matches!(shown, Page::Vaults(_)) => {
            Effects::none().out(Top::VaultsLeft)
        }
        // A page of the device left for another: its area is told, by the one rule (A13).
        Some(Page::Device(page)) if !matches!(shown, Page::Device(p) if p == page) => {
            match faraday_device::Msg::page_left(&page) {
                Some(msg) => Effects::none().then(Msg::Device(msg)),
                None => Effects::none(),
            }
        }
        _ => Effects::none(),
    };
    fx.and(sweep)
        .and(secrets)
        .and(scan)
        .and(secure_boot)
        .and(slot)
        .and(kept)
}

/// What the device composite tells the app: a page to show or a sheet to put up is the app's own
/// message, an ending goes to the runtime.
pub(crate) fn device_out(out: faraday_device::Out) -> Route<Msg, Out> {
    use faraday_device::Out as D;
    match out {
        D::Open(page) => Route::To(Msg::Open(Page::Device(page))),
        D::Visit => Route::To(Msg::Visit { asked: false }),
        D::VisitAsked => Route::To(Msg::Visit { asked: true }),
        D::KeyStands => Route::To(Msg::KeyStands),
        D::Pulled(unlock) => Route::To(Msg::Pulled(unlock)),
        D::Vaults => Route::To(Msg::Open(Page::Vaults(
            faraday_kernel::vaults::Page::Vaults,
        ))),
        D::Settings | D::SettingsAt(_) => Route::To(Msg::Open(Page::Settings(
            faraday_kernel::settings::Page::Settings,
        ))),
        D::Front(sheet) => Route::To(Msg::Front(sheet)),
        D::Away(sheet) => Route::To(Msg::Away(sheet)),
        D::Row(row) => Route::To(Msg::Row(row)),
        D::Top(top) => Route::Up(top),
        // A published sample asked for goes to the strip's own load, which answers what it can
        // and refuses it off Practice.
        D::Sample(ask) => Route::To(Msg::Strip(faraday_strip::Msg::Ask(ask))),
        // A flow that ends leaves its page, as Back does.
        D::Leave(_) => Route::To(Msg::Press(Press::Back)),
        // The frame records the device app as the camera's holder.
        D::Camera(on) => Route::To(Msg::Camera(on)),
    }
}

/// What the strip tells the app: the first wallet a load added is shown, and a sample asked for
/// goes to the page that asked.
pub(crate) fn strip_out(out: faraday_strip::Out) -> Route<Msg, Out> {
    match out {
        faraday_strip::Out::Show(id) => Route::To(Msg::ShowWallet(id)),
        faraday_strip::Out::Codex32(set) => {
            Route::To(Msg::Device(faraday_device::Msg::codex32_sample(set)))
        }
    }
}

/// What Transfer tells its parent: nothing here, where no press opens it yet.
pub(crate) fn transfer_out(out: faraday_transfer::Out) -> Route<Msg, Out> {
    use faraday_transfer::Out as T;
    match out {
        // quiet: no press: Faraday Demo shows no Transfer page, so none of its presses is drawn.
        T::Show { .. } | T::ShowText(_) | T::Receive | T::Said(_) | T::Hold(_) => Route::Drop,
    }
}
