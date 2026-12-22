//! Loading what a vault keeps into the session: the Load sheet an unlock offers (F62), a key
//! record's or wallet record's own Load, and the load with a passphrase typed now. `main`'s
//! `vault/load.rs`, `load_job.rs` and `load_screen.rs`.
//!
//! The words of a key never leave `faraday-keys` (F70): the keys are stretched in a job over the
//! open vault (`OpenVaults::load_job`, `passphrase_job`) and move whole into the session as
//! `AddLoaded`; the wallets then come in as `AddKept` (F254's named way, every refusal before the
//! sheet standing). What the sheet shows is worked out once, when it opens (a fingerprint and a
//! wallet parse each cost work), and the draw only compares it with what the session holds.

use std::collections::{BTreeMap, BTreeSet};

use faraday_bip::keys::{Fingerprint, ScriptType};
use faraday_bip::policy::{Template, Wrapper};
use faraday_crypto::work::Compute;
use faraday_kernel::{View, WalletId};
use faraday_keys::vault::{OpenVaults, RecordView, VaultId, key_identity};
use faraday_strings::{Strings, fill};
use faraday_text::Text;
use faraday_vault::records::{field, kind};

/// The sheet a vault's unlock offers, while it is up: what it shows, worked out once, and what
/// is ticked. Nothing here is a secret; a lock leaves none of it.
pub(crate) struct Load {
    pub(crate) vault: VaultId,
    /// The vault's version when the sheet was worked out: every record it names is a place in it.
    pub(crate) version: u64,
    /// The vault's name, as its tab reads.
    pub(crate) name: Text,
    pub(crate) wallets: Vec<WalletCard>,
    /// A wallet record has no card: a MuSig2 wallet two of whose keys are one seed's.
    pub(crate) left_out: bool,
    pub(crate) keys: Vec<KeyCard>,
    /// The wallet records and Keys-card key records ticked.
    pub(crate) ticked: BTreeSet<usize>,
    /// The passphrase chosen for a key record that has several kept for it: its place, and which
    /// of them (from 0). Absent: the first.
    pub(crate) choice: BTreeMap<usize, usize>,
}

/// A wallet record, read once.
pub(crate) struct WalletCard {
    pub(crate) record: usize,
    pub(crate) name: Text,
    /// "2 of 3 · native SegWit".
    pub(crate) shape: Text,
    /// `WalletPolicy::same_text`: what tells it from another wallet, and the session's own copy.
    pub(crate) same: Text,
    /// The fingerprint each of its keys names; none for a key with no origin.
    pub(crate) fps: Vec<Option<Fingerprint>>,
    /// The record loads at unlock.
    pub(crate) loads: bool,
}

/// A key record, read once: its fingerprint and what is kept for it.
pub(crate) struct KeyCard {
    pub(crate) record: usize,
    pub(crate) fp: Option<Fingerprint>,
    pub(crate) label: Text,
    /// Where several passphrases are kept alone for it: how each reads. Empty with none or one.
    pub(crate) passphrases: Vec<Text>,
    pub(crate) loads: bool,
}

/// The sheet of seeds kept with no passphrase, opened from a wallet short of a key (F62): what
/// it lists, worked out once when it opens, and the one whose passphrase is being typed.
pub(crate) struct PassSeeds {
    pub(crate) wallet_name: Text,
    /// The wallet's policy: the key a passphrase gives must be one of its keys, all of it.
    pub(crate) policy: faraday_bip::policy::WalletPolicy,
    /// The fingerprints of the wallet's keys the session lacks, when it asked.
    pub(crate) missing: Vec<Fingerprint>,
    pub(crate) seeds: Vec<PassSeed>,
    /// The seed picked, an index of `seeds`.
    pub(crate) picked: Option<usize>,
}

/// A seed an open vault keeps without a passphrase.
pub(crate) struct PassSeed {
    pub(crate) vault: VaultId,
    pub(crate) record: usize,
    /// The vault's version when the seeds were listed: `record` is a place in it.
    pub(crate) version: u64,
    pub(crate) vault_name: Text,
    pub(crate) line: Text,
}

