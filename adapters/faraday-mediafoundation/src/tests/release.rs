//! Dropping a camera whose device has stopped sending.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use crate::Camera;

/// A camera whose capture thread runs `capture`, handed the camera's stop flag.
fn camera(capture: impl FnOnce(&AtomicBool) + Send + 'static) -> Camera {
    let (over, ended) = mpsc::channel::<()>();
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    let thread = std::thread::spawn(move || {
        let _over = over;
        capture(&flag);
    });
    Camera {
        stop,
        thread: Some(thread),
        ended,
    }
}

/// Invariant: Closing the scan sheet tells the capture to stop and waits until it has released the device; a capture stuck in a read that never returns is waited for no longer than the bound `release` is given.
/// Regression: Dropping a camera joined its capture thread for ever, so a device that stopped sending held the app up; or the drop returns with the camera still on.
/// Owner: adapter
#[test]
fn a_camera_that_stops_sending_does_not_hold_up_its_drop() {
    // Stuck in a read: the stop flag is never looked at.
    let (free, release) = mpsc::channel::<()>();
    let gone = Arc::new(AtomicBool::new(false));
    let end = Arc::clone(&gone);
    camera(move |_| {
        let _ = release.recv_timeout(Duration::from_secs(30));
        end.store(true, Ordering::SeqCst);
    })
    .release(Duration::from_millis(10));
    assert!(
        !gone.load(Ordering::SeqCst),
        "the drop waited for a read that never returned"
    );
    let _ = free.send(());
    // A capture that looks at the flag ends only for it, and closes the device after a moment.
    let closed = Arc::new(AtomicBool::new(false));
    let end = Arc::clone(&closed);
    let mut ends = camera(move |stop| {
        for _ in 0..1000 {
            if stop.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(20));
                end.store(true, Ordering::SeqCst);
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    ends.release(Duration::from_secs(10));
    assert!(closed.load(Ordering::SeqCst), "the device is still open");
}
