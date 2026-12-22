//! Which screen the Pi's boot script finds (`docs/IMAGES.md` §3.2), run
//! over a stand-in `/sys`, configfs, `/dev` and screen directory with the
//! probe answers faked: what a person sees is the screen the Pi starts
//! on, HDMI when none is found, and the arguments the shell is given. The
//! script's waits are counted and not slept, and what comes late comes at
//! one of them.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::process::Command;

fn script() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../build/image/common/rootfs-overlay/etc/init.d/screen")
}

/// Runs the script `$1` with a `sleep` that sleeps nothing: the `N`th one
/// runs `sleeps/at-N`, where a test put it there.
const RUN: &str = r#"
sleep() {
    _slept=$(($(cat "$FARADAY_TEST_SLEEPS/count") + 1))
    echo "$_slept" > "$FARADAY_TEST_SLEEPS/count"
    if [ -f "$FARADAY_TEST_SLEEPS/at-$_slept" ]; then . "$FARADAY_TEST_SLEEPS/at-$_slept"; fi
}
. "$1"
"#;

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
            "sleeps",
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
        fs::write(root.join("sleeps/count"), "0\n").unwrap();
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
        let r = &self.root;
        let dev = r.join(format!("sys/devices/{bus}/3-00{addr}/input/input3"));
        fs::create_dir_all(&dev).unwrap();
        fs::write(dev.join("name"), format!("{name} Capacitive TouchScreen\n")).unwrap();
        symlink(&dev, r.join("sys/class/input/input3")).unwrap();
    }

    /// Has `command` run at the script's `n`th wait.
    fn at_wait(&self, n: u32, command: &str) {
        fs::write(self.root.join(format!("sleeps/at-{n}")), command).unwrap();
    }

    /// The framebuffer the rebind leaves, at `size` (`W,H`).
    fn framebuffer(&self, size: &str) {
        fs::write(self.root.join("dev/fb0"), "").unwrap();
        fs::write(self.root.join("sys/class/graphics/fb0/virtual_size"), size).unwrap();
    }

    fn run(&self) -> String {
        self.run_waiting_for_hdmi("0")
    }

    /// The script run with `tenths` of a second for HDMI to read connected.
    fn run_waiting_for_hdmi(&self, tenths: &str) -> String {
        let r = &self.root;
        let ok = Command::new("sh")
            .args(["-c", RUN, "sh"])
            .arg(script())
            .env("FARADAY_TEST_SLEEPS", r.join("sleeps"))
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
        args.trim().to_string()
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

/// Invariant: A connected monitor that already has a framebuffer is left as it is.
/// Regression: The connector is forced on over a working framebuffer (main 26e1b0b2b)
/// Owner: adapter
#[test]
fn a_connected_monitor_with_a_framebuffer_is_left_alone() {
    let rig = Rig::new("hdmi-up");
    rig.hdmi("connected");
    rig.framebuffer("1920,1080");
    let args = rig.run();
    assert_eq!(args, HDMI);
    assert_eq!(rig.hdmi_status(), "connected");
}

/// Invariant: A connected monitor with no framebuffer has its connector forced on.
/// Regression: A monitor with no framebuffer stays dark (main 26e1b0b2b)
/// Owner: adapter
#[test]
fn a_connected_monitor_with_no_framebuffer_is_forced_on() {
    let rig = Rig::new("hdmi-no-modes");
    rig.hdmi("connected");
    let args = rig.run();
    assert_eq!(args, HDMI);
    assert_eq!(rig.hdmi_status().trim(), "on-digital");
}

/// Invariant: The 2.8 inch panel with HDMI unplugged gives its own screen, its overlays kept, and leaves the connector alone.
/// Regression: The HDMI connector is forced on when nothing is plugged in (main 26e1b0b2b)
/// Owner: adapter
#[test]
fn a_panel_with_hdmi_unplugged_does_not_force_the_connector() {
    let rig = Rig::new("hdmi-unplugged");
    rig.controller("i2c-gpio", "5d", "Goodix");
    rig.framebuffer("480,640");
    assert_eq!(rig.run_waiting_for_hdmi("5"), DPI28);
    assert_eq!(rig.loaded().len(), 2, "its touch and display overlays stay");
    assert_ne!(rig.hdmi_status().trim(), "on-digital");
}

/// Invariant: An HDMI screen slow to read as connected still wins over the panel.
/// Regression: A monitor that reads connected late loses to the panel (main 26e1b0b2b, dba68b92f)
/// Owner: adapter
#[test]
fn an_hdmi_screen_slow_to_read_connected_wins_over_the_panel_also_attached() {
    let rig = Rig::new("hdmi-slow");
    rig.controller("i2c-gpio", "5d", "Goodix");
    // The panel's own mode: tried, it would be taken.
    rig.framebuffer("480,640");
    let status = rig.root.join("sys/class/drm/card0-HDMI-A-1/status");
    rig.at_wait(2, &format!("echo connected > '{}'", status.display()));
    let args = rig.run_waiting_for_hdmi("20");
    assert_eq!(args, HDMI);
    assert!(rig.loaded().is_empty(), "no panel's overlay is loaded");
}

/// Invariant: A controller of another name, address or bus is not taken for a screen.
/// Regression: Any touch controller selects a panel.
/// Owner: adapter
#[test]
fn a_controller_of_another_name_address_or_bus_is_not_the_screen() {
    for (bus, addr, name) in [
        ("i2c-gpio", "5d", "Other"),
        ("i2c-gpio", "27", "Goodix"),
        ("i2c-1", "5d", "Goodix"),
    ] {
        let rig = Rig::new("other");
        rig.controller(bus, addr, name);
        rig.framebuffer("480,640");
        let args = rig.run();
        assert_eq!(args, HDMI, "{name} at {addr} on {bus}");
        assert!(rig.loaded().is_empty());
    }
}

/// Invariant: A controller that answers late is found within the wait.
/// Regression: A late controller is missed and the Pi starts on HDMI.
/// Owner: adapter
#[test]
fn a_controller_that_answers_late_is_found_within_the_wait() {
    let rig = Rig::new("late");
    rig.framebuffer("480,640");
    rig.controller("i2c-gpio", "5d", "Goodix");
    let (link, away) = (
        rig.root.join("sys/class/input/input3"),
        rig.root.join("away"),
    );
    fs::rename(&link, &away).unwrap();
    rig.at_wait(2, &format!("mv '{}' '{}'", away.display(), link.display()));
    let args = rig.run();
    assert_eq!(args, DPI28);
}

/// Invariant: A rebind that leaves no framebuffer starts the Pi on HDMI.
/// Regression: The panel is kept with no framebuffer behind it.
/// Owner: adapter
#[test]
fn a_rebind_leaving_no_framebuffer_starts_on_hdmi() {
    let rig = Rig::new("nofb");
    rig.controller("i2c-gpio", "5d", "Goodix");
    let args = rig.run();
    assert_eq!(args, HDMI);
    assert!(rig.loaded().is_empty(), "the overlays are removed");
}

/// Invariant: A framebuffer at another mode than the panel's starts the Pi on HDMI.
/// Regression: A wrong-sized framebuffer is accepted for the panel.
/// Owner: adapter
#[test]
fn a_framebuffer_at_another_mode_starts_on_hdmi() {
    let rig = Rig::new("mode");
    rig.controller("i2c-gpio", "5d", "Goodix");
    rig.framebuffer("1920,1080");
    let args = rig.run();
    assert_eq!(args, HDMI);
}

/// Invariant: The GT911 at the overlay's other address is found too.
/// Regression: Only one of the controller's two addresses is probed (main d841b0eeb)
/// Owner: adapter
#[test]
fn the_gt911_at_the_overlays_other_address_is_found_too() {
    let rig = Rig::new("addr14");
    rig.controller("i2c-gpio", "14", "Goodix");
    rig.framebuffer("480,640");
    let args = rig.run();
    assert_eq!(args, DPI28);
}
