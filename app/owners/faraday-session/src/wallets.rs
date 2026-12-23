//! The wallets the session holds, and the rules a wallet is added under (`main`'s `wallet.rs`,
//! `Session::add_checked` and what it calls). A wallet is public data: a policy, a name, where it
//! came from. The keys it names are the key store's.

use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::policy::{KeyPath, WalletPolicy};
use faraday_crypto::work::Compute;
use faraday_intake::wallet::{policy_network, wallet_name};
use faraday_kernel::session::{AddRefusal, Confirm, WalletSource, WalletView};
use faraday_kernel::{AtLock, Carried, CarryName, CarryValue, Holds, Public, WalletId};
use faraday_keys::{Keys, Refusal};
use faraday_secrets::{SecretKind, TextCheck, check};
use faraday_text::Text;

use crate::store::Store;

/// What the session keeps of a wallet beside what it shows: its descriptor as the same wallet
/// compares equal in, and the keys that were loaded and the keys held for their backup when it
/// was last checked against them (`main`'s `Wallet::checked` and `waited`).
struct Meta {
    same: Text,
    seen: Vec<Fingerprint>,
    waited: Vec<Fingerprint>,
}

/// The wallets held, the wallets waiting to be confirmed and the descriptors the person
/// confirmed in this build of the scope (`main`'s `wallets`, `wallet_asked` and
/// `wallet_confirmed`).
#[derive(Default)]
pub(crate) struct Wallets {
    views: Vec<WalletView>,
    meta: Vec<Meta>,
    next: u32,
    /// The wallets that wait for their sheet (F254, F132), by descriptor, in the order found:
    /// what `add` held back. The sheet's content went back to the asker with `Unconfirmed`.
    asked: Vec<Text>,
    confirmed: Vec<Text>,
    /// The wallets whose check passed since power-on, held or not: one that comes in again reads
    /// checked (`main`'s `checked_wallets`).
    checked: Vec<faraday_bip::policy::WalletId>,
}

/// The wallets checked, by the hash of the whole descriptor, in hex: never the descriptor, whose
/// keys a lock lets go. Not carried where the mode changes, as `main` kept nothing there.
#[derive(Public, CarryValue)]
struct Checked(Vec<Text>);

pub(crate) const CHECKED: CarryName = CarryName::new("session.checked-wallets", false, false);

/// What an `add` did to the wallets held.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Came {
    /// A wallet not held before.
    New,
    /// A silent payments wallet already held, raised to a higher count of labels.
    Raised,
    /// A wallet already held, unchanged.
    Same,
}

impl Came {
    /// Whether the session's wallets changed.
    pub(crate) fn changed(self) -> bool {
        self != Came::Same
    }
}

impl Wallets {
    /// What a lock leaves the next scope: which wallets were checked.
    pub(crate) fn carry(&self, into: &mut Carried) {
        if !self.checked.is_empty() {
            let ids = self.checked.iter().map(|id| id.to_hex()).collect();
            into.put(CHECKED, &Checked(ids));
        }
    }

    /// The wallets the last scope left as checked. An id that is none is dropped: its wallet is
    /// only checked once more.
    pub(crate) fn restore(&mut self, carried: &mut Carried) {
        if let Some(Checked(ids)) = carried.take(CHECKED) {
            self.checked = ids
                .iter()
                .filter_map(|id| faraday_bip::policy::WalletId::from_hex(id))
                .collect();
        }
    }

    pub(crate) fn views(&self) -> &[WalletView] {
        &self.views
    }

    pub(crate) fn view(&self, id: WalletId) -> Option<&WalletView> {
        self.views.iter().find(|w| w.id == id)
    }

    fn place(&self, id: WalletId) -> Option<usize> {
        self.views.iter().position(|w| w.id == id)
    }

    /// How many wallets wait for their sheet.
    #[cfg(test)]
    pub(crate) fn asked(&self) -> usize {
        self.asked.len()
    }

