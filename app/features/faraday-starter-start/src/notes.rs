//! The sheet to take to the computer (`docs/STARTER.md` §3.4, F47): what to write down, the keys
//! to circle and the numbered steps, on the Start page as rows and as a one-page PDF to print.

use faraday_crypto::Secret;
use faraday_crypto::work::Compute;
use faraday_port::bytes::Bytes;
use faraday_port::system::{Computer, Os, RecoveryKey};
use faraday_strings::EN;

use crate::key_sheet;

/// The sheet's file name.
pub(crate) const FILE_NAME: &str = "faraday-start-from-the-stick.pdf";

/// One thing to write down: its label, and its value, `None` when this computer's maker has no
/// page (a line to write on).
pub(crate) struct Row {
    /// What it is.
    pub(crate) label: &'static str,
    /// Its value, or `None` when not known.
    pub(crate) value: Option<&'static str>,
    /// The keys to try when `value` is not known (a key row only).
    pub(crate) try_keys: Vec<&'static str>,
}

/// One step of the sheet: what to do, and its lines of how.
struct Step {
    head: &'static str,
    lines: Vec<&'static str>,
}

/// A line of the sheet to circle the key that worked (F47): its label, and the keys, this
/// computer's maker's first, then every other key the maker table names, then a line to write on.
struct Circle {
    label: &'static str,
    keys: Vec<&'static str>,
}

impl Circle {
    /// The line's value as the sheet prints it: the keys apart, then Other with a line to write
    /// on.
    fn text(&self) -> String {
        let mut parts: Vec<&str> = self.keys.clone();
        parts.push(EN.starter_sheet_other_key);
        parts.join(" · ")
    }
}

/// The single keys a maker table phrase names, in its order: "Esc, then F10" names Esc and F10,
/// "F2 (or Fn+F2)" F2 and Fn+F2, "F2, held" F2.
fn keys_of(phrase: &'static str) -> Vec<&'static str> {
    phrase
        .split([',', '(', ')'])
        .map(str::trim)
        .map(|k| k.strip_prefix("then ").unwrap_or(k))
        .map(|k| k.strip_prefix("or ").unwrap_or(k))
        .filter(|k| !k.is_empty() && *k != "held")
        .collect()
}

/// Where a key goes in the fixed order: Esc, the function keys by number, Fn with a function key,
/// then the rest as the table has them.
fn rank(key: &str) -> u32 {
    let f = |k: &str| k.strip_prefix('F').and_then(|n| n.parse::<u32>().ok());
    if key == EN.starter_sheet_key_esc {
        0
    } else if let Some(n) = f(key) {
        n
    } else if let Some(n) = key.strip_prefix("Fn+").and_then(f) {
        50 + n
    } else {
        100
    }
}

/// The keys to circle: `own`'s first (this maker's phrase, when its maker has a page), then every
/// key of `all` (the table's phrases) not yet named, in the fixed order.
fn circle_keys(own: Option<&'static str>, all: &[&'static str]) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = own.map(keys_of).unwrap_or_default();
    let mut rest: Vec<&'static str> = Vec::new();
    for phrase in all {
        for k in keys_of(phrase) {
            if !out.contains(&k) && !rest.contains(&k) {
                rest.push(k);
            }
        }
    }
    rest.sort_by_key(|k| rank(k));
    out.extend(rest);
    out
}

/// The line for a Secure Boot setting that cannot be found, for the system this computer runs.
pub(crate) fn not_found(os: Os) -> &'static str {
    if os == Os::Windows {
        EN.starter_not_found_windows
    } else {
        EN.starter_not_found
    }
}

/// The three things and the steps, for one computer.
pub(crate) struct Notes {
    /// The things to write down.
    pub(crate) rows: Vec<Row>,
    circles: Vec<Circle>,
    steps: Vec<Step>,
}

impl Notes {
    /// The notes for this computer, or `None` for one that cannot start the stick (an ARM
    /// computer).
    pub(crate) fn for_computer(c: &Computer) -> Option<Notes> {
        if c.arm {
            return None;
        }
        let maker = faraday_guide::maker(c.maker.as_str(), c.family.as_str(), c.model.as_str());
        let row = |label, value: Option<&'static str>, circle: Option<&Circle>| Row {
            label,
            value,
            try_keys: circle
                .filter(|_| value.is_none())
                .map(|c| c.keys.clone())
                .unwrap_or_default(),
        };
        let windows = c.os == Os::Windows;
        let boot: Vec<&'static str> = faraday_guide::MAKERS.iter().map(|m| m.boot_key).collect();
        let bios: Vec<&'static str> = faraday_guide::MAKERS.iter().map(|m| m.bios_key).collect();
        let boot_circle = Circle {
            label: EN.starter_sheet_boot_key_used,
            keys: circle_keys(maker.map(|m| m.boot_key), &boot),
        };
        let bios_circle = Circle {
            label: EN.starter_sheet_bios_key_used,
            keys: circle_keys(maker.map(|m| m.bios_key), &bios),
        };
        Some(Notes {
            rows: vec![
                row(
                    EN.starter_notes_boot_key,
                    maker.map(|m| m.boot_key),
                    Some(&boot_circle),
                ),
                row(
                    EN.starter_notes_bios_key,
                    maker.map(|m| m.bios_key),
                    Some(&bios_circle),
                ),
                row(EN.starter_notes_setting, maker.map(|m| m.secure_boot), None),
            ],
            circles: vec![boot_circle, bios_circle],
            steps: vec![
                Step {
                    head: EN.starter_secure_boot_turn_off,
                    lines: vec![EN.starter_sheet_off_how, not_found(c.os)],
                },
                Step {
                    head: EN.starter_boot_from_stick,
                    lines: vec![if windows {
                        EN.starter_sheet_boot_how_windows
                    } else {
                        EN.starter_sheet_boot_how
                    }],
                },
                Step {
                    head: if windows {
                        EN.starter_afterwards_windows
                    } else {
                        EN.starter_afterwards
                    },
                    lines: vec![EN.starter_sheet_back_how],
                },
            ],
        })
    }

    /// Costs a picture drawn (through `faraday_paper::pdf::notes`): the title, the rows, a line to
    /// write on for a value not known, the lines to circle the keys that worked, the recovery keys
    /// given, each with its ID, and the steps. `None` where a key is not one. The rows' copy of
    /// the keys is wiped once the PDF is made, and the PDF when it is dropped.
    pub(crate) fn pdf(&self, c: &Compute, keys: &[RecoveryKey]) -> Option<Bytes> {
        let mut rows: Secret<Vec<(String, Option<String>)>> = Secret::new(
            self.rows
                .iter()
                .map(|r| (r.label.to_owned(), r.value.map(str::to_owned)))
                .collect(),
        );
        for circle in &self.circles {
            rows.expose_mut()
                .push((circle.label.to_owned(), Some(circle.text())));
        }
        if !key_sheet::add_rows(rows.expose_mut(), keys) {
            return None;
        }
        let steps: Vec<(String, Vec<String>)> = self
            .steps
            .iter()
            .map(|s| {
                (
                    s.head.to_owned(),
                    s.lines.iter().map(|l| (*l).to_owned()).collect(),
                )
            })
            .collect();
        let pdf = faraday_paper::pdf::notes(c, EN.starter_item_start, rows.expose(), &steps);
        Some(Bytes::new(pdf))
    }
}
