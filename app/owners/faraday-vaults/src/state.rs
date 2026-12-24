use std::collections::{BTreeMap, BTreeSet};

use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_kernel::vaults::{
    self, Amounts, KeptIn, KeptOf, LockBlock, Nonces, VaultKey, VaultKeys,
};
use faraday_kernel::{AtLock, Carried, Ctx, Edits, Feature, Gate, Holds, Loss, Losses, Public};
use faraday_keys::vault::{OpenVaults, SEAL_RANDOM_LEN, VaultId};
use faraday_text::Text;
use faraday_vault::records::{field, kind};
use faraday_vault_seal::Cannot;

use crate::summaries::Summaries;

/// A vault open now: its handle in the store, what names it and the file it came from.
#[derive(Clone, Debug)]
pub struct OpenVault {
    /// The vault's handle in the store.
    pub id: VaultId,
    /// The vault's identifier: the root group's UUID in hex.
    pub vault_id: [u8; 32],
    /// The file it was opened from.
    pub file: Text,
    /// The file's handle: View contents on that file shows this vault.
    pub source: faraday_kernel::FileId,
    /// The edits not taken back: what the vault holds that its file does not (`main`'s
    /// `changes`). A new passphrase or memory step is the store's own (`rekeyed`).
    pub changes: usize,
    /// The SHA-256 of the file this vault was last opened from or sealed into: the copy a seal
    /// descends from (`main`'s `seal_digest`).
    pub digest: Option<[u8; 32]>,
}

/// A key file the next seal of an open vault writes, whose file is in the Outbox or in Files.
#[derive(Clone, Debug)]
pub struct KeyPend {
    /// The vault, by its identifier: its handle in the store is gone when it closes.
    pub vault_id: [u8; 32],
    /// The file the vault was opened from, by which the seal names it in its outcome.
    pub vault_file: Text,
    /// The `.keyx` of a made key in the Outbox, or the file of Files that was chosen.
    pub file: faraday_kernel::FileId,
    /// A made key's `.keyx` leaves the Outbox where the vault is let go unsealed; a chosen file
    /// leaves Files once the vault is sealed.
    pub made: bool,
}

