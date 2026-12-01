//! A key record of an open vault as Convert's source (`main`'s `convert::from_vault` and
//! `Faraday::vault_key_load`): listed under From beside the loaded keys, loaded into the session by
//! the session owner when pressed, with the passphrase the record stores, and then converted as a
//! loaded key. The flow holds no words: a row is the record's place, its fingerprint and the
//! lines that name it.

use faraday_bip::keys::Fingerprint;
use faraday_crypto::work::Compute;
use faraday_kernel::session::VaultKeyRefusal;
use faraday_kernel::{Public, View};
use faraday_keys::Refusal as KeysRefusal;
use faraday_keys::vault::{VaultId, key_identity};
use faraday_text::Text;
use faraday_vault::records::{field, kind};

/// One key record of an open vault whose key the session does not hold. Nothing here is a secret.
#[derive(Public, PartialEq, Eq)]
pub struct VaultKeyRow {
    pub(crate) vault: VaultId,
    pub(crate) record: usize,
    pub(crate) fingerprint: Fingerprint,
    /// The fingerprint and the record's label, as the Keys card names it.
    pub(crate) line: Text,
    /// The vault's label, else a plain "Vault".
    pub(crate) vault_name: Text,
}

/// Why a vault key was not loaded, for the note.
#[derive(Public, PartialEq, Eq)]
pub enum NoVaultKey {
    /// A stick is attached: keys load with none.
    Stick(Text),
    /// The self-test has not passed.
    SelfTest,
    /// The record is no longer there, or is not the key chosen.
    Gone,
    /// Not the network of the loaded keys.
    Network(faraday_bip::keys::Network, faraday_bip::keys::Network),
    /// The keys refused it as a key (Practice, a published sample on Mainnet).
    NotAllowed(Text),
    /// The words make no key.
    Words(Text),
    /// Any other refusal of the keys.
    Other,
}

impl NoVaultKey {
    /// The note for a refusal; none for a refusal said by the press that caused it.
    pub(crate) fn of(why: VaultKeyRefusal) -> Option<NoVaultKey> {
        Some(match why {
            VaultKeyRefusal::Moving | VaultKeyRefusal::Stopped => return None,
            VaultKeyRefusal::SelfTest => NoVaultKey::SelfTest,
            VaultKeyRefusal::Gone => NoVaultKey::Gone,
            VaultKeyRefusal::Keys(why) => match why {
                KeysRefusal::StickAttached(noun) => NoVaultKey::Stick(Text::of(noun)),
                KeysRefusal::Network { offered, loaded } => NoVaultKey::Network(offered, loaded),
                KeysRefusal::NotAllowed(t) => NoVaultKey::NotAllowed(t),
                KeysRefusal::Words(t) => NoVaultKey::Words(t),
                _ => NoVaultKey::Other,
            },
        })
    }
}

/// Costs a PBKDF2 and two elliptic-curve multiplications for each key record of each open vault.
/// The key records of the open vaults whose key the session does not hold, in the vaults' order.
pub(crate) fn rows(c: &Compute, view: &View<'_>) -> Vec<VaultKeyRow> {
    let open = view.vaults.open();
    let network = view.session.keys().network();
    let mut out: Vec<VaultKeyRow> = Vec::new();
    for vault in open.ids() {
        let records = open.records(vault);
        let name = records
            .of(kind::SLOT_LABEL)
            .find_map(|(_, r)| r.public_text(field::LABEL))
            .filter(|l| !l.is_empty())
            .map_or_else(|| Text::of(faraday_strings::EN.vaults_vault), Text::of);
        for (record, r) in records.of(kind::KEY) {
            let Some((fingerprint, _)) = key_identity(c, network, r) else {
                continue;
            };
            let held = view
                .session
                .keys()
                .all()
                .any(|k| k.fingerprint == fingerprint);
            if held || out.iter().any(|o| o.fingerprint == fingerprint) {
                continue;
            }
            let label = r.public_text(field::KEY_LABEL).unwrap_or("").trim();
            let f = Text::formatted(format_args!("{fingerprint}"));
            let line = if label.is_empty() || label.eq_ignore_ascii_case(f.as_str()) {
                f
            } else {
                Text::formatted(format_args!("{} \u{b7} {label}", f.as_str()))
            };
            out.push(VaultKeyRow {
                vault,
                record,
                fingerprint,
                line,
                vault_name: name.clone(),
            });
        }
    }
    out
}
