//! A key record of an open vault as Convert's source (`main`'s `convert::from_vault` and
//! `Faraday::vault_key_load`): listed under From beside the loaded keys, loaded into the session by
//! the session owner when pressed, with the passphrase the record stores, and then converted as a
//! loaded key. The flow holds no words: a row is the record's place, its fingerprint and the
//! lines that name it.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::VaultKeyRefusal;
use faraday_kernel::{Public, View};
use faraday_keys::Refusal as KeysRefusal;
use faraday_keys::vault::VaultId;
use faraday_text::Text;
use faraday_vault::records::field;

/// One key record of an open vault whose key the session does not hold. Nothing here is a secret.
#[derive(Public, PartialEq, Eq)]
pub struct VaultKeyRow {
    pub(crate) vault: VaultId,
    pub(crate) record: usize,
    pub(crate) fingerprint: Fingerprint,
    /// The fingerprint and the record's label, as the Keys card names it.
    pub(crate) line: Text,
    /// The name the vault shows: its label, else the file it was opened from.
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

/// The key records of the open vaults, as the vault owner read them (`vaults::Read::vault_keys`:
/// the fingerprint each loads as, the name the vault shows), in the vaults' order. A key the
/// session holds is listed too and left out where it is drawn. Each fingerprint is listed once,
/// under the first vault that keeps it. A vault read at another version than the open one is
/// left out until the vault owner reads it again.
pub(crate) fn rows(view: &View<'_>) -> Vec<VaultKeyRow> {
    let open = view.vaults.open();
    let mut out: Vec<VaultKeyRow> = Vec::new();
    for read in view.vaults.vault_keys() {
        if !open.ids().any(|v| v == read.vault) || open.version(read.vault) != read.version {
            continue;
        }
        for key in &read.keys {
            let fingerprint = key.fingerprint;
            if out.iter().any(|o| o.fingerprint == fingerprint) {
                continue;
            }
            let label = open
                .records(read.vault)
                .get(key.record)
                .and_then(|r| r.public_text(field::KEY_LABEL))
                .unwrap_or("")
                .trim()
                .to_owned();
            let f = Text::formatted(format_args!("{fingerprint}"));
            let label = if label.is_empty() {
                faraday_strings::EN.vaults_seed
            } else {
                label.as_str()
            };
            let line = if label.eq_ignore_ascii_case(f.as_str()) {
                f
            } else {
                Text::formatted(format_args!("{} \u{b7} {label}", f.as_str()))
            };
            out.push(VaultKeyRow {
                vault: read.vault,
                record: key.record,
                fingerprint,
                line,
                vault_name: read.name.clone(),
            });
        }
    }
    out
}
