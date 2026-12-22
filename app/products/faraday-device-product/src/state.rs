use faraday_kernel::{AtLock, Frame};

use crate::Page;

/// The device app's `App` (06 §4.1).
#[derive(AtLock)]
pub struct DeviceApp {
    #[lock(kept)]
    device: faraday_device::State,
    #[lock(public)]
    frame: Frame<Page>,
    /// The on-screen keyboard's Shift and symbol layer (04 §12.6.7, K20).
    #[lock(session)]
    osk_shift: bool,
    #[lock(session)]
    osk_symbols: bool,
    /// The key whose row stands open on a page, its details in the page's second pane
    /// (`docs/SESSION-PANE.md` §2).
    #[lock(session)]
    open_row: OpenRow,
    /// The page the wide window's keyboard button brought the keyboard up on, if it is up
    /// (04 §12.6.7, K20); it is put away by leaving that page.
    #[lock(session)]
    keyboard_up: KeyboardUp,
    /// The small panel's Hide keyboard was pressed, and no field or Show since.
    #[lock(session)]
    keyboard_down: bool,
    /// The flow page a stick's visit left for Files, shown again when the stick is pulled with
    /// Files still shown (FLOWS, "Pulling the stick"). A lock builds the app again without it.
    #[lock(public)]
    after_visit: faraday_device::AfterVisit<Page>,
    /// The page GPG's sign sheet asked Set the time from, shown again when Set the time is done
    /// (F63); forgotten when Settings is left any other way. A lock builds the app again without
    /// it.
    #[lock(public)]
    after_set_time: Option<Page>,
    /// The page a vault's Unlock was asked from (`VaultAsk::UnlockAndBack`), shown again when the
    /// vault is open; forgotten when no vault page is shown. A lock builds the app again without
    /// it.
    #[lock(public)]
    after_unlock: Option<Page>,
    /// The page the Secret out sheet was up over when it was left: the sheet, kept off the screen
    /// with its secret, is up again when this page is shown again (A13). A lock builds the app
    /// again without it.
    #[lock(public)]
    secrets_page: Option<Page>,
    /// The page the Sweep sheet was up over when it was left: the sheet, kept off the screen with
    /// what was typed or read, is up again when this page is shown again (A13). A lock builds the
    /// app again without it.
    #[lock(public)]
    sweep_page: Option<Page>,
    /// The vault page the Secure Boot keys sheet was up over when it was left for Add randomness,
    /// Set the time or a stick's visit: the sheet is up again when this page is shown again, and
    /// goes down when another is. A lock builds the app again without it.
    #[lock(public)]
    secure_boot_page: Option<Page>,
}

/// Where the wide window's keyboard stands up: on this page only. A lock puts it away.
#[derive(Default)]
pub(crate) enum KeyboardUp {
    /// The keyboard is not up.
    #[default]
    Away,
    /// Up on this page.
    On(Page),
}

faraday_kernel::reset_at_lock!(KeyboardUp => KeyboardUp::Away);

/// The session pane's row that stands open, and the page it was opened on: the frame keeps it,
/// and its details show only while that page is shown. A lock closes it.
#[derive(Default)]
pub(crate) enum OpenRow {
    /// No row stands open.
    #[default]
    Closed,
    /// This row stands open on this page.
    On(Page, faraday_kernel::session::Opened),
}

faraday_kernel::reset_at_lock!(OpenRow => OpenRow::Closed);

impl DeviceApp {
    /// A build of the scope: the device composite and a frame showing Home.
    pub(crate) fn new(device: faraday_device::State) -> DeviceApp {
        DeviceApp {
            device,
            frame: Frame::new(Page::Device(faraday_device::Page::Home)),
            osk_shift: false,
            osk_symbols: false,
            open_row: OpenRow::default(),
            keyboard_up: KeyboardUp::default(),
            keyboard_down: false,
            after_visit: faraday_device::AfterVisit::default(),
            after_set_time: None,
            after_unlock: None,
            secrets_page: None,
            sweep_page: None,
            secure_boot_page: None,
        }
    }

