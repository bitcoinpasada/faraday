use faraday_device::OskAct;
use faraday_kernel::{
    Carried, Ctx, Effects, Feature, Frame, FrameSheet, Notice, Public, Route, Top, View, route,
};

use crate::{App, AppPress, DeviceApp, Msg, Page};

/// The frame's name for the device composite as the camera's holder: the one child of the app
/// that turns the camera on.
const DEVICE: faraday_kernel::Holder = faraday_kernel::Holder(0);

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// The device composite refused it.
    Device(faraday_device::Refusal),
}

impl Feature for App {
    type State = DeviceApp;
    type Msg = Msg;
    type Out = Top;
    type Refusal = Refusal;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (DeviceApp, Effects<Msg, Top>) {
        let (device, effects) = <faraday_device::Device as Feature>::start(carried, cx);
        (DeviceApp::new(device), effects.lift(Msg::Device, out))
    }

    fn update(state: &mut DeviceApp, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Top> {
        let shown = state.frame().nav().shown();
        let mut effects = step(state, msg, cx);
        if state.frame().nav().shown() != shown {
            // The Secret out sheet goes with the page it was up over, its secret kept, and is up
            // again when that page is (A13).
            if let Some(msg) = state.secrets_page_changed(shown) {
                effects = effects.then(Msg::Device(msg));
            }
            // So does the Sweep sheet, with what was typed or read.
            if let Some(msg) = state.sweep_page_changed(shown) {
                effects = effects.then(Msg::Device(msg));
            }
            // The scan that stands in the session pane's place ends with the page beside it.
            if state.device().scan_in_pane() {
                effects = effects.then(Msg::Device(faraday_device::Msg::scan_pane_left()));
            }
            // And the Secure Boot keys sheet, up again when its vault page is.
            if let Some((msg, vaults_left)) = state.secure_boot_page_changed(shown) {
                effects = effects.then(Msg::Device(msg));
                if vaults_left {
                    effects = effects.out(Top::VaultsLeft);
                }
            }
            effects = effects.and(told_shown(state));
            state.osk_mut().put_away();
            state.forget_after_unlock();
            if state.visit_left(shown) {
                effects = effects.then(Msg::Device(faraday_device::Msg::SlotGone));
            }
            // Settings left for another page than the one that asked for Set the time: the sign
            // sheet kept for the way back goes (F63).
            if state.forget_after_set_time() {
                effects = effects.out(Top::VaultsLeft);
            }
        }
        tell_shown(state, &cx.view);
        effects.and(tell_on_top(state, cx))
    }

    /// Every notice goes to the device composite, which tells its children.
    fn notice(state: &mut DeviceApp, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Top> {
        tell_shown(state, &cx.view);
        let (device, _) = state.parts();
        let fx = <faraday_device::Device as Feature>::notice(device, notice, cx);
        let fx = fx.lift(Msg::Device, out);
        if faraday_kernel::vaults::opened(notice) && state.unlock_waited() {
            fx.then(Msg::UnlockDone)
        } else {
            fx
        }
    }

    /// What the lock leaves the next build: the device composite's children carry (05 §7.4).
    fn carry(state: &mut DeviceApp, into: &mut Carried) {
        let (device, _) = state.parts();
        <faraday_device::Device as Feature>::carry(device, into);
    }

    fn refuses(state: &DeviceApp, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Device(m) => <faraday_device::Device as Feature>::refuses(state.device(), m, view)
                .map(Refusal::Device),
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

/// Whether a press of the frame would lead away from a step that must not be left (a key being
/// made): another page, Back with no sheet to put away first, or Forward. The ⋮, the rail, the
/// sidebar, the bar's destinations, Escape and the hardware Back all reach the app as these.
fn leaves(state: &DeviceApp, press: &AppPress) -> bool {
    let Page::Device(page) = state.frame().nav().shown() else {
        return false;
    };
    if !state.device().must_stay(page) {
        return false;
    }
    match press {
        AppPress::Open(to) => *to != Page::Device(page),
        AppPress::Back => state.frame().sheets().is_empty(),
        AppPress::Forward | AppPress::More => true,
        _ => false,
    }
}

/// Where a press on a destination goes (WORKSPACE §16): the flow last left while its tab holds
/// one in progress and the flow is not on screen, else the tab's own page.
fn tab_press(state: &DeviceApp, to: Page, view: &View<'_>) -> Page {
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

/// The device composite is told the page shown, so a stick that arrives over the backup flow
/// does not take the person away from it.
fn tell_shown(state: &mut DeviceApp, view: &View<'_>) {
    let shown = state.frame().nav().shown();
    if let Page::Device(page) = shown {
        state.parts().0.set_shown(&page, view);
    } else {
        state.parts().0.set_shown(&faraday_device::Page::Home, view);
    }
}

/// The page shown changed: a page that keeps whether it is on screen is told.
fn told_shown(state: &DeviceApp) -> Effects<Msg, Top> {
    let told = match state.frame().nav().shown() {
        Page::Device(page) => faraday_device::Msg::page_shown(&page),
        _ => None,
    };
    told.map_or_else(Effects::none, |m| Effects::none().then(Msg::Device(m)))
}

/// The device check times the New input sheet's quiet Enter only while that sheet is the top one
/// (F202, 06 §7): it is told each time that changes, so the idle warning, a LockAsk or a Lock
/// over the sheet ends the wait, which starts afresh when the sheet is on top again.
fn tell_on_top(state: &mut DeviceApp, cx: &Ctx<'_>) -> Effects<Msg, Top> {
    let on = state.frame().sheets().first() == Some(&FrameSheet::NewInput);
    if on == state.device().devices().on_top() {
        return Effects::none();
    }
    let told = faraday_device::Msg::Devices(faraday_devices::Msg::OnTop(on));
    route::<faraday_device::Device>(state.parts().0, told, cx).lift(Msg::Device, out)
}

/// One of the on-screen keyboard's own keys, or its Show and Hide.
fn osk(state: &mut DeviceApp, act: OskAct) -> Effects<Msg, Top> {
    state.osk_mut().act(act);
    Effects::none()
}

/// What a message does to the app, before the keyboard button's state follows the page shown.
fn step(state: &mut DeviceApp, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Top> {
    match msg {
        Msg::Device(m) => {
            let (device, frame) = state.parts();
            // A mode asked on the mode sheet puts the sheet away before the Lock sheet comes up.
            if matches!(
                m,
                faraday_device::Msg::Power(faraday_power::Msg::ModeLock(_))
            ) {
                frame.take_menus();
            }
            route::<faraday_device::Device>(device, m, cx).lift(Msg::Device, out)
        }
        Msg::Away(sheet) => {
            take_out(state.parts().1, sheet);
            unhide(state.parts().1);
            Effects::none()
        }
        Msg::Front(sheet) => {
            cover(state.parts().1, sheet);
            if sheet.is_none() {
                unhide(state.parts().1);
            }
            hide_under(sheet)
        }
        Msg::Open(page) => {
            state.parts().1.take_menus();
            // A Tools flow opened with nothing before it (a lock's restart brings it back over
            // the unseen Home): Tools stands behind it, so its Back leaves there.
            if let Page::Device(p) = page
                && !state.frame().nav().can_back()
                && let Some(from) = state.parts().0.begun_on(p)
            {
                // quiet: the page left is the Home a restart starts on, which holds nothing to end.
                let _ = state.parts().1.nav_mut().open(Page::Device(from));
            }
            let left = state.parts().1.nav_mut().open(page);
            if let Some(Page::Device(left)) = left {
                state.parts().0.left_flow(left);
            }
            let fx = left_settings(left, state);
            match page {
                // The vault owner opens its codes screen itself, behind the device check.
                Page::Vaults(page @ faraday_vaults::Page::Codes) => fx.out(Top::VaultsShown(page)),
                // Vaults pressed on another page: the owner opens Make a new vault where there is
                // no vault file to list.
                Page::Vaults(page @ faraday_vaults::Page::Vaults) if left.is_some() => {
                    fx.out(Top::VaultsShown(page))
                }
                _ => fx,
            }
        }
        Msg::Leave => {
            // Its Cancel is a row of the bar's menu on a compact window, which goes with it.
            state.parts().1.take_menus();
            let left = state.parts().1.nav_mut().leave();
            if let Some(Page::Device(left)) = left {
                state.parts().0.ended_flow(left);
            }
            left_settings(left, state)
        }
        Msg::Camera(on) => {
            state.parts().1.hold_camera(on.then_some(DEVICE));
            Effects::none()
        }
        Msg::Row(key) => {
            state.press_row(key);
            Effects::none()
        }
        Msg::Visit { asked } => {
            let for_key = state.visit_begins(asked);
            let fx = step(
                state,
                Msg::Open(Page::Device(faraday_device::Page::FILES)),
                cx,
            );
            if for_key {
                fx.then(Msg::Device(faraday_device::Msg::VisitForKey))
            } else {
                fx
            }
        }
        Msg::KeyStands => step(
            state,
            Msg::Open(Page::Device(faraday_device::Page::WALLETS)),
            cx,
        ),
        // Files still shown: the flow the stick came in during is shown again; with none kept,
        // the person stays on Files (FLOWS, "Pulling the stick"), and a vault sealed for the
        // visit is unlocked, as `main` did.
        Msg::Pulled(unlock) => {
            let on_files = state.frame().nav().shown() == Page::Device(faraday_device::Page::FILES);
            match (state.take_after_visit(), unlock) {
                (Some(page), _) => step(state, Msg::Open(page), cx),
                (None, Some((file, name))) if on_files => Effects::none().out(Top::VaultFile(
                    file,
                    name,
                    faraday_kernel::feature::VaultAsk::Unlock,
                )),
                _ => Effects::none(),
            }
        }
        Msg::UnlockAndBack => {
            let shown = state.frame().nav().shown();
            state.unlock_from(shown);
            let vaults = Page::Vaults(faraday_vaults::Page::Vaults);
            step(state, Msg::Open(vaults), cx)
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
            step(
                state,
                Msg::Open(Page::Settings(faraday_settings::Page::Settings)),
                cx,
            )
        }
        // Set the time done while Settings is still shown: the page that asked is shown again,
        // by the way back it was left by (F63).
        Msg::SetTimeDone => match state.take_after_set_time() {
            Some(page) if matches!(state.frame().nav().shown(), Page::Settings(_)) => {
                shown_again(state, page, cx)
            }
            _ => Effects::none(),
        },
        Msg::Press(AppPress::Back) => back(state, cx),
        Msg::Press(AppPress::Forward) => {
            let left = state.parts().1.nav_mut().forward();
            left_settings(left, state)
        }
        Msg::Press(AppPress::Shift) => osk(state, OskAct::Shift),
        Msg::Press(AppPress::ShiftOff) => osk(state, OskAct::ShiftOff),
        Msg::Press(AppPress::Symbols) => osk(state, OskAct::Symbols),
        // Show and Hide are rows of the ⋮ too, which they put away (S17).
        Msg::Press(AppPress::KeyboardShow) => {
            state.parts().1.take_menus();
            osk(state, OskAct::Show)
        }
        Msg::Press(AppPress::KeyboardHide) => {
            state.parts().1.take_menus();
            osk(state, OskAct::Hide)
        }
        Msg::Press(AppPress::Keyboard) => osk(state, OskAct::Toggle),
        // The bar's menus, one at a time: a press on another button puts the standing one away.
        Msg::Press(
            press @ (AppPress::More
            | AppPress::PowerMenu
            | AppPress::ModeMenu
            | AppPress::StartMenu),
        ) => {
            let sheet = match press {
                AppPress::More => FrameSheet::Menu,
                AppPress::PowerMenu => FrameSheet::PowerMenu,
                AppPress::StartMenu => FrameSheet::StartMenu,
                _ => FrameSheet::ModeMenu,
            };
            let frame = state.parts().1;
            let was = frame.menu();
            frame.take_menus();
            // A press on the button of the menu standing puts it away.
            if was != Some(sheet) {
                cover(frame, Some(sheet));
            }
            hide_under(Some(sheet))
        }
        // A press on a destination goes to the tab's flow in progress while it has one (the
        // tab's press cycle, WORKSPACE §16).
        Msg::Press(AppPress::Open(page)) => {
            state.parts().1.take_menus();
            let to = tab_press(state, page, &cx.view);
            step(state, Msg::Open(to), cx)
        }
        // Any other press puts the menu away first, then does what it says (S17).
        Msg::Press(press) => {
            // A fact a page lays (the pane's scan ended by a menu) puts no menu away.
            if !matches!(&press, AppPress::Device(p) if p.is_laid()) {
                state.parts().1.take_menus();
            }
            <App as Feature>::update(state, Msg::of_press(press), cx)
        }
    }
}

/// A sheet that comes over the page takes every secret off the screen, and they stay off when it
/// is put away: Lock and its ask, Power, Restart, Uninstall, Devices, New input and the idle
/// warning. The menu and the guide leave a secret shown as it is: neither is a risk to it, and the
/// person comes back to it as they left it (F349).
fn hide_under(sheet: Option<FrameSheet>) -> Effects<Msg, Top> {
    match sheet {
        Some(sheet) if sheet.is_menu() => Effects::none(),
        None | Some(FrameSheet::Guide) => Effects::none(),
        Some(_) => Effects::none().out(Top::Hide),
    }
}

/// A sheet comes up in its place of the stack. The Lock sheet and the Power sheet replace the Devices sheet: the
/// press that waited under it is dropped by the composite, and the sheet goes from the stack so
/// it does not come back empty when the Lock sheet is put away. A New input sheet waits under
/// it and stays.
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
/// under another sheet does not come back (06 §4.5, S17).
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

/// Back goes first to the top sheet of the frame's stack, then to an open row's details, then one
/// page back (06 §4.3).
fn back(state: &mut DeviceApp, cx: &Ctx<'_>) -> Effects<Msg, Top> {
    // With no sheet up, Back over an open row's details closes them: the page stays.
    if state.frame().sheets().is_empty() && !state.device().sweep_open() && state.close_row() {
        return Effects::none();
    }
    match state.frame().sheets().first() {
        // The power feature's own sheets: Away puts the sheet away in its state and tells the
        // frame.
        Some(FrameSheet::Lock | FrameSheet::LockAsk | FrameSheet::IdleWarn | FrameSheet::Power) => {
            <App as Feature>::update(
                state,
                Msg::Device(faraday_device::Msg::Power(faraday_power::Msg::Press(
                    faraday_power::Press::Away,
                ))),
                cx,
            )
        }
        // The New input sheet stays until the device is decided (F202): Back and Escape do
        // nothing over it.
        Some(FrameSheet::NewInput) => Effects::none(),
        // The Devices sheet is put away, and the feature drops the press that waited under it
        // (`Notice::Left`) so a later press brings the sheet up again.
        Some(FrameSheet::Devices) => {
            take_out(state.parts().1, FrameSheet::Devices);
            // Devices alone is told: Back leaves no page, so no other child's notice applies.
            <App as Feature>::update(state, Msg::Device(faraday_device::Msg::devices_away()), cx)
        }
        Some(_) => {
            state.parts().1.front(None);
            Effects::none()
        }
        // New key's worksheet goes back a card at a time; its first card's Back shows New key's
        // Start.
        None if matches!(state.frame().nav().shown(), Page::Device(p) if p.is_new_key())
            && state.device().keys().codex_shares().card_before().is_some() =>
        {
            Effects::none().then(Msg::Device(faraday_device::Msg::sheet_back()))
        }
        // Back over the open Secret out sheet is its Cancel: the page stays.
        None if state.device().secrets_open() => {
            Effects::none().then(Msg::Device(faraday_device::Msg::secrets_cancel()))
        }
        // Back over the open Sweep sheet closes it and erases its key: the page stays.
        None if state.device().sweep_open() => {
            Effects::none().then(Msg::Device(faraday_device::Msg::sweep_close()))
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
        None => {
            let left = state.parts().1.nav_mut().back();
            if let Some(Page::Device(left)) = left {
                state.parts().0.left_flow(left);
            }
            left_settings(left, state)
        }
    }
}

/// `page`, left for another owner's page, shown again by the way back it was left by.
fn shown_again(state: &mut DeviceApp, page: Page, cx: &Ctx<'_>) -> Effects<Msg, Top> {
    // What was gone to on the way comes off the trail, with what was opened from it.
    let nav = state.parts().1.nav_mut();
    let left = nav.return_to(page).or_else(|| nav.back());
    let fx = left_settings(left, state);
    if state.frame().nav().shown() == page {
        fx
    } else {
        fx.and(step(state, Msg::Open(page), cx))
    }
}

/// A page left by the navigation: where it was the settings owner's, and the page shown now is
/// not, the owner is told (A13), so what its screen held goes and the frame and the owner stay
/// in step (06 §4.4). The device composite's pages hold nothing a feature's screen needs yet.
fn left_settings(left: Option<Page>, state: &DeviceApp) -> Effects<Msg, Top> {
    // Any page left for another (a device page, or a vault page whose GPG key offered its
    // revocation) puts the Secret out sheet it offered, and the Sweep sheet up over it, off the
    // screen: `App::update` does it, as the page shown changes.
    left_page(left, state)
}

fn left_page(left: Option<Page>, state: &DeviceApp) -> Effects<Msg, Top> {
    let shown = state.frame().nav().shown();
    match left {
        Some(Page::Settings(_)) if !matches!(shown, Page::Settings(_)) => {
            Effects::none().out(Top::SettingsLeft)
        }
        // The record's page under the Secure Boot keys sheet stays as it is until the person is
        // back, or leaves for another page (`secure_boot_page_changed`).
        Some(Page::Vaults(_)) if state.device().secure_boot_open() => Effects::none(),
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
    }
}

/// What the device composite tells the app: a page to show or a sheet to put up is the app's
/// own message, an ending goes to the runtime.
fn out(out: faraday_device::Out) -> Route<Msg, Top> {
    use faraday_device::Out;
    match out {
        Out::Open(page) => Route::To(Msg::Open(Page::Device(page))),
        Out::Visit => Route::To(Msg::Visit { asked: false }),
        Out::VisitAsked => Route::To(Msg::Visit { asked: true }),
        Out::KeyStands => Route::To(Msg::KeyStands),
        Out::Pulled(unlock) => Route::To(Msg::Pulled(unlock)),
        Out::Vaults => Route::To(Msg::Open(Page::Vaults(faraday_vaults::Page::Vaults))),
        Out::Settings => Route::To(Msg::Open(Page::Settings(faraday_settings::Page::Settings))),
        Out::SettingsAt(at) => Route::Up(Top::SettingsFound(at)),
        Out::Front(sheet) => Route::To(Msg::Front(sheet)),
        Out::Away(sheet) => Route::To(Msg::Away(sheet)),
        Out::Row(key) => Route::To(Msg::Row(key)),
        Out::Top(top) => Route::Up(top),
        // The device app has no Practice and no strip: a sample asked for is dropped (09 §2.1).
        // quiet: no press: the device app has no strip to load a sample.
        Out::Sample(_) => Route::Drop,
        // A flow that ends lands on the page it was first begun from.
        Out::Leave(_) => Route::To(Msg::Leave),
        // The frame records the device composite as the camera's holder (06 §6.2).
        Out::Camera(on) => Route::To(Msg::Camera(on)),
    }
}

#[cfg(test)]
mod tests {
    use faraday_app_test::{TestView, seen};
    use faraday_kernel::{Carried, Gate};
    use faraday_port::Text;
    use faraday_port::devices::{Edid, Interface, UsbDevice};

    use super::*;

    /// Sends `msg` through the app and everything it sends itself, as the runtime does.
    fn send(state: &mut DeviceApp, msg: Msg, view: &TestView) {
        let mut waiting = vec![msg];
        while let Some(msg) = waiting.pop() {
            let fx = route::<App>(state, msg, &view.ctx());
            waiting.extend(seen(fx).thens);
        }
    }

    /// A key kept nowhere: a Lock asks first.
    fn something_to_lose() -> faraday_kernel::Holds {
        faraday_kernel::Holds {
            asks_first: faraday_kernel::Losses::one(faraday_kernel::Loss::new("test.loss", |s| {
                s.flow_loss_key_nowhere
            })),
            ..faraday_kernel::Holds::NONE
        }
    }

    /// A machine whose screen is an ordinary monitor, so no reminder is due at start.
    fn on_a_monitor() -> TestView {
        TestView::device().with_machine(|m| {
            let mut e = [0u8; 128];
            e[..8].copy_from_slice(&[0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0]);
            e[54 + 3] = 0xfc;
            for (i, b) in b"Monitor".iter().enumerate() {
                e[54 + 5 + i] = *b;
            }
            m.screen = Some(Edid(e));
        })
    }

    fn started(view: &TestView) -> DeviceApp {
        <App as Feature>::start(&mut Carried::empty(), &view.ctx()).0
    }

    fn kvm() -> UsbDevice {
        UsbDevice {
            port: Text::of("1-2"),
            vendor: 0x1d6b,
            product: 0x0104,
            manufacturer: Text::new(),
            name: Text::of("PiKVM"),
            interfaces: vec![Interface {
                class: 3,
                subclass: 0,
                protocol: 1,
            }],
        }
    }

    /// A message to the codex32 worksheet, through the app.
    fn sheet(msg: faraday_codex_shares::Msg) -> Msg {
        Msg::Device(faraday_device::Msg::Keys(
            faraday_keys_area::Msg::CodexShares(msg),
        ))
    }

    fn typing(state: &mut DeviceApp, text: &str, view: &TestView) {
        for c in text.chars() {
            send(
                state,
                sheet(faraday_codex_shares::Msg::Key(
                    faraday_port::event::Key::Char(c),
                )),
                view,
            );
        }
    }

    /// New key's page shown with the worksheet open on its Entropy-less first rolls: the name
    /// `name`, the dice way, one roll entered.
    fn rolled(view: &TestView) -> DeviceApp {
        use faraday_codex_shares::Press as Sheet;
        let mut state = started(view);
        let page = faraday_device::Page::Keys(faraday_keys_area::Page::KeyGen);
        send(&mut state, Msg::Open(Page::Device(page)), view);
        send(
            &mut state,
            Msg::Device(faraday_device::Msg::Keys(
                faraday_keys_area::Msg::OpenCodex32,
            )),
            view,
        );
        send(&mut state, sheet(Sheet::Next.into()), view);
        typing(&mut state, "name", view);
        send(&mut state, sheet(Sheet::Next.into()), view);
        send(&mut state, sheet(Sheet::Next.into()), view);
        send(
            &mut state,
            sheet(faraday_codex_shares::Msg::Typed(Sheet::Face(2))),
            view,
        );
        let sheet = state.device().keys().codex_shares();
        assert!(sheet.open() && sheet.make().seq_len() > 0);
        state
    }

    /// The ask over the worksheet, its rolls still in, answered Discard.
    fn discarded(state: &mut DeviceApp, view: &TestView) {
        let worksheet = state.device().keys().codex_shares();
        assert!(worksheet.asking() && worksheet.make().seq_len() > 0);
        send(
            state,
            sheet(faraday_codex_shares::Press::Discard.into()),
            view,
        );
    }

    /// Invariant: Done on the loaded key's Made card ends New key's flow: the worksheet is gone and the app answers without a panic, back on the page before New key.
    /// Regression: Done sends a leave the product does not route, so the press panics the device app.
    /// Owner: app
    #[test]
    fn done_on_the_made_card_ends_the_flow_without_a_panic() {
        use faraday_codex_shares::Press as Sheet;
        let view = TestView::device().with_selftest_passed();
        let mut state = started(&view);
        let page = faraday_device::Page::Keys(faraday_keys_area::Page::KeyGen);
        send(&mut state, Msg::Open(Page::Device(page)), &view);
        send(
            &mut state,
            Msg::Device(faraday_device::Msg::Keys(
                faraday_keys_area::Msg::OpenCodex32,
            )),
            &view,
        );
        send(&mut state, sheet(Sheet::Next.into()), &view);
        typing(&mut state, "name", &view);
        send(&mut state, sheet(Sheet::Next.into()), &view);
        send(&mut state, sheet(Sheet::Way(1).into()), &view);
        send(&mut state, sheet(Sheet::Next.into()), &view);
        typing(&mut state, "320zyxwvutsrqpnmlkjhgfedca", &view);
        typing(&mut state, "acdefghjklmnpqrstuvwxyz023", &view);
        send(&mut state, sheet(Sheet::Next.into()), &view);
        send(&mut state, sheet(Sheet::Next.into()), &view);
        let n = state
            .device()
            .keys()
            .codex_shares()
            .make()
            .strings()
            .map_or(0, <[_]>::len);
        for _ in 0..n * 2 {
            send(&mut state, sheet(Sheet::Skip.into()), &view);
        }
        send(
            &mut state,
            sheet(faraday_codex_shares::Msg::Loaded(Ok(None))),
            &view,
        );
        assert!(state.device().keys().codex_shares().make().locked());
        send(&mut state, sheet(Sheet::Next.into()), &view);
        assert!(!state.device().keys().codex_shares().open());
        assert!(matches!(
            state.frame().nav().shown(),
            Page::Device(faraday_device::Page::Home)
        ));
    }

    /// A secret offered on New key's page.
    fn offered(state: &mut DeviceApp, view: &TestView) {
        let page = faraday_device::Page::Keys(faraday_keys_area::Page::KeyGen);
        send(state, Msg::Open(Page::Device(page)), view);
        let secret = faraday_kernel::SecretOut::new(
            "seed.txt",
            faraday_port::bytes::Bytes::new(b"abandon abandon about".to_vec()),
            "a seed",
            "all of it",
        );
        send(
            state,
            Msg::Device(faraday_device::Msg::secrets_offer(secret)),
            view,
        );
        assert!(state.device().secrets_open());
    }

    /// Invariant: Back over the open Secret out sheet closes it and wipes the secret (the person's discard), and the page under it stays; the next Back leaves the page. Leaving the page for another by the app's navigation takes the sheet off the screen and keeps its secret: the sheet is up again when the page is shown again, and a lock wipes it.
    /// Regression: The sheet and its seed stayed drawn over the next page; or leaving the page wiped the secret, so the person coming back had to make it again (A13).
    /// Owner: app
    #[test]
    fn back_closes_the_secret_sheet_and_leaving_the_page_keeps_it() {
        let view = TestView::device();
        let mut state = started(&view);
        offered(&mut state, &view);
        let page = state.frame().nav().shown();
        send(&mut state, Msg::Press(AppPress::Back), &view);
        assert!(!state.device().secrets_open());
        assert!(!faraday_kernel::AtLock::holds(state.device()).typed);
        assert_eq!(state.frame().nav().shown(), page);

        offered(&mut state, &view);
        send(
            &mut state,
            Msg::Open(Page::Device(faraday_device::Page::Home)),
            &view,
        );
        assert!(!state.device().secrets_open());
        assert!(faraday_kernel::AtLock::holds(state.device()).typed);
        send(&mut state, Msg::Open(page), &view);
        assert!(state.device().secrets_open(), "up again on its page");
        send(
            &mut state,
            Msg::Open(Page::Device(faraday_device::Page::Home)),
            &view,
        );
        faraday_kernel::AtLock::at_lock(&mut state);
        assert!(!faraday_kernel::AtLock::holds(state.device()).typed);
    }

    /// Invariant: Back from the codex32 worksheet's first card asks while it holds rolls and drops nothing; Discard there, the person's, drops the worksheet with them.
    /// Regression: The worksheet stays up over the next page with its rolls and strings after the person went back out of it, until the device is locked.
    /// Owner: app
    #[test]
    fn back_out_of_new_keys_page_drops_the_worksheet() {
        let view = TestView::device();
        let mut state = rolled(&view);
        // Back goes a card at a time (Enter, Entropy, Identifier, Scheme); the first card's asks.
        for _ in 0..4 {
            send(&mut state, Msg::Press(AppPress::Back), &view);
        }
        discarded(&mut state, &view);
        let sheet = state.device().keys().codex_shares();
        assert!(!sheet.open() && !sheet.make().entered_any() && sheet.make().seq_len() == 0);
    }

    /// Invariant: Back on a later card of the codex32 worksheet shows the card before with the rolls still there; on the first card it asks, and Discard drops the worksheet, nothing of it held, and New key's Start shows; Back again leaves New key's page.
    /// Regression: Back on any card leaves the page and drops the worksheet with the person's rolls.
    /// Owner: app
    #[test]
    fn back_goes_one_card_at_a_time() {
        use faraday_codex_shares::Card;
        let view = TestView::device();
        let mut state = rolled(&view);
        let new_key = state.frame().nav().shown();
        send(&mut state, Msg::Press(AppPress::Back), &view);
        let sheet = state.device().keys().codex_shares();
        assert_eq!(sheet.make().open(), Some(Card::Entropy));
        assert!(sheet.open() && sheet.make().seq_len() > 0);
        assert_eq!(state.frame().nav().shown(), new_key);
        send(&mut state, Msg::Press(AppPress::Back), &view);
        assert_eq!(
            state.device().keys().codex_shares().make().open(),
            Some(Card::Identifier)
        );
        send(&mut state, Msg::Press(AppPress::Back), &view);
        let sheet = state.device().keys().codex_shares();
        assert_eq!(sheet.make().open(), Some(Card::Scheme));
        assert!(sheet.make().seq_len() > 0);
        // The first card's Back asks, and Discard shows New key's Start; the next Back leaves.
        send(&mut state, Msg::Press(AppPress::Back), &view);
        discarded(&mut state, &view);
        let sheet = state.device().keys().codex_shares();
        assert!(!sheet.open() && !sheet.make().entered_any() && sheet.make().seq_len() == 0);
        assert_eq!(state.frame().nav().shown(), new_key);
        send(&mut state, Msg::Press(AppPress::Back), &view);
        assert_ne!(state.frame().nav().shown(), new_key);
    }

    /// Invariant: A page of the keys area or of the wallets area left by the app's own navigation, for any other page, ends the press that waited for the device check, so its late answer goes up as nobody's and opens nothing; and an area's scan ask never makes the app panic.
    /// Regression: The keys area's `Msg::Left` did not clear its record, or the root sent no `wallets_left` (or the device composite did not wipe on it) when a wallets page was left, so a Show answered after the page was left still opened its words.
    /// Owner: app
    #[test]
    fn a_page_left_ends_the_ask_of_its_area() {
        let view = on_a_monitor();
        let gate = Gate::app(1);
        let cleared_up = |state: &mut DeviceApp| {
            let mut outs = Vec::new();
            let mut waiting = vec![Msg::Device(faraday_device::Msg::Cleared(gate))];
            while let Some(msg) = waiting.pop() {
                let fx = seen(route::<App>(state, msg, &view.ctx()));
                outs.extend(fx.outs);
                waiting.extend(fx.thens);
            }
            outs.iter()
                .any(|o| matches!(o, Top::Cleared(g) if *g == gate))
        };
        let mut state = started(&view);
        send(
            &mut state,
            devices(faraday_devices::Msg::Usb(vec![kvm()])),
            &view,
        );
        let page = faraday_device::Page::Keys(faraday_keys_area::Page::KeyGen);
        send(&mut state, Msg::Open(Page::Device(page)), &view);
        // The child asks as its Show press does (the page's words are not made here).
        let ask = faraday_keys_area::Ask::Reveal(faraday_keys_area::Asker::KeyGen, gate);
        send(
            &mut state,
            Msg::Device(faraday_device::Msg::Keys(faraday_keys_area::Msg::Asked(
                ask,
            ))),
            &view,
        );
        assert_eq!(waiting(&state), Some(gate));
        // Another page opens: New key is left, and the answer that comes is nobody's.
        send(
            &mut state,
            Msg::Open(Page::Device(faraday_device::Page::Home)),
            &view,
        );
        assert!(cleared_up(&mut state));
        // The same for a wallets page: Back up asks for a reveal, then the person goes to another
        // wallets page (Create), which is left as well.
        let backup = faraday_device::Page::Wallets(faraday_wallets_area::Page::Backup);
        send(&mut state, Msg::Open(Page::Device(backup)), &view);
        let ask = faraday_wallets_area::Ask::Reveal(faraday_wallets_area::Asker::Backup, gate);
        send(
            &mut state,
            Msg::Device(faraday_device::Msg::Wallets(
                faraday_wallets_area::Msg::Asked(ask),
            )),
            &view,
        );
        assert_eq!(waiting(&state), Some(gate));
        let create = faraday_device::Page::Wallets(faraday_wallets_area::Page::Create);
        send(&mut state, Msg::Open(Page::Device(create)), &view);
        assert!(cleared_up(&mut state));
        // A scan an area asks for goes to the scan feature.
        let scan = faraday_device::Ask::Scan(faraday_kernel::ScanFor::Key);
        send(
            &mut state,
            Msg::Device(faraday_device::Msg::AreaAsked(
                faraday_device::Area::Keys,
                scan,
            )),
            &view,
        );
    }

    fn devices(msg: faraday_devices::Msg) -> Msg {
        Msg::Device(faraday_device::Msg::Devices(msg))
    }

    fn waiting(state: &DeviceApp) -> Option<Gate> {
        state.device().devices().waiting()
    }

    /// Invariant: With a capture device held, a vault owner's ask waits for the Devices sheet and is answered up to the vault owner only when the hold ends; with none held it is answered at once.
    /// Regression: The vault owner's ask was dropped or answered while a capture device was held, so an eye showed a secret on a screen that could be captured.
    /// Owner: app
    #[test]
    fn a_vault_ask_waits_for_a_held_capture_device_and_is_answered_up() {
        use faraday_runtime::Root;
        let view = on_a_monitor();
        #[expect(
            clippy::disallowed_methods,
            reason = "the test makes a gate of the vault owner's space to see it routed"
        )]
        let gate = Gate::of_vaults(1).unwrap_or(Gate::app(0));
        let ask = |state: &mut DeviceApp, msg: Msg| {
            let mut outs = Vec::new();
            let mut waiting = vec![msg];
            while let Some(msg) = waiting.pop() {
                let fx = seen(route::<App>(state, msg, &view.ctx()));
                outs.extend(fx.outs);
                waiting.extend(fx.thens);
            }
            outs
        };
        let reveal = || match crate::Device.reveal_asked(gate) {
            Some(faraday_runtime::Addr::App(msg)) => msg,
            _ => panic!("the device product gives the ask to the app"),
        };
        let cleared = |outs: &[Top]| {
            outs.iter()
                .any(|o| matches!(o, Top::Cleared(g) if *g == gate))
        };
        // Nothing held: answered at once.
        let mut state = started(&view);
        assert!(cleared(&ask(&mut state, reveal())));
        // A capture device held: nothing is answered until it goes.
        let mut state = started(&view);
        let _ = ask(&mut state, devices(faraday_devices::Msg::Usb(vec![kvm()])));
        assert!(!cleared(&ask(&mut state, reveal())));
        assert_eq!(waiting(&state), Some(gate));
        let _ = ask(&mut state, devices(faraday_devices::Msg::Usb(Vec::new())));
        assert!(cleared(&ask(
            &mut state,
            devices(faraday_devices::Press::Check.into())
        )));
    }

    /// Invariant: Every way off a vault page (a destination, Settings, which Set the time from a vault page goes through, Back) gives the runtime a vault-owner left, and staying within the vault pages gives none.
    /// Regression: The frame never told the vault owner its page was left, so a vault page's secrets and codes outlived it.
    /// Owner: app
    #[test]
    fn leaving_the_vault_pages_by_any_way_is_told_to_the_runtime() {
        let view = TestView::device();
        let vaults = Page::Vaults(faraday_vaults::Page::Vaults);
        let left = |outs: &[Top]| outs.iter().any(|o| matches!(o, Top::VaultsLeft));
        let run = |state: &mut DeviceApp, msg: Msg| {
            let mut outs = Vec::new();
            let mut waiting = vec![msg];
            while let Some(msg) = waiting.pop() {
                let fx = seen(route::<App>(state, msg, &view.ctx()));
                outs.extend(fx.outs);
                waiting.extend(fx.thens);
            }
            outs
        };
        let mut state = started(&view);
        let _ = run(&mut state, Msg::Open(vaults));
        // Within the vault pages: not left.
        let codes = Page::Vaults(faraday_vaults::Page::Codes);
        assert!(!left(&run(&mut state, Msg::Open(codes))));
        for page in [
            Page::Device(faraday_device::Page::Home),
            Page::Settings(faraday_settings::Page::Settings),
        ] {
            let _ = run(&mut state, Msg::Open(vaults));
            assert!(left(&run(&mut state, Msg::Open(page))));
        }
        let _ = run(&mut state, Msg::Open(vaults));
        assert!(left(&run(&mut state, Msg::Press(AppPress::Back))));
        assert!(!left(&run(&mut state, Msg::Press(AppPress::Forward))));
    }

    /// Invariant: A refusal of the device check reaches the product: a press of Continue anyway nobody asked for is refused, never swallowed.
    /// Regression: The product's Refusal was empty, so the device check's refusal broke the build and had nowhere to go.
    /// Owner: app
    #[test]
    fn the_device_checks_refusal_reaches_the_product() {
        let view = TestView::device();
        let (state, _) = <App as Feature>::start(&mut Carried::empty(), &view.ctx());
        let msg = Msg::Device(faraday_device::Msg::Devices(
            faraday_devices::Press::LetThrough.into(),
        ));
        assert!(matches!(
            <App as Feature>::refuses(&state, &msg, &view.ctx().view),
            Some(Refusal::Device(faraday_device::Refusal::Devices(
                faraday_devices::Refusal::NotAsked
            )))
        ));
    }

    /// Invariant: The Devices sheet's Power off puts the Power dialog in the Devices sheet's place, and nothing ends before the dialog is answered.
    /// Regression: The Power dialog came up under the Devices sheet, which stayed on top and left Power off pressing nothing.
    /// Owner: app
    /// Holds: main `state.rs:2532` (`PowerAsk` replaces the Devices sheet).
    #[test]
    fn the_devices_sheets_power_off_replaces_it_with_the_power_dialog() {
        let view = on_a_monitor().with_outbox_file();
        let mut state = started(&view);
        send(
            &mut state,
            devices(faraday_devices::Msg::Usb(vec![kvm()])),
            &view,
        );
        assert!(state.frame().sheets().contains(&FrameSheet::Devices));
        let mut waiting = vec![devices(faraday_devices::Press::PowerOff.into())];
        let mut tops = Vec::new();
        while let Some(msg) = waiting.pop() {
            let fx = seen(route::<App>(&mut state, msg, &view.ctx()));
            tops.extend(fx.outs);
            waiting.extend(fx.thens);
        }
        assert_eq!(state.frame().sheets(), [FrameSheet::Power]);
        assert!(!tops.iter().any(|o| matches!(o, Top::End(_))));
    }

    /// Invariant: The press that waited under the Devices sheet is dropped when the Lock sheet comes up over it, and the sheet does not come back when the Lock sheet is put away.
    /// Regression: A press made before the lock was asked was answered by Check again after Away, and the notice never reached the device check.
    /// Owner: app
    #[test]
    fn a_lock_sheet_drops_the_press_that_waited_under_the_devices_sheet() {
        let view = on_a_monitor().with_holds(something_to_lose());
        let mut state = started(&view);
        send(
            &mut state,
            devices(faraday_devices::Msg::Usb(vec![kvm()])),
            &view,
        );
        send(
            &mut state,
            devices(faraday_devices::Msg::Reveal(Gate::app(1))),
            &view,
        );
        assert_eq!(waiting(&state), Some(Gate::app(1)));
        assert!(state.frame().sheets().contains(&FrameSheet::Devices));

        send(
            &mut state,
            Msg::Device(faraday_device::Msg::Power(faraday_power::Msg::Lock {
                asks_first: true,
            })),
            &view,
        );
        assert_eq!(waiting(&state), None);
        assert_eq!(state.frame().sheets(), [FrameSheet::LockAsk]);
        send(&mut state, Msg::Press(AppPress::Back), &view);
        assert!(state.frame().sheets().is_empty());
        assert_eq!(waiting(&state), None);
    }

    /// Invariant: Back or Escape over the Devices sheet puts it away and the feature forgets it was up, so the next press that shows a secret brings it up again; over New input they do nothing.
    /// Regression: The sheet went but the feature kept it as up, so every later press waited with nothing on screen; Escape over New input took away a sheet that stays until its device is decided.
    /// Owner: app
    #[test]
    fn back_puts_the_devices_sheet_away_and_leaves_new_input() {
        let view = on_a_monitor();
        let mut state = started(&view);
        send(
            &mut state,
            devices(faraday_devices::Msg::Usb(vec![kvm()])),
            &view,
        );
        send(
            &mut state,
            devices(faraday_devices::Msg::Reveal(Gate::app(1))),
            &view,
        );
        send(&mut state, Msg::Press(AppPress::Back), &view);
        assert!(state.frame().sheets().is_empty());
        assert_eq!(waiting(&state), None);
        assert!(!state.device().devices().devices_up());
        send(
            &mut state,
            devices(faraday_devices::Msg::Reveal(Gate::app(2))),
            &view,
        );
        assert_eq!(state.frame().sheets(), [FrameSheet::Devices]);
        assert_eq!(waiting(&state), Some(Gate::app(2)));

        // A New input sheet over it stays.
        send(&mut state, Msg::Front(Some(FrameSheet::NewInput)), &view);
        send(&mut state, Msg::Press(AppPress::Back), &view);
        assert_eq!(
            state.frame().sheets(),
            [FrameSheet::NewInput, FrameSheet::Devices]
        );
    }

    /// Invariant: A sheet the feature puts away goes by name: with the Lock sheet over New input, the New input entry goes and Back then puts the Lock sheet away.
    /// Regression: The feature's put-away took the top sheet, so the Lock sheet went and a stale New input entry swallowed Back.
    /// Owner: app
    #[test]
    fn a_sheet_put_away_by_name_leaves_what_is_over_it() {
        let view = on_a_monitor().with_holds(something_to_lose());
        let mut state = started(&view);
        send(&mut state, Msg::Front(Some(FrameSheet::NewInput)), &view);
        send(
            &mut state,
            Msg::Device(faraday_device::Msg::Power(faraday_power::Msg::Lock {
                asks_first: true,
            })),
            &view,
        );
        assert_eq!(
            state.frame().sheets(),
            [FrameSheet::LockAsk, FrameSheet::NewInput]
        );
        send(&mut state, Msg::Away(FrameSheet::NewInput), &view);
        assert_eq!(state.frame().sheets(), [FrameSheet::LockAsk]);
        send(&mut state, Msg::Press(AppPress::Back), &view);
        assert!(state.frame().sheets().is_empty());
    }

    /// Invariant: Check again sends the waiting press through the hold again: with a reminder still due it stays held and the Devices sheet stays up.
    /// Regression: Pulling the KVM and pressing Check again answered the press at once and the wireless receiver's reminder was never shown.
    /// Owner: app
    #[test]
    fn check_again_keeps_the_press_held_while_a_reminder_is_due() {
        let view = on_a_monitor();
        let mut state = started(&view);
        let receiver = UsbDevice {
            port: Text::of("1-3"),
            vendor: 0x046d,
            product: 0xc52b,
            name: Text::of("Wireless Receiver"),
            ..kvm()
        };
        send(
            &mut state,
            devices(faraday_devices::Msg::Usb(vec![kvm(), receiver.clone()])),
            &view,
        );
        send(
            &mut state,
            devices(faraday_devices::Msg::Reveal(Gate::app(1))),
            &view,
        );
        send(
            &mut state,
            devices(faraday_devices::Msg::Usb(vec![receiver])),
            &view,
        );
        send(
            &mut state,
            devices(faraday_devices::Press::Check.into()),
            &view,
        );
        assert_eq!(waiting(&state), Some(Gate::app(1)));
        assert!(state.device().devices().devices_up());
        assert_eq!(state.frame().sheets(), [FrameSheet::Devices]);
    }

    /// Invariant: A menu with another sheet over it does not come back when that sheet is put away.
    /// Regression: The Lock sheet comes up over the open menu, and putting it away shows the menu again.
    /// Owner: app
    #[test]
    fn a_menu_hidden_under_another_sheet_does_not_come_back() {
        let view = on_a_monitor();
        let mut state = started(&view);
        send(&mut state, Msg::Press(AppPress::More), &view);
        send(&mut state, Msg::Front(Some(FrameSheet::NewInput)), &view);
        assert_eq!(
            state.frame().sheets(),
            [FrameSheet::NewInput, FrameSheet::Menu]
        );
        send(&mut state, Msg::Away(FrameSheet::NewInput), &view);
        assert!(state.frame().sheets().is_empty());
    }

    /// Invariant: Every sheet that comes over the page and is a risk or a new screen (Lock and its ask, Power, Devices, New input) tells every feature to take its secrets off the screen; the menu, the guide and putting a sheet away tell nothing.
    /// Regression: A password shown inside a vault stayed held when a sheet came over the page, and under New input or Devices stayed drawn, where `main` dropped it; or the guide or the menu closed a secret the person had shown.
    /// Owner: app
    #[test]
    fn every_sheet_over_the_page_hides_secrets() {
        let view = on_a_monitor();
        let mut state = started(&view);
        let hides = |state: &mut DeviceApp, sheet: Option<FrameSheet>| {
            seen(route::<App>(state, Msg::Front(sheet), &view.ctx()))
                .outs
                .iter()
                .any(|o| matches!(o, Top::Hide))
        };
        for sheet in [
            FrameSheet::LockAsk,
            FrameSheet::Power,
            FrameSheet::Devices,
            FrameSheet::NewInput,
        ] {
            assert!(hides(&mut state, Some(sheet)), "{sheet:?}");
        }
        for sheet in [FrameSheet::Guide, FrameSheet::Menu] {
            assert!(!hides(&mut state, Some(sheet)), "{sheet:?}");
        }
        assert!(!hides(&mut state, None));
    }

    /// Invariant: The app's carry reaches the lock feature: after the lock feature began an idle lock, the carry the app puts holds what was locked and the idle time, for the next build to start from; the devices' counts go the same way.
    /// Regression: The product's `carry` is the default, so nothing the features put crosses a lock.
    /// Owner: app
    /// Holds: 05 §7.4 (the app composite calls each child's `carry`).
    #[test]
    fn the_apps_carry_reaches_its_features() {
        let view = |now| {
            TestView::device()
                .with_idle(30, 60)
                .with_now(now)
                .with_holds(faraday_kernel::Holds {
                    kept: true,
                    ..faraday_kernel::Holds::NONE
                })
        };
        let mut state = started(&view(0));
        let tick = faraday_kernel::Notice::Facts(faraday_kernel::FactsChanged::Time);
        let _ = <App as Feature>::notice(&mut state, &tick, &view(0).ctx());
        let _ = <App as Feature>::notice(&mut state, &tick, &view(30 * 60_000).ctx());
        let mut into = Carried::empty();
        <App as Feature>::carry(&mut state, &mut into);
        assert_eq!(
            into.take::<faraday_power::Locked>(faraday_power::LOCKED),
            Some(faraday_power::Locked::Idle(30 * 60_000))
        );
        assert!(
            into.take::<faraday_devices::Counts>(faraday_devices::COUNTS)
                .is_some()
        );
    }
}
