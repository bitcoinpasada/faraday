//! The codex32 identifiers other sets on this device carry, each with where (`docs/CODEX32.md`
//! §6.4.5, `main`'s `codex32::taken`), as far as the view lends them: the set of each key held,
//! and the codex32 share records and the sets of the key records of every open vault. The parent
//! adds what only it holds (Add a key's strings) to the worksheet's `Begin`.

use faraday_kernel::View;
use faraday_keys::vault::{codex32_key_set_identifier, codex32_share_header};
use faraday_vault::records::kind;

use crate::types::{Place, Taken};

/// The identifiers the view's keys and open vaults carry, lower case. A lookup: a parse of each
/// codex32 record's header.
#[must_use]
pub fn on_device(view: &View<'_>) -> Vec<Taken> {
    let lower = |id: [u8; 4]| id.map(|b| b.to_ascii_lowercase());
    let keys = view.session.keys();
    let mut taken: Vec<Taken> = keys
        .all()
        .filter_map(|info| {
            info.codex32.as_ref().map(|set| Taken {
                id: lower(set.identifier),
                place: Place::Key(info.fingerprint),
            })
        })
        .collect();
    let open = view.vaults.open();
    for v in open.ids() {
        let name = view.vaults.name_of(v).cloned().unwrap_or_default();
        let shares = open
            .records(v)
            .of(kind::CODEX32_SHARE)
            .filter_map(|(_, r)| codex32_share_header(r).map(|(_, id, _)| id));
        let sets = open
            .records(v)
            .of(kind::KEY)
            .filter_map(|(_, r)| codex32_key_set_identifier(r));
        taken.extend(shares.chain(sets).map(|id| Taken {
            id: lower(id),
            place: Place::Vault(name.clone()),
        }));
    }
    taken
}
