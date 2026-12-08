//! Whether the screen is shared: a wireless display (Miracast) showing it, or a remote session
//! using the computer. The window reads both and sends `HostFact::WirelessDisplay` and
//! `HostFact::RemoteSession` when either changes, once at the start and then on change only, so
//! the Starter's Start holds its restart while the screen could be recorded (`docs/STARTER.md`
//! §3.4).

use faraday_port::event::{Event, HostFact};

/// One reading: `None` where this system cannot tell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    /// A wireless display shows the screen.
    pub wireless_display: Option<bool>,
    /// The computer is used through a remote session.
    pub remote_session: Option<bool>,
}

/// What was last sent, so that a reading sends only what changed.
#[derive(Debug, Default)]
pub struct Watch {
    sent: Reading,
}

impl Watch {
    /// A watch that has sent nothing.
    pub fn new() -> Watch {
        Watch::default()
    }

    /// The events a reading sends: each fact the system can tell, the first time and when it
    /// changes. A fact it cannot tell sends nothing and leaves what was sent.
    pub fn read(&mut self, now: Reading) -> Vec<Event> {
        let mut out = Vec::new();
        if let Some(on) = now.wireless_display
            && self.sent.wireless_display != Some(on)
        {
            self.sent.wireless_display = Some(on);
            out.push(Event::Host(HostFact::WirelessDisplay(on)));
        }
        if let Some(on) = now.remote_session
            && self.sent.remote_session != Some(on)
        {
            self.sent.remote_session = Some(on);
            out.push(Event::Host(HostFact::RemoteSession(on)));
        }
        out
    }
}

/// This system's reading. Nothing is read yet on any system: Windows' Miracast output
/// (`QueryDisplayConfig`'s output technology) and `GetSystemMetrics(SM_REMOTESESSION)` need
/// `unsafe` Win32 calls and windows-sys features this crate does not enable yet.
pub fn reading() -> Reading {
    Reading::default()
}
