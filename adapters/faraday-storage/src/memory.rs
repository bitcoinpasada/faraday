//! The memory read (02 §4.7): what is free for a vault's Argon2id, in MiB.

/// The memory available, in MiB: `/proc/meminfo`'s `MemAvailable`, less than the control group's
/// limit when one is set.
pub fn available_mib() -> Option<u32> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let mut mib = crate::sysfs::meminfo_mib(&info, "MemAvailable:")?;
    let max = std::fs::read_to_string("/sys/fs/cgroup/memory.max").ok();
    let current = std::fs::read_to_string("/sys/fs/cgroup/memory.current").ok();
    if let Some(free) = max.and_then(|m| cgroup_free_mib(&m, current.as_deref())) {
        mib = mib.min(free);
    }
    Some(mib)
}

/// The control group's limit less its use; `None` for no limit.
fn cgroup_free_mib(max: &str, current: Option<&str>) -> Option<u32> {
    let max: u64 = max.trim().parse().ok()?;
    let used: u64 = current.and_then(|c| c.trim().parse().ok()).unwrap_or(0);
    u32::try_from(max.saturating_sub(used) / (1024 * 1024)).ok()
}
