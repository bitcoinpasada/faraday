use faraday_kernel::{AtLock, Carried, Ctx, Effects, Feature, Frame};
use faraday_strip::Strip;
use faraday_transfer::Transfer;

use crate::{Msg, Out, Page};

/// What the online app's features keep: the device composite, the strip and Transfer.
#[derive(AtLock)]
pub struct State {
    #[lock(kept)]
    device: faraday_device::State,
    #[lock(kept)]
    strip: faraday_strip::State,
    #[lock(kept)]
    transfer: faraday_transfer::State,
}

/// Faraday Demo's `App`, and the Starter's inside its lock scope (06 §4.1).
#[derive(AtLock)]
pub struct OnlineApp {
    #[lock(kept)]
    online: State,
    #[lock(public)]
    frame: Frame<Page>,
}

impl OnlineApp {
    /// A build of the scope: the children started from what the last build carried and a frame
    /// showing Home.
    pub(crate) fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (OnlineApp, Effects<Msg, Out>) {
        let (device, device_fx) = <faraday_device::Device as Feature>::start(carried, cx);
        let (strip, strip_fx) = <Strip as Feature>::start(carried, cx);
        let (transfer, transfer_fx) = <Transfer as Feature>::start(carried, cx);
        let app = OnlineApp {
            online: State {
                device,
                strip,
                transfer,
            },
            frame: Frame::new(Page::Device(faraday_device::Page::Home)),
        };
        let effects = device_fx
            .lift(Msg::Device, crate::update::device_out)
            .and(strip_fx.lift(Msg::Strip, crate::update::strip_out))
            .and(transfer_fx.lift(Msg::Transfer, crate::update::transfer_out));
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

    /// Transfer's state.
    #[must_use]
    pub fn transfer(&self) -> &faraday_transfer::State {
        &self.online.transfer
    }

    /// Transfer's state, for writing.
    pub(crate) fn transfer_mut(&mut self) -> &mut faraday_transfer::State {
        &mut self.online.transfer
    }

    /// The page frame the app shows.
    #[must_use]
    pub fn frame(&self) -> &Frame<Page> {
        &self.frame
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
