//! What the person is told after an edit of a key's record.

use faraday_kernel::vaults::GpgRefusal;
use faraday_kernel::{Line, Public, Show, Worded};
use faraday_port::Text;

/// A note after an edit of the record: dates and names only, nothing secret.
#[derive(Public, PartialEq, Eq)]
pub enum Told {
    /// The key is marked revoked.
    MarkedRevoked,
    /// The key was renewed and its public file waits in the Outbox; true where the medium is a
    /// card.
    Renewed(Text, bool),
    /// A file of that name waits in the Outbox already: the renewed key's was not put there.
    Exists(Text),
    /// A ticked file changed after it was ticked, so it was not signed.
    Changed(Text),
    /// This many signatures wait in the Outbox; true where the medium is a card.
    Signed(usize, bool),
    /// The vault owner did not write.
    Refused(GpgRefusal),
}

impl Worded for Told {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Told::MarkedRevoked => Line::Fixed(s.gpg_marked_revoked),
            Told::Renewed(name, card) => Line::Filled(Text::fill(
                s.gpg_renewed_waits,
                &[
                    name,
                    if *card {
                        s.medium_for_the_card_or_stick_inline
                    } else {
                        s.medium_for_the_stick_inline
                    },
                ],
            )),
            Told::Changed(name) => Line::Filled(Text::fill(s.gpg_changed, &[name])),
            Told::Signed(n, card) => {
                let medium = if *card {
                    s.medium_for_the_card_or_stick_inline
                } else {
                    s.medium_for_the_stick_inline
                };
                match n {
                    1 => Line::Filled(Text::fill(s.gpg_1_signature_waits, &[medium])),
                    n => Line::Filled(Text::fill(
                        s.gpg_signatures_wait,
                        &[&Text::num(*n as u64), medium],
                    )),
                }
            }
            Told::Exists(name) => Line::Filled(Text::fill(s.gpg_exists, &[name])),
            Told::Refused(why) => match why {
                GpgRefusal::NoVault | GpgRefusal::NoRecord => Line::Fixed(s.gpg_no_key_selected),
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
