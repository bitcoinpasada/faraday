//! Decode a Lightning invoice on the device, which has no clipboard: no Paste is drawn.

use faraday_present::Pressed as _;

use super::Run;

/// Invariant: On the device, which has no clipboard, Decode a Lightning invoice's Input card draws Scan and no Paste.
/// Regression: Paste was drawn on the device, where the clipboard's ask can only fail.
/// Owner: app
#[test]
fn the_device_draws_no_paste() {
    let mut run = Run::start_at(480, 640, 286);
    run.open_tool(faraday_kernel::Tool::Invoice);
    let kinds: Vec<&str> = run.runtime.hits().iter().map(|h| h.press.kind()).collect();
    assert!(
        kinds.contains(&"faraday-lightning.Scan"),
        "the Input card is not drawn: {kinds:?}"
    );
    assert!(
        !kinds.contains(&"faraday-lightning.Paste"),
        "Paste is drawn on the device"
    );
}