/// What a load is for, kept beside its job and handed back with the answer: the vault as it was,
/// and the wallets to add once the keys are in.
pub(crate) struct Run {
    /// Which load: an answer of another is stale.
    pub(crate) n: u32,
    pub(crate) vault: VaultId,
    pub(crate) version: u64,
    pub(crate) wallets: Vec<(faraday_bip::policy::WalletPolicy, Text)>,
    /// The sheet closes when it is done.
    pub(crate) sheet: bool,
    /// A wallet to open when it is in (a record's own Load, from its page).
    pub(crate) open: bool,
    /// The keys a passphrase load may add: any other key it gives is refused (`main`'s
    /// `pass_seed_try`). Empty: any.
    pub(crate) wanted: Vec<Fingerprint>,
    /// The wallet the key is for: another key of a wanted fingerprint is refused too.
    pub(crate) policy: Option<faraday_bip::policy::WalletPolicy>,
    /// The wallet's name, for the line a key that is not its own gets.
    pub(crate) wallet_name: Text,
    /// What came in so far.
    pub(crate) keys_in: usize,
    pub(crate) wallets_in: usize,
    /// Wallets asked of the session and not yet answered.
    pub(crate) waiting: usize,
    /// Why the first key was left out.
    pub(crate) refused: Option<crate::said::Why>,
    /// A wallet left out, and why.
    pub(crate) wallet_refused: Option<(Text, crate::said::Why)>,
    /// The fingerprint of the last key that came in.
    pub(crate) key_fp: Option<Fingerprint>,
    /// The load is of a seed of the sheet of seeds with no passphrase.
    pub(crate) from_seeds: bool,
    /// The wallet the load opened, by the session's handle.
    pub(crate) opened: Option<WalletId>,
}

/// The wallet's name as its record gives it.
fn wallet_name(r: RecordView<'_>, s: &Strings) -> Text {
    match r.public_text(field::WALLET_NAME) {
        Some(n) if !n.trim().is_empty() => Text::of(n),
        _ => Text::of(s.vaults_wallet),
    }
}

/// A wallet's shape as its card says it: "2 of 3 · native SegWit", "Single key · native SegWit".
fn shape(policy: &faraday_bip::policy::WalletPolicy, s: &Strings) -> Text {
    let script = |t: ScriptType| match t {
        ScriptType::Legacy => s.wallet_legacy,
        ScriptType::NestedSegwit => s.wallet_nested_segwit,
        ScriptType::NativeSegwit => s.wallet_native_segwit,
        ScriptType::Taproot => s.wallet_taproot,
    };
    let n = |k: usize| Text::num(k as u64);
    match (policy.template(), policy.quorum()) {
        (Template::Single { script: t }, _) => Text::fill(s.wallet_single_key, &[script(t)]),
        (Template::Multi { wrapper, .. }, Some((m, k))) => {
            let template = match wrapper {
                Wrapper::Sh => s.wallet_of_legacy_multisig,
                Wrapper::ShWsh => s.wallet_of_nested_segwit,
                Wrapper::Wsh => s.wallet_of_native_segwit,
            };
            Text::fill(template, &[&n(m), &n(k)])
        }
        _ => Text::fill(s.wallet_keys_miniscript, &[&n(policy.keys().len())]),
    }
}

/// How a passphrase kept alone for a key reads: "Passphrase for key {fp}", with the vault's name
/// where more than one is open.
fn passphrase_line(
    store: &OpenVaults,
    names: &[(VaultId, Text)],
    (vid, at): (VaultId, usize),
    fp: Fingerprint,
    s: &Strings,
) -> Text {
    let fp = store
        .records(vid)
        .get(at)
        .and_then(|r| r.public(field::PASSPHRASE_KEY))
        .and_then(|b| <[u8; 4]>::try_from(b).ok())
        .map_or(fp, Fingerprint);
    let said = Text::fill(
        s.vault_related_passphrase,
        &[&faraday_organisms::fp_text(fp.0)],
    );
    match names.iter().find(|n| n.0 == vid) {
        Some((_, name)) if names.len() > 1 => Text::fill(s.vault_related_in, &[&said, name]),
        _ => said,
    }
}

