//! Dropping a camera whose device has stopped sending.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::Camera;

/// A camera whose capture thread is stuck in a read that returns only when `release` says: the
/// device stopped sending without ending, so the stop flag is never looked at.
fn stuck(release: mpsc::Receiver<()>) -> Camera {
    let (over, ended) = mpsc::channel::<()>();
    let thread = std::thread::spawn(move || {
        let _over = over;
        let _ = release.recv_timeout(Duration::from_secs(30));
    });
    Camera {
        stop: Arc::new(AtomicBool::new(false)),
        thread: Some(thread),
        ended,
    }
}

/// Invariant: Closing the scan sheet while the camera has stopped sending without ending returns within the bound `release` is given; the app is not held up by the device, and a capture that does end is waited for until the device is released.
/// Regression: Dropping a camera joined its capture thread for ever, so a device that stopped sending held the app up when the scan sheet closed.
/// Owner: adapter
#[test]
fn a_camera_that_stops_sending_does_not_hold_up_its_drop() {
    let (free, release) = mpsc::channel();
    let mut stuck = stuck(release);
    let began = Instant::now();
    stuck.release(Duration::from_millis(100));
    assert!(
        began.elapsed() < Duration::from_secs(5),
        "the drop waited for a read that never returned"
    );
    // The capture that does end is waited for: the thread has ended when `release` returns.
    let (free2, release2) = mpsc::channel();
    let mut ends = self::stuck(release2);
    free2.send(()).unwrap();
    ends.release(Duration::from_secs(10));
    assert!(ends.thread.is_none());
    let _ = free.send(());
}
