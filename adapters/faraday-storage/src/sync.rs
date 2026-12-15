//! How the shells take a lock another thread panicked holding (02 P30): they take it. What the
//! shells keep behind a lock is plain data (a set of generations, a folder, a panel's bytes, a
//! wake flag) that a panic leaves whole enough to read, and a refusal is worse than a stale value:
//! a dropped generation that cannot be read is answered after all, a folder that cannot be read is
//! written into the wrong place. One function, so no copy of a shell decides it another way.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Takes the lock; a thread that panicked holding it does not make the data unusable for the
/// others.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Waits on `cv` with `guard`, and takes the lock back as [`lock`] does.
pub fn wait<'a, T>(cv: &Condvar, guard: MutexGuard<'a, T>) -> MutexGuard<'a, T> {
    cv.wait(guard).unwrap_or_else(PoisonError::into_inner)
}

/// Waits on `cv` with `guard` for up to `timeout`, and takes the lock back as [`lock`] does.
pub fn wait_timeout<'a, T>(
    cv: &Condvar,
    guard: MutexGuard<'a, T>,
    timeout: Duration,
) -> MutexGuard<'a, T> {
    cv.wait_timeout(guard, timeout)
        .unwrap_or_else(PoisonError::into_inner)
        .0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// Invariant: a lock whose holder panicked is taken, with what the holder left in it.
    /// Regression: a poisoned lock read as "no" or as an empty value, so a dropped ask was answered and a print went to the empty path.
    /// Owner: adapter
    #[test]
    fn a_lock_whose_holder_panicked_is_taken() {
        let m = Arc::new(Mutex::new(7u8));
        let held = Arc::clone(&m);
        let _ = std::thread::spawn(move || {
            let _guard = held.lock().unwrap();
            panic!("the holder panics");
        })
        .join();
        assert!(m.is_poisoned());
        assert_eq!(*lock(&m), 7);
        *lock(&m) = 9;
        assert_eq!(*lock(&m), 9);
    }
}
