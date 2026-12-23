//! What the person is told after an edit of a key's record, a signing or a key made.

use faraday_kernel::vaults::GpgRefusal;
use faraday_kernel::{Line, Public, Show, Worded};
use faraday_port::Text;

/// A note after an edit of the record: dates and names only, nothing secret.
#[derive(Public, PartialEq, Eq)]
pub enum Told {
    /// The key is marked revoked.
    MarkedRevoked,
    /// The key was renewed and its public file waits in the Outbox; the medium it waits for.
    Renewed(Text, faraday_port::values::Medium),
    /// The public key waits in the Outbox under this name; the medium it waits for.
    Waits(Text, faraday_port::values::Medium),
    /// A file of that name waits in the Outbox already: the renewed key's was not put there.
    Exists(Text),
    /// The Outbox did not take the key's public file, and why.
    NotOut(faraday_keys::Refusal),
    /// A ticked file changed after it was ticked, so it was not signed.
    Changed(Text),
    /// This many signatures wait in the Outbox; the medium they wait for.
    Signed(usize, faraday_port::values::Medium),
    /// The vault owner did not write.
    Refused(GpgRefusal),
    /// A key was made and kept, with its revocation certificate, in the vault of this name.
    Made(Text),
}

impl Worded for Told {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Told::MarkedRevoked => Line::Fixed(s.gpg_marked_revoked),
            Told::Renewed(name, medium) => Line::Filled(Text::fill(
                s.gpg_renewed_waits,
                &[name, show.medium(*medium).for_the()],
            )),
            Told::Waits(name, medium) => Line::Filled(Text::fill(
                s.toast_out_waits,
                &[name, show.medium(*medium).for_the()],
            )),
            Told::Changed(name) => Line::Filled(Text::fill(s.gpg_changed, &[name])),
            Told::Signed(n, medium) => {
                let medium = show.medium(*medium).for_the();
                match n {
                    1 => Line::Filled(Text::fill(s.gpg_1_signature_waits, &[medium])),
                    n => Line::Filled(Text::fill(
                        s.gpg_signatures_wait,
                        &[&Text::num(*n as u64), medium],
                    )),
                }
            }
            Told::Exists(name) => Line::Filled(Text::fill(s.gpg_exists, &[name])),
            Told::NotOut(why) => Line::Filled(Text::fill(
                s.transfer_not_saved,
                &[&faraday_present::refused::refusal_words(s, why)],
            )),
            Told::Made(vault) => Line::Filled(Text::fill(s.gpg_made_kept, &[vault])),
            Told::Refused(why) => match why {
                GpgRefusal::NoVault => Line::Fixed(s.gpg_no_key_selected),
                GpgRefusal::NoRecord => Line::Fixed(s.gpg_vault_changed),
                GpgRefusal::ReadOnly | GpgRefusal::Sealing | GpgRefusal::Unwritable => {
                    Line::Fixed(s.vaults_cannot_write)
                }
                GpgRefusal::Revoked => Line::Fixed(s.gpg_revoked_renews_nothing),
                GpgRefusal::NoRoom => Line::Fixed(s.vaults_slot_too_small),
                GpgRefusal::Short(mib) => Line::Filled(Text::fill(
                    s.vault_error_memory,
                    &[&Text::num(u64::from(*mib))],
                )),
            },
        }
    }
}
