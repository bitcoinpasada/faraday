//! The CPU's lowest clock, raised while something moves
//! (`docs/MOTION.md` §3.2).
//!
//! On a CPU whose clock the kernel's schedutil governor sets, the clock
//! rises only once work has run a while, so a fade, which starts from
//! idle, draws its first steps slowly and is turned off. While input
//! arrives or frames are drawn, the shell sets each CPU's lowest clock to
//! its highest, and puts it back a second after the last. Init lets the
//! app write `scaling_min_freq` only on CPUs that run schedutil, the
//! PC's and the Pi's; a CPU whose driver sets its own clock is left
//! alone, and with nothing writable this does nothing.

use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Where the kernel lists each group of CPUs that share a clock.
const CPUFREQ: &str = "/sys/devices/system/cpu/cpufreq";

/// How long the clock stays raised after the last input or frame.
const HOLD: Duration = Duration::from_secs(1);

/// One group of CPUs: its `scaling_min_freq`, and the lowest and highest
/// clocks it can be set to, as the kernel wrote them.
struct Policy {
    min_file: PathBuf,
    low: String,
    high: String,
}

/// The groups whose lowest clock this shell may raise, and whether it is
/// raised.
pub struct Boost {
    policies: Vec<Policy>,
    raised: bool,
    last: Option<Instant>,
    /// How long each write took, when `--timings` asked for it.
    took: Option<Vec<Duration>>,
}

impl Boost {
    /// Costs a read of each CPU group's files in sysfs, once at start:
    /// the groups that run schedutil. `timed` keeps how long each write
    /// takes, for `--timings` (`take_writes`).
    pub fn new(timed: bool) -> Boost {
        Boost::at(std::path::Path::new(CPUFREQ), timed)
    }

    /// As [`Boost::new`], over the CPU groups listed in `cpufreq`.
    pub fn at(cpufreq: &std::path::Path, timed: bool) -> Boost {
        let read = |p: &PathBuf, name: &str| {
            std::fs::read_to_string(p.join(name)).map(|s| s.trim().to_owned())
        };
        let mut policies = Vec::new();
        for entry in std::fs::read_dir(cpufreq).into_iter().flatten().flatten() {
            let dir = entry.path();
            let is_policy = dir
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("policy"));
            if !is_policy || read(&dir, "scaling_governor").ok().as_deref() != Some("schedutil") {
                continue;
            }
            if let (Ok(low), Ok(high)) = (
                read(&dir, "cpuinfo_min_freq"),
                read(&dir, "cpuinfo_max_freq"),
            ) {
                policies.push(Policy {
                    min_file: dir.join("scaling_min_freq"),
                    low,
                    high,
                });
            }
        }
        Boost {
            policies,
            raised: false,
            last: None,
            took: timed.then(Vec::new),
        }
    }

    /// Costs a write to sysfs per CPU group when the clock is not raised
    /// yet: something moves at `now`.
    pub fn moving(&mut self, now: Instant) {
        self.last = Some(now);
        if !self.raised {
            self.raised = true;
            self.set(true);
        }
    }

    /// Costs a write to sysfs per CPU group when the clock comes down:
    /// a pass at `now` with nothing moving.
    pub fn still(&mut self, now: Instant) {
        if self.raised && self.last.is_none_or(|t| now.duration_since(t) >= HOLD) {
            self.raised = false;
            self.set(false);
        }
    }

    /// Whether the clock is raised now, for `--timings`.
    pub fn raised(&self) -> bool {
        self.raised
    }

    /// How long the writes since the last call took, for `--timings`;
    /// empty unless `new` was asked to time them.
    pub fn take_writes(&mut self) -> Vec<Duration> {
        self.took.as_mut().map_or_else(Vec::new, std::mem::take)
    }

    /// Sets each group's lowest clock to its highest, or back. A group
    /// that cannot be written is dropped: init did not hand it over.
    fn set(&mut self, high: bool) {
        let start = self.took.is_some().then(Instant::now);
        self.policies.retain(|p| {
            let value = if high { &p.high } else { &p.low };
            std::fs::write(&p.min_file, value).is_ok()
        });
        if let (Some(start), Some(took)) = (start, self.took.as_mut()) {
            took.push(start.elapsed());
        }
    }
}
