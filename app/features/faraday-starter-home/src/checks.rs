//! What Home reads from this computer's facts (`docs/STARTER.md` §3.1, §3.1a): the checks and
//! their summary, the checklist and its next step, the card's button and what holds a restart.
//! `main`'s `decide.rs` and the Starter's lookups, as pure functions of the facts; next carries no
//! Mac (`faraday_port::system::Os` is Linux or Windows), so `main`'s Mac rows are not here.

use faraday_port::Text;
use faraday_port::system::{Bus, Camera, Computer, Concern, ConcernKind, Disk, FaradayStick, Os};
use faraday_strings::EN;

/// How a check on This computer reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Passed: green.
    Good,
    /// A step to take, not a failure: amber.
    Step,
    /// Not compatible: red.
    Bad,
}

/// One check on This computer: what was checked, what it found and how it reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    /// What was checked.
    pub label: &'static str,
    /// What it found.
    pub value: Text,
    /// How it reads.
    pub tone: Tone,
}

/// The summary line above the checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Summary {
    /// Every check that decides it passes.
    Can,
    /// It can, but the stick has no camera to use.
    CanWithoutCamera,
    /// A red row: a check that decides it fails, or something that holds the restart.
    Cannot,
}

/// An item of the checklist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// Make a Faraday stick.
    MakeStick,
    /// Start this computer from the stick.
    Start,
    /// Turn Secure Boot back on.
    SecureBootOn,
}

/// One row of the checklist.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The item.
    pub item: Item,
    /// What it shows.
    pub state: Text,
    /// It is done.
    pub done: bool,
}

/// The This computer card's button: the first that applies (§3.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    /// No Faraday stick attached, or a computer that cannot start one: Make a Faraday stick.
    Make,
    /// Windows, another encryption product's rescue not confirmed (§6.4).
    Rescue,
    /// Secure Boot on or not known, or the restart from the stick did not happen: Restart into
    /// the BIOS, after the sheet.
    Firmware,
    /// Secure Boot off: Restart from the stick, after the sheet.
    Stick,
}

/// What Home's lookups read, every time Home is drawn.
#[derive(Clone, Copy)]
pub struct Facts<'a> {
    /// This computer.
    pub computer: &'a Computer,
    /// The disks attached.
    pub disks: &'a [Disk],
    /// What was found attached that can see or record (§3.1a).
    pub concerns: &'a [Concern],
    /// The items of concern let through until the app is closed, by id.
    pub let_through: &'a [Text],
    /// BitLocker is on on the system drive, as last read (Windows).
    pub bitlocker_on: bool,
    /// Another encryption product is here and its rescue is not yet confirmed (§6.4).
    pub other_open: bool,
    /// The restart from the stick was tried and did not happen.
    pub stick_restart_failed: bool,
}