impl Load {
    /// Costs what `key_identity`, `read_wallet` and `passphrases_of_key` cost for each record.
    /// The sheet for `vault`, as the unlock leaves it: a card for each wallet, a key for each key
    /// record, everything that loads at unlock ticked. None when the vault holds no key and no
    /// wallet, or the session holds all of them already (`main`'s `load_sheet_offer`).
    pub(crate) fn open(
        c: &Compute,
        view: &View<'_>,
        vault: VaultId,
        names: &[(VaultId, Text)],
        found: &[(usize, Text, Option<usize>, [u8; 32])],
        s: &Strings,
    ) -> Option<Load> {
        let store = view.vaults.open();
        let records = store.records(vault);
        if !records
            .iter()
            .any(|(_, r)| matches!(r.kind(), kind::KEY | kind::WALLET))
        {
            return None;
        }
        let network = view.mode.network;
        let held = |fp: Fingerprint| view.session.keys().all().any(|k| k.fingerprint == fp);
        let any_passphrase = names
            .iter()
            .any(|(id, _)| store.records(*id).of(kind::PASSPHRASE).next().is_some());
        let mut keys = Vec::new();
        for (i, r) in records.of(kind::KEY) {
            // The fingerprint was worked out for the page, once for each version of the vault.
            let fp = found
                .iter()
                .find(|k| k.0 == i)
                .and_then(|k| parse_fp(k.1.as_str()))
                .or_else(|| key_identity(c, network, r).map(|(fp, _)| fp));
            let kept = match fp {
                Some(f) if any_passphrase && !held(f) => {
                    store.passphrases_of_key(c, view.session.keys(), vault, i)
                }
                _ => Vec::new(),
            };
            let passphrases = if kept.len() > 1 {
                kept.iter()
                    .map(|&at| {
                        passphrase_line(store, names, at, fp.unwrap_or(Fingerprint([0; 4])), s)
                    })
                    .collect()
            } else {
                Vec::new()
            };
            keys.push(KeyCard {
                record: i,
                fp,
                label: Text::of(r.public_text(field::KEY_LABEL).unwrap_or("")),
                passphrases,
                loads: r.loads_at_unlock(),
            });
        }
        let mut wallets = Vec::new();
        let mut left_out = false;
        for (i, r) in records.of(kind::WALLET) {
            let Some(text) = r.public_text(field::WALLET) else {
                continue;
            };
            let Ok(policy) = faraday_intake::wallet::read_wallet(c, text) else {
                continue;
            };
            // A MuSig2 wallet two of whose keys are one seed's can never load: no card.
            if policy.musig_one_seed() {
                left_out = true;
                continue;
            }
            wallets.push(WalletCard {
                record: i,
                name: wallet_name(r, s),
                shape: shape(&policy, s),
                same: policy.same_text(),
                fps: policy.keys().iter().map(|k| k.fingerprint()).collect(),
                loads: r.loads_at_unlock(),
            });
        }
        let ticked = wallets
            .iter()
            .filter(|w| w.loads)
            .map(|w| w.record)
            .chain(keys.iter().filter(|k| k.loads).map(|k| k.record))
            .collect();
        let mut load = Load {
            vault,
            version: store.version(vault),
            name: names
                .iter()
                .find(|n| n.0 == vault)
                .map(|n| n.1.clone())
                .unwrap_or_default(),
            wallets,
            left_out,
            keys,
            ticked,
            choice: BTreeMap::new(),
        };
        // A key on a wallet's card has no tick of its own: it loads with its card.
        let on_card: BTreeSet<usize> = load
            .view(view)
            .cards
            .iter()
            .flat_map(|c| c.seeds.iter().map(|s| s.record))
            .collect();
        load.ticked.retain(|r| !on_card.contains(r));
        // Everything it holds is in the session already: nothing to ask.
        load.view(view).tickable().then_some(load)
    }

    /// The records to load with nothing asked: the vault holds one wallet, set to load at unlock,
    /// and nothing else, and no seed of it has several passphrases to choose from. Empty where the
    /// sheet has something to ask (`main`'s `load_sheet_auto`).
    pub(crate) fn alone(&self, view: &View<'_>) -> BTreeSet<usize> {
        let shown = self.view(view);
        match shown.cards.as_slice() {
            [card]
                if !self.left_out
                    && shown.keys.is_empty()
                    && card.seeds.iter().all(|s| s.passphrases.len() < 2) =>
            {
                shown.to_load()
            }
            _ => BTreeSet::new(),
        }
    }

