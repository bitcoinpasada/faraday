use faraday_kernel::{AtLock, Frame};

use crate::Page;

/// The device app's `App` (06 §4.1).
#[derive(AtLock)]
pub struct DeviceApp {
    #[lock(kept)]
    device: faraday_device::State,
    #[lock(public)]
    frame: Frame<Page>,
    /// What Home's search field holds, as the bar's search shows it (03 §6).
    #[lock(public)]
    find: faraday_text::Text,
    #[lock(public)]
    find_focused: bool,
    /// The on-screen keyboard's Shift and symbol layer (04 §12.6.7, K20).
    #[lock(session)]
    osk_shift: bool,
    #[lock(session)]
    osk_symbols: bool,
}

impl DeviceApp {
    /// A build of the scope: the device composite and a frame showing Home.
    pub(crate) fn new(device: faraday_device::State) -> DeviceApp {
        DeviceApp {
            device,
            frame: Frame::new(Page::Device(faraday_device::Page::Home)),
            find: faraday_text::Text::default(),
            find_focused: false,
            osk_shift: false,
            osk_symbols: false,
        }
    }

    #[must_use]
    pub fn device(&self) -> &faraday_device::State {
        &self.device
    }

    #[must_use]
    pub fn frame(&self) -> &Frame<Page> {
        &self.frame
    }

    /// The words in the bar's search.
    #[must_use]
    pub fn find(&self) -> &faraday_text::Text {
        &self.find
    }

    /// The typing goes to the bar's search.
    #[must_use]
    pub fn find_focused(&self) -> bool {
        self.find_focused
    }

    pub(crate) fn set_find(&mut self, typed: faraday_text::Text, focused: bool) {
        self.find = typed;
        self.find_focused = focused;
    }

    /// The on-screen keyboard's layers.
    #[must_use]
    pub fn osk(&self) -> faraday_organisms::keyboard::Keys {
        faraday_organisms::keyboard::Keys {
            shift: self.osk_shift,
            symbols: self.osk_symbols,
            ..Default::default()
        }
    }

    pub(crate) fn osk_press(&mut self, press: faraday_organisms::keyboard::OskPress) {
        let mut keys = self.osk();
        keys.press(press);
        (self.osk_shift, self.osk_symbols) = (keys.shift, keys.symbols);
    }

    pub(crate) fn parts(&mut self) -> (&mut faraday_device::State, &mut Frame<Page>) {
        (&mut self.device, &mut self.frame)
    }
}
