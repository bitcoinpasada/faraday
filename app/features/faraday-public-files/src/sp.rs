//! A silent payments wallet's BIP-392 `sp()` descriptor (`docs/INTEROP.md` §5), which carries the
//! scan key: it is no public file, and leaves only through the Secret out sheet (`main`'s
//! `silent_descriptor_out`).

use faraday_kernel::session::WalletView;
use faraday_kernel::shared::silent::check_record;
use faraday_kernel::{Ctx, SecretOut};
use faraday_keys::{Part, Reveal};
use faraday_port::bytes::Bytes;
use faraday_strings::EN;
use faraday_text::text;

/// Costs `check_record`'s derivations. The descriptor of `w` as a secret on its way out; none
/// where no loaded key gives the wallet's record.
pub(crate) fn descriptor_out(w: &WalletView, cx: &Ctx<'_>) -> Option<SecretOut> {
    let record = w.policy.silent()?;
    let (_, receiver) = check_record(cx.compute, cx.view.session.keys(), record);
    let held = receiver?.descriptor(
        Reveal::OutboxFile(Part::ScanKey),
        record.fingerprint,
        record.account,
    )?;
    let line = held.as_str();
    let mut bytes = Vec::with_capacity(line.len() + 1);
    bytes.extend_from_slice(line.as_bytes());
    bytes.push(b'\n');
    Some(SecretOut::new(
        text!("{}-sp-descriptor.txt", &*crate::file_stem(&w.name)).as_str(),
        Bytes::new(bytes),
        EN.silent_a_silent_payments_descriptor,
        EN.silent_whoever_has,
    ))
}