    /// What the sheet shows now, from what it was worked out for and what the session holds
    /// (cheap: compares only).
    pub(crate) fn view(&self, view: &View<'_>) -> LoadView {
        let session_keys = view.session.keys();
        let held_key = |fp: Option<Fingerprint>| {
            fp.is_some_and(|f| session_keys.all().any(|k| k.fingerprint == f))
        };
        let held_wallet = |same: &Text| {
            view.session
                .wallets()
                .iter()
                .any(|w| w.policy.same_text().as_str() == same.as_str())
        };
        let in_wallet =
            |fp: Option<Fingerprint>, w: &WalletCard| fp.is_some() && w.fps.contains(&fp);
        let seed = |k: &KeyCard, also: Vec<Text>| {
            let loaded = held_key(k.fp);
            let passphrases = if loaded {
                Vec::new()
            } else {
                k.passphrases.clone()
            };
            LoadSeed {
                record: k.record,
                line: match k.fp {
                    Some(f) => faraday_keys::key_line(f, k.label.as_str()),
                    None => k.label.clone(),
                },
                also,
                loaded,
                ticked: false,
                passphrase: self
                    .choice
                    .get(&k.record)
                    .copied()
                    .unwrap_or(0)
                    .min(passphrases.len().saturating_sub(1)),
                passphrases,
            }
        };
        let mut out = LoadView {
            key_total: self.keys.len(),
            ..LoadView::default()
        };
        for w in &self.wallets {
            let seeds: Vec<LoadSeed> = self
                .keys
                .iter()
                .filter(|k| in_wallet(k.fp, w))
                .map(|k| {
                    let also = self
                        .wallets
                        .iter()
                        .filter(|o| o.record != w.record && in_wallet(k.fp, o))
                        .map(|o| o.name.clone())
                        .collect();
                    seed(k, also)
                })
                .collect();
            let total = w.fps.len();
            let here = w
                .fps
                .iter()
                .filter(|f| f.is_some() && self.keys.iter().any(|k| &k.fp == *f))
                .count();
            let elsewhere = if total == 0 {
                None
            } else if here == 0 {
                Some(true)
            } else if here < total {
                Some(false)
            } else {
                None
            };
            let loaded = held_wallet(&w.same);
            let done = loaded && seeds.iter().all(|s| s.loaded);
            out.cards.push(LoadCard {
                record: w.record,
                name: w.name.clone(),
                shape: w.shape.clone(),
                watch_only: elsewhere == Some(true),
                elsewhere: (elsewhere == Some(false)).then(|| (total - here, total)),
                loaded,
                done,
                ticked: !done && self.ticked.contains(&w.record),
                seeds,
            });
        }
        for k in self
            .keys
            .iter()
            .filter(|k| !self.wallets.iter().any(|w| in_wallet(k.fp, w)))
        {
            let mut s = seed(k, Vec::new());
            s.ticked = !s.loaded && self.ticked.contains(&s.record);
            out.keys.push(s);
        }
        out
    }
}

/// A fingerprint written as eight hex digits.
pub(crate) fn parse_fp(text: &str) -> Option<Fingerprint> {
    // Exactly eight hex digits: `from_str_radix` alone takes a leading sign (main 32b90e7c5).
    if text.len() != 8 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut b = [0u8; 4];
    for (i, byte) in b.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(Fingerprint(b))
}

/// What the sheet shows.
#[derive(Default)]
pub(crate) struct LoadView {
    pub(crate) cards: Vec<LoadCard>,
    /// The Keys card: keys in no wallet of the vault.
    pub(crate) keys: Vec<LoadSeed>,
    /// Every key record of the vault, on a card or not.
    pub(crate) key_total: usize,
}

/// A wallet's card.
pub(crate) struct LoadCard {
    pub(crate) record: usize,
    pub(crate) name: Text,
    pub(crate) shape: Text,
    /// No seed of it is kept here.
    pub(crate) watch_only: bool,
    /// How many of its seeds are kept elsewhere, of how many.
    pub(crate) elsewhere: Option<(usize, usize)>,
    /// The session has the wallet.
    pub(crate) loaded: bool,
    /// The wallet and every seed on the card are loaded: no tick.
    pub(crate) done: bool,
    pub(crate) ticked: bool,
    pub(crate) seeds: Vec<LoadSeed>,
}