/// Whether the seal's outcome `outcome` is for the vault opened from `vault_file`: the seal
/// names the file it wrote after the vault's own, with a number before the extension where that
/// name was taken (`a.kdbx`, then `a-2.kdbx`, as the session's `put_outbox_over` names a file put beside). A name that
/// could be another vault's counts as this one's: a made key's `.keyx` is then kept for a vault
/// that was let go, an extra file, and never removed from a vault that was sealed under it.
pub(crate) fn written_as(vault_file: &str, outcome: &str) -> bool {
    if vault_file.eq_ignore_ascii_case(outcome) {
        return true;
    }
    // The extension keeps its dot: `a` and `.kdbx`, or the whole name and nothing.
    let (stem, ext) = vault_file
        .rfind('.')
        .map_or((vault_file, ""), |at| vault_file.split_at(at));
    outcome
        .len()
        .checked_sub(ext.len())
        .and_then(|cut| outcome.get(..cut).zip(outcome.get(cut..)))
        .filter(|(_, tail)| tail.eq_ignore_ascii_case(ext))
        .and_then(|(head, _)| head.get(..stem.len()).zip(head.get(stem.len()..)))
        .is_some_and(|(s, number)| {
            s.eq_ignore_ascii_case(stem)
                && number
                    .strip_prefix('-')
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
}

/// A wallet record of an open vault, as `kept_in` reads it: its same text, whether it can load, and
/// whether it is chosen to load at unlock.
struct KeptWallet {
    same: Text,
    can: bool,
    chosen: bool,
}

/// The open vaults, the store and the list of what is open. An open vault holds its records and
/// its key file's key: a lock closes every one and wipes them.
#[derive(Default)]
pub struct Open {
    pub(crate) store: OpenVaults,
    pub(crate) each: Vec<OpenVault>,
    /// An older copy opened and held unread at **Open this copy?** (VAULT §11): in the store, not
    /// among `each`, until the person answers. A lock closes it with the store.
    pub(crate) held: Option<HeldCopy>,
    /// What is said of each vault's copy that is not the newest seen (VAULT §11), the held one's
    /// among them, until the vault closes.
    pub(crate) warns: Vec<crate::seals::Warn>,
    /// How many of the seal's outcomes the summaries have been told: each is read once.
    pub(crate) seals_read: usize,
    /// What the vaults were when [`Open::blocks`] and [`Open::answers`] were read: each vault, the
    /// store's version of it and its edits not taken back.
    read: Vec<(VaultId, u64, usize)>,
    /// The vaults a sealing Lock cannot seal, as read (`main`'s `cannot_seal`).
    blocks: Vec<LockBlock>,
    /// The vaults `blocks` names, by handle.
    blocked: Vec<VaultId>,
    /// A count of that read was not made for want of memory: read again as more is free.
    short_read: bool,
    /// The session's random answers the seals of the changed vaults take.
    answers: usize,
    /// Each open vault holding changes a seal would write, by the name it shows, as read.
    unsealed: Vec<Text>,
    /// Each open vault by the name it shows, as read with `unsealed`.
    names: Vec<Text>,
    /// The file each open vault was opened from, in the order of `names`.
    pub(crate) sources: Vec<faraday_kernel::FileId>,
    /// Each vault file of Files read, its SHA-256 and the vault it is a copy of where one seen
    /// since power-on is: public facts, as read at the end of every update and notice.
    copies: Vec<(faraday_kernel::FileId, [u8; 32], Option<[u8; 32]>)>,
    /// Where each open vault stands, in the order of `names` (`vaults::Read::standings`).
    standings: Vec<vaults::Standing>,
    /// What the vaults and the session were when [`Open::kept_in`] was read.
    kept_read: Option<(Vec<(VaultId, u64)>, Edits)>,
    /// Which open vault holds each session wallet and key, as read.
    kept_in: Vec<KeptIn>,
    /// Each session wallet and key the file of an open vault holds as it was opened, with that
    /// vault, read with `kept_in`: every vault that does.
    in_file: Vec<(KeptOf, VaultId)>,
    /// Those of `in_file` whose vault's bytes are on a stick, the first vault of each
    /// (`vaults::Read::kept_on_stick`), as read at the end of every update and notice.
    kept_on_stick: Vec<KeptIn>,
    /// What each open vault holds, at the store's version it was read at.
    pub(crate) contents: Vec<(VaultId, u64, vaults::VaultHolds)>,
    /// The store's version of each open vault at which `contents` was what its file held.
    pub(crate) filed: Vec<(VaultId, u64)>,
    /// The plan the open vaults keep for each session wallet that has one, and the date its
    /// coins were last moved as those plans note it, read with `kept_in`.
    kept_plans: Vec<(faraday_kernel::WalletId, vaults::KeptPlan)>,
    /// How many of each open vault's wallets chosen to load at unlock the session does not hold,
    /// read with `kept_in`: what Load wallet with keys in Files counts.
    unloaded: Vec<(VaultId, u16)>,
    /// The open vaults that keep a wallet that can load and the session does not hold, chosen to
    /// load at unlock or not, read with `kept_in`.
    lends: Vec<VaultId>,
    /// The vaults whose keys were answered, each at the store's version it was read at.
    keys_done: Vec<(VaultId, u64)>,
    /// The passphrase records the open vaults keep alone, by the fingerprint each names, when the
    /// keys were last read: a change reads every vault again.
    keys_pass: Vec<(VaultId, Vec<Vec<u8>>)>,
    /// The vault whose keys are being worked out, and the version it was at: one at a time.
    keys_out: Option<(VaultId, u64)>,
    /// The session wallets the read out matches its keys with.
    keys_out_for: Vec<faraday_kernel::WalletId>,
    /// The session wallets each vault's keys were matched with, as last answered.
    keys_for: Vec<(VaultId, Vec<faraday_kernel::WalletId>)>,
    /// Each open vault's shown name and key records with the fingerprint each loads as, as read.
    keys: Vec<VaultKeys>,
    /// The vaults whose last seal ran out of memory, with the MiB it needed, the store's version
    /// and the edits at the time: named by the Lock sheet until the vault changes
    /// (`main`'s `Stuck::Short`).
    short: Vec<(VaultId, u32, u64, usize)>,
    /// Items moved out of the first vault into the second and not sealed there yet (`main`'s
    /// `moved`): the first must be sealed after the second, or the item is in neither file. Each
    /// pair goes when either vault closes.
    moved: Vec<(VaultId, VaultId)>,
    /// What a GPG key or Secure Boot keys moved into a vault and not sealed there yet are known
    /// by (`main`'s `moved_subjects`): a backup flow does not take them out of it.
    moved_keys: Vec<(VaultId, Vec<u8>)>,
    /// The entry form up on the contents page came from the codes screen's Add an entry: the
    /// codes screen is shown again when it is saved or cancelled.
    pub(crate) from_codes: bool,
    /// The key files the next seals write and the files that go with them, until the seal
    /// settles each (`main`'s `key_outbox` and `key_chosen`).
    pub(crate) key_files: Vec<KeyPend>,
    /// The open vaults a seal would write waiting nonce entries into: counted as changed, so the
    /// Lock sheet and the seal agree (03 §7.5).
    nonce_marks: Vec<VaultId>,
}

impl Open {
    /// Whether `file` is the `.keyx` of a made key still pending on an open vault that is
    /// sealing and cannot take the key back (`main`'s `outbox_may_remove`, negated).
    pub(crate) fn key_file_pending(&self, file: faraday_kernel::FileId) -> bool {
        self.key_files.iter().any(|k| {
            k.made
                && k.file == file
                && self.each().iter().any(|o| {
                    o.vault_id == k.vault_id
                        && self.store.key_file_made(o.id)
                        && self.store.is_locked(o.id)
                })
        })
    }

    /// The vaults the waiting nonce entries would change are `marks`.
    pub(crate) fn set_nonce_marks(&mut self, marks: Vec<VaultId>) {
        if self.nonce_marks != marks {
            self.nonce_marks = marks;
            self.read.clear();
        }
    }

    /// An item moved from `from` into `to` waits for `to`'s seal.
    pub(crate) fn moved_add(&mut self, from: VaultId, to: VaultId) {
        self.moved.push((from, to));
    }

    /// The record moved last into `to` is noted by what its key is known by, where it is one a
    /// backup flow keeps; a key since deleted from its vault, or moved on, is no longer one moved
    /// there.
    pub(crate) fn moved_key(&mut self, to: VaultId) {
        self.moved_keys_kept();
        let last = self.store.records(to).iter().last();
        if let Some(known) = last.and_then(|(_, r)| crate::put_every::known_by(r)) {
            self.moved_keys.push((to, known));
        }
    }

    /// Lets go of each key moved that its vault no longer holds.
    pub(crate) fn moved_keys_kept(&mut self) {
        let store = &self.store;
        self.moved_keys.retain(|(v, known)| {
            let mut held = store.records(*v).iter();
            held.any(|(_, r)| crate::put_every::known_by(r).as_ref() == Some(known))
        });
    }

    /// Whether the key known by `known` was moved into `id` and waits for its seal (`main`'s
    /// `moved_subject_in`).
    pub(crate) fn moved_here(&self, id: VaultId, known: &[u8]) -> bool {
        self.moved_keys
            .iter()
            .any(|(v, k)| *v == id && k.as_slice() == known)
    }

    /// The items moved out of one vault into another and not sealed yet, as the page reads them.
    pub(crate) fn moved(&self) -> &[(VaultId, VaultId)] {
        &self.moved
    }

    /// The vaults an item moved out of `id` waits in.
    pub(crate) fn waits_for(&self, id: VaultId) -> Vec<VaultId> {
        self.moved
            .iter()
            .filter(|(o, _)| *o == id)
            .map(|(_, t)| *t)
            .collect()
    }

    /// The name of the vault to be sealed before `id`: an item moved out of `id` waits in it, so
    /// `id` sealed alone would leave the item in neither file (VAULT §7.2).
    pub(crate) fn lock_first(&self, id: VaultId) -> Option<Text> {
        self.waits_for(id).first().and_then(|t| self.label_of(*t))
    }

    /// `ids` with each vault after the ones it waits for (`moved_order`).
    pub(crate) fn moved_order(&self, ids: Vec<VaultId>) -> Vec<VaultId> {
        fn visit(
            moved: &[(VaultId, VaultId)],
            id: VaultId,
            all: &[VaultId],
            done: &mut Vec<VaultId>,
            out: &mut Vec<VaultId>,
        ) {
            if done.contains(&id) {
                return;
            }
            done.push(id);
            for &(o, t) in moved {
                if o == id && all.contains(&t) {
                    visit(moved, t, all, done, out);
                }
            }
            out.push(id);
        }
        let (mut out, mut done) = (Vec::new(), Vec::new());
        for &id in &ids {
            visit(&self.moved, id, &ids, &mut done, &mut out);
        }
        out
    }

    /// The key files of vaults the lock has met: one whose vault is closed is settled (a vault
    /// still open keeps its entries), and the files that go with it are returned. A vault closed
    /// after its seal wrote its key (`sealed` says so by the name of the file it was opened from)
    /// keeps a made key's `.keyx` and sheds a chosen file; one let go unsealed sheds the `.keyx` and
    /// keeps the chosen file in Files (`main`'s `drop_gone` and `sealed`). Where the lock's `Close`
    /// is answered (`closed`), a vault still open was let go unsealed too (only a sealed vault is
    /// closed as the run goes): its made `.keyx` is returned and its entry ends.
    pub(crate) fn settle_keys(
        &mut self,
        closed: bool,
        sealed: impl Fn(&str) -> bool,
    ) -> Vec<faraday_kernel::FileId> {
        let mut gone = Vec::new();
        let all = core::mem::take(&mut self.key_files);
        for k in all {
            if self.each.iter().any(|o| o.vault_id == k.vault_id) {
                if !closed {
                    self.key_files.push(k);
                } else if k.made {
                    gone.push(k.file);
                }
            } else if sealed(k.vault_file.as_str()) != k.made {
                gone.push(k.file);
            }
        }
        gone
    }

    /// The vaults open, in the order they opened.
    pub fn each(&self) -> &[OpenVault] {
        &self.each
    }

    /// Whether a vault is open.
    pub fn is_open(&self) -> bool {
        !self.each.is_empty()
    }

    /// Whether the Lock sheet names vault `id`, as read: a Lock without saving lets it go.
    pub(crate) fn named(&self, id: VaultId) -> bool {
        self.blocked.contains(&id)
    }

    /// The session's random answers the seals of the changed vaults take, as read.
    pub(crate) fn answers(&self) -> usize {
        self.answers
    }

    /// Whether open vault `id` holds changes a seal would write: an edit not taken back, or a
    /// new passphrase, memory step or key file, in a vault that can be written (`main`:
    /// `changes > 0` or `rekeyed`, and not read-only).
    pub fn changed(&self, id: VaultId) -> bool {
        self.store.read_only(id).is_none()
            && (self.edited_itself(id) || self.nonce_marks.contains(&id))
    }

    /// Whether open vault `id` was changed itself, by an edit not taken back or a new passphrase,
    /// memory step or key file (`main`'s `changes`). What waits for any vault's seal (signed
    /// amounts, nonce entries) is no change of this one.
    pub(crate) fn edited_itself(&self, id: VaultId) -> bool {
        self.each.iter().any(|o| o.id == id && o.changes > 0) || self.store.rekeyed(id)
    }

    /// Each open vault holding changes a seal would write, by the name it shows: read at the end
    /// of every update and notice, so that a power off right after a save or a note reads them.
    /// It costs a look-up of each open vault's label record, and works nothing else out.
    /// The name open vault `vault` shows, as `refresh_unsealed` last read it.
    pub(crate) fn name_of(&self, vault: VaultId) -> Option<&Text> {
        let i = self.each.iter().position(|o| o.id == vault)?;
        self.names.get(i)
    }

    /// The file open vault `vault` was opened from.
    pub(crate) fn source_of(&self, vault: VaultId) -> Option<faraday_kernel::FileId> {
        self.each.iter().find(|o| o.id == vault).map(|o| o.source)
    }

    /// The name open vault `vault` shows now, its label else its file, read from the vault itself
    /// rather than from the last refresh: a refusal names a vault the update has not refreshed.
    /// It costs a look-up of the vault's label record.
    pub(crate) fn label_of(&self, vault: VaultId) -> Option<Text> {
        let o = self.each.iter().find(|o| o.id == vault)?;
        Some(self.vault_label(o))
    }

    pub(crate) fn refresh_unsealed(
        &mut self,
        sticks: &crate::on_stick::OnSticks,
        session: &dyn faraday_kernel::session::Read,
    ) {
        self.names = self.each.iter().map(|o| self.vault_label(o)).collect();
        self.sources = self.each.iter().map(|o| o.source).collect();
        self.standings = self.standings_of(sticks);
        self.unsealed = self
            .each
            .iter()
            .filter(|o| self.changed(o.id))
            .map(|o| self.vault_label(o))
            .collect();
        let mut stays: Vec<KeptIn> = Vec::new();
        for (of, vault) in &self.in_file {
            let Some(at) = self.each.iter().position(|o| o.id == *vault) else {
                continue;
            };
            let noted = self.standings.get(at).is_some_and(|s| s.on_stick.is_some());
            if (noted || session.read_from_stick(self.each[at].source))
                && let Some(name) = self.names.get(at)
                && !stays.iter().any(|k| k.of == *of)
            {
                stays.push(KeptIn {
                    of: *of,
                    vault: name.clone(),
                });
            }
        }
        self.kept_on_stick = stays;
    }

    /// The figure of what is free moved: a read that lacked memory for a count is made again.
    pub(crate) fn forget_short_read(&mut self) {
        if core::mem::take(&mut self.short_read) {
            self.read.clear();
        }
    }

    /// A record of vault `id` was put in, changed or taken out.
    pub fn edited(&mut self, id: VaultId) {
        if let Some(o) = self.each.iter_mut().find(|o| o.id == id) {
            o.changes += 1;
        }
    }

    /// An edit of vault `id` was taken back (`main`'s `Vaults::unchanged`): the count falls and
    /// never below none.
    pub fn taken_back(&mut self, id: VaultId) {
        if let Some(o) = self.each.iter_mut().find(|o| o.id == id) {
            o.changes = o.changes.saturating_sub(1);
        }
    }

    /// Costs a walk of the records of each changed vault and, where one does not fit, a document
    /// write (`faraday_vault_seal::cannot_seal`), but only after a vault changed since the last
    /// read. What the Lock sheet says of the vaults (`lock_blocks`, `seal_answers`) is this read,
    /// so that drawing works nothing out. Called where the vaults can have changed (a wall second
    /// of the runtime, a lock that stopped).
    pub(crate) fn warm(&mut self, c: &Compute) {
        let now: Vec<(VaultId, u64, usize)> = self
            .each
            .iter()
            .map(|o| (o.id, self.store.version(o.id), o.changes))
            .collect();
        if now == self.read {
            return;
        }
        self.blocks.clear();
        self.blocked.clear();
        self.short_read = false;
        self.answers = 0;
        // A memory shortfall is kept only while the vault is as it was.
        let each = &self.each;
        let store = &self.store;
        self.short.retain(|s| {
            each.iter()
                .any(|o| o.id == s.0 && o.changes == s.3 && store.version(o.id) == s.2)
        });
        let changed: Vec<(VaultId, Text, usize)> = self
            .each
            .iter()
            .filter(|o| self.changed(o.id))
            .map(|o| (o.id, self.vault_label(o), o.changes))
            .collect();
        for (id, name, edits) in changed {
            if let Some(n) = self.store.uuid_bytes(id) {
                self.answers += SEAL_RANDOM_LEN.div_ceil(32) + usize::from(n > 0);
            }
            // A memory shortfall comes first: a vault changed only by a new passphrase or memory
            // step has no edits and is still the likeliest to run short.
            if let Some(s) = self.short.iter().find(|s| s.0 == id) {
                self.blocks.push(LockBlock {
                    name,
                    over: None,
                    short: Some(s.1),
                    moved: None,
                });
                self.blocked.push(id);
                continue;
            }
            if edits == 0 {
                continue;
            }
            let cannot = faraday_vault_seal::cannot_seal(&self.store, c, id);
            self.short_read |= self.store.copy_was_short();
            let over = match cannot {
                Some(Cannot::Over(n)) => Some(n),
                Some(Cannot::Unwritable) => None,
                None => continue,
            };
            self.blocks.push(LockBlock {
                name,
                over,
                short: None,
                moved: None,
            });
            self.blocked.push(id);
        }
        // A vault with an item moved to a named one goes with it: its last sealed file holds the
        // item, the target's seal does not (`main`'s `vault_lock_moved`). Repeated until no more
        // vaults are added, so a chain of moves is named whole.
        loop {
            let more = self.each.iter().find_map(|o| {
                if self.blocked.contains(&o.id) || !self.changed(o.id) {
                    return None;
                }
                let target = self
                    .waits_for(o.id)
                    .into_iter()
                    .find(|t| self.blocked.contains(t))?;
                let to = self.each.iter().find(|e| e.id == target)?;
                Some((o.id, self.vault_label(o), self.vault_label(to)))
            });
            let Some((id, name, to)) = more else { break };
            self.blocks.push(LockBlock {
                name,
                over: None,
                short: None,
                moved: Some(to),
            });
            self.blocked.push(id);
        }
        self.read = now;
    }

    /// Costs a parse of each open vault's wallet records and of each key record's words, but only
    /// after a vault or the session changed since the last read. Which open vault holds each
    /// session wallet (by its descriptor) and key (by its words or master seed), the first that
    /// does (`main`'s `wallets_wiped` and `key_vault`): what the Lock card and the Power sheet
    /// say is kept is this read, never worked out while drawing. With it, how many of each open
    /// vault's wallets chosen to load at unlock the session does not hold: what Files' Load
    /// wallet with keys counts (`Read::file_is`).
    pub(crate) fn warm_kept(&mut self, c: &Compute, session: &dyn faraday_kernel::session::Read) {
        self.read_contents(c);
        let now = (
            self.each
                .iter()
                .map(|o| (o.id, self.store.version(o.id)))
                .collect::<Vec<_>>(),
            session.edits(),
        );
        if self.kept_read.as_ref() == Some(&now) {
            return;
        }
        let mut held = Vec::new();
        let named: Vec<(VaultId, Text)> = self
            .each
            .iter()
            .map(|o| (o.id, self.vault_label(o)))
            .collect();
        // Each wallet record's same text, whether it can load (a MuSig2 wallet two of whose keys
        // are one seed's never loads, as its Load sheet shows no card for it), and whether it is
        // chosen to load at unlock.
        let sames: Vec<(usize, Vec<KeptWallet>)> = named
            .iter()
            .enumerate()
            .map(|(n, (id, _))| {
                let texts = self
                    .store
                    .records(*id)
                    .of(kind::WALLET)
                    .filter_map(|(_, r)| {
                        let policy = WalletPolicy::parse_any(c, r.public_text(field::WALLET)?);
                        policy.ok().map(|p| KeptWallet {
                            same: p.same_text(),
                            can: !p.musig_one_seed(),
                            chosen: r.loads_at_unlock(),
                        })
                    })
                    .collect();
                (n, texts)
            })
            .collect();
        // The wallets each vault's file holds as it was opened: a vault with no edit since is its
        // file.
        let filed: Vec<Vec<Text>> = sames
            .iter()
            .zip(&named)
            .map(|((_, texts), (id, _))| {
                if self.store.version(*id) == 0 {
                    return texts.iter().map(|k| k.same.clone()).collect();
                }
                self.store
                    .file_records(*id, kind::WALLET)
                    .filter_map(|r| {
                        let policy = WalletPolicy::parse_any(c, r.public_text(field::WALLET)?);
                        policy.ok().map(|p| p.same_text())
                    })
                    .collect()
            })
            .collect();
        let mut in_file = Vec::new();
        let wallets = session.wallets();
        let lacks = |t: &Text| {
            let held = |w: &faraday_kernel::session::WalletView| {
                w.policy.same_text().as_str() == t.as_str()
            };
            !wallets.iter().any(held)
        };
        self.lends = sames
            .iter()
            .filter(|(_, texts)| texts.iter().any(|k| k.can && lacks(&k.same)))
            .filter_map(|(n, _)| named.get(*n).map(|(id, _)| *id))
            .collect();
        self.unloaded = sames
            .iter()
            .filter_map(|(n, texts)| {
                let unloaded = texts
                    .iter()
                    .filter(|k| k.can && k.chosen && lacks(&k.same))
                    .count();
                named
                    .get(*n)
                    .map(|(id, _)| (*id, u16::try_from(unloaded).unwrap_or(u16::MAX)))
            })
            .collect();
        for w in wallets {
            let same = w.policy.same_text();
            let vault = sames
                .iter()
                .find(|(_, texts)| texts.iter().any(|k| *k.same == *same))
                .and_then(|(n, _)| named.get(*n));
            if let Some((_, label)) = vault {
                held.push(KeptIn {
                    of: KeptOf::Wallet(w.id),
                    vault: label.clone(),
                });
            }
            for ((id, _), texts) in named.iter().zip(&filed) {
                if texts.iter().any(|t| **t == *same) {
                    in_file.push((KeptOf::Wallet(w.id), *id));
                }
            }
        }
        let keys = session.keys();
        for (k, info) in keys.all().enumerate() {
            let vault = named.iter().find(|(id, _)| {
                self.store
                    .records(*id)
                    .of(kind::KEY)
                    .any(|(i, r)| self.store.key_record_is(c, keys, *id, (i, r), k))
            });
            if let Some((_, label)) = vault {
                held.push(KeptIn {
                    of: KeptOf::Key(info.id),
                    vault: label.clone(),
                });
            }
        }
        for (id, _) in &named {
            let filed = self.store.file_keys(c, keys, *id);
            in_file.extend(
                filed
                    .into_iter()
                    .filter_map(|k| Some((KeptOf::Key(keys.info(k)?.id), *id))),
            );
        }
        self.kept_in = held;
        self.in_file = in_file;
        self.kept_plans = self.read_kept_plans(c, session);
        self.kept_read = Some(now);
    }

    /// Costs a parse of each plan record of each open vault. Which session wallets an open vault
    /// keeps a plan for, and the last `moved` note those plans hold (`docs/BACKUP-FLOW.md`
    /// §18.4): its coins' date.
    fn read_kept_plans(
        &self,
        c: &Compute,
        session: &dyn faraday_kernel::session::Read,
    ) -> Vec<(faraday_kernel::WalletId, vaults::KeptPlan)> {
        let wallets = session.wallets();
        let policies: Vec<&WalletPolicy> = wallets.iter().map(|w| &w.policy).collect();
        faraday_vault_seal::plan::kept_plans(&self.store, c, &policies)
            .into_iter()
            .zip(wallets)
            .filter_map(|(plan, w)| Some((w.id, plan?)))
            .collect()
    }

    /// Costs a parse of the words of each key record of the next vault to read, but only for a
    /// vault whose version moved since its last answer (all of them where the passphrase records
    /// the open vaults keep alone changed, as they decide what a record loads as). The work for
    /// the next such vault, one at a time: the stretch itself is a light job of this owner
    /// ([`crate::keys_read`]), never worked out on the root thread. `None` where a read is out or
    /// every vault's keys were answered at its version.
    pub(crate) fn next_keys(
        &mut self,
        c: &Compute,
        network: faraday_bip::keys::Network,
        session: &[faraday_kernel::session::WalletView],
    ) -> Option<crate::keys_read::Work> {
        if self.keys_out.is_some() {
            return None;
        }
        self.keys
            .retain(|k| self.each.iter().any(|o| o.id == k.vault));
        self.keys_done
            .retain(|d| self.each.iter().any(|o| o.id == d.0));
        self.keys_for
            .retain(|f| self.each.iter().any(|o| o.id == f.0));
        let pass = self.passphrase_keys();
        if pass != self.keys_pass {
            // What a record loads as may differ with a passphrase kept alone: read each again.
            self.keys_pass = pass;
            self.keys_done.clear();
        }
        let o = self.each.iter().find(|o| {
            let v = self.store.version(o.id);
            !self.keys_done.contains(&(o.id, v)) || self.unmatched(o.id, session)
        })?;
        let (id, version) = (o.id, self.store.version(o.id));
        let jobs = self
            .store
            .records(id)
            .of(kind::KEY)
            .map(|(record, _)| {
                let mut job = self.store.load_job(
                    c,
                    network,
                    id,
                    &BTreeSet::from([record]),
                    &BTreeMap::new(),
                );
                for w in session {
                    job.check_at(&w.policy);
                }
                (record, job)
            })
            .collect();
        let records = self.store.records(id);
        let bare = records
            .of(kind::KEY)
            .filter(|(_, r)| {
                !r.has(field::KEY_PASSPHRASE) && self.store.record_word_count(c, *r).is_some()
            })
            .map(|(record, _)| record)
            .collect();
        let wallets = records
            .of(kind::WALLET)
            .filter_map(|(_, r)| r.public_text(field::WALLET).map(Text::of))
            .collect();
        self.keys_out = Some((id, version));
        self.keys_out_for = session.iter().map(|w| w.id).collect();
        Some(crate::keys_read::Work {
            session: session.iter().map(|w| (w.id, w.policy.clone())).collect(),
            vault: id,
            version,
            jobs,
            bare,
            wallets,
        })
    }

    /// The fingerprint each open vault's passphrase records name, in the order the vaults are
    /// held: public values, for telling that the passphrases kept alone changed.
    fn passphrase_keys(&self) -> Vec<(VaultId, Vec<Vec<u8>>)> {
        self.each
            .iter()
            .map(|o| {
                let names = self
                    .store
                    .records(o.id)
                    .of(kind::PASSPHRASE)
                    .map(|(_, r)| r.public(field::PASSPHRASE_KEY).unwrap_or_default().to_vec())
                    .collect::<Vec<_>>();
                (o.id, names)
            })
            .filter(|(_, names)| !names.is_empty())
            .collect()
    }

    /// Whether a session wallet names a key of `vault` by its fingerprint and the vault's keys were
    /// not matched with that wallet yet: it came after they were read. A lookup.
    fn unmatched(&self, vault: VaultId, wallets: &[faraday_kernel::session::WalletView]) -> bool {
        let Some(read) = self.keys.iter().find(|k| k.vault == vault) else {
            return false;
        };
        let with = self.keys_for.iter().find(|f| f.0 == vault);
        wallets.iter().any(|w| {
            !with.is_some_and(|f| f.1.contains(&w.id))
                && faraday_kernel::session::seeds_of(&w.policy)
                    .iter()
                    .any(|fp| read.keys.iter().any(|k| k.fingerprint == *fp))
        })
    }

    /// The answer of the read of `vault` started at `version`: taken only where it is the read
    /// out and the vault still stands at that version, else dropped (a lock, a close or an edit
    /// came first and the next read starts again).
    pub(crate) fn keys_answered(
        &mut self,
        vault: VaultId,
        version: u64,
        keys: Vec<VaultKey>,
        wallet_keys: Vec<(usize, faraday_kernel::WalletId)>,
    ) -> bool {
        if self.keys_out != Some((vault, version)) {
            return false;
        }
        self.keys_out = None;
        let with = core::mem::take(&mut self.keys_out_for);
        let Some(o) = self.each.iter().find(|o| o.id == vault) else {
            return false;
        };
        if self.store.version(vault) != version {
            return false;
        }
        let read = VaultKeys {
            vault,
            version,
            name: self.vault_label(o),
            keys,
            wallet_keys,
        };
        match self.keys.iter_mut().find(|k| k.vault == vault) {
            Some(at) => *at = read,
            None => self.keys.push(read),
        }
        self.keys_done.retain(|d| d.0 != vault);
        self.keys_done.push((vault, version));
        self.keys_for.retain(|f| f.0 != vault);
        self.keys_for.push((vault, with));
        true
    }

    /// A lock that stopped ended the read out with the jobs it stopped: its answer never comes,
    /// so the next read may start.
    pub(crate) fn keys_stopped(&mut self) {
        self.keys_out = None;
    }

    /// The name the vault shows: its label where it has one, else the file it was opened from.
    pub(crate) fn vault_label(&self, o: &OpenVault) -> Text {
        self.store
            .records(o.id)
            .of(kind::SLOT_LABEL)
            .find_map(|(_, r)| r.public_text(field::LABEL))
            .filter(|l| !l.is_empty())
            .map_or_else(|| o.file.clone(), Text::of)
    }

    /// A seal of vault `id` ran out of memory and needs `mib`: kept until the
    /// vault changes.
    pub(crate) fn ran_short(&mut self, id: VaultId, mib: u32) {
        if let Some(o) = self.each.iter().find(|o| o.id == id) {
            let entry = (id, mib, self.store.version(id), o.changes);
            self.short.retain(|s| s.0 != id);
            self.short.push(entry);
        }
        self.read.clear();
    }

    /// The next [`Open::warm`] reads again: the memory free may have changed since.
    pub(crate) fn unread(&mut self) {
        self.read.clear();
    }

    /// Forgets the vaults the store no longer holds: a seal closes a vault in the store. The
    /// ones let go are returned, to be told as `Changed::Closed` (03 §7).
    #[must_use]
    pub(crate) fn sync(&mut self) -> Vec<VaultId> {
        let store = &self.store;
        let gone: Vec<VaultId> = self
            .each
            .iter()
            .filter(|o| store.vault_id(o.id).is_none())
            .map(|o| o.id)
            .collect();
        self.each.retain(|o| store.vault_id(o.id).is_some());
        let each = &self.each;
        self.moved
            .retain(|&(o, t)| each.iter().any(|e| e.id == o) && each.iter().any(|e| e.id == t));
        let moved = &self.moved;
        self.moved_keys
            .retain(|(v, _)| moved.iter().any(|(_, t)| t == v));
        self.nonce_marks.retain(|m| each.iter().any(|e| e.id == *m));
        self.warns.retain(|w| store.vault_id(w.id).is_some());
        gone
    }
}

impl Open {
    /// The vault open now that the file `file` is a copy of, if one is: the file it was unlocked
    /// from, or one whose SHA-256 is another copy of it seen since power-on, whatever its name
    /// (`main`'s `summary_of_file`). A file of the same name with other bytes may be another
    /// vault and is not matched.
    pub(crate) fn opened_from(&self, file: faraday_kernel::FileId) -> Option<&OpenVault> {
        self.each.get(self.place_of(file)?)
    }

    /// The place among `each` of [`Open::opened_from`]'s vault.
    pub(crate) fn place_of(&self, file: faraday_kernel::FileId) -> Option<usize> {
        let source = self.each.iter().position(|o| o.source == file);
        source.or_else(|| {
            let (_, _, vault) = self.copies.iter().find(|(f, _, _)| *f == file)?;
            let vault = (*vault)?;
            self.each.iter().position(|o| o.vault_id == vault)
        })
    }

    /// Whether the files `a` and `b` of Files are known to be copies of one vault.
    pub(crate) fn same_vault(&self, a: faraday_kernel::FileId, b: faraday_kernel::FileId) -> bool {
        let of = |file| self.copies.iter().find(|(f, _, _)| *f == file);
        match (of(a), of(b)) {
            (Some((_, x, v)), Some((_, y, w))) => x == y || (v.is_some() && v == w),
            (Some(_) | None, _) => a == b,
        }
    }

    /// The vault files of Files read again: each by its hash, and the vault remembered as
    /// keeping a copy of it.
    pub(crate) fn refresh_copies(
        &mut self,
        shas: &crate::files_kept::FileShas,
        summaries: &Summaries,
    ) {
        self.copies = shas
            .read()
            .map(|(file, sha)| (file, sha, summaries.of_copy(&sha).map(|s| s.id)))
            .collect();
    }

    /// Whether the vault opened from `file` keeps a wallet the session lacks, from what was read.
    pub(crate) fn lends(&self, file: faraday_kernel::FileId) -> bool {
        self.opened_from(file)
            .is_some_and(|o| self.lends.contains(&o.id))
    }

    /// What the vault file `file` of Files is now, from what was read: compares only.
    pub(crate) fn file_is(&self, file: faraday_kernel::FileId) -> vaults::FileIs {
        match self.opened_from(file) {
            None => vaults::FileIs::Locked,
            Some(o) => vaults::FileIs::Open {
                unloaded: self
                    .unloaded
                    .iter()
                    .find(|(id, _)| *id == o.id)
                    .map_or(0, |(_, n)| *n),
            },
        }
    }
}

impl AtLock for Open {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            kept: !self.each.is_empty(),
            typed: false,
            session: false,
            // An open vault with changes a lock would not keep unless it seals: the Lock sheet
            // asks first, as `main`'s `lock_ask` does for any vault with `changes > 0`
            // (`idle.rs:228`). `main`'s `lock_would_lose` is the other check, made by the lock
            // after the sheet (open: `seal_waits`, `cannot_seal`).
            asks_first: Losses::when(
                self.each.iter().any(|o| self.changed(o.id)),
                Loss::new("vaults.changes", |s| s.flow_loss_vault_changes).kept_by_seal(),
            ),
            holds_idle_off: false,
        }
    }

    fn hide(&mut self) {}

    /// The open vaults are closed and wiped, and so is a made vault's key held in the store.
    fn at_lock(&mut self) {
        self.store.clear();
        self.each.clear();
        self.held = None;
        self.warns.clear();
        self.seals_read = 0;
        self.read.clear();
        self.blocks.clear();
        self.blocked.clear();
        self.answers = 0;
        self.unsealed.clear();
        self.names.clear();
        self.sources.clear();
        self.standings.clear();
        self.kept_read = None;
        self.kept_in.clear();
        self.in_file.clear();
        self.kept_on_stick.clear();
        self.kept_plans.clear();
        self.unloaded.clear();
        self.lends.clear();
        self.keys_done.clear();
        self.keys_pass.clear();
        self.keys_out = None;
        self.keys_out_for.clear();
        self.keys_for.clear();
        self.keys.clear();
        self.short.clear();
        self.moved.clear();
        self.from_codes = false;
        self.key_files.clear();
        self.nonce_marks.clear();
    }
}

