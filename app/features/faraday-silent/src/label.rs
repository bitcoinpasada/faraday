//! The label a press of "+" or "-" steps to.

/// The label after a press of "+" (`delta` 1) or "-" (-1), within 0..=`MAX_LABELS`. From no
/// label, "+" is the first label not yet handed out (`handed` is the most any record or earlier
/// press has handed out).
pub(crate) fn stepped(label: u32, handed: u32, delta: i32) -> u32 {
    use faraday_bip::silent_wallet::MAX_LABELS;
    let next = if label == 0 && delta > 0 {
        i64::from(handed) + 1
    } else {
        i64::from(label) + i64::from(delta)
    };
    u32::try_from(next.clamp(0, i64::from(MAX_LABELS))).unwrap_or(0)
}