/// A seed of a wallet's card, or a key of the Keys card.
pub(crate) struct LoadSeed {
    pub(crate) record: usize,
    pub(crate) line: Text,
    /// The other wallets of the vault it is in, by name.
    pub(crate) also: Vec<Text>,
    pub(crate) loaded: bool,
    pub(crate) ticked: bool,
    /// Where several passphrases are kept for this key: how each reads.
    pub(crate) passphrases: Vec<Text>,
    /// Which of them loads.
    pub(crate) passphrase: usize,
}

impl LoadSeed {
    /// "also in Spending", "also in Spending and Taproot", "also in 3 other wallets".
    pub(crate) fn also_line(&self, s: &Strings) -> Option<Text> {
        match self.also.as_slice() {
            [] => None,
            [one] => Some(Text::fill(s.load_sheet_also_in_wallet, &[one])),
            [one, two] => Some(Text::fill(s.load_sheet_also_in_two, &[one, two])),
            more => Some(Text::of(&fill(
                s.load_sheet_also_in_n,
                &[&more.len().to_string()],
            ))),
        }
    }
}

impl LoadView {
    /// Something is ticked: Load ticked is enabled, and the line above the cards reads Unselect
    /// all.
    pub(crate) fn any_ticked(&self) -> bool {
        self.cards
            .iter()
            .any(|c| c.ticked || c.seeds.iter().any(|s| s.ticked))
            || self.keys.iter().any(|k| k.ticked)
    }

    /// Something can be ticked: not everything is loaded.
    pub(crate) fn tickable(&self) -> bool {
        self.cards.iter().any(|c| !c.done) || self.keys.iter().any(|k| !k.loaded)
    }

    /// The records a tick can name, each once.
    pub(crate) fn tickable_records(&self) -> Vec<usize> {
        self.cards
            .iter()
            .filter(|c| !c.done)
            .map(|c| c.record)
            .chain(self.keys.iter().filter(|k| !k.loaded).map(|k| k.record))
            .collect()
    }

    /// The records Load ticked loads: each ticked card's wallet and seeds, each ticked key, only
    /// what the session does not hold, each once.
    pub(crate) fn to_load(&self) -> BTreeSet<usize> {
        let mut set = BTreeSet::new();
        for c in self.cards.iter().filter(|c| c.ticked) {
            if !c.loaded {
                set.insert(c.record);
            }
            set.extend(c.seeds.iter().filter(|s| !s.loaded).map(|s| s.record));
        }
        set.extend(
            self.keys
                .iter()
                .filter(|k| k.ticked && !k.loaded)
                .map(|k| k.record),
        );
        set
    }

    /// The main button's label: "Load 2 wallets and 1 key"; "Load ticked" while nothing is
    /// ticked.
    pub(crate) fn label(&self, s: &Strings) -> Text {
        let set = self.to_load();
        if set.is_empty() {
            return Text::of(s.load_sheet_load_ticked);
        }
        let wallets = self.cards.iter().filter(|c| c.ticked && !c.loaded).count();
        let keys = set.len().saturating_sub(wallets);
        let n = |k: usize, one: &str, many: &str| {
            Text::formatted(format_args!("{k} {}", if k == 1 { one } else { many }))
        };
        let wallets = (wallets > 0).then(|| n(wallets, s.load_sheet_wallet, s.load_sheet_wallets));
        let keys = (keys > 0).then(|| n(keys, s.load_sheet_key, s.load_sheet_keys));
        let said = match (wallets, keys) {
            (Some(w), Some(k)) => Text::fill(s.load_sheet_and, &[&w, &k]),
            (Some(one), None) | (None, Some(one)) => one,
            (None, None) => Text::new(),
        };
        Text::fill(s.load_sheet_load_count, &[&said])
    }

    /// "2 wallets · 1 key".
    pub(crate) fn count(&self, s: &Strings) -> Text {
        let n = |k: usize, one: &str, many: &str| {
            Text::formatted(format_args!("{k} {}", if k == 1 { one } else { many }))
        };
        let keys = self.key_total;
        let parts: Vec<Text> = [
            (self.cards.len(), s.load_sheet_wallet, s.load_sheet_wallets),
            (keys, s.load_sheet_key, s.load_sheet_keys),
        ]
        .into_iter()
        .filter(|(k, ..)| *k > 0)
        .map(|(k, one, many)| n(k, one, many))
        .collect();
        Text::of(
            &parts
                .iter()
                .map(Text::as_str)
                .collect::<Vec<_>>()
                .join(" \u{b7} "),
        )
    }
}
