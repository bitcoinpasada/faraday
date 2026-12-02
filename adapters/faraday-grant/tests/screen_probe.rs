//! Which screen the Pi's boot script finds (`docs/IMAGES.md` §3.2), run
//! over a stand-in `/sys`, configfs, `/dev` and screen directory with the
//! probe answers faked: what a person sees is the screen the Pi starts
//! on, HDMI when none is found, and the arguments the shell is given.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

fn script() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../image/common/rootfs-overlay/etc/init.d/screen")
}

/// A stand-in system, in its own directory.
struct Rig {
    root: PathBuf,
}

/// What a panel's probe expects: (screen, controller name, bus, address),
/// and its panel.conf.
const SCREENS: &[(&str, &str, &str, &str, &str)] = &[(
    "dpi28",
    "Goodix",
    "i2c-gpio",
    "14 5d",
    "SIZE=480x640\nDPI=286\nTOUCH_NAME=Goodix\nTOUCH_GRID=640x480\nNATIVE=portrait\n",
)];

const HDMI: &str = "--touch-grid 1280x800";

const DPI28: &str =
    "--size 480x640 --dpi 286 --touch-name Goodix --touch-grid 640x480 --native portrait";

impl Rig {
    fn new(name: &str) -> Rig {
        let root =
            std::env::temp_dir().join(format!("faraday-screen-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for d in [
            "sys/class/drm/card0-HDMI-A-1",
            "sys/class/input",
            "sys/class/graphics/fb0",
            "sys/bus/platform/drivers/vc4-drm",
            "cfg/device-tree/overlays",
            "dev",
            "run",
        ] {
            fs::create_dir_all(root.join(d)).unwrap();
        }
        let drv = root.join("sys/bus/platform/drivers/vc4-drm");
        fs::write(drv.join("bind"), "").unwrap();
        fs::write(drv.join("unbind"), "").unwrap();
        symlink("../../../../devices/gpu", drv.join("gpu")).unwrap();
        let screens = root.join("etc/screens");
        for (s, name, bus, addr, conf) in SCREENS {
            let d = screens.join(s);
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join("panel.conf"), conf).unwrap();
            fs::write(
                d.join("probe.conf"),
                format!("KIND=gpio\nTOUCH_NAME={name}\nI2C_BUS={bus}\nI2C_ADDR=\"{addr}\"\n"),
            )
            .unwrap();
            fs::write(d.join("touch.dtbo"), "touch").unwrap();
            fs::write(d.join("display.dtbo"), "display").unwrap();
        }
        fs::create_dir_all(screens.join("hdmi")).unwrap();
        fs::write(screens.join("hdmi/panel.conf"), "TOUCH_GRID=1280x800\n").unwrap();
        fs::write(screens.join("order"), "dpi28\n").unwrap();
        let rig = Rig { root };
        rig.hdmi("disconnected");
        rig
    }

    fn hdmi(&self, status: &str) {
        fs::write(
            self.root.join("sys/class/drm/card0-HDMI-A-1/status"),
            status,
        )
        .unwrap();
    }

    fn hdmi_status(&self) -> String {
        fs::read_to_string(self.root.join("sys/class/drm/card0-HDMI-A-1/status")).unwrap()
    }

    /// The input device a controller answers as, on the bus the overlay
    /// creates.
    fn controller(&self, bus: &str, addr: &str, name: &str) {
        controller_in(&self.root, bus, addr, name);
    }

    /// The framebuffer the rebind leaves, at `size` (`W,H`).
    fn framebuffer(&self, size: &str) {
        fs::write(self.root.join("dev/fb0"), "").unwrap();
        fs::write(self.root.join("sys/class/graphics/fb0/virtual_size"), size).unwrap();
    }

    fn run(&self) -> (String, String) {
        self.run_waiting_for_hdmi("0")
    }

    /// The script run with `tenths` of a second for HDMI to read connected.
    fn run_waiting_for_hdmi(&self, tenths: &str) -> (String, String) {
        let r = &self.root;
        let ok = Command::new("sh")
            .arg(script())
            .env("FARADAY_SCREEN_SYS", r.join("sys"))
            .env("FARADAY_SCREEN_CONFIGFS", r.join("cfg"))
            .env("FARADAY_SCREEN_DIR", r.join("etc/screens"))
            .env("FARADAY_SCREEN_RUN", r.join("run/faraday-screen"))
            .env("FARADAY_SCREEN_DEV", r.join("dev"))
            .env("FARADAY_SCREEN_KMSG", r.join("kmsg"))
            .env("FARADAY_SCREEN_MOUNT", "true")
            .env("FARADAY_SCREEN_UMOUNT", "true")
            .env("FARADAY_SCREEN_WAIT", "5")
            .env("FARADAY_SCREEN_FB_WAIT", "3")
            .env("FARADAY_SCREEN_HDMI_WAIT", tenths)
            .status()
            .unwrap()
            .success();
        assert!(ok, "the script ends 0 whatever it finds");
        let args = fs::read_to_string(r.join("run/faraday-screen/args")).unwrap();
        let log = fs::read_to_string(r.join("kmsg")).unwrap_or_default();
        (args.trim().to_string(), log)
    }

