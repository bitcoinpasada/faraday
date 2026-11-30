//! Whether the clock is known and was checked: the one rule every code is worked out by.

use faraday_kernel::View;

/// A clock reading below this is not known: the Pi has no real-time clock and starts at 1970
/// (`main`'s `CLOCK_FLOOR`; the settings owner reads it the same way).
const CLOCK_FLOOR: u64 = 1_577_836_800;

/// Now, in Unix seconds, where the clock is known and the person has set or kept it this
/// power-on (`main`'s `checked_now`); otherwise `None` and no code is worked out. The reading
/// corrected by the offset a time set by hand gives it; with no offset a reading below the
/// floor is not known.
pub(crate) fn now(view: &View<'_>) -> Option<u64> {
    view.clock.set.then(|| known(view)).flatten()
}

/// Now where the clock reads a time, checked or not: what the top row shows (`main`'s
/// `clock_now`), so the person can see the reading they would keep.
pub(crate) fn known(view: &View<'_>) -> Option<u64> {
    let c = &view.clock;
    let raw = if c.unix_secs != 0 {
        c.unix_secs
    } else if c.offset_secs != 0 {
        c.now_ms / 1000
    } else {
        return None;
    };
    if c.offset_secs != 0 {
        let at = i64::try_from(raw)
            .unwrap_or(i64::MAX)
            .saturating_add(c.offset_secs);
        Some(u64::try_from(at).unwrap_or(0))
    } else {
        (raw >= CLOCK_FLOOR).then_some(raw)
    }
}
