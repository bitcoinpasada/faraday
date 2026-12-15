//! The phone code of the Start sheets and page (`docs/STARTER.md` §3.4, §7.3): the address of the
//! guide for this computer, which a phone reads to follow the steps while the screen is the
//! computer's own.

use faraday_codec::qr::{Ecc, Payload, QrMatrix};
use faraday_kernel::{Ctx, View};
use faraday_port::system::Os;

/// The id of this computer's guide: its maker's page, else the general one of its system. None
/// before the computer is read.
pub(crate) fn guide(view: &View<'_>) -> Option<&'static str> {
    let c = view.facts.system.computer.as_ref()?;
    let general = match c.os {
        Os::Windows => "windows",
        Os::Linux => "linux",
    };
    Some(faraday_guide::guide_id(
        c.maker.as_str(),
        c.family.as_str(),
        c.model.as_str(),
        general,
    ))
}

/// The address of this computer's guide.
pub(crate) fn address(view: &View<'_>) -> Option<String> {
    guide(view).map(faraday_guide::guide_address)
}

/// Costs a QR encoding: the code of [`address`].
pub(crate) fn code(cx: &Ctx<'_>) -> Option<QrMatrix> {
    let address = address(&cx.view)?;
    faraday_codec::qr::encode(cx.compute, Payload::Bytes(address.as_bytes()), Ecc::Medium).ok()
}
