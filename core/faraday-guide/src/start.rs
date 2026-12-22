//! The website's guides to starting a computer from the stick (`docs/STARTER.md` §7): every page
//! under `docs/guide/start/` the Starter reads, the Intel Mac's left out. The website publishes
//! each at `https://faradayoffline.app/start/<id>` ([`crate::guide_address`], §7.4); the
//! desktop app and the stick refer to one only by its address and never read this table, so
//! it is not in their binaries. Read by the Starter.

use std::sync::OnceLock;

use crate::{Page, page_of};

/// Every guide here, each by its id. Edited as `docs/guide/start/<id>.md`. The id is the file's
/// name and stays as it is: the Starter's screens open a page by it, and the website publishes
/// each guide at its address.
const OWN: [(&str, &str); 18] = [
    (
        "windows",
        include_str!("../../../docs/guide/start/windows.md"),
    ),
    ("linux", include_str!("../../../docs/guide/start/linux.md")),
    (
        "replace-faraday",
        include_str!("../../../docs/guide/start/replace-faraday.md"),
    ),
    (
        "secure-boot-bitlocker",
        include_str!("../../../docs/guide/start/secure-boot-bitlocker.md"),
    ),
    (
        "screens-that-record",
        include_str!("../../../docs/guide/start/screens-that-record.md"),
    ),
    (
        "what-else-runs",
        include_str!("../../../docs/guide/start/what-else-runs.md"),
    ),
    (
        "boot-entry",
        include_str!("../../../docs/guide/start/boot-entry.md"),
    ),
    (
        "not-starting",
        include_str!("../../../docs/guide/start/not-starting.md"),
    ),
    (
        "maker-dell",
        include_str!("../../../docs/guide/start/maker-dell.md"),
    ),
    (
        "maker-hp",
        include_str!("../../../docs/guide/start/maker-hp.md"),
    ),
    (
        "maker-lenovo-thinkpad",
        include_str!("../../../docs/guide/start/maker-lenovo-thinkpad.md"),
    ),
    (
        "maker-lenovo-ideapad",
        include_str!("../../../docs/guide/start/maker-lenovo-ideapad.md"),
    ),
    (
        "maker-asus",
        include_str!("../../../docs/guide/start/maker-asus.md"),
    ),
    (
        "maker-acer",
        include_str!("../../../docs/guide/start/maker-acer.md"),
    ),
    (
        "maker-msi",
        include_str!("../../../docs/guide/start/maker-msi.md"),
    ),
    (
        "maker-framework",
        include_str!("../../../docs/guide/start/maker-framework.md"),
    ),
    (
        "maker-surface",
        include_str!("../../../docs/guide/start/maker-surface.md"),
    ),
    (
        "maker-other",
        include_str!("../../../docs/guide/start/maker-other.md"),
    ),
];

/// This module's own pages, read once, in [`OWN`]'s order.
fn own() -> &'static [Page] {
    static PAGES: OnceLock<Vec<Page>> = OnceLock::new();
    PAGES.get_or_init(|| OWN.iter().map(|(_, md)| page_of(md)).collect())
}

/// The guides to starting a computer from the stick (`docs/STARTER.md` §7.2) the Guide
/// destination lists after this computer's own, by id, in the order they are read: Windows,
/// Linux, when the stick does not start, replacing Faraday on a stick, what Secure Boot and
/// BitLocker are (§3.1b), screens and devices that can record (§3.1a), the boot entry (§3.1c) and
/// what else runs on this computer.
pub const BOOT: [&str; 8] = [
    "windows",
    "linux",
    "not-starting",
    "replace-faraday",
    "secure-boot-bitlocker",
    "screens-that-record",
    "boot-entry",
    "what-else-runs",
];

/// The guide with this id; `None` for an id not among them.
#[must_use]
pub fn page(id: &str) -> Option<&'static Page> {
    OWN.iter().position(|(i, _)| *i == id).map(|n| &own()[n])
}

#[cfg(test)]
mod tests {
    use super::{BOOT, page};
    use crate::MAKERS;

    /// Invariant: Every guide the Starter lists, and every maker's guide a computer is sent to, has its page, with a title and at least one section.
    /// Regression: A maker or a listed guide is added without its page, so its link opens nothing and the list silently drops it.
    /// Owner: domain
    #[test]
    fn every_listed_guide_has_a_page() {
        for id in BOOT.iter().copied().chain(MAKERS.iter().map(|m| m.id)) {
            let p = page(id);
            assert!(
                p.is_some_and(|p| !p.title.is_empty() && !p.sections.is_empty()),
                "{id}"
            );
        }
    }
}
