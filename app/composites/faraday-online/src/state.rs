use faraday_kernel::{AtLock, Carried, Ctx, Effects, Feature, Frame};
use faraday_strip::Strip;

use crate::{Msg, Out, Page};

/// What the online app's features keep: the device composite and the strip.
#[derive(AtLock)]
pub struct State {
    #[lock(kept)]
    device: faraday_device::State,
    #[lock(kept)]
    strip: faraday_strip::State,
}

/// Faraday Demo's `App`, and the Starter's inside its lock scope (06 §4.1).
#[derive(AtLock)]
pub struct OnlineApp {
    #[lock(kept)]
    online: State,
    #[lock(public)]
    frame: Frame<Page>,
    /// What Home's search field holds, as the bar's search shows it (03 §6).
    #[lock(public)]
    find: faraday_text::Text,
    #[lock(public)]
    find_focused: bool,
}

impl OnlineApp {
    /// A build of the scope: the children started from what the last build carried and a frame
    /// showing Home.
    pub(crate) fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (OnlineApp, Effects<Msg, Out>) {
        let (device, device_fx) = <faraday_device::Device as Feature>::start(carried, cx);
        let (strip, strip_fx) = <Strip as Feature>::start(carried, cx);
        let app = OnlineApp {
            online: State { device, strip },
            frame: Frame::new(Page::Device(faraday_device::Page::Home)),
            find: faraday_text::Text::default(),
            find_focused: false,
        };
        let effects = device_fx
            .lift(Msg::Device, crate::update::device_out)
            .and(strip_fx.lift(Msg::Strip, crate::update::strip_out));
        (app, effects)
    }

    /// The device composite's state.
    #[must_use]
    pub fn device(&self) -> &faraday_device::State {
        &self.online.device
    }

    /// The strip's state.
    #[must_use]
    pub fn strip(&self) -> &faraday_strip::State {
        &self.online.strip
    }

    /// The page frame the app shows.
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

    /// The children's states and the frame, each borrowed for writing.
    pub(crate) fn parts(
        &mut self,
    ) -> (
        &mut faraday_device::State,
        &mut faraday_strip::State,
        &mut Frame<Page>,
    ) {
        (
            &mut self.online.device,
            &mut self.online.strip,
            &mut self.frame,
        )
    }
}