/// What the vault composite holds: each child's state and the open vaults.
#[derive(AtLock)]
pub struct State {
    #[lock(kept)]
    pub(crate) list: faraday_vault_list::State,
    /// Make a new vault opened by itself, as Vaults was pressed with no vault file to list: left,
    /// it goes back to where Vaults was pressed.
    #[lock(public)]
    pub(crate) alone: bool,
    /// What the one open vault holds of the session's keys and wallets, for Vaults' pane: read in
    /// update, never while drawing.
    #[lock(kept)]
    pub(crate) marks: faraday_vault_list::Marks,
    #[lock(kept)]
    pub(crate) unlock: faraday_vault_unlock::State,
    #[lock(kept)]
    pub(crate) contents: faraday_vault_contents::State,
    #[lock(kept)]
    pub(crate) seal: faraday_vault_seal::State,
    #[lock(kept)]
    pub(crate) totp: faraday_totp::State,
    #[lock(kept)]
    pub(crate) gpg: faraday_gpg::State,
    /// Generate with dice on Make a new vault: the randomness feature's entry, hosted here, its
    /// rolls wiped at a lock.
    #[lock(kept)]
    pub(crate) dice: faraday_randomness::State,
    /// The vaults open now, wiped at a lock.
    #[lock(kept)]
    pub(crate) open: Open,
    /// What was free when the store was last told.
    #[lock(public)]
    pub(crate) told: crate::room::Told,
    /// What is remembered of the vaults seen: public facts.
    #[lock(public)]
    pub(crate) summaries: Summaries,
    /// The sticks vault files' bytes are on: public facts, carried across a lock.
    #[lock(public)]
    pub(crate) on_stick: crate::on_stick::OnSticks,
    /// The SHA-256 of each vault file of Files, read once as it comes: public facts.
    #[lock(public)]
    pub(crate) file_shas: crate::files_kept::FileShas,
    /// Each vault file of Files no open vault came from, with where its bytes stand
    /// (`Read::files_kept`), as read when Files, a vault or a stick changed.
    #[lock(public)]
    pub(crate) files_kept: Vec<vaults::FileKept>,
    /// The device check's gates asked for the children, by the child that asked.
    #[lock(public)]
    pub(crate) gates: Gates,
    /// The camera ask the GPG page has out (the paperkey's code): its ticket, live until it is
    /// answered, the page is left or a lock.
    #[lock(session)]
    pub(crate) scan: faraday_kernel::Waiting,
    /// The child that asked for it: the answer goes to it alone.
    #[lock(public)]
    pub(crate) scan_by: Option<Asker>,
    /// The unlock the Files area's import has out: its ticket and the file asked for, until it is
    /// answered, replaced by a second ask or a lock.
    #[lock(public)]
    pub(crate) import_ask: Option<(faraday_kernel::Ticket, faraday_kernel::FileId)>,
    /// Whether that ask is still live: a lock ends it, so a late answer says nothing.
    #[lock(session)]
    pub(crate) import_live: faraday_kernel::Waiting,
    /// The vault that ask opened, while its Load sheet is up: the import is told `Opened` once the
    /// sheet is gone (`main`'s `load_sheet_close`).
    #[lock(public)]
    pub(crate) import_offers: Option<VaultId>,
    /// The unlock a backup flow's Vaults card has out (`vaults::FlowUnlock`): the change to
    /// answer, the file asked for and the vault it is to be, until it is answered, replaced by a
    /// second ask or a lock.
    #[lock(public)]
    pub(crate) flow_unlock: Option<crate::flow_unlock::Asked>,
    /// Whether that ask is still live: a lock ends it, so a late answer says nothing.
    #[lock(session)]
    pub(crate) flow_live: faraday_kernel::Waiting,
    /// The **Make {vault}** a backup flow has out (`vaults::FlowCreate`), until the vault is made,
    /// its form or the vault pages are left, or a second ask takes its place.
    #[lock(public)]
    pub(crate) flow_create: Option<faraday_kernel::ChangeId>,
    /// Unlock was asked by a page that is shown again once the vault is open
    /// (`VaultAsk::UnlockAndBack`), until that or until the vault pages are left.
    #[lock(public)]
    pub(crate) unlock_back: bool,
    /// The key whose page is shown once the vault of this file is open (`VaultAsk::KeyPage`),
    /// until that or until its Unlock or the vault pages are left.
    #[lock(public)]
    pub(crate) key_page: Option<(faraday_kernel::FileId, faraday_kernel::feature::KeyMark)>,
    /// A setup code carried through the unlock of the vault it goes into.
    #[lock(kept)]
    pub(crate) setup: crate::setup::Carried,
    /// The nonce history (03 §7.5): not secret, carried by no entry, emptied after the seal.
    #[lock(session)]
    pub(crate) nonces: Nonces,
    /// The signed amounts (03 §7.7): not secret, what waits carried by its entry, emptied after
    /// the seal.
    #[lock(session)]
    pub(crate) amounts: Amounts,
    /// The marks "backup pending" this session's locks made, and the files they are in: hashes
    /// alone, carried by their entry.
    #[lock(public)]
    pub(crate) pending_marks: crate::pending::Marks,
    /// The vault being sealed alone for a new passphrase, until its seal ends: sealed, its Unlock
    /// opens for the one unlock with the new passphrase (F301).
    #[lock(public)]
    pub(crate) rekeying: Option<VaultId>,
    /// The press that waits for the stick to be pulled, under the app's Pull sheet.
    #[lock(session)]
    pub(crate) held_press: Option<crate::stick::Held>,
    /// The Tools tile pressed with no vault open: it opens once a vault is (`main`'s tile that
    /// leads into making or unlocking a vault and comes back).
    #[lock(public)]
    pub(crate) tile: Option<faraday_kernel::Tool>,
}

