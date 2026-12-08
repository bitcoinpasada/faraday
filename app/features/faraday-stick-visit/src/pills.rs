//! The stick pills: the boot stick, which is Stick 1, then Stick 2, 3 and on, each with its state,
//! in or out.
//!
//! Where the sticks are folders (Faraday Demo's host strip) a pill is pressed to plug its folder in
//! or pull it, and the pills are the boot stick and Stick 2 when nothing asks for more; while a
//! backup flow is on screen there is a pill for each stick it needs, and a stick that is in keeps
//! its pill. On a device a stick is put in by hand: the pills are the boot stick's and the flow's,
//! while a flow on screen uses sticks, lit only while the stick in reads as that one, and no press
//! does anything.

use faraday_port::Order;
use faraday_port::storage::{StickId, StickInfo};
use faraday_text::Text;

use crate::folders::{BOOT_FOLDER, FIRST_BACKUP, backup_folder, folder_number};

/// The most pills there are: a pill's press carries its number in a byte, so a stick past the
/// 255th has none.
pub const MAX_STICK_PILLS: usize = u8::MAX as usize;

/// The sticks a backup flow waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wanted {
    /// How many sticks the flow uses, the boot stick not counted.
    pub count: usize,
    /// The stick it asks for now, by its pill's number (the first backup stick is 2, the boot
    /// stick being 1); none while it asks for none.
    pub now: Option<usize>,
}

/// One stick's pill.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pill {
    /// 1 the boot stick, `n` Stick `n` from 2.
    pub n: usize,
    /// The stick's folder in Faraday Demo's host; empty on a device.
    pub folder: Text,
    /// The stick is in.
    pub inserted: bool,
    /// The app asks for this stick now: the backup flow for it, or the Pull sheet for it out.
    pub asked: bool,
}

/// What the pills are worked out from.
pub struct PillsFor<'a> {
    /// The sticks currently plugged in, as the host reports them.
    pub sticks: &'a [StickInfo],
    /// The sticks are folders in a host (`Abilities::names_sticks` is false).
    pub folders: bool,
    /// The stick the app wants, if any.
    pub wanted: Option<Wanted>,
    /// The Pull sheet stands: it asks for every stick that is in to be pulled.
    pub pulling: bool,
    /// The step on screen waits for the boot stick to be pulled.
    pub asks_out: bool,
    /// On a device: the numbers of the sticks in that read as one of the flow's.
    pub lit: &'a [usize],
}

fn boot(f: &PillsFor<'_>) -> Pill {
    Pill {
        n: 1,
        folder: Text::of(BOOT_FOLDER),
        inserted: f.sticks.iter().any(|s| s.boot),
        asked: false,
    }
}

/// The pills across the top, the boot stick first. None where nothing is to show.
#[must_use]
pub fn pills(f: &PillsFor<'_>) -> Vec<Pill> {
    if !f.folders {
        return device_pills(f);
    }
    let held = f
        .sticks
        .iter()
        .filter_map(|s| folder_number(&s.label))
        .max()
        .unwrap_or(0);
    let last = f
        .wanted
        .map_or(0, |w| w.count + FIRST_BACKUP - 1)
        .max(held)
        .clamp(FIRST_BACKUP, MAX_STICK_PILLS);
    let asked = f.wanted.and_then(|w| w.now);
    let is_in = |folder: &str| f.sticks.iter().any(|s| s.label == folder);
    let mut first = boot(f);
    first.asked = asked == Some(1) || (f.pulling && first.inserted) || f.asks_out;
    let mut all = vec![first];
    for n in FIRST_BACKUP..=last {
        let folder = backup_folder(n);
        let inserted = is_in(&folder);
        all.push(Pill {
            n,
            folder,
            inserted,
            asked: asked == Some(n) || (f.pulling && inserted),
        });
    }
    all
}

/// A device's pills, while the backup flow on screen uses sticks: the boot stick's, then one per
/// stick of the flow, lit while the stick in reads as that one.
fn device_pills(f: &PillsFor<'_>) -> Vec<Pill> {
    let Some(wanted) = f.wanted else {
        return Vec::new();
    };
    let mut first = boot(f);
    first.folder = Text::new();
    first.asked = wanted.now == Some(1);
    let mut all = vec![first];
    all.extend((0..wanted.count).map(|j| {
        let n = j + FIRST_BACKUP;
        Pill {
            n,
            folder: Text::new(),
            inserted: f.lit.contains(&n),
            asked: wanted.now == Some(n),
        }
    }));
    all
}

/// A press on pill `n`: the order that plugs the stick's folder in or pulls it. None on a device,
/// whose sticks are put in by hand.
#[must_use]
pub fn pressed(n: u8, folders: bool) -> Option<Order> {
    if !folders {
        return None;
    }
    let n = usize::from(n);
    let folder = if n <= 1 {
        Text::of(BOOT_FOLDER)
    } else {
        backup_folder(n)
    };
    Some(Order::ToggleStick(StickId(folder)))
}