    /// A stick's visit leaves the page shown for Files, asked for by a button of that page or
    /// begun by a stick that came in: whether it is Add a key's.
    pub(crate) fn visit_begins(&mut self, asked: bool) -> bool {
        self.after_visit.begin(self.frame.nav(), device_page, asked)
    }

    /// The page shown changed from `left`: whether the slot Add a key was begun for waits no more.
    pub(crate) fn visit_left(&mut self, left: Page) -> bool {
        let shown = device_page(self.frame.nav().shown());
        device_page(left).is_some_and(|left| self.after_visit.left(left, shown))
    }

    /// The page kept at the visit, taken: none once Files has been left.
    pub(crate) fn take_after_visit(&mut self) -> Option<Page> {
        let on_files = device_page(self.frame.nav().shown()) == Some(faraday_device::Page::FILES);
        self.after_visit.pulled(on_files)
    }

    /// A vault's Unlock is asked from the page shown, which is kept to go back to.
    pub(crate) fn unlock_from(&mut self, shown: Page) {
        self.after_unlock = Some(shown);
    }

    /// Whether a page waits for a vault to open.
    pub(crate) fn unlock_waited(&self) -> bool {
        self.after_unlock.is_some()
    }

    /// The page a vault's Unlock was asked from, taken.
    pub(crate) fn take_after_unlock(&mut self) -> Option<Page> {
        self.after_unlock.take()
    }

    /// No vault page is shown: the page kept for a vault's Unlock is forgotten.
    pub(crate) fn forget_after_unlock(&mut self) {
        if !matches!(self.frame.nav().shown(), Page::Vaults(_)) {
            self.after_unlock = None;
        }
    }

    /// Set the time is asked from the page shown, which is kept to go back to (F63).
    pub(crate) fn set_time_from(&mut self, shown: Page) {
        self.after_set_time = Some(shown);
    }

    /// The page Set the time was asked from, taken.
    pub(crate) fn take_after_set_time(&mut self) -> Option<Page> {
        self.after_set_time.take()
    }

    /// Settings is no longer shown: the page kept for Set the time is forgotten. True where that
    /// was a vault page and another page is shown, so the vault owner is told it was left after
    /// all.
    pub(crate) fn forget_after_set_time(&mut self) -> bool {
        let shown = self.frame.nav().shown();
        if matches!(shown, Page::Settings(_)) {
            return false;
        }
        matches!(self.after_set_time.take(), Some(p @ Page::Vaults(_)) if p != shown)
    }

    /// The page shown changed from `left`: where the Secure Boot keys sheet was up over `left`, it
    /// goes off the screen with it, and is up again when `left` is shown again (Back from Add
    /// randomness, Set the time done); when another page is shown instead it goes down. The
    /// device composite's message, if one is due, and whether the vault page was left after all,
    /// which its owner, not told while the sheet waited, is told then.
    pub(crate) fn secure_boot_page_changed(
        &mut self,
        left: Page,
    ) -> Option<(faraday_device::Msg, bool)> {
        let shown = self.frame.nav().shown();
        if self.device.secure_boot_open() {
            self.secure_boot_page = Some(left);
            return Some((faraday_device::Msg::secure_boot_left(), false));
        }
        if !self.device.secure_boot_away() {
            return None;
        }
        let over = self.secure_boot_page.take();
        if over == Some(shown) {
            return Some((faraday_device::Msg::secure_boot_back(), false));
        }
        let vaults_left = !matches!(shown, Page::Vaults(_));
        Some((faraday_device::Msg::secure_boot_close(), vaults_left))
    }

    /// The page shown changed from `left`: where the Secret out sheet was up over `left`, it goes
    /// off the screen with its secret kept, and is up again when `left` is shown again (A13). The
    /// device composite's message, if one is due.
    pub(crate) fn secrets_page_changed(&mut self, left: Page) -> Option<faraday_device::Msg> {
        let shown = self.frame.nav().shown();
        if self.device.secrets_open() {
            self.secrets_page = Some(left);
            return Some(faraday_device::Msg::secrets_left());
        }
        if self.device.secrets_away() && self.secrets_page == Some(shown) {
            self.secrets_page = None;
            return Some(faraday_device::Msg::secrets_back());
        }
        None
    }

