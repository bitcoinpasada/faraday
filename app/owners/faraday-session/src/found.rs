//! What the Inbox's files give together (`main`'s `found_in`, `inbox.rs`): the wallets they
//! describe, the seeds their words make and the account keys no wallet uses, each by the
//! handle of the file it came from. A file is read once, when it comes in, and only public facts
//! are kept of it (a descriptor's keys, a seed's fingerprint, an account key's text); `assemble`
//! puts them together with the session's own wallets and keys whenever any of the three changes,
//! never while drawing, and the session owner wipes the result at a lock with the files.

use faraday_bip::bitcoin::bip32::ChildNumber;
use faraday_bip::keys::{Fingerprint, Network, ScriptType};
use faraday_bip::policy::{PolicyKey, Template, WalletPolicy, Wrapper};
use faraday_crypto::work::Compute;
use faraday_kernel::session::{
    FileKind, FileView, Found, FoundSeed, FoundWallet, FoundXpub, TimestampFile, WalletView,
};
use faraday_kernel::{FileId, WalletId};
use faraday_keys::Keys;
use faraday_keys::identity::Material;
use faraday_psbt::verify::PsbtSeen;
use faraday_strings::EN;
use faraday_text::Text;

use crate::together::Together;
use crate::wallets::same_wallet;

/// What one file gave when it came in: public facts only, never its bytes or a word of it.
#[derive(Default)]
pub(crate) struct Gives {
    wallet: Option<GivenWallet>,
    seed: Option<Fingerprint>,
    xpub: Option<GivenXpub>,
    /// What a PSBT says: its signatures and what its first input spends.
    psbt: Option<PsbtSeen>,
    /// What the file is to Check a timestamp (`crate::timestamp`).
    pub(crate) timestamp: TimestampFile,
}

impl Gives {
    /// What the PSBT says, finished inputs' signatures counted as well; `None` for any other file.
    pub(crate) fn psbt(&self) -> Option<&PsbtSeen> {
        self.psbt.as_ref()
    }

    /// How many keys the wallet the file describes has; `None` for a file that describes none.
    pub(crate) fn wallet_keys(&self) -> Option<usize> {
        self.wallet.as_ref().map(|w| w.keys.len())
    }
}

struct GivenWallet {
    name: Text,
    descriptor: Text,
    keys: Vec<Fingerprint>,
    shape: Text,
    needed: usize,
}

struct GivenXpub {
    key: Text,
    fingerprint: Fingerprint,
    path: Text,
    /// The key as the descriptors of a wallet write it, to tell whether a wallet here uses it.
    xpub: Text,
}

/// A file name without its extension.
pub(crate) fn stem(name: &str) -> Text {
    match name.rfind('.') {
        Some(i) if i > 0 => Text::of(&name[..i]),
        _ => Text::of(name),
    }
}

/// The name the wallet file `file`, reading `text`, gives its wallet, on one line: the one the
/// text carries, or else the file's name in words (`main`'s `file_wallet_name`).
fn file_wallet_name(file: &str, text: &str) -> Text {
    let name = stem(file);
    let mut words = Text::new();
    for (n, w) in name
        .strip_suffix("-wallet")
        .unwrap_or(&name)
        .split(['-', '_'])
        .enumerate()
    {
        if n > 0 {
            words.push(' ');
        }
        words.push_str(&Text::first_uppercase(w));
    }
    let carried = faraday_intake::wallet::carried_name(text).unwrap_or(words);
    let one = faraday_intake::wallet::one_line(&carried);
    Text::of(&faraday_intake::wallet::wallet_name(&one))
}

/// A wallet's shape as its card says it: "2 of 3 · native SegWit", "Single key · native SegWit".
fn shape(policy: &WalletPolicy) -> Text {
    let script = |t: ScriptType| match t {
        ScriptType::Legacy => EN.wallet_legacy,
        ScriptType::NestedSegwit => EN.wallet_nested_segwit,
        ScriptType::NativeSegwit => EN.wallet_native_segwit,
        ScriptType::Taproot => EN.wallet_taproot,
    };
    let n = |k: usize| Text::num(k as u64);
    match (policy.template(), policy.quorum()) {
        (Template::Single { script: t }, _) => Text::fill(EN.wallet_single_key, &[script(t)]),
        (Template::Multi { wrapper, .. }, Some((m, k))) => {
            let template = match wrapper {
                Wrapper::Sh => EN.wallet_of_legacy_multisig,
                Wrapper::ShWsh => EN.wallet_of_nested_segwit,
                Wrapper::Wsh => EN.wallet_of_native_segwit,
            };
            Text::fill(template, &[&n(m), &n(k)])
        }
        _ => Text::fill(EN.wallet_keys_miniscript, &[&n(policy.keys().len())]),
    }
}