    /// Costs what `refused_before_sheet`, the dedupe and a derivation per key cost. Adds the
    /// wallet of `policy` under `name`, or says why not: refused before any sheet, held back for
    /// its sheet (`confirm`, F254) or taken from another network kind (`main`'s `add_checked`).
    #[expect(
        clippy::result_large_err,
        reason = "the answer is the kernel's `AddRefusal`, moved once to the asker"
    )]
    pub(crate) fn add(
        &mut self,
        c: &Compute,
        store: &Store,
        add: (WalletPolicy, Option<Text>, WalletSource),
        confirm: bool,
    ) -> Result<(WalletId, Came), AddRefusal> {
        let (policy, name, source) = add;
        let keys = store.keys();
        if let Some(refusal) = refused_before_sheet(c, store, &policy, true) {
            return Err(AddRefusal::Refused(refusal));
        }
        let same = same_wallet(&policy);
        if let Some(i) = self.meta.iter().position(|m| m.same == same) {
            // How many labels were handed out is no part of which wallet a silent payments
            // record is: the one held takes a higher count, never a lower.
            let mut came = Came::Same;
            if let Some(held) = self.views[i].policy.silent()
                && let Some(new) = policy.silent()
                && new.labels > held.labels
            {
                let mut record = held.clone();
                record.labels = new.labels;
                self.views[i].policy = WalletPolicy::of_silent(record);
                came = Came::Raised;
            }
            return Ok((self.views[i].id, came));
        }
        if confirm && self.held_for_sheet(keys, &policy, &same) {
            // The sheet shows the name the wallet will be held under, or none.
            let name = Some(named(c, name.as_ref())).filter(|n| !n.is_empty());
            let asked = Confirm {
                policy,
                name,
                source,
            };
            if !self.asked.contains(&same) {
                self.asked.push(same);
            }
            return Err(AddRefusal::Unconfirmed(asked));
        }
        let network = policy_network(&policy, keys.network());
        follow(keys, network).map_err(AddRefusal::Refused)?;
        let wallet = policy.id();
        let id = WalletId::minted(self.next);
        self.next = self.next.saturating_add(1);
        self.meta.push(Meta {
            same,
            seen: keys.all().map(|k| k.fingerprint).collect(),
            waited: store.held_fingerprints(),
        });
        self.views.push(WalletView {
            id,
            name: named(c, name.as_ref()),
            policy,
            source,
            checked: self.checked.contains(&wallet),
            network: network.unwrap_or_else(|| keys.network()),
            ticks: Vec::new(),
        });
        Ok((id, Came::New))
    }

    /// Costs what `add` costs. The person confirmed the sheet of `confirm`: it must be one the
    /// session held back, and it is checked again before it comes in (F254).
    pub(crate) fn confirm(
        &mut self,
        c: &Compute,
        store: &Store,
        confirm: Confirm,
    ) -> Result<(WalletId, Came), Refusal> {
        let same = same_wallet(&confirm.policy);
        let Some(at) = self.asked.iter().position(|a| *a == same) else {
            // Nothing asked for it: a wallet of several keys comes in only through the sheet
            // that was shown.
            return Err(Refusal::Unconfirmed);
        };
        self.asked.remove(at);
        if let Some(refusal) = refused_before_sheet(c, store, &confirm.policy, true) {
            return Err(refusal);
        }
        self.confirmed.push(same);
        let Confirm {
            policy,
            name,
            source,
        } = confirm;
        match self.add(c, store, (policy, name, source), false) {
            Ok(added) => Ok(added),
            Err(AddRefusal::Refused(refusal)) => Err(refusal),
            Err(AddRefusal::Unconfirmed(_)) => Err(Refusal::Unconfirmed),
        }
    }

    /// A wallet of several keys of which one is no loaded key's own, or one a key not of its own
    /// spends alone, waits for its sheet, unless the session holds it or the person confirmed it
    /// (`main`'s `held_for_sheet`).
    fn held_for_sheet(&self, keys: &Keys, policy: &WalletPolicy, same: &Text) -> bool {
        let outside = policy.keys().len() > 1 && !all_keys_loaded(keys, policy);
        let other = matches!(policy.key_path(), Some(KeyPath::Other(_)));
        (outside || other) && !self.confirmed.iter().any(|d| d == same)
    }

    pub(crate) fn remove(&mut self, id: WalletId) -> bool {
        let Some(at) = self.place(id) else {
            return false;
        };
        self.views.remove(at);
        self.meta.remove(at);
        true
    }

    pub(crate) fn rename(&mut self, c: &Compute, id: WalletId, name: &Text) -> bool {
        let Some(at) = self.place(id) else {
            return false;
        };
        self.views[at].name = named(c, Some(name));
        true
    }

    /// The person's ticks of wallet `id`'s keys, one per key: ticks of another count change
    /// nothing.
    pub(crate) fn tick_keys(&mut self, id: WalletId, ticks: Vec<bool>) {
        if let Some(at) = self.place(id)
            && ticks.len() == self.views[at].policy.keys().len()
        {
            self.views[at].ticks = ticks;
        }
    }

    pub(crate) fn mark_checked(&mut self, id: WalletId) -> bool {
        let Some(at) = self.place(id) else {
            return false;
        };
        self.views[at].checked = true;
        let wallet = self.views[at].policy.id();
        if !self.checked.contains(&wallet) {
            self.checked.push(wallet);
        }
        true
    }

    /// Costs a key derivation per wallet key under a fingerprint loaded, or that began to be held,
    /// since the wallet was checked, and two per loaded key for a silent payments record. Takes
    /// out every wallet whose key under such a fingerprint is not what that key gives at its path
    /// (a wallet added before its key), or that is under no loaded fingerprint and is a key that
    /// began to be held for its backup since; returns those gone (`main`'s `drop_forged`). Per
    /// event (a key came, a key is held), never per frame.
    pub(crate) fn drop_forged(&mut self, c: &Compute, store: &Store) -> Vec<WalletId> {
        let keys = store.keys();
        let now: Vec<Fingerprint> = keys.all().map(|k| k.fingerprint).collect();
        let waiting = store.held_fingerprints();
        let mut gone = Vec::new();
        let mut i = 0;
        while i < self.views.len() {
            if self.meta[i].seen == now && self.meta[i].waited == waiting {
                i += 1;
                continue;
            }
            let new = now.iter().any(|f| !self.meta[i].seen.contains(f));
            let silent = self.views[i]
                .policy
                .silent()
                .filter(|_| new)
                .and_then(|w| other_key_gives(c, keys, w).map(|k| (k, w)))
                .map(|(k, w)| Refusal::SilentOtherKey {
                    key: faraday_organisms::fp_text(k.0),
                    record: faraday_organisms::fp_text(w.fingerprint.0),
                });
            let forged = silent.or_else(|| forged_key(c, store, &self.views[i].policy, true));
            if forged.is_some() {
                gone.push(self.views[i].id);
                self.views.remove(i);
                self.meta.remove(i);
            } else {
                self.meta[i].seen.clone_from(&now);
                self.meta[i].waited.clone_from(&waiting);
                i += 1;
            }
        }
        gone
    }
}