/// A copy held at **Open this copy?**: the vault as it joins the open ones on **Open**, what was
/// remembered of it before the unlock (put back on **Keep locked**), and the key file it opened
/// with, which leaves Files only once it is open.
pub(crate) struct HeldCopy {
    pub(crate) vault: OpenVault,
    pub(crate) prior: Option<crate::Summary>,
    pub(crate) key_file: Option<faraday_kernel::FileId>,
}

impl State {
    pub(crate) fn start(carried: &mut Carried, cx: &Ctx<'_>) -> State {
        State {
            held_press: None,
            tile: None,
            alone: false,
            list: <faraday_vault_list::VaultList as Feature>::start(carried, cx).0,
            marks: faraday_vault_list::Marks::default(),
            unlock: <faraday_vault_unlock::VaultUnlock as Feature>::start(carried, cx).0,
            contents: <faraday_vault_contents::VaultContents as Feature>::start(carried, cx).0,
            seal: <faraday_vault_seal::VaultSeal as Feature>::start(carried, cx).0,
            totp: <faraday_totp::Totp as Feature>::start(carried, cx).0,
            gpg: <faraday_gpg::Gpg as Feature>::start(carried, cx).0,
            // The roller is Faraday Demo's, in Practice (`main`'s `set_roller_offered`).
            dice: faraday_randomness::State::new(faraday_randomness::Offers {
                pointer_keys: false,
                roller: cx.view.mode.online,
            }),
            open: Open::default(),
            told: crate::room::Told::default(),
            summaries: carried
                .take::<Summaries>(crate::summaries::SUMMARIES)
                .unwrap_or_default(),
            on_stick: crate::on_stick::OnSticks::start(carried),
            file_shas: crate::files_kept::FileShas::default(),
            files_kept: Vec::new(),
            gates: Gates::default(),
            unlock_back: false,
            key_page: None,
            setup: crate::setup::Carried::default(),
            import_ask: None,
            import_offers: None,
            import_live: faraday_kernel::Waiting::default(),
            flow_unlock: None,
            flow_create: None,
            flow_live: faraday_kernel::Waiting::default(),
            scan: faraday_kernel::Waiting::default(),
            scan_by: None,
            nonces: Nonces::default(),
            amounts: crate::signed::start(carried, cx.view.settings.seal_amounts),
            pending_marks: crate::pending::Marks::start(carried),
            rekeying: None,
        }
    }
}

