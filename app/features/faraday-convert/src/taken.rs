//! The codex32 identifiers other sets on the device carry (`main`'s `codex32::taken` and
//! `taken_ids`): a set made here draws one that is none of them. Read from the keys' view (the set
//! of each held key) and the open vaults (codex32 share records and the sets of key records).
//! Not read here: the Add a key form's strings and the plan's answers, which no part of `next`
//! lends a feature yet (09, Open).

use faraday_kernel::View;
use faraday_keys::vault::{codex32_key_set_identifier, codex32_share_header};
use faraday_vault::records::kind;

/// The identifiers, lower case, sorted and each once.
pub(crate) fn ids(view: &View<'_>) -> Vec<[u8; 4]> {
    let lower = |id: [u8; 4]| id.map(|b| b.to_ascii_lowercase());
    let keys = view.session.keys();
    let mut out: Vec<[u8; 4]> = keys
        .all()
        .filter_map(|info| info.codex32.as_ref().map(|set| lower(set.identifier)))
        .collect();
    let open = view.vaults.open();
    for v in open.ids() {
        let records = open.records(v);
        out.extend(
            records
                .of(kind::CODEX32_SHARE)
                .filter_map(|(_, r)| codex32_share_header(r))
                .map(|(_, id, _)| lower(id)),
        );
        out.extend(
            open.records(v)
                .of(kind::KEY)
                .filter_map(|(_, r)| codex32_key_set_identifier(r).map(lower)),
        );
    }
    out.sort_unstable();
    out.dedup();
    out
}