impl AtLock for Wallets {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: false,
            session: !self.views.is_empty() || !self.asked.is_empty(),
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    fn hide(&mut self) {}

    /// The wallets, the sheets that wait and the descriptors confirmed all go; the handle counter
    /// stays, so a handle is never reused.
    fn at_lock(&mut self) {
        self.views.clear();
        self.meta.clear();
        self.asked.clear();
        self.confirmed.clear();
        self.checked.clear();
    }
}

/// The name a wallet is held under: one line, cut at the most a name keeps, and none (the default
/// name, which `present` words) for a name that reads as a secret (`main`'s `safe_name`). Costs
/// the text check of `faraday-secrets` on the name as given and on its one-line form, before the
/// cut: a phrase cut to 64 bytes is no longer a phrase to the parser, and its words would stay as
/// the name. A name under 26 bytes is no key or seed (the shortest is 12 words); a compact
/// SeedQR's size is the size of a plain name and is not refused.
fn named(c: &Compute, name: Option<&Text>) -> Text {
    let Some(name) = name else {
        return Text::new();
    };
    let raw = name.as_str();
    let line = faraday_intake::wallet::one_line(raw);
    for (i, text) in [raw, &*line].into_iter().enumerate() {
        if text.trim().len() >= 26 && (i == 0 || text != raw) {
            match check(c, text) {
                TextCheck::Secret(SecretKind::CompactSeedQr) => {}
                TextCheck::Secret(_) | TextCheck::Inside(_) | TextCheck::TooLong => {
                    return Text::new();
                }
                _ => {}
            }
        }
    }
    Text::of(&wallet_name(&line))
}

