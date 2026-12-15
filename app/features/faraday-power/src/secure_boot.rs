//! The Power sheet's Secure Boot reminder (`main`'s `secure_boot/state.rs`, `docs/STARTER.md`
//! §7.5): on a PC stick started with Secure Boot not on, the sheet says to turn it back on before
//! Windows starts, names the computer's usual BIOS key where its maker has a guide page, and shows
//! the code of the guide for this computer, the same the Starter shows for it.

use faraday_codec::qr::{Ecc, Payload, QrMatrix};
use faraday_kernel::{Ctx, View};
use faraday_port::event::SecureBootAtStart;
use faraday_port::values::Medium;

/// The computer's maker, family and model as the firmware reports them; empty where it does not.
fn names<'v>(view: &'v View<'_>) -> (&'v str, &'v str, &'v str) {
    let m = &view.facts.machine;
    let of = |t: &'v Option<faraday_text::Text>| t.as_ref().map_or("", |t| t.as_str());
    (of(&m.maker), of(&m.family), of(&m.product))
}

/// Whether the Power sheet carries the reminder: on the PC stick only (not the Pi's card, not
/// Faraday Demo or the Starter on the desktop, not a Mac), unless Secure Boot was read as on.
pub(crate) fn reminder(view: &View<'_>) -> bool {
    let (maker, _, _) = names(view);
    view.facts.medium == Medium::Stick
        && !maker.trim_start().starts_with("Apple")
        && view.facts.machine.secure_boot != SecureBootAtStart::On
}

/// This computer's usual BIOS key, from its maker's guide page, where the sheet shows the
/// reminder and a maker page is for it.
pub(crate) fn bios_key(view: &View<'_>) -> Option<&'static str> {
    if !reminder(view) {
        return None;
    }
    let (maker, family, model) = names(view);
    faraday_guide::maker(maker, family, model).map(|m| m.bios_key)
}

/// The address of the guide for this computer, where the sheet shows the reminder: its maker's
/// page, else the Windows one.
pub(crate) fn guide(view: &View<'_>) -> Option<String> {
    reminder(view).then(|| {
        let (maker, family, model) = names(view);
        faraday_guide::guide_address(faraday_guide::guide_id(maker, family, model, "windows"))
    })
}

/// Costs a QR encoding. The code of the guide's address, where the sheet shows the reminder.
pub(crate) fn guide_code(cx: &Ctx<'_>) -> Option<QrMatrix> {
    let address = guide(&cx.view)?;
    faraday_codec::qr::encode(cx.compute, Payload::Bytes(address.as_bytes()), Ecc::Medium).ok()
}
