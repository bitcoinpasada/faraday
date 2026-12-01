//! What the vault area remembers of each vault it has seen, public facts only (`main`'s
//! `VaultSummary`, `vault/area.rs:3422`): written when a vault is made or unlocked, never read
//! back from a secret. The kept-state encoding and the seal counts are the seal's.

use faraday_kernel::Public;
use faraday_text::Text;

/// What is remembered of one vault.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    /// The file it was last seen in.
    pub file: Text,
    /// The vault's identifier: the root group's UUID in hex.
    pub id: [u8; 32],
    /// The name it is shown by.
    pub name: Text,
    /// How many entries it holds, when seen open.
    pub entries: usize,
    /// The SHA-256 of each file seen to be a copy of it.
    pub copies: Vec<[u8; 32]>,
    /// Which copy came from which: (child, parent).
    pub parents: Vec<([u8; 32], [u8; 32])>,
}

/// A vault's UUID as the 32 hex characters that name it (`vault_id`).
pub fn hex_id(id: &[u8; 16]) -> [u8; 32] {
    let mut out = [0u8; 32];
    for (k, b) in id.iter().enumerate() {
        out[2 * k] = b"0123456789abcdef"[usize::from(b >> 4)];
        out[2 * k + 1] = b"0123456789abcdef"[usize::from(b & 15)];
    }
    out
}

/// The vaults remembered.
#[derive(Default, Public)]
pub struct Summaries(pub(crate) Vec<Summary>);

impl Summaries {
    /// Writes each fresh summary over the one kept for its vault, keeping the copies and parents
    /// seen since power-on (`merge_summaries`, `vault/area.rs:224`).
    pub fn merge(&mut self, fresh: Summary) {
        match self.0.iter_mut().find(|o| o.id == fresh.id) {
            Some(old) => {
                let mut fresh = fresh;
                for d in fresh.copies.drain(..) {
                    if !old.copies.contains(&d) {
                        old.copies.push(d);
                    }
                }
                old.file = fresh.file;
                old.name = fresh.name;
                old.entries = fresh.entries;
            }
            None => self.0.push(fresh),
        }
    }

    /// The vaults remembered.
    pub fn all(&self) -> &[Summary] {
        &self.0
    }
}
