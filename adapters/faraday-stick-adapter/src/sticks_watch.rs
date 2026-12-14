//! What the kernel shows of storage and which medium Faraday started from, told to the app as the
//! port's `SticksFact::Attached` and `SticksFact::BootMedium` (02 §3.5, §8), as `main`'s stick
//! scan told them.
//!
//! Each look reads the record of the medium Faraday started from (`/etc/faraday/exchange`) and
//! what `/sys` shows attached ([`crate::attached`]), every [`EVERY`]: never the disk process, so
//! one that is slow or silent does not make the stick rule fail open (`docs/SECURITY-MODEL.md`).
//! `Attached` is told at the first look and whenever storage comes or goes; `BootMedium` at the
//! first look and whenever the record changes what it says. After `Exit::Reset` both are told
//! again (05 §7.6).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use faraday_boot::medium::Record;
use faraday_port::event::SticksFact;
use faraday_port::storage::BootMedium;

use crate::{attached, machine};

/// How often the watch looks (`main`'s stick scan).
pub const EVERY: Duration = Duration::from_millis(700);

pub struct SticksWatch {
    /// Off the device nothing is looked at: the build machine's own disks are not sticks.
    on: bool,
    sys_block: PathBuf,
    usb_root: PathBuf,
    exchange: PathBuf,
    /// Whether storage was told attached; `None` until it is, and again after a reset.
    attached_told: Option<bool>,
    /// The medium last told; `None` until it is, and again after a reset.
    medium_told: Option<BootMedium>,
    looked: Option<Instant>,
}

impl SticksWatch {
    /// The device's watch, over the machine's own `/sys` and record; none off the device.
    pub fn new(off_device: bool) -> Self {
        let mut watch = Self::at(
            PathBuf::from(machine::SYS_BLOCK),
            PathBuf::from(machine::USB_DEVICES),
            PathBuf::from(machine::EXCHANGE),
        );
        watch.on = !off_device;
        watch
    }

    /// A watch over `sys_block` (`/sys/class/block`), `usb_root` (`/sys/bus/usb/devices`) and the
    /// record at `exchange`.
    pub fn at(sys_block: PathBuf, usb_root: PathBuf, exchange: PathBuf) -> Self {
        SticksWatch {
            on: true,
            sys_block,
            usb_root,
            exchange,
            attached_told: None,
            medium_told: None,
            looked: None,
        }
    }

    /// `Exit::Reset`: the next look tells both facts again.
    pub fn again(&mut self) {
        self.attached_told = None;
        self.medium_told = None;
        self.looked = None;
    }

    /// The facts a look now makes, when a look is due.
    pub fn due(&mut self) -> Vec<SticksFact> {
        if !self.on || self.looked.is_some_and(|t| t.elapsed() < EVERY) {
            return Vec::new();
        }
        self.looked = Some(Instant::now());
        self.look()
    }

    fn look(&mut self) -> Vec<SticksFact> {
        let mut facts = Vec::new();
        let record = Record::parse(&std::fs::read_to_string(&self.exchange).unwrap_or_default());
        // The medium Faraday started from is left out of what is attached once the record names
        // it; until then it counts, which keeps a passphrase from being typed (fail closed).
        let boot = match &record {
            Record::Found { partition, diskseq } => Some((partition.as_str(), diskseq.as_deref())),
            Record::Waiting | Record::NotFound | Record::Two => None,
        };
        let now = !attached::attached(&self.sys_block, &self.usb_root, boot).is_empty();
        if self.attached_told != Some(now) {
            self.attached_told = Some(now);
            facts.push(SticksFact::Attached(now));
        }
        let medium = match record {
            Record::Two => BootMedium::Two,
            Record::NotFound => BootMedium::NotFound,
            Record::Found { .. } | Record::Waiting => BootMedium::Known,
        };
        if self.medium_told != Some(medium) {
            self.medium_told = Some(medium);
            facts.push(SticksFact::BootMedium(medium));
        }
        facts
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::Path;

    use super::*;

    /// A fact as the test compares it.
    #[derive(Debug, PartialEq, Eq)]
    pub(crate) enum Said {
        Attached(bool),
        Medium(BootMedium),
        Other,
    }

    pub(crate) fn said<'a>(facts: impl IntoIterator<Item = &'a SticksFact>) -> Vec<Said> {
        facts
            .into_iter()
            .map(|f| match f {
                SticksFact::Attached(on) => Said::Attached(*on),
                SticksFact::BootMedium(m) => Said::Medium(*m),
                _ => Said::Other,
            })
            .collect()
    }

    /// A stand-in `/sys` and record of the test's own: `class/block` for `/sys/class/block`,
    /// `usb` for `/sys/bus/usb/devices`, `exchange` for the record.
    pub(crate) struct Sys {
        pub(crate) top: PathBuf,
    }