/// What the vault composite's own children read of it while it updates: the runtime lends a
/// composite's own update the empty readers (it holds the state `&mut`), so its children read the
/// open vaults through this, from the same fields.
pub(crate) struct Reader<'a> {
    pub(crate) open: &'a Open,
    pub(crate) current: Option<VaultId>,
    pub(crate) nonces: &'a Nonces,
    pub(crate) amounts: &'a Amounts,
}

impl vaults::Read for Reader<'_> {
    fn open(&self) -> &OpenVaults {
        &self.open.store
    }

    fn current(&self) -> Option<VaultId> {
        self.current
    }

    fn edits(&self) -> Edits {
        Edits::NONE
    }

    fn lock_blocks(&self) -> &[LockBlock] {
        &self.open.blocks
    }

    fn seal_answers(&self) -> usize {
        self.open.answers
    }

    fn kept_in(&self) -> &[KeptIn] {
        &self.open.kept_in
    }

    fn kept_on_stick(&self) -> &[KeptIn] {
        &self.open.kept_on_stick
    }

    fn kept_plan(&self, wallet: faraday_kernel::WalletId) -> Option<&vaults::KeptPlan> {
        self.open
            .kept_plans
            .iter()
            .find(|(w, _)| *w == wallet)
            .map(|(_, plan)| plan)
    }

    fn vault_keys(&self) -> &[VaultKeys] {
        &self.open.keys
    }

    fn contents_of(&self, vault: VaultId) -> Option<&vaults::VaultHolds> {
        self.open.contents_of(vault)
    }

    fn unsealed(&self) -> &[Text] {
        &self.open.unsealed
    }

    fn open_names(&self) -> &[Text] {
        &self.open.names
    }

    fn name_of(&self, vault: VaultId) -> Option<&Text> {
        self.open.name_of(vault)
    }

    fn source_of(&self, vault: VaultId) -> Option<faraday_kernel::FileId> {
        self.open.source_of(vault)
    }

    fn open_sources(&self) -> &[faraday_kernel::FileId] {
        &self.open.sources
    }

    fn standings(&self) -> &[vaults::Standing] {
        &self.open.standings
    }

    fn key_file_pending(&self, file: faraday_kernel::FileId) -> bool {
        self.open.key_file_pending(file)
    }

    fn file_is(&self, file: faraday_kernel::FileId) -> vaults::FileIs {
        self.open.file_is(file)
    }

    fn open_at(&self, file: faraday_kernel::FileId) -> Option<usize> {
        self.open.place_of(file)
    }

    fn same_vault(&self, a: faraday_kernel::FileId, b: faraday_kernel::FileId) -> bool {
        self.open.same_vault(a, b)
    }

    fn opened_from(&self, file: faraday_kernel::FileId) -> Option<VaultId> {
        self.open.opened_from(file).map(|o| o.id)
    }

    fn lends_wallet(&self, file: faraday_kernel::FileId) -> bool {
        self.open.lends(file)
    }

    fn nonces(&self) -> Nonces {
        self.nonces.clone()
    }

    fn amounts(&self) -> Amounts {
        self.amounts.clone()
    }
}