/// A wallet or a PSBT of another network kind is refused: the network is the mode's, fixed for a
/// build of the scope (`main`'s `follow`, which moved an empty session).
pub(crate) fn follow(keys: &Keys, network: Option<Network>) -> Result<(), Refusal> {
    match network {
        Some(n) if n.kind() != keys.network().kind() => Err(Refusal::Network {
            offered: n,
            loaded: keys.network(),
        }),
        _ => Ok(()),
    }
}

/// `Follow`'s answer (03 §7.4): `Same` for a network of the session's kind; `Moves` where the
/// session is empty, is not Practice and its product offers that network's mode; else the
/// refusal naming both networks.
pub(crate) fn followed(
    state: &crate::State,
    mode: &faraday_kernel::Mode,
    started: faraday_kernel::Started,
    others_ask: bool,
    network: Network,
) -> Result<faraday_kernel::session::Followed, Refusal> {
    use faraday_kernel::session::Followed;
    if state.moving() {
        return Err(Refusal::Moving);
    }
    match follow(state.store.keys(), Some(network)) {
        Ok(()) => Ok(Followed::Same),
        Err(refused) => {
            // A build that began as a move moves no further: the root has not read the mode moved to.
            if started != faraday_kernel::Started::Moved
                && !others_ask
                && state.empty()
                && !mode.practice
                && mode.offered.of_network(network).is_some()
            {
                Ok(Followed::Moves(network))
            } else {
                Err(refused)
            }
        }
    }
}

/// Whether every key of `policy` has a fingerprint and an origin path and the fingerprint is a
/// loaded key's: nothing in the wallet came in from outside (`main`'s `all_keys_loaded`).
fn all_keys_loaded(keys: &Keys, policy: &WalletPolicy) -> bool {
    policy.keys().iter().all(|k| {
        k.path().is_some()
            && k.fingerprint()
                .is_some_and(|fp| keys.position(fp).is_some())
    })
}

/// Costs `forged_key`'s derivations and the silent record's. Why `policy` is refused before any
/// sheet asks about it (`main`'s `refused_before_sheet`). `see_waiting` as in `forged_key`.
pub(crate) fn refused_before_sheet(
    c: &Compute,
    store: &Store,
    policy: &WalletPolicy,
    see_waiting: bool,
) -> Option<Refusal> {
    if let Some(w) = policy.silent()
        && let Some(refusal) = silent_refusal(c, store.keys(), w)
    {
        return Some(refusal);
    }
    if musig_one_seed(policy) {
        return Some(Refusal::MuSigOneSeed);
    }
    forged_key(c, store, policy, see_waiting)
}