    impl Sys {
        pub(crate) fn new(name: &str) -> Sys {
            let top =
                std::env::temp_dir().join(format!("faraday-sticks-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&top);
            fs::create_dir_all(top.join("class/block")).unwrap();
            fs::create_dir_all(top.join("usb")).unwrap();
            Sys { top }
        }

        pub(crate) fn watch(&self) -> SticksWatch {
            SticksWatch::at(
                self.top.join("class/block"),
                self.top.join("usb"),
                self.top.join("exchange"),
            )
        }

        pub(crate) fn record(&self, text: &str) {
            fs::write(self.top.join("exchange"), text).unwrap();
        }

        fn put(path: &Path, text: &str) {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        /// A USB disk of 1000 sectors behind `port`, with its data partition `<name>2`.
        pub(crate) fn stick(&self, port: &str, name: &str, diskseq: &str) {
            let real = self
                .top
                .join(format!("devices/pci/usb1/{port}/{port}:1.0/host0/block"))
                .join(name);
            Self::put(&real.join("size"), "1000\n");
            Self::put(&real.join("diskseq"), &format!("{diskseq}\n"));
            symlink(&real, self.top.join("class/block").join(name)).unwrap();
            let part = real.join(format!("{name}2"));
            Self::put(&part.join("size"), "10\n");
            Self::put(&part.join("partition"), "2\n");
            symlink(&part, self.top.join("class/block").join(format!("{name}2"))).unwrap();
        }

        /// The disk `name` and its partition pulled out.
        pub(crate) fn pull(&self, name: &str) {
            let _ = fs::remove_file(self.top.join("class/block").join(name));
            let _ = fs::remove_file(self.top.join("class/block").join(format!("{name}2")));
        }
    }

    impl Drop for Sys {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.top);
        }
    }

    /// Invariant: The stick Faraday started from is not told as attached; another stick put in is, and its pull is told; each change is told once.
    /// Regression: Nothing on the device told the app storage was attached, so a passphrase could be typed and a key loaded beside a stick the disk process did not list.
    /// Owner: adapter
    #[test]
    fn a_stick_put_in_beside_the_boot_stick_is_told_attached_and_its_pull_too() {
        let sys = Sys::new("attached");
        sys.stick("1-1", "sda", "4");
        sys.record("/dev/sda2 4\n");
        let mut watch = sys.watch();
        assert_eq!(
            said(&watch.look()),
            [Said::Attached(false), Said::Medium(BootMedium::Known)]
        );
        assert!(
            said(&watch.look()).is_empty(),
            "nothing changed, nothing told"
        );
        sys.stick("1-2", "sdb", "5");
        assert_eq!(said(&watch.look()), [Said::Attached(true)]);
        assert!(said(&watch.look()).is_empty());
        sys.pull("sdb");
        assert_eq!(said(&watch.look()), [Said::Attached(false)]);
    }

    /// Invariant: Until the record names the medium Faraday started from, that stick counts as attached.
    /// Regression: A stick not yet known for the boot one was left out, so the rule that blocks typing beside a stick failed open.
    /// Owner: adapter
    #[test]
    fn the_boot_stick_counts_as_attached_until_the_record_names_it() {
        let sys = Sys::new("waiting");
        sys.stick("1-1", "sda", "4");
        let mut watch = sys.watch();
        assert_eq!(
            said(&watch.look()),
            [Said::Attached(true), Said::Medium(BootMedium::Known)]
        );
        sys.record("/dev/sda2 4\n");
        assert_eq!(said(&watch.look()), [Said::Attached(false)]);
    }

    /// Invariant: A record of two sticks of this build, or of none found, is told as that boot medium, and both of those sticks count as attached.
    /// Regression: The record was read by no one on the device, so Files never said that the stick Faraday started from was not known.
    /// Owner: adapter
    #[test]
    fn two_sticks_or_none_found_is_told_as_the_boot_medium() {
        let sys = Sys::new("medium");
        sys.stick("1-1", "sda", "4");
        sys.stick("1-2", "sdb", "5");
        sys.record("two\n");
        let mut watch = sys.watch();
        assert_eq!(
            said(&watch.look()),
            [Said::Attached(true), Said::Medium(BootMedium::Two)]
        );
        sys.record("none\n");
        assert_eq!(said(&watch.look()), [Said::Medium(BootMedium::NotFound)]);
    }

    /// Invariant: After a reset of the scope both facts are told again at the next look, unchanged as they are.
    /// Regression: A scope built again in the process was never told a stick was in.
    /// Owner: adapter
    #[test]
    fn a_reset_tells_both_facts_again() {
        let sys = Sys::new("reset");
        sys.stick("1-2", "sdb", "5");
        sys.record("none\n");
        let mut watch = sys.watch();
        assert_eq!(said(&watch.due()).len(), 2);
        assert!(said(&watch.due()).is_empty(), "not due again so soon");
        watch.again();
        assert_eq!(
            said(&watch.due()),
            [Said::Attached(true), Said::Medium(BootMedium::NotFound)]
        );
    }

    /// Invariant: Off the device the watch tells nothing.
    /// Regression: A run off the device told the app the build machine's own USB disks were sticks attached.
    /// Owner: adapter
    #[test]
    fn off_the_device_nothing_is_told() {
        let mut watch = SticksWatch::new(true);
        assert!(said(&watch.due()).is_empty());
    }
}