impl vaults::Read for State {
    fn open(&self) -> &OpenVaults {
        &self.open.store
    }

    fn last_seal(&self) -> vaults::LastSeal {
        let last = self.seal.last();
        vaults::LastSeal {
            lost: last.0.iter().any(|o| {
                matches!(
                    o.how,
                    faraday_vault_seal::How::Lost(
                        faraday_vault_seal::Why::Full(_)
                            | faraday_vault_seal::Why::CannotWrite
                            | faraday_vault_seal::Why::Memory(_)
                            | faraday_vault_seal::Why::Failed
                    )
                )
            }),
            no_seed: last.0.iter().any(|o| {
                matches!(
                    o.how,
                    faraday_vault_seal::How::Lost(faraday_vault_seal::Why::NoSeed)
                )
            }),
            step_dropped: last.0.iter().any(|o| {
                matches!(
                    o.how,
                    faraday_vault_seal::How::Sealed {
                        step_dropped: true,
                        ..
                    }
                )
            }),
        }
    }

    fn sealed_at_lock(&self) -> Vec<vaults::SealedCopy> {
        crate::sealed::sealed_at_lock(self)
    }

    fn sealed_now(&self, id: VaultId) -> Option<vaults::SealedCopy> {
        crate::sealed::sealed_now(self, id)
    }