    /// Overlays still loaded when the script ended.
    fn loaded(&self) -> Vec<String> {
        fs::read_dir(self.root.join("cfg/device-tree/overlays"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect()
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn controller_in(root: &Path, bus: &str, addr: &str, name: &str) {
    let dev = root.join(format!("sys/devices/{bus}/3-00{addr}/input/input3"));
    fs::create_dir_all(&dev).unwrap();
    fs::write(dev.join("name"), format!("{name} Capacitive TouchScreen\n")).unwrap();
    let link = root.join("sys/class/input/input3");
    let _ = fs::remove_file(&link);
    symlink(&dev, link).unwrap();
}

/// Invariant: A connected HDMI screen is chosen over an attached panel.
/// Regression: A panel's overlay is loaded while a monitor is connected.
/// Owner: adapter
#[test]
fn an_hdmi_screen_wins_over_the_panel_also_attached() {
    if !script().exists() {
        return;
    }
    let rig = Rig::new("hdmi");
    rig.hdmi("connected");
    rig.controller("i2c-gpio", "5d", "Goodix");
    rig.framebuffer("480,640");
    let (args, _) = rig.run();
    assert_eq!(args, HDMI);
    assert!(rig.loaded().is_empty(), "no panel's overlay is loaded");
}

/// Invariant: A connected monitor that already has a framebuffer is left as it is.
/// Regression: The connector is forced on over a working framebuffer.
/// Owner: adapter
#[test]
fn a_connected_monitor_with_a_framebuffer_is_left_alone() {
    if !script().exists() {
        return;
    }
    let rig = Rig::new("hdmi-up");
    rig.hdmi("connected");
    rig.framebuffer("1920,1080");
    let (args, log) = rig.run();
    assert_eq!(args, HDMI);
    assert_eq!(rig.hdmi_status(), "connected");
    assert!(!log.contains("forcing"), "{log}");
}

/// Invariant: A connected monitor with no framebuffer has its connector forced on.
/// Regression: A monitor with no framebuffer stays dark.
/// Owner: adapter
#[test]
fn a_connected_monitor_with_no_framebuffer_is_forced_on() {
    if !script().exists() {
        return;
    }
    let rig = Rig::new("hdmi-no-modes");
    rig.hdmi("connected");
    let (args, log) = rig.run();
    assert_eq!(args, HDMI);
    assert_eq!(rig.hdmi_status().trim(), "on-digital");
    assert!(log.contains("still no framebuffer"), "{log}");
    assert!(rig.loaded().is_empty(), "no panel's overlay is loaded");
}

/// Invariant: A panel with HDMI unplugged leaves the connector alone.
/// Regression: The HDMI connector is forced on when nothing is plugged in.
/// Owner: adapter
#[test]
fn a_panel_with_hdmi_unplugged_does_not_force_the_connector() {
    if !script().exists() {
        return;
    }
    let rig = Rig::new("hdmi-unplugged");
    rig.controller("i2c-gpio", "5d", "Goodix");
    rig.framebuffer("480,640");
    let (args, _) = rig.run_waiting_for_hdmi("5");
    assert_eq!(args, DPI28);
    assert_ne!(rig.hdmi_status().trim(), "on-digital");
}

/// Invariant: An HDMI screen slow to read as connected still wins over the panel.
/// Regression: A monitor that reads connected late loses to the panel.
/// Owner: adapter
#[test]
fn an_hdmi_screen_slow_to_read_connected_wins_over_the_panel_also_attached() {
    if !script().exists() {
        return;
    }
    let rig = Rig::new("hdmi-slow");
    rig.controller("i2c-gpio", "5d", "Goodix");
    rig.framebuffer("1920,1080");
    let status = rig.root.join("sys/class/drm/card0-HDMI-A-1/status");
    let done = Arc::new(AtomicBool::new(false));
    let screen = done.clone();
    let t = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        // The script's own write lands in this stand-in file, so the screen
        // goes on saying so.
        while !screen.load(Ordering::Relaxed) {
            fs::write(&status, "connected").unwrap();
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    let (args, log) = rig.run_waiting_for_hdmi("20");
    done.store(true, Ordering::Relaxed);
    t.join().unwrap();
    assert_eq!(args, HDMI);
    assert!(log.contains("HDMI connected"), "{log}");
    assert!(rig.loaded().is_empty(), "no panel's overlay is loaded");
}

/// Invariant: The 2.8 inch GT911 controller answering gives its screen.
/// Regression: The 2.8 inch panel is not recognised and the Pi starts on HDMI.
/// Owner: adapter
#[test]
fn the_2_8_inch_gt911_answering_gives_its_screen() {
    if !script().exists() {
        return;
    }
    let rig = Rig::new("gt911");
    rig.controller("i2c-gpio", "5d", "Goodix");
    rig.framebuffer("480,640");
    let (args, _) = rig.run();
    assert_eq!(args, DPI28);
    assert_eq!(rig.loaded().len(), 2, "its touch and display overlays stay");
}

/// Invariant: A controller of another name, address or bus is not taken for a screen.
/// Regression: Any touch controller selects a panel.
/// Owner: adapter
#[test]
fn a_controller_of_another_name_address_or_bus_is_not_the_screen() {
    if !script().exists() {
        return;
    }
    for (bus, addr, name) in [
        ("i2c-gpio", "5d", "Other"),
        ("i2c-gpio", "27", "Goodix"),
        ("i2c-1", "5d", "Goodix"),
    ] {
        let rig = Rig::new("other");
        rig.controller(bus, addr, name);
        rig.framebuffer("480,640");
        let (args, _) = rig.run();
        assert_eq!(args, HDMI, "{name} at {addr} on {bus}");
        assert!(rig.loaded().is_empty());
    }
}

/// Invariant: A controller that answers late is found within the wait.
/// Regression: A late controller is missed and the Pi starts on HDMI.
/// Owner: adapter
#[test]
fn a_controller_that_answers_late_is_found_within_the_wait() {
    if !script().exists() {
        return;
    }
    let rig = Rig::new("late");
    rig.framebuffer("480,640");
    let root = rig.root.clone();
    let t = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        controller_in(&root, "i2c-gpio", "5d", "Goodix");
    });
    let (args, _) = rig.run();
    t.join().unwrap();
    assert_eq!(args, DPI28);
}

/// Invariant: A rebind that leaves no framebuffer starts the Pi on HDMI.
/// Regression: The panel is kept with no framebuffer behind it.
/// Owner: adapter
#[test]
fn a_rebind_leaving_no_framebuffer_starts_on_hdmi() {
    if !script().exists() {
        return;
    }
    let rig = Rig::new("nofb");
    rig.controller("i2c-gpio", "5d", "Goodix");
    let (args, log) = rig.run();
    assert_eq!(args, HDMI);
    assert!(log.contains("no framebuffer"));
    assert!(rig.loaded().is_empty(), "the overlays are removed");
}

/// Invariant: A framebuffer at another mode than the panel's starts the Pi on HDMI.
/// Regression: A wrong-sized framebuffer is accepted for the panel.
/// Owner: adapter
#[test]
fn a_framebuffer_at_another_mode_starts_on_hdmi() {
    if !script().exists() {
        return;
    }
    let rig = Rig::new("mode");
    rig.controller("i2c-gpio", "5d", "Goodix");
    rig.framebuffer("1920,1080");
    let (args, _) = rig.run();
    assert_eq!(args, HDMI);
}

/// Invariant: With no screen found the Pi starts on HDMI and the overlays are removed.
/// Regression: A panel's overlay stays loaded after nothing was found.
/// Owner: adapter
#[test]
fn nothing_found_is_hdmi_and_the_overlays_are_gone() {
    if !script().exists() {
        return;
    }
    let rig = Rig::new("none");
    let (args, log) = rig.run();
    assert_eq!(args, HDMI);
    assert!(log.contains("no panel found"));
    assert!(rig.loaded().is_empty());
}

/// Invariant: The GT911 at the overlay's other address is found too.
/// Regression: Only one of the controller's two addresses is probed.
/// Owner: adapter
#[test]
fn the_gt911_at_the_overlays_other_address_is_found_too() {
    if !script().exists() {
        return;
    }
    let rig = Rig::new("addr14");
    rig.controller("i2c-gpio", "14", "Goodix");
    rig.framebuffer("480,640");
    let (args, _) = rig.run();
    assert_eq!(args, DPI28);
}

/// Invariant: A configfs that stays mounted is logged.
/// Regression: A failed unmount of configfs passes without a trace.
/// Owner: adapter
#[test]
fn a_configfs_that_stays_mounted_is_logged() {
    if !script().exists() {
        return;
    }
    let rig = Rig::new("umount");
    let r = &rig.root;
    let ok = Command::new("sh")
        .arg(script())
        .env("FARADAY_SCREEN_SYS", r.join("sys"))
        .env("FARADAY_SCREEN_CONFIGFS", r.join("cfg"))
        .env("FARADAY_SCREEN_DIR", r.join("etc/screens"))
        .env("FARADAY_SCREEN_RUN", r.join("run/faraday-screen"))
        .env("FARADAY_SCREEN_DEV", r.join("dev"))
        .env("FARADAY_SCREEN_KMSG", r.join("kmsg"))
        .env("FARADAY_SCREEN_MOUNT", "true")
        .env("FARADAY_SCREEN_UMOUNT", "false")
        .env("FARADAY_SCREEN_WAIT", "2")
        .env("FARADAY_SCREEN_HDMI_WAIT", "0")
        .status()
        .unwrap()
        .success();
    assert!(ok);
    let log = fs::read_to_string(r.join("kmsg")).unwrap();
    assert!(log.contains("configfs was not unmounted"));
}
