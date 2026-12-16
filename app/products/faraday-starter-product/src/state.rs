use faraday_kernel::{AtLock, Frame};

/// The Starter's `Outside` (06 §4.1).
#[derive(AtLock)]
pub struct StarterApp {
    #[lock(kept)]
    pub(crate) starter: faraday_starter::State,
    #[lock(public)]
    pub(crate) frame: Frame<faraday_starter::Page>,
    /// Whether the lock scope is built: Faraday Demo's sticks were prepared and the runtime
    /// opened it, and it has not closed since.
    #[lock(public)]
    pub(crate) demo: bool,
}

impl StarterApp {
    /// The composite as started, Home shown, the lock scope not built.
    pub(crate) fn new(starter: faraday_starter::State) -> Self {
        StarterApp {
            starter,
            frame: Frame::new(faraday_starter::Page::Home),
            demo: false,
        }
    }

    /// Whether the Demo is the page shown: its own frame draws it and takes its keys.
    pub(crate) fn demo_shown(&self) -> bool {
        self.frame.nav().shown() == faraday_starter::Page::Demo
    }

    /// Whether Transfer is the page shown: a file dropped on the window is its own to send.
    pub(crate) fn transfer_shown(&self) -> bool {
        self.frame.nav().shown() == faraday_starter::Page::Transfer
    }

    /// Whether the Starter's own scan holds the camera.
    pub(crate) fn camera_held(&self) -> bool {
        self.frame.camera().is_some()
    }
}