/// Costs what `read_wallet` costs for a wallet file, a PBKDF2 and a master key for a words file
/// (`fingerprint_of_words`), and base58 decodes for a key file. What the file gives, read once.
pub(crate) fn read(c: &Compute, name: &str, bytes: &[u8], kind: FileKind) -> Gives {
    if kind == FileKind::Psbt {
        // The one reading of a PSBT that came in: binary or base64, version 0 or 2.
        return Gives {
            psbt: faraday_psbt::Psbt::read(c, bytes).map(|psbt| PsbtSeen::of(&psbt)),
            ..Gives::default()
        };
    }
    let Ok(text) = core::str::from_utf8(bytes) else {
        return Gives::default();
    };
    match kind {
        FileKind::Wallet | FileKind::SecretWallet => {
            let wallet = faraday_intake::wallet::read_wallet(c, text)
                .ok()
                .filter(|p| p.silent().is_none())
                .map(|policy| GivenWallet {
                    name: file_wallet_name(name, text),
                    descriptor: same_wallet(&policy),
                    keys: policy
                        .keys()
                        .iter()
                        .filter_map(PolicyKey::fingerprint)
                        .collect(),
                    shape: shape(&policy),
                    needed: policy.quorum().map_or(1, |(need, _)| need),
                });
            Gives {
                wallet,
                ..Gives::default()
            }
        }
        FileKind::Words => Gives {
            seed: faraday_keys::identity::fingerprint_of_words(
                c,
                &faraday_intake::file_words(text),
                "",
            )
            .ok(),
            ..Gives::default()
        },
        FileKind::KeyLine => Gives {
            seed: line_seed(c, text),
            ..Gives::default()
        },
        FileKind::Key | FileKind::KeyWithSecret => Gives {
            xpub: read_xpub(text),
            ..Gives::default()
        },
        _ => Gives::default(),
    }
}

/// The fingerprint of the key a file of one line makes: an extended private key at depth 0 or a
/// master seed in hex (`main`'s `line_seeds`). A hex file may be a hash, which is why a listed
/// seed loads only when it is opened.
fn line_seed(c: &Compute, text: &str) -> Option<Fingerprint> {
    let line = text.trim();
    if line.is_empty() || line.split_whitespace().nth(1).is_some() {
        return None;
    }
    if matches!(
        faraday_intake::secret_text(c, line),
        Some(faraday_intake::TextSecret::ExtendedPrivateKey)
    ) {
        return [Network::Mainnet, Network::Testnet]
            .into_iter()
            .find_map(|n| faraday_keys::identity::fingerprint(c, Material::Xprv(line), "", n));
    }
    let seed = faraday_keys::xprv::parse_hex_seed(line).ok()?;
    faraday_keys::identity::fingerprint_of_seed(c, &seed)
}

/// The account key a key file gives that a wallet could be made of: one with its origin, of a
/// single-key purpose (BIP-45, 48 and 87 are a cosigner's key, not a wallet on its own).
fn read_xpub(text: &str) -> Option<GivenXpub> {
    let key = faraday_secrets::read_key(text)?;
    let parsed = PolicyKey::parse(&key).ok()?;
    let (fingerprint, path) = (parsed.fingerprint()?, parsed.path()?);
    let purpose = path.into_iter().next().map(|c| match c {
        ChildNumber::Hardened { index } | ChildNumber::Normal { index } => *index,
    });
    if matches!(purpose, Some(45 | 48 | 87)) {
        return None;
    }
    let mut shown = Text::new();
    for ch in format!("m/{path}").chars() {
        shown.push(if ch == '\'' { 'h' } else { ch });
    }
    Some(GivenXpub {
        key: Text::of(&key),
        fingerprint,
        path: shown,
        xpub: Text::of(&parsed.xpub().to_string()),
    })
}

/// Costs a script derivation for each place the first input states, for each PSBT and wallet not in
/// `pays` yet. The PSBTs a key here is left to sign ([`Found::to_sign`]): the first input spends
/// from a loaded wallet, and it is not one signed already that no key held is left to sign.
pub(crate) fn to_sign(
    c: &Compute,
    files: &[(&FileView, &Gives)],
    wallets: &[WalletView],
    keys: &Keys,
    pays: &mut Vec<(FileId, WalletId, bool)>,
) -> Vec<FileId> {
    pays.retain(|(file, wallet, _)| {
        files.iter().any(|(view, _)| view.id == *file) && wallets.iter().any(|w| w.id == *wallet)
    });
    let mut pays_from = |file: FileId, seen: &PsbtSeen, wallet: &WalletView| {
        if let Some((_, _, known)) = pays.iter().find(|(f, w, _)| (*f, *w) == (file, wallet.id)) {
            return *known;
        }
        let spends = wallet.policy.silent().is_none()
            && seen.first.as_ref().is_some_and(|(script, places)| {
                places.iter().any(|(change, index)| {
                    wallet
                        .policy
                        .script_at(c, *change, *index)
                        .is_ok_and(|made| made == *script)
                })
            });
        pays.push((file, wallet.id, spends));
        spends
    };
    files
        .iter()
        .filter_map(|(view, gives)| gives.psbt().map(|seen| (view.id, seen)))
        .filter(|(_, seen)| !seen.signed_elsewhere(|fp| keys.find(fp).is_some()))
        .filter(|(id, seen)| wallets.iter().any(|w| pays_from(*id, seen, w)))
        .map(|(id, _)| id)
        .collect()
}

