//! Silent payments (BIP-352): a key's scan and spend halves.
#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

use faraday_bip::bitcoin::Transaction;
use faraday_bip::bitcoin::secp256k1::{All, PublicKey, Secp256k1};
use faraday_bip::keys::{Fingerprint, MasterKey, Network};
use faraday_bip::silent as bip352;
use faraday_crypto::work::Compute;
use faraday_text::Text;

use crate::{Held, Part, Reveal, fp_text};

pub use faraday_bip::silent::Payment;

/// A key's scan and spend keys at one account. It holds the scan private
/// key, so it is neither `Clone` nor `Debug` and gives out public values;
/// the scan key leaves only through [`Receiver::scan_key`], for a reason
/// that names it.
pub struct Receiver(bip352::Receiver, Secp256k1<All>);

/// Costs two key derivations. The scan and spend keys of `master`, at
/// `account`.
#[expect(
    clippy::disallowed_methods,
    reason = "a secp256k1 context holds no key"
)]
pub(crate) fn receiver(c: &Compute, master: &MasterKey, account: u32) -> Receiver {
    Receiver(
        bip352::Receiver::derive(c, master, account),
        master.secp().clone(),
    )
}

impl Receiver {
    /// The network the keys are for.
    pub fn network(&self) -> Network {
        self.0.network()
    }

    /// Costs an elliptic-curve multiplication. The scan public key.
    pub fn scan_public_key(&self) -> PublicKey {
        self.0.scan_public_key(&self.1)
    }

    /// The spend public key.
    pub fn spend_public_key(&self) -> PublicKey {
        self.0.spend_public_key()
    }

    /// Costs an address (point additions). The `sp1…` address, unlabelled
    /// for `label` 0 and labelled otherwise; `None` when the address cannot
    /// be made.
    pub fn address(&self, label: u32) -> Option<Text> {
        let a = if label == 0 {
            self.0.address(&self.1)
        } else {
            self.0.labelled_address(&self.1, label)
        };
        a.ok().map(|t| Text::of(t.as_str()))
    }

    /// The scan key as text, BIP-392's `spscan1q…`, for `why`: into a
    /// vault record (`Reveal::VaultEntry`) or a file to the Outbox
    /// (`Reveal::OutboxFile`), of `Part::ScanKey`. `None` for another
    /// reason.
    pub fn scan_key(&self, why: Reveal) -> Option<Held<Text>> {
        if !matches!(
            why,
            Reveal::VaultEntry(Part::ScanKey) | Reveal::OutboxFile(Part::ScanKey)
        ) {
            return None;
        }
        let k = self.0.scan_key_text().ok()?;
        Some(Held::of(crate::texts::wiped(k.as_str())))
    }

    /// The scan key as a vault note: a title line naming the key `fingerprint`
    /// (`silent_silent_payments_scan`), then the scan key as
    /// [`Receiver::scan_key`] gives it, in a buffer wiped on drop. `None` for
    /// a reason `scan_key` refuses.
    pub fn scan_key_note(&self, why: Reveal, fingerprint: Fingerprint) -> Option<Held<Text>> {
        let key = self.scan_key(why)?;
        let title = Text::fill(
            faraday_strings::EN.silent_silent_payments_scan,
            &[&*fp_text(fingerprint)],
        );
        let mut note = Text::with_room(title.len() + 1 + key.as_str().len());
        note.push_str(&title);
        note.push('\n');
        note.push_str(key.as_str());
        Some(Held::of(note))
    }

    /// The scan key as BIP-392's descriptor, `sp([fp/352h/coinh/accounth]spscan1q…)`,
    /// with the origin of the key it came from, for the same reasons as
    /// [`Receiver::scan_key`]: it carries the scan key. `None` for another
    /// reason.
    pub fn descriptor(
        &self,
        why: Reveal,
        fingerprint: faraday_bip::keys::Fingerprint,
        account: u32,
    ) -> Option<Held<Text>> {
        if !matches!(
            why,
            Reveal::VaultEntry(Part::ScanKey) | Reveal::OutboxFile(Part::ScanKey)
        ) {
            return None;
        }
        let d = self.0.descriptor(Some((fingerprint, account))).ok()?;
        Some(Held::of(crate::texts::wiped(d.as_str())))
    }

    /// Costs a scan of the transaction's outputs. The payments `tx` makes
    /// to these keys under `labels`, its inputs' scripts being `scripts`.
    pub fn payments_in(
        &self,
        tx: &Transaction,
        scripts: &[&[u8]],
        labels: &[u32],
    ) -> Result<Vec<Payment>, bip352::Error> {
        bip352::find_payments(&self.1, &self.0, tx, scripts, labels)
    }
}
