//! The device check's watch (`Order::WatchDevices`, 06 section 7): while it is on, the USB
//! devices attached and the screen's EDID are looked at every [`EVERY`] and told to the app when
//! they change, from the same sources `main` read: `/sys/bus/usb/devices` and the connected
//! connector's EDID under `/sys/class/drm`.
//!
//! A failed look is never sent as "nothing attached" or "no screen": it tells
//! `DevicesFact::Unread` for its source, once per run of failed looks, so the device check holds
//! a "could not be checked" item. The look is made again at the next turn, and the next good
//! look tells the list or the screen, which ends the run.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use faraday_port::devices::Edid;
use faraday_port::devices::UsbDevice;
use faraday_port::event::{DevicesFact, Watched};

use crate::{machine, orient, usb};

/// How often the watch looks (`main`'s stick scan).
pub const EVERY: Duration = Duration::from_millis(700);

pub struct DevicesWatch {
    on: bool,
    usb_root: PathBuf,
    drm_root: PathBuf,
    /// Whether the screen is watched: only on the device, as `main` did, and only where the
    /// kernel has a DRM class at start (the Pi). A PC's image has no DRM driver: its screen is the
    /// one whose EDID the firmware passed at start, and there is no connector to look at again.
    screen: bool,
    /// The USB list last told; `None` until one is, and again after the watch is turned off.
    usb_told: Option<Vec<UsbDevice>>,
    /// The connected connector's EDID as last seen; at first the one read at start.
    screen_seen: Vec<u8>,
    /// The EDID read at start, which every device check the app builds starts from.
    screen_at_start: Vec<u8>,
    /// The USB looks are failing and `Unread(Usb)` was told for the run.
    usb_unread: bool,
    /// The screen looks are failing and `Unread(Screen)` was told for the run.
    screen_unread: bool,
    looked: Option<Instant>,
    /// What the last failed look was, for the dev log.
    pub failed: Option<&'static str>,
}

impl DevicesWatch {
    pub fn new(off_device: bool, edid_at_start: &[u8]) -> Self {
        Self::at(
            PathBuf::from(machine::USB_DEVICES),
            PathBuf::from(machine::DRM_CLASS),
            !off_device,
            edid_at_start,
        )
    }

    /// `screen`: the device, which watches its screen where `drm_root` is there now.
    pub fn at(usb_root: PathBuf, drm_root: PathBuf, screen: bool, edid_at_start: &[u8]) -> Self {
        let screen = screen && drm_root.is_dir();
        DevicesWatch {
            on: false,
            usb_root,
            drm_root,
            screen,
            usb_told: None,
            screen_seen: edid_at_start.to_vec(),
            screen_at_start: edid_at_start.to_vec(),
            usb_unread: false,
            screen_unread: false,
            looked: None,
            failed: None,
        }
    }

    /// `Order::WatchDevices(on)`. Every `true` is a device check that has been told nothing (the
    /// app is built again after a lock whose keep failed, as `main`'s `start_again` knew): the
    /// first look tells the USB list, and the screen when it differs from the one read at
    /// start, which the new check starts from; a source that fails is told `Unread` again.
    /// Turned off, nothing more is sent.
    pub fn set(&mut self, on: bool) {
        self.on = on;
        self.looked = None;
        self.usb_told = None;
        self.screen_seen = self.screen_at_start.clone();
        self.usb_unread = false;
        self.screen_unread = false;
    }

    /// The facts a look now makes, when the watch is on and a look is due.
    pub fn due(&mut self) -> Vec<DevicesFact> {
        if !self.on || self.looked.is_some_and(|t| t.elapsed() < EVERY) {
            return Vec::new();
        }
        self.looked = Some(Instant::now());
        self.look()
    }

