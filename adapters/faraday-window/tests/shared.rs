//! The window's report of a shared screen (STARTER §3.4): a wireless display or a remote
//! session, sent once and then on change only.

use faraday_port::event::{Event, HostFact};
use faraday_window::shared::{Reading, Watch};

fn facts(events: Vec<Event>) -> Vec<HostFact> {
    events
        .into_iter()
        .filter_map(|e| match e {
            Event::Host(f) => Some(f),
            _ => None,
        })
        .collect()
}

/// Invariant: The first reading sends each fact the system can tell; a reading that changes
/// nothing sends nothing; a change sends that fact alone.
/// Regression: Start keeps its restart held after the wireless display is gone, or the window
/// floods the queue with the same fact on every reading.
/// Owner: adapter
#[test]
fn a_shared_screen_is_reported_once_and_on_change() {
    let mut watch = Watch::new();
    let shown = Reading {
        wireless_display: Some(true),
        remote_session: Some(false),
    };
    assert_eq!(
        facts(watch.read(shown)),
        vec![
            HostFact::WirelessDisplay(true),
            HostFact::RemoteSession(false)
        ]
    );
    assert!(watch.read(shown).is_empty());
    let gone = Reading {
        wireless_display: Some(false),
        remote_session: Some(false),
    };
    assert_eq!(
        facts(watch.read(gone)),
        vec![HostFact::WirelessDisplay(false)]
    );
}

/// Invariant: A fact the system cannot tell is never sent, and does not clear what was sent.
/// Regression: A system that cannot read the remote session reports one that is not there, or
/// takes back a remote session it reported.
/// Owner: adapter
#[test]
fn a_fact_the_system_cannot_tell_is_not_sent() {
    let mut watch = Watch::new();
    assert!(watch.read(Reading::default()).is_empty());
    let remote = Reading {
        wireless_display: None,
        remote_session: Some(true),
    };
    assert_eq!(
        facts(watch.read(remote)),
        vec![HostFact::RemoteSession(true)]
    );
    assert!(watch.read(Reading::default()).is_empty());
    assert!(watch.read(remote).is_empty());
}
