//! The keys held that no wallet held uses: what the small panel lists under Keys with no wallet
//! and what Make a wallet from this key is offered for.

use faraday_kernel::View;

/// The keys held that no wallet held uses, in the session's order (`main`'s `loose_keys`).
pub(crate) fn loose_keys<'s>(view: &View<'s>) -> Vec<&'s faraday_keys::KeyInfo> {
    let held = view.session.wallets();
    view.session
        .keys()
        .all()
        .filter(|k| {
            !held.iter().any(|w| {
                w.policy
                    .keys()
                    .iter()
                    .any(|wk| wk.fingerprint() == Some(k.fingerprint))
            })
        })
        .collect()
}