    fn current(&self) -> Option<VaultId> {
        self.contents.current()
    }

    fn edits(&self) -> Edits {
        Edits::NONE
    }

    fn lock_blocks(&self) -> &[LockBlock] {
        &self.open.blocks
    }

    fn seal_answers(&self) -> usize {
        self.open.answers
    }

    fn kept_in(&self) -> &[KeptIn] {
        &self.open.kept_in
    }

    fn kept_on_stick(&self) -> &[KeptIn] {
        &self.open.kept_on_stick
    }

    fn saves(&self, key: faraday_kernel::KeyId) -> bool {
        self.marks.saves().any(|(id, _)| id == key)
    }

    fn kept_plan(&self, wallet: faraday_kernel::WalletId) -> Option<&vaults::KeptPlan> {
        self.open
            .kept_plans
            .iter()
            .find(|(w, _)| *w == wallet)
            .map(|(_, plan)| plan)
    }

    fn vault_keys(&self) -> &[VaultKeys] {
        &self.open.keys
    }

    fn contents_of(&self, vault: VaultId) -> Option<&vaults::VaultHolds> {
        self.open.contents_of(vault)
    }

    fn remembered(&self) -> Vec<vaults::Remembered<'_>> {
        let open = |id: &[u8; 32]| self.open.each.iter().any(|o| o.vault_id == *id);
        let all = self.summaries.all().iter().filter(|s| !open(&s.id));
        all.map(|s| vaults::Remembered {
            name: &s.name,
            copies: &s.copies,
            contents: &s.contents,
            contents_file: s.contents_file,
        })
        .collect()
    }

    fn unsealed(&self) -> &[Text] {
        &self.open.unsealed
    }

    fn open_names(&self) -> &[Text] {
        &self.open.names
    }

    fn name_of(&self, vault: VaultId) -> Option<&Text> {
        self.open.name_of(vault)
    }

    fn source_of(&self, vault: VaultId) -> Option<faraday_kernel::FileId> {
        self.open.source_of(vault)
    }

    fn open_sources(&self) -> &[faraday_kernel::FileId] {
        &self.open.sources
    }

    fn standings(&self) -> &[vaults::Standing] {
        &self.open.standings
    }

    fn files_kept(&self) -> &[vaults::FileKept] {
        &self.files_kept
    }

    fn key_file_pending(&self, file: faraday_kernel::FileId) -> bool {
        self.open.key_file_pending(file)
    }

    fn file_on_stick(&self, file: faraday_kernel::FileId) -> Option<&Text> {
        self.on_stick.label(&self.file_shas.of(file)?)
    }

    fn file_sha(&self, file: faraday_kernel::FileId) -> Option<[u8; 32]> {
        self.file_shas.of(file)
    }

    fn key_files_used(&self) -> &[Text] {
        self.unlock.key_files_used()
    }

    fn file_is(&self, file: faraday_kernel::FileId) -> vaults::FileIs {
        self.open.file_is(file)
    }

    fn open_at(&self, file: faraday_kernel::FileId) -> Option<usize> {
        self.open.place_of(file)
    }

    fn same_vault(&self, a: faraday_kernel::FileId, b: faraday_kernel::FileId) -> bool {
        self.open.same_vault(a, b)
    }

    fn opened_from(&self, file: faraday_kernel::FileId) -> Option<VaultId> {
        self.open.opened_from(file).map(|o| o.id)
    }

    fn lends_wallet(&self, file: faraday_kernel::FileId) -> bool {
        self.open.lends(file)
    }

    fn made_or_unlocked(&self, sha: &[u8; 32]) -> bool {
        let open = self.open.each();
        self.summaries
            .all()
            .iter()
            .any(|s| s.copies.contains(sha) && open.iter().any(|o| o.vault_id == s.id))
    }

    fn vault_copies(&self, sha: &[u8; 32]) -> Vec<[u8; 32]> {
        self.summaries.copies_of(sha)
    }

    fn vault_of_copy(&self, sha: &[u8; 32]) -> Option<([u8; 32], Text)> {
        self.summaries
            .all()
            .iter()
            .find(|s| s.copies.contains(sha))
            .map(|s| {
                let name = if s.name.is_empty() { &s.file } else { &s.name };
                (s.id, name.clone())
            })
    }

    fn copy_lists(&self) -> Vec<Vec<[u8; 32]>> {
        self.summaries
            .all()
            .iter()
            .filter(|s| !s.copies.is_empty())
            .map(|s| s.copies.clone())
            .collect()
    }

    fn nonces(&self) -> Nonces {
        self.nonces.clone()
    }

    fn amounts(&self) -> Amounts {
        self.amounts.clone()
    }
}

