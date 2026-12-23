//! What the vault area remembers of each vault it has seen, public facts only (`main`'s
//! `VaultSummary`, `vault/area.rs:3422`): written when a vault is made or unlocked, never read
//! back from a secret. The kept-state encoding and the seal counts are the seal's.

use faraday_kernel::vaults::VaultHolds;
use faraday_kernel::{CarryName, CarryValue, Public};
use faraday_text::Text;

/// What the vault owner carries across a lock (05 §7.4, "vault summaries"): each vault's file,
/// name, entry count, copies and which copy came from which. Hashes of vault files and names are
/// public, never a record or a key; `main` kept them for the whole power-on.
pub const SUMMARIES: CarryName = CarryName::new("vaults.summaries", false, true);

/// What is remembered of one vault.
#[derive(Public, CarryValue, PartialEq, Eq)]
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
    /// The highest seal count seen of it since power-on, with the SHA-256 of the file at that
    /// count, so that two seals of one count are told apart (VAULT §11): raised at every unlock
    /// and every seal.
    pub seen: Option<(u64, [u8; 32])>,
    /// The ids, in hex, of the wallets it holds or keeps a plan of, when last seen open: a plan
    /// of one kept in another vault records this vault's seals (VAULT §11).
    pub wallets: Vec<Text>,
    /// What its file holds, as read when it was opened or sealed: a change let go is not in it.
    pub contents: VaultHolds,
    /// The SHA-256 of that file: another copy of the vault, newer or older, may hold other things.
    pub contents_file: Option<[u8; 32]>,
}

impl Summary {
    /// The count seen raised to `seen` where it is higher; one of the same count is not taken
    /// over the first seen, which an unlock compares with.
    fn raise(&mut self, seen: Option<(u64, [u8; 32])>) {
        if let Some((count, digest)) = seen
            && self.seen.is_none_or(|(c, _)| count > c)
        {
            self.seen = Some((count, digest));
        }
    }

    /// Whether the copy of seal `count` and SHA-256 `digest` is to be asked about before it
    /// opens (VAULT §11): older than the highest count seen, or of the same count with other
    /// changes. The count seen, where it is.
    pub fn asks(&self, count: u64, digest: Option<[u8; 32]>) -> Option<u64> {
        let (seen, at) = self.seen?;
        let other = digest.is_some_and(|d| d != at);
        (count < seen || (count == seen && other)).then_some(seen)
    }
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
#[derive(Default, Public, CarryValue)]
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
                old.raise(fresh.seen);
            }
            None => self.0.push(fresh),
        }
    }

    /// The copy `digest` is a copy of the vault `id` (`main`'s `copy_seen`); a vault
    /// with no summary kept keeps nothing.
    pub fn copy_seen(&mut self, id: &[u8; 32], digest: [u8; 32]) {
        if let Some(s) = self.0.iter_mut().find(|s| &s.id == id)
            && !s.copies.contains(&digest)
        {
            s.copies.push(digest);
        }
    }

    /// The vault `id` was seen open with the wallets `wallets`; a vault with no summary kept keeps
    /// nothing.
    pub(crate) fn wallets_are(&mut self, id: &[u8; 32], wallets: Vec<Text>) {
        if let Some(s) = self.0.iter_mut().find(|s| &s.id == id) {
            s.wallets = wallets;
        }
    }

    /// The file of vault `id` whose SHA-256 is `file` holds `contents`; a vault with no summary
    /// kept keeps nothing.
    pub(crate) fn contents_are(
        &mut self,
        id: &[u8; 32],
        file: Option<[u8; 32]>,
        contents: VaultHolds,
    ) {
        if let Some(s) = self.0.iter_mut().find(|s| &s.id == id) {
            s.contents = contents;
            s.contents_file = file;
        }
    }

    /// A copy of vault `id` sealed `count` times was seen, recorded by a backup plan (`main`'s
    /// `seals_raise`); a vault with no summary kept keeps nothing.
    pub(crate) fn copy_counted(&mut self, id: &[u8; 32], count: u64, digest: [u8; 32]) {
        if let Some(s) = self.0.iter_mut().find(|s| &s.id == id) {
            s.raise(Some((count, digest)));
        }
    }

    /// The summary kept of vault `id`, if any.
    pub fn of(&self, id: &[u8; 32]) -> Option<&Summary> {
        self.0.iter().find(|s| &s.id == id)
    }

    /// The summary of the vault the file of SHA-256 `sha` is a copy of (`main`'s
    /// `summary_of_file`); `None` for a file never opened or sealed here.
    pub(crate) fn of_copy(&self, sha: &[u8; 32]) -> Option<&Summary> {
        self.0.iter().find(|s| s.copies.contains(sha))
    }

    /// What was remembered of vault `id` put back as it was, or forgotten where nothing was:
    /// **Keep locked** on an older copy (VAULT §11). The highest count seen of a vault that was
    /// remembered stays seen.
    pub(crate) fn put_back(&mut self, id: &[u8; 32], prior: Option<Summary>) {
        let seen = self.of(id).and_then(|s| s.seen);
        self.0.retain(|s| &s.id != id);
        if let Some(mut prior) = prior {
            prior.raise(seen);
            self.0.push(prior);
        }
    }

    /// The vault `id` was sealed from the copy `parent` into the copy `digest` at seal `count`
    /// (`main`'s `seals_sealed`): the file is a copy seen, descends from the one it was sealed
    /// from, and its count is seen.
    pub fn sealed(
        &mut self,
        id: &[u8; 32],
        parent: Option<[u8; 32]>,
        digest: [u8; 32],
        count: u64,
    ) {
        self.copy_seen(id, digest);
        if let Some(s) = self.0.iter_mut().find(|s| &s.id == id) {
            s.raise(Some((count, digest)));
        }
        if let (Some(parent), Some(s)) = (parent, self.0.iter_mut().find(|s| &s.id == id))
            && parent != digest
            && !s.parents.iter().any(|(c, _)| *c == digest)
        {
            s.parents.push((digest, parent));
        }
    }

    /// The digests of the files the copy `digest` of the vault `id` descends from by seals this
    /// device made, itself first (`main`'s `copy_lineage`). A copy of the same vault from another
    /// line is not in it.
    fn lineage(&self, id: &[u8; 32], digest: [u8; 32]) -> Vec<[u8; 32]> {
        let mut out = vec![digest];
        let Some(s) = self.0.iter().find(|s| &s.id == id) else {
            return out;
        };
        let mut at = digest;
        while let Some((_, parent)) = s.parents.iter().find(|(child, _)| *child == at) {
            if out.contains(parent) {
                break;
            }
            out.push(*parent);
            at = *parent;
        }
        out
    }

    /// What a write of the vault file `digest` names to the stick's disk process (`main`'s
    /// `vault_copies`): the lineage of the file in each vault that has seen it as a copy, and the
    /// file itself, sorted.
    pub fn copies_of(&self, digest: &[u8; 32]) -> Vec<[u8; 32]> {
        let mut out: Vec<[u8; 32]> = self
            .0
            .iter()
            .filter(|s| s.copies.contains(digest))
            .flat_map(|s| self.lineage(&s.id, *digest))
            .collect();
        out.push(*digest);
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The vaults remembered.
    pub fn all(&self) -> &[Summary] {
        &self.0
    }
}
