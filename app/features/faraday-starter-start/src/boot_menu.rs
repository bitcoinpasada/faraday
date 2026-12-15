//! What the firmware is expected to list the stick as in its boot menu (`docs/STARTER.md` §3.4):
//! the stick's own vendor and model under the pattern this computer's maker family is known to
//! use.

use faraday_port::system::Computer;
use faraday_strings::{EN, fill};

/// An INQUIRY or USB descriptor string, trimmed and its interior whitespace collapsed to single
/// spaces (those fields are space-padded).
fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether `vendor` (already cleaned) is one a boot menu entry drops rather than repeat: empty,
/// or one of the generic strings a stick without its own vendor reports, ignoring case.
fn generic_vendor(vendor: &str) -> bool {
    let vendors: &[&str] = &["USB", "GENERIC", "MASS STORAGE"];
    vendor.is_empty() || vendors.contains(&vendor.to_ascii_uppercase().as_str())
}

/// The entry the boot menu is expected to show for a stick: Lenovo's IdeaPad family and Framework
/// `EFI USB Device (<vendor> <model>)`, HP `USB Hard Drive - <vendor> <model>`, any other maker
/// `UEFI: <vendor> <model>, Partition 1`. A vendor that is empty or generic is dropped when the
/// model already carries it. None when the stick reports neither a vendor nor a model.
pub(crate) fn entry(vendor: &str, model: &str, computer: &Computer) -> Option<String> {
    let vendor = clean(vendor);
    let model = clean(model);
    let drop_vendor = generic_vendor(&vendor)
        && (vendor.is_empty()
            || model
                .to_ascii_uppercase()
                .contains(&vendor.to_ascii_uppercase()));
    let label = match (drop_vendor, model.is_empty()) {
        (true, _) => model,
        (false, true) => vendor,
        (false, false) => format!("{vendor} {model}"),
    };
    if label.is_empty() {
        return None;
    }
    let maker = faraday_guide::maker(
        computer.maker.as_str(),
        computer.family.as_str(),
        computer.model.as_str(),
    );
    let template = match maker.map(|m| m.id) {
        Some("maker-lenovo-ideapad" | "maker-framework") => EN.starter_boot_menu_efi_usb_device,
        Some("maker-hp") => EN.starter_boot_menu_hp,
        _ => EN.starter_boot_menu_default,
    };
    Some(fill(template, &[label.as_str()]))
}
