//! The stick pills of Faraday Demo's host: the boot stick's folder and each backup stick's, in or
//! out, the folders not plugged in as well as the sticks the adapter lists as attached.

use faraday_kernel::View;
use faraday_organisms_online::strip::Mark;
use faraday_port::Text;
use faraday_port::values::Medium;
use faraday_strings::Strings;

/// The boot stick's folder, Stick 1.
const BOOT_FOLDER: &str = "BOOTSTICK";
/// The number of the first backup stick.
const FIRST_BACKUP: usize = 2;
/// The most pills there are.
const MOST: usize = 255;

/// One stick's pill.
pub(crate) struct Pill {
    /// The stick's folder, which a press hands the adapter.
    pub(crate) folder: Text,
    /// Its name and state: "Stick 2 · out".
    pub(crate) label: Text,
    /// The stick is in.
    pub(crate) inserted: bool,
    /// What the app asks of the stick: a step waits for the boot stick to be pulled.
    pub(crate) mark: Mark,
}

/// The number of a backup stick's folder, `STICK-n`.
fn number(folder: &str) -> Option<usize> {
    folder
        .strip_prefix("STICK-")?
        .parse()
        .ok()
        .filter(|n| *n >= FIRST_BACKUP)
}

/// The pills across the strip, the boot stick first, then Stick 2 and as many more as the
/// adapter lists. None where the sticks are not folders (a device's are put in by hand).
pub(crate) fn pills(view: &View<'_>, s: &Strings) -> Vec<Pill> {
    if view.facts.abilities.names_sticks {
        return Vec::new();
    }
    let listed = &view.facts.sticks.listed;
    let last = listed
        .iter()
        .filter_map(|st| number(st.label.as_str()))
        .max()
        .unwrap_or(FIRST_BACKUP)
        .clamp(FIRST_BACKUP, MOST);
    let state = |inserted: bool| {
        if inserted {
            s.stick_pill_inserted
        } else {
            s.stick_pill_out
        }
    };
    let boot_in = listed
        .iter()
        .any(|st| st.boot || st.label.as_str() == BOOT_FOLDER);
    let boot_name = if matches!(view.facts.medium, Medium::SdCard) {
        s.backup_flow_pill_boot_card
    } else {
        s.stick_pill_boot
    };
    let mut all = vec![Pill {
        folder: Text::of(BOOT_FOLDER),
        label: Text::fill(s.stick_pill_state, &[boot_name, state(boot_in)]),
        inserted: boot_in,
        mark: if boot_in && view.facts.asks_stick_out() {
            Mark::Flash
        } else {
            Mark::No
        },
    }];
    for n in FIRST_BACKUP..=last {
        let folder = Text::fill("STICK-{}", &[&n.to_string()]);
        let inserted = listed.iter().any(|st| st.label == folder);
        let name = Text::fill(s.board_stick, &[&n.to_string()]);
        all.push(Pill {
            label: Text::fill(s.stick_pill_state, &[name.as_str(), state(inserted)]),
            folder,
            inserted,
            mark: Mark::No,
        });
    }
    all
}