    fn look(&mut self) -> Vec<DevicesFact> {
        let mut facts = Vec::new();
        self.failed = None;
        match usb::devices_read(&self.usb_root) {
            Some(now) => {
                // After a failed look the list is told whatever it was before.
                if self.usb_told.as_ref() != Some(&now) {
                    facts.push(DevicesFact::Usb(now.clone()));
                    self.usb_told = Some(now);
                }
                self.usb_unread = false;
            }
            None => {
                // not shown: the stick shell's console, log and timing report; no screen shows it
                self.failed = Some("the USB devices could not be read");
                self.usb_told = None;
                if !std::mem::replace(&mut self.usb_unread, true) {
                    facts.push(DevicesFact::Unread(Watched::Usb));
                }
            }
        }
        if self.screen {
            self.look_at_screen(&mut facts);
        }
        facts
    }
}

impl DevicesWatch {
    fn look_at_screen(&mut self, facts: &mut Vec<DevicesFact>) {
        let failed = match orient::drm_edid_read(&self.drm_root) {
            // not shown: the stick shell's console, log and timing report; no screen shows it
            None => Some("the screen could not be read"),
            // Unchanged and whole, and not owed after a failed look: a short EDID is a failed
            // read though it is the one read at start.
            Some(now)
                if now == self.screen_seen && !self.screen_unread && edid_of(&now).is_some() =>
            {
                None
            }
            Some(now) => match edid_of(&now) {
                // `Some(None)`: no connected screen with an EDID now.
                Some(edid) => {
                    facts.push(DevicesFact::Screen(edid));
                    self.screen_seen = now;
                    self.screen_unread = false;
                    None
                }
                // not shown: the stick shell's console, log and timing report; no screen shows it
                None => Some("the screen's EDID is shorter than a block"),
            },
        };
        if let Some(why) = failed {
            self.failed = Some(why);
            if !std::mem::replace(&mut self.screen_unread, true) {
                facts.push(DevicesFact::Unread(Watched::Screen));
            }
        }
    }
}

