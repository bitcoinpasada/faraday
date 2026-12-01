//! The device check's watch (`Order::WatchDevices`, 06 section 7): while it is on, the USB
//! devices attached and the screen's EDID are looked at every [`EVERY`] and told to the app when
//! they change, from the same sources `main` read: `/sys/bus/usb/devices` and the connected
//! connector's EDID under `/sys/class/drm`.
//!
//! The port has no fact for a look that failed. A failed look therefore tells nothing: what was
//! last told stays what the check holds, the look is made again at the next turn, and a failure
//! is never sent as "nothing attached" or "no screen".

use std::path::PathBuf;
use std::time::{Duration, Instant};

use faraday_port::devices::Edid;
use faraday_port::devices::UsbDevice;
use faraday_port::event::DevicesFact;

use crate::{machine, orient, usb};

/// How often the watch looks (`main`'s stick scan).
pub const EVERY: Duration = Duration::from_millis(700);

pub struct DevicesWatch {
    on: bool,
    usb_root: PathBuf,
    drm_root: PathBuf,
    /// Whether the screen is watched: only on the device, as `main` did.
    screen: bool,
    /// The USB list last told; `None` until one is, and again after the watch is turned off.
    usb_told: Option<Vec<UsbDevice>>,
    /// The connected connector's EDID as last seen; at first the one read at start.
    screen_seen: Vec<u8>,
    /// The EDID read at start, which every device check the app builds starts from.
    screen_at_start: Vec<u8>,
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

    pub fn at(usb_root: PathBuf, drm_root: PathBuf, screen: bool, edid_at_start: &[u8]) -> Self {
        DevicesWatch {
            on: false,
            usb_root,
            drm_root,
            screen,
            usb_told: None,
            screen_seen: edid_at_start.to_vec(),
            screen_at_start: edid_at_start.to_vec(),
            looked: None,
            failed: None,
        }
    }

    /// `Order::WatchDevices(on)`. Every `true` is a device check that has been told nothing (the
    /// app is built again after a lock whose keep failed, as `main`'s `start_again` knew): the
    /// first look tells the USB list, and the screen when it differs from the one read at
    /// start, which the new check starts from. Turned off, nothing more is sent.
    pub fn set(&mut self, on: bool) {
        self.on = on;
        self.looked = None;
        self.usb_told = None;
        self.screen_seen = self.screen_at_start.clone();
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
                if self.usb_told.as_ref() != Some(&now) {
                    facts.push(DevicesFact::Usb(now.clone()));
                    self.usb_told = Some(now);
                }
            }
            None => self.failed = Some("the USB devices could not be read"),
        }
        if self.screen {
            match orient::drm_edid_read(&self.drm_root) {
                Some(now) if now != self.screen_seen => match edid_of(&now) {
                    // `Some(None)`: no connected screen with an EDID now.
                    Some(edid) => {
                        facts.push(DevicesFact::Screen(edid));
                        self.screen_seen = now;
                    }
                    None => self.failed = Some("the screen's EDID is shorter than a block"),
                },
                Some(_) => {}
                None => self.failed = Some("the screen could not be read"),
            }
        }
        facts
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

    /// Invariant: a USB look that fails (the directory gone, a device's identity or an interface's class unreadable) tells nothing, so it is never "nothing attached", and what was told stays.
    /// Regression: a failed read taken as an empty list, which clears a KVM from the check.
    /// Owner: adapter
    #[test]
    fn a_failed_usb_look_is_not_an_empty_list() {
        let sys = Sys::new("usbfail");
        sys.kvm();
        let mut watch = sys.watch();
        watch.set(true);
        assert_eq!(usb_of(&watch.due()).len(), 1);
        // An interface whose class cannot be read.
        fs::remove_file(sys.usb.join("1-3:1.0").join("bInterfaceClass")).unwrap();
        watch.looked = None;
        assert!(watch.due().is_empty());
        assert!(watch.failed.is_some());
        // A device whose identity cannot be read.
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

    /// Invariant: a USB look that fails before any list was told tells nothing either, and the first look that works tells the list.
    /// Regression: the first failure taken as an empty list.
    /// Owner: adapter
    #[test]
    fn a_watch_started_on_an_unreadable_directory_tells_the_list_once_it_reads() {
        let sys = Sys::new("usbfirst");
        fs::remove_dir_all(&sys.usb).unwrap();
        let mut watch = sys.watch();
        watch.set(true);
        assert!(usb_of(&watch.due()).is_empty());
        fs::create_dir_all(&sys.usb).unwrap();
        sys.kvm();
        watch.looked = None;
        assert_eq!(usb_of(&watch.due()).len(), 1);
    }

    /// Invariant: a screen look that fails (the connectors cannot be listed, a connected one's EDID cannot be read, an EDID is shorter than a block) tells nothing, so it is never "no screen" and never a block of zeros.
    /// Regression: a failed read taken as no screen, which clears a held TV from the check.
    /// Owner: adapter
    #[test]
    fn a_failed_screen_look_is_not_no_screen() {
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
        assert!(watch.due().is_empty());
        assert!(watch.failed.is_some());
        // An EDID cut short.
        fs::write(sys.drm.join("card0-HDMI-A-1").join("edid"), [9u8; 40]).unwrap();
        watch.looked = None;
        assert!(watch.due().is_empty());
        assert!(watch.failed.is_some());
        // The connectors cannot be listed.
        fs::remove_dir_all(&sys.drm).unwrap();
        watch.looked = None;
        assert!(watch.due().is_empty());
        assert!(watch.failed.is_some());
    }
}