impl Facts<'_> {
    /// This computer can start the x86-64 stick at all: not an ARM computer.
    pub fn can_start(&self) -> bool {
        !self.computer.arm
    }

    /// The first Faraday stick attached, when one is.
    pub fn stick(&self) -> Option<&Disk> {
        self.disks
            .iter()
            .find(|d| d.bus == Bus::Usb && d.faraday.is_some())
    }

    /// The items that hold the restart buttons (§3.1a): a virtual machine always (the stick must
    /// start on the real computer), a TV and a KVM switch not let through; a wireless receiver
    /// holds nothing.
    pub fn restart_holds(&self) -> Vec<&Concern> {
        self.concerns
            .iter()
            .filter(|c| match c.kind {
                ConcernKind::VirtualMachine => true,
                ConcernKind::Tv | ConcernKind::Kvm => !self.let_through.contains(&c.id),
                ConcernKind::Receiver | ConcernKind::BoltReceiver => false,
            })
            .collect()
    }

    /// Home's line for a wireless receiver attached, which holds nothing: the warning for any
    /// receiver but Logitech's Bolt, the Bolt's own line when it is the only kind attached.
    pub fn receiver_line(&self) -> Option<&'static str> {
        let has = |k: ConcernKind| self.concerns.iter().any(|c| c.kind == k);
        if has(ConcernKind::Receiver) {
            Some(EN.devices_receiver_notice)
        } else if has(ConcernKind::BoltReceiver) {
            Some(EN.devices_bolt_notice)
        } else {
            None
        }
    }

    /// The checks of this computer: start mode, Secure Boot and camera always, the processor only
    /// when ARM, BitLocker only on Windows with it on. The verdicts are `main`'s: UEFI good,
    /// legacy BIOS bad, ARM a bad row, Secure Boot on or not read a step.
    pub fn checks(&self) -> Vec<Check> {
        let c = self.computer;
        let check = |label, value: &str, tone| Check {
            label,
            value: Text::of(value),
            tone,
        };
        let mut rows = vec![if c.uefi {
            check(
                EN.starter_check_start_mode,
                EN.starter_check_uefi,
                Tone::Good,
            )
        } else {
            check(
                EN.starter_check_start_mode,
                EN.starter_check_legacy,
                Tone::Bad,
            )
        }];
        if c.arm {
            rows.push(check(
                EN.starter_check_processor,
                EN.starter_check_arm,
                Tone::Bad,
            ));
        }
        rows.push(match c.secure_boot {
            Some(false) => check(
                EN.starter_check_secure_boot,
                EN.starter_check_off,
                Tone::Good,
            ),
            Some(true) => check(
                EN.starter_check_secure_boot,
                EN.starter_check_on,
                Tone::Step,
            ),
            None => check(
                EN.starter_check_secure_boot,
                EN.starter_check_not_read,
                Tone::Step,
            ),
        });
        let (value, tone) = match c.camera {
            Camera::Usable => (EN.starter_check_camera_usable, Tone::Good),
            Camera::None => (EN.starter_check_camera_none, Tone::Step),
            Camera::NotUsable => (EN.starter_check_camera_not_usable, Tone::Step),
            Camera::Unknown => (EN.starter_check_camera_unknown, Tone::Step),
        };
        rows.push(check(EN.starter_check_camera, value, tone));
        if c.os == Os::Windows && self.bitlocker_on {
            rows.push(check(
                EN.starter_check_bitlocker,
                EN.starter_check_on,
                Tone::Step,
            ));
        }
        rows
    }

    /// The lines of the items that hold the restart, each red (§3.1a's findings), with the id Continue
    /// anyway lets through: none for a virtual machine.
    pub fn hold_lines(&self) -> Vec<(Text, Option<Text>)> {
        self.restart_holds()
            .into_iter()
            .map(|c| {
                let template = match c.kind {
                    ConcernKind::Tv => EN.starter_concern_tv,
                    ConcernKind::Kvm => EN.starter_concern_kvm,
                    _ => EN.starter_concern_vm,
                };
                let name = if c.name.is_empty() {
                    match c.kind {
                        ConcernKind::Tv => EN.starter_concern_screen,
                        ConcernKind::Kvm => EN.starter_concern_device,
                        _ => EN.starter_concern_computer,
                    }
                } else {
                    c.name.as_str()
                };
                // A TV and a KVM switch can be let through by their id; a virtual machine never.
                let id = (c.kind != ConcernKind::VirtualMachine).then(|| c.id.clone());
                (Text::fill(template, &[name]), id)
            })
            .collect()
    }

    /// The summary above the checks: cannot while any row is red (the start mode, the processor,
    /// or something that holds the restart); without a camera while the Camera row reads none
    /// found or not usable; can otherwise. A step to take does not change it.
    pub fn summary(&self) -> Summary {
        let c = self.computer;
        if !c.uefi || !self.can_start() || !self.restart_holds().is_empty() {
            Summary::Cannot
        } else if matches!(c.camera, Camera::None | Camera::NotUsable) {
            Summary::CanWithoutCamera
        } else {
            Summary::Can
        }
    }

    /// The checklist, in order, without the items that do not apply.
    pub fn checklist(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        let stick = self.stick().and_then(|d| d.faraday.as_ref()).map(|f| {
            if f.read {
                faraday_paper::build::version(f.release.as_ref().map(Text::as_str))
            } else {
                EN.starter_version_not_read.to_string()
            }
        });
        rows.push(Row {
            item: Item::MakeStick,
            done: stick.is_some(),
            state: stick.map_or_else(
                || Text::of(EN.starter_state_no_stick),
                |v| Text::fill(EN.starter_state_stick, &[&v]),
            ),
        });
        if !self.can_start() {
            return rows;
        }
        let secure_boot = match self.computer.secure_boot {
            Some(true) => EN.starter_secure_boot_enabled,
            Some(false) => EN.starter_secure_boot_off,
            None => EN.starter_secure_boot_unknown,
        };
        rows.push(Row {
            item: Item::Start,
            state: Text::of(secure_boot),
            done: false,
        });
        // The Starter keeps no record: the step back applies whenever Secure Boot is off.
        if self.computer.secure_boot == Some(false) {
            rows.push(Row {
                item: Item::SecureBootOn,
                state: Text::of(EN.starter_secure_boot_off),
                done: false,
            });
        }
        rows
    }

    /// The next step: the first of Make a Faraday stick and Start this computer from the stick
    /// that is not done. Turn Secure Boot back on is never marked.
    pub fn next_step(&self) -> Option<Item> {
        self.checklist()
            .iter()
            .find(|r| !r.done && matches!(r.item, Item::MakeStick | Item::Start))
            .map(|r| r.item)
    }

    /// The card's button, the first that applies (§3.1): Make with no stick attached, on a
    /// computer that cannot start one or started in legacy BIOS mode; the rescue confirmation
    /// while another encryption product is open; Restart from the stick with Secure Boot off;
    /// Restart into the BIOS with it on or unknown, or when the restart from the stick did not
    /// happen.
    pub fn card(&self) -> Card {
        if self.stick().is_none() || !self.can_start() || !self.computer.uefi {
            Card::Make
        } else if self.other_open {
            Card::Rescue
        } else if self.computer.secure_boot == Some(false) && !self.stick_restart_failed {
            Card::Stick
        } else {
            Card::Firmware
        }
    }

    /// Windows' Use a device (Restart from the stick) is offered only while Windows reports
    /// Secure Boot off at this moment (F33).
    pub fn use_a_device(&self) -> bool {
        self.computer.os != Os::Windows || self.computer.secure_boot == Some(false)
    }
}

/// The line a Faraday stick's boot partition check shows (`docs/STARTER.md` §10.4), on Home's
/// Make a Faraday stick row and on Make's stick card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BootLine {
    /// The boot partition is the release's.
    Matches,
    /// It is not: the rewrite that mends it is named.
    Differs,
}

impl BootLine {
    /// The line's words.
    pub fn words(self) -> &'static str {
        match self {
            BootLine::Matches => EN.starter_stick_boot_matches,
            BootLine::Differs => EN.starter_stick_boot_differs,
        }
    }
}

/// The boot partition check: the sum the adapter read of the stick's boot partition against the
/// listed image's boot sum. No line with no image listed, or when the partition was not read
/// (on Windows, before Check this stick). A partition that differs only by a boot file signed
/// for this release is judged by a second read, the adapter's; until it answers, it differs.
pub fn boot_line(stick: &FaradayStick, listed_boot_sum: Option<&str>) -> Option<BootLine> {
    let want = listed_boot_sum?;
    if !stick.read {
        return None;
    }
    let read = stick.boot_sha256.as_ref()?;
    Some(if read.as_str().eq_ignore_ascii_case(want) {
        BootLine::Matches
    } else {
        BootLine::Differs
    })
}