/// The child of the vault composite that asked the device check to show a secret.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Asker {
    /// The vault's contents.
    Contents,
    /// The codes.
    Totp,
    /// The GPG keys.
    Gpg,
    /// The vault's contents, for its reveal part (Show SeedQR): answered with the kernel's
    /// `reveal::Answer`, which only a composite makes.
    ContentsPart,
}

/// The gates the vault composite put to the device check (06 §7). The contents page and the
/// codes screen each count their own gates from 1, so the composite asks with a gate of its own
/// and keeps whose it was: an answer is given to the one child that asked, by the composite's
/// gate, and an answer with no entry (a stale one, or one after a lock built the state again)
/// shows nothing.
#[derive(Default, Public)]
pub struct Gates {
    last: u32,
    /// (the composite's gate, the child, the child's gate), the oldest first.
    asked: Vec<(Gate, Asker, Gate)>,
}

/// The gates kept at most: a person presses one eye at a time.
const GATES_KEPT: usize = 16;

impl Gates {
    /// The gate to put to the device check for a child's `inner`; none when the count ran out,
    /// so nothing is asked and nothing is shown.
    #[expect(
        clippy::disallowed_methods,
        reason = "the vault owner makes the gates of its own space (06 §7)"
    )]
    pub(crate) fn ask(&mut self, who: Asker, inner: Gate) -> Option<Gate> {
        let last = self.last.checked_add(1)?;
        let outer = Gate::of_vaults(last)?;
        // A code's ask stays a code's, so the device check hides the rest before it answers.
        let outer = if inner.is_code() {
            outer.coded()
        } else {
            outer
        };
        self.last = last;
        if self.asked.len() == GATES_KEPT {
            self.asked.remove(0);
        }
        self.asked.push((outer, who, inner));
        Some(outer)
    }

    /// The child and the gate it asked with, for a composite gate answered; each is answered once.
    pub(crate) fn answer(&mut self, outer: Gate) -> Option<(Asker, Gate)> {
        let at = self.asked.iter().position(|(g, _, _)| *g == outer)?;
        let (_, who, inner) = self.asked.remove(at);
        Some((who, inner))
    }
}
