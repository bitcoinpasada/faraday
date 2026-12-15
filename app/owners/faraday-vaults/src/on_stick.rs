//! The sticks vault files' bytes are on (`docs/VAULT.md` §6): what the stick visit wrote or read
//! (`vaults::OnStick`), by SHA-256 and label, kept until power-off across every lock (`main`'s
//! receipt and `vault-from`). From it an open vault with no changes reads "On {label} · current".

use faraday_kernel::vaults::{self, Standing};
use faraday_kernel::{Carried, CarryName, CarryValue, Public};
use faraday_port::bytes::Bytes;
use faraday_text::Text;

use crate::state::Open;

/// The entry this is carried across a lock by: hashes of vault files and sticks' labels, public.
pub const ON_STICK: CarryName = CarryName::new("vaults.on_stick", false, true);

/// The most files remembered: the oldest goes first.
const MOST: usize = 256;

/// One vault file's bytes on a stick.
#[derive(Public, PartialEq, Eq)]
pub struct Seen {
    /// The SHA-256 of the bytes.
    pub sha: [u8; 32],
    /// The label of the stick they were last written to or read from.
    pub label: Text,
}

/// Every vault file's bytes known to be on a stick, oldest first.
#[derive(Default, Public)]
pub struct OnSticks(pub(crate) Vec<Seen>);

impl OnSticks {
    /// What was carried across the last lock, or none.
    pub(crate) fn start(carried: &mut Carried) -> OnSticks {
        carried.take::<OnSticks>(ON_STICK).unwrap_or_default()
    }

    /// Carries every one across the lock.
    pub(crate) fn carry(&self, into: &mut faraday_kernel::Carried) {
        if !self.0.is_empty() {
            into.put(ON_STICK, self);
        }
    }

    /// The bytes `sha` are on the stick `label`: its newest stick replaces any older.
    pub(crate) fn note(&mut self, note: &vaults::OnStick) {
        self.0.retain(|s| s.sha != note.sha);
        if self.0.len() >= MOST {
            self.0.remove(0);
        }
        self.0.push(Seen {
            sha: note.sha,
            label: note.label.clone(),
        });
    }

    /// The label of the stick the bytes `sha` are on, if one is known.
    pub(crate) fn label(&self, sha: &[u8; 32]) -> Option<&Text> {
        self.0.iter().find(|s| s.sha == *sha).map(|s| &s.label)
    }
}

impl CarryValue for OnSticks {
    /// Per file: the SHA-256 (32 bytes), then the label (its length in four bytes, then its
    /// bytes).
    fn encode(&self) -> Bytes {
        let mut out = Vec::new();
        for s in &self.0 {
            out.extend_from_slice(&s.sha);
            crate::summaries::put_text(&mut out, s.label.as_str());
        }
        Bytes::new(out)
    }

    fn decode(mut bytes: &[u8]) -> Option<Self> {
        let bytes = &mut bytes;
        let mut all = Vec::new();
        while !bytes.is_empty() {
            let sha = crate::summaries::take_hash(bytes)?;
            let label = crate::summaries::take_text(bytes)?;
            all.push(Seen { sha, label });
        }
        Some(OnSticks(all))
    }
}

impl Open {
    /// Where each open vault stands, read with its name: read-only, changed, and the stick the
    /// bytes it was opened from are known to be on.
    pub(crate) fn standings_of(&self, sticks: &OnSticks) -> Vec<Standing> {
        self.each
            .iter()
            .map(|o| Standing {
                read_only: self.store.read_only(o.id).is_some(),
                changed: self.changed(o.id),
                changes: if self.changed(o.id) {
                    u32::try_from(o.changes).unwrap_or(u32::MAX).max(1)
                } else {
                    0
                },
                on_stick: o.digest.and_then(|d| sticks.label(&d)).cloned(),
            })
            .collect()
    }
}