/// Costs a key derivation per key of `policy` under a loaded fingerprint, and one per key held
/// for its backup for each key under an unloaded fingerprint (none when `see_waiting` is false).
/// The refusal for a key under a loaded fingerprint that is not what that key gives at the key's
/// origin path (`NotYourKey`), or under no loaded fingerprint and what a key held for its backup
/// gives there (`NotBackedUp`). Only the stated origin path is compared (`main`'s `forged_key`).
fn forged_key(
    c: &Compute,
    store: &Store,
    policy: &WalletPolicy,
    see_waiting: bool,
) -> Option<Refusal> {
    let keys = store.keys();
    let waiting = store.held_fingerprints();
    let same = |x: faraday_bip::bitcoin::bip32::Xpub, key: &faraday_bip::policy::PolicyKey| {
        x.public_key == key.xpub().public_key && x.chain_code == key.xpub().chain_code
    };
    for key in policy.keys() {
        let (Some(fp), Some(path)) = (key.fingerprint(), key.path()) else {
            continue;
        };
        let Some(i) = keys.position(fp) else {
            // Another fingerprint over the extended public key of a key held for its backup:
            // the hold finds a key by fingerprint, so the wallet is refused.
            if see_waiting
                && keys.all().enumerate().any(|(j, k)| {
                    waiting.contains(&k.fingerprint)
                        && keys.xpub_at(c, j, path).is_some_and(|x| same(x, key))
                })
            {
                return Some(Refusal::NotBackedUp(faraday_organisms::fp_text(fp.0)));
            }
            continue;
        };
        if !keys.xpub_at(c, i, path).is_some_and(|x| same(x, key)) {
            return Some(Refusal::NotYourKey(faraday_organisms::fp_text(fp.0)));
        }
    }
    None
}

/// Costs two key derivations per loaded key with the record's fingerprint; where none matches and
/// none differs, two per loaded key of another fingerprint, four at an account other than 0. Why
/// silent payments record `w`, which a loaded key contradicts, is refused: the loaded key under
/// another fingerprint that gives its points, else the key with its own fingerprint (`main`'s
/// `check_record` and `silent_refusal`). `None` where a loaded key gives both points, or none
/// contradicts it.
fn silent_refusal(
    c: &Compute,
    keys: &Keys,
    w: &faraday_bip::silent_wallet::SilentWallet,
) -> Option<Refusal> {
    let mut differs = false;
    let mut own = false;
    for place in 0..keys.len() {
        let Some(info) = keys.info(place) else {
            continue;
        };
        if info.fingerprint != w.fingerprint {
            continue;
        }
        own = true;
        let Some(r) = keys.silent_receiver(c, place, w.account) else {
            continue;
        };
        if r.scan_public_key() == w.scan && r.spend_public_key() == w.spend {
            return None;
        }
        differs = true;
    }
    let other = other_key_gives(c, keys, w);
    if !own {
        differs = other.is_some();
    }
    if !differs {
        return None;
    }
    Some(match other {
        Some(k) => Refusal::SilentOtherKey {
            key: faraday_organisms::fp_text(k.0),
            record: faraday_organisms::fp_text(w.fingerprint.0),
        },
        None => Refusal::SilentDiffers(faraday_organisms::fp_text(w.fingerprint.0)),
    })
}

/// Costs two key derivations per loaded key (four at an account other than 0). The fingerprint of
/// the first loaded key that gives both of the record's points, at its account or at account 0,
/// while the record states a fingerprint of its own that no loaded key has.
fn other_key_gives(
    c: &Compute,
    keys: &Keys,
    w: &faraday_bip::silent_wallet::SilentWallet,
) -> Option<Fingerprint> {
    if keys.all().any(|k| k.fingerprint == w.fingerprint) {
        return None;
    }
    let gives = |place: usize, account: u32| {
        keys.silent_receiver(c, place, account)
            .is_some_and(|r| r.scan_public_key() == w.scan && r.spend_public_key() == w.spend)
    };
    (0..keys.len())
        .find(|&place| gives(place, w.account) || (w.account != 0 && gives(place, 0)))
        .and_then(|place| keys.info(place).map(|k| k.fingerprint))
}

/// Whether `policy` is a MuSig2 wallet two of whose keys share a master fingerprint: refused
/// wherever a wallet is added (`main`'s `musig_one_seed`).
fn musig_one_seed(policy: &WalletPolicy) -> bool {
    policy.musig_one_seed()
}

/// A wallet's descriptor, the form the same wallet read from a descriptor, a wallet file or a
/// multisig config compares equal in: every hardened step written `h`, and the keys of a
/// `sortedmulti` or a `sortedmulti_a` in text order (`main`'s `same_wallet`, F66).
pub(crate) fn same_wallet(policy: &WalletPolicy) -> Text {
    policy.same_text()
}