    /// The page shown changed from `left`: where the Sweep sheet was up over `left`, it goes off
    /// the screen with what it holds, and is up again when `left` is shown again (A13). The
    /// device composite's message, if one is due.
    pub(crate) fn sweep_page_changed(&mut self, left: Page) -> Option<faraday_device::Msg> {
        let shown = self.frame.nav().shown();
        if self.device.sweep_open() {
            self.sweep_page = Some(left);
            return Some(faraday_device::Msg::sweep_left());
        }
        if self.device.sweep_away() && self.sweep_page == Some(shown) {
            self.sweep_page = None;
            return Some(faraday_device::Msg::sweep_back());
        }
        None
    }

    /// The device app's state.
    #[must_use]
    pub fn device(&self) -> &faraday_device::State {
        &self.device
    }

    /// The frame around the pages.
    #[must_use]
    pub fn frame(&self) -> &Frame<Page> {
        &self.frame
    }

    /// The on-screen keyboard's layers: Shift and the symbol layer.
    #[must_use]
    pub fn osk_layers(&self) -> (bool, bool) {
        (self.osk_shift, self.osk_symbols)
    }

    pub(crate) fn toggle_shift(&mut self) {
        self.osk_shift = !self.osk_shift;
    }

    pub(crate) fn shift_off(&mut self) {
        self.osk_shift = false;
    }

    pub(crate) fn toggle_symbols(&mut self) {
        self.osk_symbols = !self.osk_symbols;
    }

    /// Whether the keyboard button has the keyboard up on the page shown.
    #[must_use]
    pub fn keyboard_up(&self) -> bool {
        matches!(self.keyboard_up, KeyboardUp::On(page) if page == self.frame.nav().shown())
    }

    /// A page left: the keyboard brought up by hand is put away, and the next one comes up with
    /// its letters and Shift off.
    pub(crate) fn put_keyboard_away(&mut self) {
        self.keyboard_up = KeyboardUp::Away;
        self.keyboard_down = false;
        self.osk_shift = false;
        self.osk_symbols = false;
    }

    /// Whether the small panel's Hide keyboard holds.
    #[must_use]
    pub fn keyboard_down(&self) -> bool {
        self.keyboard_down
    }

    /// The small panel's Hide keyboard (`hide`), or its Show keyboard.
    pub(crate) fn hide_keyboard(&mut self, hide: bool) {
        self.keyboard_down = hide;
        self.keyboard_up = if hide {
            KeyboardUp::Away
        } else {
            KeyboardUp::On(self.frame.nav().shown())
        };
    }

    pub(crate) fn toggle_keyboard(&mut self) {
        self.keyboard_up = if self.keyboard_up() {
            KeyboardUp::Away
        } else {
            KeyboardUp::On(self.frame.nav().shown())
        };
    }

    /// The key whose row stands open on the page shown, if one does.
    #[must_use]
    pub fn open_row(&self) -> Option<faraday_kernel::session::Opened> {
        match self.open_row {
            OpenRow::On(page, key) if page == self.frame.nav().shown() => Some(key),
            _ => None,
        }
    }

    /// A press on a key's row: its details open on the page shown, in place of another row's;
    /// a second press on the same row closes them.
    pub(crate) fn press_row(&mut self, key: faraday_kernel::session::Opened) {
        self.open_row = if self.open_row() == Some(key) {
            OpenRow::Closed
        } else {
            OpenRow::On(self.frame.nav().shown(), key)
        };
    }

    /// Back over an open row's details: they close, and the page stays. Says whether they stood.
    pub(crate) fn close_row(&mut self) -> bool {
        let open = self.open_row().is_some();
        self.open_row = OpenRow::Closed;
        open
    }

    pub(crate) fn parts(&mut self) -> (&mut faraday_device::State, &mut Frame<Page>) {
        (&mut self.device, &mut self.frame)
    }
}

/// The device composite's page, where `page` is one.
fn device_page(page: Page) -> Option<faraday_device::Page> {
    match page {
        Page::Device(page) => Some(page),
        _ => None,
    }
}
