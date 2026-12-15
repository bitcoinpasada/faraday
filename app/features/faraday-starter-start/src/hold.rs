//! What holds the restart from the stick (`docs/STARTER.md` §3.1a, §3.4): a virtual machine
//! always, and is never let through; a TV or a KVM switch until let through; a wireless display
//! or a remote session until Continue anyway; a wireless receiver never.

use faraday_port::Text;
use faraday_port::system::{Concern, ConcernKind};
use faraday_strings::{EN, fill};

/// One thing that holds the restart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hold {
    /// The computer is a virtual machine: never let through.
    VirtualMachine(Text),
    /// A TV attached: let through by its id.
    Tv(Text, Text),
    /// A KVM switch attached: let through by its id.
    Kvm(Text, Text),
    /// The screen is shown on a wireless display (Miracast).
    WirelessDisplay,
    /// The computer is used through a remote session.
    RemoteSession,
}

/// What the screen is shared with, as the window's adapter reports it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shared {
    /// A wireless display shows the screen.
    pub wireless_display: bool,
    /// A remote session shows the screen.
    pub remote_session: bool,
}

/// The holds now, in the order they are shown: what the attached devices hold, then what the
/// screen is shared with. `let_through` are the ids let through until the app is closed;
/// `anyway` is Continue anyway pressed on a wireless display or remote session.
pub fn holds(
    concerns: &[Concern],
    let_through: &[Text],
    shared: Shared,
    anyway: bool,
) -> Vec<Hold> {
    let mut out: Vec<Hold> = concerns
        .iter()
        .filter_map(|c| match c.kind {
            ConcernKind::VirtualMachine => Some(Hold::VirtualMachine(c.name.clone())),
            ConcernKind::Tv if !let_through.contains(&c.id) => {
                Some(Hold::Tv(c.name.clone(), c.id.clone()))
            }
            ConcernKind::Kvm if !let_through.contains(&c.id) => {
                Some(Hold::Kvm(c.name.clone(), c.id.clone()))
            }
            ConcernKind::Tv | ConcernKind::Kvm => None,
            ConcernKind::Receiver | ConcernKind::BoltReceiver => None,
        })
        .collect();
    if !anyway {
        if shared.wireless_display {
            out.push(Hold::WirelessDisplay);
        }
        if shared.remote_session {
            out.push(Hold::RemoteSession);
        }
    }
    out
}

/// Whether Continue anyway is offered: a wireless display or a remote session holds and no
/// virtual machine does. A TV or a KVM switch is let through on its own sheet.
pub fn can_continue(holds: &[Hold]) -> bool {
    holds
        .iter()
        .any(|h| matches!(h, Hold::WirelessDisplay | Hold::RemoteSession))
        && !holds.iter().any(|h| matches!(h, Hold::VirtualMachine(_)))
}

impl Hold {
    /// The line that says what holds the restart and what to do.
    pub fn words(&self) -> String {
        let named = |name: &Text, fallback: &str| {
            if name.as_str().is_empty() {
                fallback.to_owned()
            } else {
                name.as_str().to_owned()
            }
        };
        match self {
            Hold::VirtualMachine(n) => fill(
                EN.starter_concern_vm,
                &[&named(n, EN.starter_concern_computer)],
            ),
            Hold::Tv(n, _) => fill(
                EN.starter_concern_tv,
                &[&named(n, EN.starter_concern_screen)],
            ),
            Hold::Kvm(n, _) => fill(
                EN.starter_concern_kvm,
                &[&named(n, EN.starter_concern_device)],
            ),
            Hold::WirelessDisplay => EN.starter_hold_wireless.to_owned(),
            Hold::RemoteSession => EN.starter_hold_remote.to_owned(),
        }
    }

    /// The id that Continue anyway lets through, for a TV or a KVM switch.
    pub fn let_through(&self) -> Option<&Text> {
        match self {
            Hold::Tv(_, id) | Hold::Kvm(_, id) => Some(id),
            _ => None,
        }
    }
}