/// The port's EDID: the first 128 bytes. `Some(None)` for no screen; `None` for an EDID too
/// short to be one, which tells nothing.
fn edid_of(read: &[u8]) -> Option<Option<Edid>> {
    if read.is_empty() {
        return Some(None);
    }
    <[u8; 128]>::try_from(read.get(..128)?)
        .ok()
        .map(|b| Some(Edid(b)))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;

    /// A fake sysfs of the test's own: `usb` for `/sys/bus/usb/devices`, `drm` for
    /// `/sys/class/drm`.
    struct Sys {
        usb: PathBuf,
        drm: PathBuf,
    }

    impl Sys {
        fn new(name: &str) -> Sys {
            let top =
                std::env::temp_dir().join(format!("faraday-watch-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&top);
            fs::create_dir_all(top.join("usb")).unwrap();
            fs::create_dir_all(top.join("drm")).unwrap();
            Sys {
                usb: top.join("usb"),
                drm: top.join("drm"),
            }
        }

        fn watch(&self) -> DevicesWatch {
            DevicesWatch::at(self.usb.clone(), self.drm.clone(), true, &[])
        }

        fn put(root: &Path, dir: &str, name: &str, value: &str) {
            fs::create_dir_all(root.join(dir)).unwrap();
            fs::write(root.join(dir).join(name), format!("{value}\n")).unwrap();
        }

        /// A KVM, as `/sys/bus/usb/devices` lays one out.
        fn kvm(&self) {
            Self::put(&self.usb, "1-3", "idVendor", "1d6b");
            Self::put(&self.usb, "1-3", "idProduct", "0104");
            Self::put(&self.usb, "1-3", "product", "TinyPilot KVM");
            Self::put(&self.usb, "1-3:1.0", "bInterfaceClass", "03");
            Self::put(&self.usb, "1-3:1.0", "bInterfaceSubClass", "01");
            Self::put(&self.usb, "1-3:1.0", "bInterfaceProtocol", "01");
        }

        fn unplug_kvm(&self) {
            fs::remove_dir_all(self.usb.join("1-3")).unwrap();
            fs::remove_dir_all(self.usb.join("1-3:1.0")).unwrap();
        }

        fn screen(&self, edid: &[u8]) {
            Self::put(&self.drm, "card0-HDMI-A-1", "status", "connected");
            fs::write(self.drm.join("card0-HDMI-A-1").join("edid"), edid).unwrap();
        }
    }

    impl Drop for Sys {
        fn drop(&mut self) {
            if let Some(top) = self.usb.parent() {
                let _ = fs::remove_dir_all(top);
            }
        }
    }

    fn usb_of(facts: &[DevicesFact]) -> Vec<&Vec<UsbDevice>> {
        facts
            .iter()
            .filter_map(|f| match f {
                DevicesFact::Usb(d) => Some(d),
                DevicesFact::Screen(_)
                | DevicesFact::Unread(_)
                | DevicesFact::BootUsb(_)
                | DevicesFact::NewInput { .. }
                | DevicesFact::Typed { .. }
                | DevicesFact::Tapped { .. }
                | DevicesFact::Used { .. }
                | DevicesFact::Gone { .. }
                | DevicesFact::Trust { .. } => None,
            })
            .collect()
    }

    /// Invariant: a KVM plugged in while the watch is on reaches the device check as a USB fact naming it, and its unplugging as the list without it.
    /// Regression: the watch ignored (the order dropped), so a capture device is never seen.
    /// Owner: adapter
    #[test]
    fn a_kvm_attached_and_removed_is_told() {
        let sys = Sys::new("kvm");
        let mut watch = sys.watch();
        watch.set(true);
        let first = watch.due();
        assert_eq!(usb_of(&first), vec![&Vec::<UsbDevice>::new()]);
        sys.kvm();
        watch.looked = None;
        let attached = watch.due();
        let seen = usb_of(&attached);
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].len(), 1);
        assert_eq!(seen[0][0].name, "TinyPilot KVM");
        sys.unplug_kvm();
        watch.looked = None;
        assert_eq!(usb_of(&watch.due()), vec![&Vec::<UsbDevice>::new()]);
    }

    /// Invariant: with the watch off nothing is sent, and turned on again the list is told afresh.
    /// Regression: the order's `on` ignored, so a lock or a screen with no check still reads USB.
    /// Owner: adapter
    #[test]
    fn a_watch_that_is_off_sends_nothing() {
        let sys = Sys::new("off");
        sys.kvm();
        let mut watch = sys.watch();
        assert!(watch.due().is_empty());
        watch.set(true);
        assert_eq!(usb_of(&watch.due()).len(), 1);
        watch.set(false);
        assert!(watch.due().is_empty());
        watch.set(true);
        assert_eq!(usb_of(&watch.due()).len(), 1);
    }

    /// Invariant: a screen that is swapped in while the watch is on is told with its EDID's first block; one that is unplugged is told as none; a screen that did not change is not told.
    /// Regression: the screen not watched, so a TV swapped in mid-session is never judged.
    /// Owner: adapter
    #[test]
    fn a_screen_swapped_in_is_told() {
        let sys = Sys::new("screen");
        let mut watch = sys.watch();
        watch.set(true);
        assert!(watch.due().iter().all(|f| matches!(f, DevicesFact::Usb(_))));
        let mut tv = vec![0u8; 256];
        tv[0] = 0x55;
        tv[127] = 0x66;
        tv[200] = 0x77;
        sys.screen(&tv);
        watch.looked = None;
        let told = watch.due();
        let mut block = [0u8; 128];
        block.copy_from_slice(&tv[..128]);
        assert!(matches!(told.as_slice(), [DevicesFact::Screen(Some(Edid(b)))] if *b == block));
        watch.looked = None;
        assert!(watch.due().is_empty());
        Sys::put(&sys.drm, "card0-HDMI-A-1", "status", "disconnected");
        watch.looked = None;
        assert!(matches!(
            watch.due().as_slice(),
            [DevicesFact::Screen(None)]
        ));
    }

    /// Invariant: a device check that is built again (a second `WatchDevices(true)`) is told the USB list and a swapped-in screen again, though neither changed since the first.
    /// Regression: the second order tells nothing, so a KVM attached before a rebuild is never seen by the new check.
    /// Owner: adapter
    #[test]
    fn a_second_watch_order_tells_the_list_and_the_screen_again() {
        let sys = Sys::new("again");
        sys.kvm();
        sys.screen(&[5u8; 128]);
        let mut watch = sys.watch();
        watch.set(true);
        let first = watch.due();
        assert_eq!(usb_of(&first).len(), 1);
        assert!(
            first
                .iter()
                .any(|f| matches!(f, DevicesFact::Screen(Some(_))))
        );
        watch.set(true);
        let second = watch.due();
        assert_eq!(usb_of(&second).len(), 1);
        assert!(
            second
                .iter()
                .any(|f| matches!(f, DevicesFact::Screen(Some(_))))
        );
    }

    /// Invariant: a screen that is unchanged since the last look is not told again, for a repeated screen fact makes the check judge it afresh and put its TV reminder back.
    /// Regression: the same EDID sent at every look, so a TV that was understood is raised again every 700 ms.
    /// Owner: adapter
    #[test]
    fn an_unchanged_screen_is_not_told_again() {
        let sys = Sys::new("samescreen");
        sys.screen(&[5u8; 128]);
        let mut watch = sys.watch();
        watch.set(true);
        assert!(
            watch
                .due()
                .iter()
                .any(|f| matches!(f, DevicesFact::Screen(_)))
        );
        watch.looked = None;
        assert!(
            !watch
                .due()
                .iter()
                .any(|f| matches!(f, DevicesFact::Screen(_)))
        );
    }

    /// Invariant: at start one connector that cannot be read does not hide a screen connected on another.
    /// Regression: the start read gives up at the first unreadable connector, so a TV on the next one is judged as no screen.
    /// Owner: adapter
    #[test]
    fn an_unreadable_connector_does_not_hide_another_screen_at_start() {
        let sys = Sys::new("connectors");
        // card0 is connected and its EDID cannot be read; card1 holds the screen.
        Sys::put(&sys.drm, "card0-HDMI-A-1", "status", "connected");
        Sys::put(&sys.drm, "card1-HDMI-A-1", "status", "connected");
        fs::write(sys.drm.join("card1-HDMI-A-1").join("edid"), [5u8; 128]).unwrap();
        assert_eq!(orient::drm_edid(&sys.drm), vec![5u8; 128]);
        assert!(orient::drm_edid_read(&sys.drm).is_none());
    }

    fn unread_of(facts: &[DevicesFact]) -> Vec<Watched> {
        facts
            .iter()
            .filter_map(|f| match f {
                DevicesFact::Unread(w) => Some(*w),
                DevicesFact::Usb(_)
                | DevicesFact::Screen(_)
                | DevicesFact::BootUsb(_)
                | DevicesFact::NewInput { .. }
                | DevicesFact::Typed { .. }
                | DevicesFact::Tapped { .. }
                | DevicesFact::Used { .. }
                | DevicesFact::Gone { .. }
                | DevicesFact::Trust { .. } => None,
            })
            .collect()
    }

    /// Invariant: a USB look that fails (the directory gone, a device's identity or an interface's class unreadable) is told as `Unread(Usb)`, never as an empty list, and once for the run of failures, not at each look.
    /// Regression: a failed read taken as an empty list, or `Unread` sent at every look while it keeps failing.
    /// Owner: adapter
    #[test]
    fn a_failed_usb_look_is_unread_once_and_never_an_empty_list() {
        let sys = Sys::new("usbfail");
        sys.kvm();
        let mut watch = sys.watch();
        watch.set(true);
        assert_eq!(usb_of(&watch.due()).len(), 1);
        // An interface whose class cannot be read.
        fs::remove_file(sys.usb.join("1-3:1.0").join("bInterfaceClass")).unwrap();
        watch.looked = None;
        let first = watch.due();
        assert_eq!(unread_of(&first), vec![Watched::Usb]);
        assert!(usb_of(&first).is_empty());
        assert!(watch.failed.is_some());
        // A device whose identity cannot be read: the same run of failures.
        sys.unplug_kvm();
        Sys::put(&sys.usb, "1-4", "product", "no ids");
        watch.looked = None;
        assert!(watch.due().is_empty());
        assert!(watch.failed.is_some());
        // The directory itself.
        fs::remove_dir_all(&sys.usb).unwrap();
        watch.looked = None;
        assert!(watch.due().is_empty());
        assert!(watch.failed.is_some());
    }

    /// Invariant: a watch whose USB directory cannot be read says `Unread(Usb)` once, and the first good look after it tells the list, even the list last told before the failure.
    /// Regression: the list not told again after a failure, so the check's item for the failed look is never cleared.
    /// Owner: adapter
    #[test]
    fn a_good_look_after_a_failed_one_tells_the_list_again() {
        let sys = Sys::new("usbfirst");
        sys.kvm();
        let mut watch = sys.watch();
        watch.set(true);
        assert_eq!(usb_of(&watch.due()).len(), 1);
        fs::rename(&sys.usb, sys.usb.with_extension("away")).unwrap();
        watch.looked = None;
        assert_eq!(unread_of(&watch.due()), vec![Watched::Usb]);
        watch.looked = None;
        assert!(watch.due().is_empty());
        fs::rename(sys.usb.with_extension("away"), &sys.usb).unwrap();
        watch.looked = None;
        let told = watch.due();
        assert_eq!(usb_of(&told).len(), 1);
        assert!(unread_of(&told).is_empty());
        // A later failure is a new run.
        fs::remove_dir_all(&sys.usb).unwrap();
        watch.looked = None;
        assert_eq!(unread_of(&watch.due()), vec![Watched::Usb]);
    }

    /// Invariant: a watch started on an unreadable directory says `Unread(Usb)` at its first look, and the first look that works tells the list.
    /// Regression: the first failure taken as an empty list, or told nothing so the check reads it as nothing attached.
    /// Owner: adapter
    #[test]
    fn a_watch_started_on_an_unreadable_directory_is_unread_until_it_reads() {
        let sys = Sys::new("usbstart");
        fs::remove_dir_all(&sys.usb).unwrap();
        let mut watch = sys.watch();
        watch.set(true);
        let first = watch.due();
        assert_eq!(unread_of(&first), vec![Watched::Usb]);
        assert!(usb_of(&first).is_empty());
        fs::create_dir_all(&sys.usb).unwrap();
        sys.kvm();
        watch.looked = None;
        assert_eq!(usb_of(&watch.due()).len(), 1);
    }

    /// Invariant: a screen look that fails (a connected one's EDID cannot be read, an EDID is shorter than a block, the connectors cannot be listed) is told as `Unread(Screen)` once, never as no screen, and the good look after it tells the screen, though it is the one told before.
    /// Regression: a failed read taken as no screen, no `Unread` sent, or the same screen not told again so the item stays.
    /// Owner: adapter
    #[test]
    fn a_failed_screen_look_is_unread_once_and_the_next_good_one_is_told() {
        let sys = Sys::new("screenfail");
        let mut watch = sys.watch();
        watch.set(true);
        let _ = watch.due();
        sys.screen(&[7u8; 128]);
        watch.looked = None;
        assert_eq!(watch.due().len(), 1);
        // Connected, its EDID unreadable.
        fs::remove_file(sys.drm.join("card0-HDMI-A-1").join("edid")).unwrap();
        watch.looked = None;
        assert_eq!(unread_of(&watch.due()), vec![Watched::Screen]);
        assert!(watch.failed.is_some());
        // An EDID cut short: the same run.
        fs::write(sys.drm.join("card0-HDMI-A-1").join("edid"), [9u8; 40]).unwrap();
        watch.looked = None;
        assert!(watch.due().is_empty());
        assert!(watch.failed.is_some());
        // The connectors cannot be listed: the same run.
        fs::remove_dir_all(&sys.drm).unwrap();
        watch.looked = None;
        assert!(watch.due().is_empty());
        assert!(watch.failed.is_some());
        // The first screen reads again: told, though it is the one last told.
        sys.screen(&[7u8; 128]);
        watch.looked = None;
        assert!(matches!(
            watch.due().as_slice(),
            [DevicesFact::Screen(Some(Edid(b)))] if *b == [7u8; 128]
        ));
        watch.looked = None;
        assert!(watch.due().is_empty());
    }

    /// Invariant: a second `WatchDevices(true)` forgets an earlier `Unread` of either source, so a check built again is told that each is still unread.
    /// Regression: the run of failures remembered across the order, so the new check never learns the look fails and reads nothing as nothing attached.
    /// Owner: adapter
    #[test]
    fn a_second_watch_order_tells_unread_again() {
        let sys = Sys::new("unreadagain");
        let mut watch = sys.watch();
        fs::remove_dir_all(&sys.usb).unwrap();
        fs::remove_dir_all(&sys.drm).unwrap();
        watch.set(true);
        assert_eq!(unread_of(&watch.due()), vec![Watched::Usb, Watched::Screen]);
        watch.set(true);
        assert_eq!(unread_of(&watch.due()), vec![Watched::Usb, Watched::Screen]);
    }

    /// Invariant: a screen whose EDID is shorter than a block is `Unread(Screen)` at the first look, though it is the very EDID read at start.
    /// Regression: the unchanged check runs before the shortness check, so a short EDID present since start is never told and the check reads it as a screen it judged.
    /// Owner: adapter
    #[test]
    fn a_short_edid_already_short_at_start_is_unread() {
        let sys = Sys::new("shortstart");
        sys.screen(&[9u8; 100]);
        let mut watch = DevicesWatch::at(sys.usb.clone(), sys.drm.clone(), true, &[9u8; 100]);
        watch.set(true);
        assert_eq!(unread_of(&watch.due()), vec![Watched::Screen]);
    }

    /// Invariant: a PC, whose kernel has no DRM class, starts with no "could not be checked" item for its screen, at the first look or any later one; its USB list is told as on any machine.
    /// Regression: the missing `/sys/class/drm` taken for a failed look, so every PC, a laptop on its own panel included, opened on the Devices sheet saying the screen could not be checked.
    /// Owner: adapter
    #[test]
    fn a_pc_with_no_drm_class_has_no_unread_screen() {
        let sys = Sys::new("nodrm");
        fs::remove_dir_all(&sys.drm).unwrap();
        let mut watch = sys.watch();
        watch.set(true);
        let first = watch.due();
        assert!(unread_of(&first).is_empty());
        assert_eq!(usb_of(&first), vec![&Vec::<UsbDevice>::new()]);
        watch.looked = None;
        assert!(watch.due().is_empty());
        assert!(watch.failed.is_none());
        // A check built again after a lock: still nothing about the screen.
        watch.set(true);
        assert!(unread_of(&watch.due()).is_empty());
    }

    /// Invariant: on a Pi, whose DRM class was there at start, an HDMI screen whose connectors can no longer be listed still says `Unread(Screen)`, and one whose EDID cannot be read does too.
    /// Regression: the screen left unwatched whenever the class cannot be read, so a capture device behind an unreadable HDMI connector passes unseen.
    /// Owner: adapter
    #[test]
    fn a_pi_whose_hdmi_cannot_be_read_still_asks() {
        let sys = Sys::new("pidrm");
        sys.screen(&[7u8; 128]);
        let mut watch = DevicesWatch::at(sys.usb.clone(), sys.drm.clone(), true, &[7u8; 128]);
        watch.set(true);
        assert!(unread_of(&watch.due()).is_empty());
        fs::remove_file(sys.drm.join("card0-HDMI-A-1").join("edid")).unwrap();
        watch.looked = None;
        assert_eq!(unread_of(&watch.due()), vec![Watched::Screen]);
        fs::remove_dir_all(&sys.drm).unwrap();
        watch.set(true);
        assert_eq!(unread_of(&watch.due()), vec![Watched::Screen]);
    }
}