/// What the files, the session's wallets and its keys give together: wallets once each by
/// descriptor (a file's, then the session's own, so a seed one names is not a potential wallet),
/// seeds once each by fingerprint (the files', then the loaded keys), and the account keys no
/// wallet here uses and no seed here gives.
pub(crate) fn assemble(
    files: &[(&FileView, &Gives)],
    wallets: &[WalletView],
    keys: &Keys,
    together: &Together,
) -> Found {
    let mut found = Found::default();
    let loaded = |descriptor: &Text| {
        wallets
            .iter()
            .find(|w| w.policy.silent().is_none() && same_wallet(&w.policy) == *descriptor)
            .map(|w| w.id)
    };
    for (view, gives) in files {
        let Some(seed) = gives.seed else { continue };
        // A words file with its passphrase file is the seed they make together, not its own.
        if together.paired.contains(&view.id) {
            continue;
        }
        match found.seeds.iter_mut().find(|s| s.fingerprint == seed) {
            Some(s) => s.sets.push(vec![view.id]),
            None => found.seeds.push(FoundSeed {
                fingerprint: seed,
                label: stem(view.name.as_str()),
                sets: vec![vec![view.id]],
                beside: Vec::new(),
                loaded: false,
            }),
        }
    }
    for t in &together.seeds {
        match found
            .seeds
            .iter_mut()
            .find(|s| s.fingerprint == t.fingerprint)
        {
            Some(s) => {
                s.sets.extend(t.sets.iter().cloned());
                s.beside.extend(&t.beside);
            }
            None => found.seeds.push(FoundSeed {
                fingerprint: t.fingerprint,
                label: t.label.clone(),
                sets: t.sets.clone(),
                beside: t.beside.clone(),
                loaded: false,
            }),
        }
    }
    found.waiting.extend(together.waiting.iter().cloned());
    for key in keys.all() {
        match found
            .seeds
            .iter_mut()
            .find(|s| s.fingerprint == key.fingerprint)
        {
            Some(s) => s.loaded = true,
            None => found.seeds.push(FoundSeed {
                fingerprint: key.fingerprint,
                label: key.label.clone(),
                sets: Vec::new(),
                beside: Vec::new(),
                loaded: true,
            }),
        }
    }
    for (view, gives) in files {
        let Some(w) = &gives.wallet else { continue };
        match found
            .wallets
            .iter_mut()
            .find(|f| f.descriptor == w.descriptor)
        {
            Some(f) => f.files.push(view.id),
            None => found.wallets.push(FoundWallet {
                name: w.name.clone(),
                descriptor: w.descriptor.clone(),
                files: vec![view.id],
                keys: w.keys.clone(),
                shape: w.shape.clone(),
                needed: w.needed,
                seeds_here: 0,
                loaded: loaded(&w.descriptor),
            }),
        }
    }
    for w in wallets.iter().filter(|w| w.policy.silent().is_none()) {
        let descriptor = same_wallet(&w.policy);
        if found.wallets.iter().all(|f| f.descriptor != descriptor) {
            found.wallets.push(FoundWallet {
                name: w.name.clone(),
                descriptor,
                files: Vec::new(),
                keys: w
                    .policy
                    .keys()
                    .iter()
                    .filter_map(PolicyKey::fingerprint)
                    .collect(),
                shape: shape(&w.policy),
                needed: w.policy.quorum().map_or(1, |(need, _)| need),
                seeds_here: 0,
                loaded: Some(w.id),
            });
        }
    }
    let seeds: Vec<Fingerprint> = found.seeds.iter().map(|s| s.fingerprint).collect();
    for w in &mut found.wallets {
        w.seeds_here = w.keys.iter().filter(|k| seeds.contains(k)).count();
    }
    for (view, gives) in files {
        let Some(x) = &gives.xpub else { continue };
        if found
            .wallets
            .iter()
            .any(|w| w.descriptor.contains(x.xpub.as_str()))
            || seeds.contains(&x.fingerprint)
        {
            continue;
        }
        match found.xpubs.iter_mut().find(|f| f.key == x.key) {
            Some(f) => f.files.push(view.id),
            None => found.xpubs.push(FoundXpub {
                key: x.key.clone(),
                fingerprint: x.fingerprint,
                path: x.path.clone(),
                files: vec![view.id],
            }),
        }
    }
    found
}
