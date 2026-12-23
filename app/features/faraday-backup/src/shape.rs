//! What a wallet's plan is for, read from the wallet and the keys the session holds.

use faraday_bip::keys::{Fingerprint, Network, ScriptType};
use faraday_bip::policy::{Template, WalletPolicy};
use faraday_kernel::View;
use faraday_kernel::session::{WaitingItem, WalletView};
use faraday_plan::{Seed, Shape};
use faraday_text::{Text, text};

/// The wallet's seeds, one for each distinct fingerprint of its keys, in the order the keys
/// come.
pub(crate) use faraday_plan::kept::seeds_of as seed_fingerprints;

/// Whether the session holds a key of that seed that the backup can place: one with words (BIP-39's
/// or Electrum's), or whose seed is a codex32, Seed XOR or SLIP-39 set it knows.
pub(crate) fn kept_key<'a>(
    view: &'a View<'_>,
    fp: Fingerprint,
) -> Option<&'a faraday_keys::KeyInfo> {
    view.session.keys().all().find(|k| {
        k.fingerprint == fp
            && (k.has_words()
                || k.electrum.is_some()
                || k.codex32.is_some()
                || k.xor.is_some()
                || k.slip39.is_some())
    })
}

/// Whether the session holds the key of that seed for its backup (`WaitingItem::Held`).
fn held_for_backup(view: &View<'_>, fp: Fingerprint) -> bool {
    view.session.waiting().iter().any(|w| {
        matches!(w, WaitingItem::Held(id)
            if view.session.key(*id).is_some_and(|k| k.held && k.fingerprint == fp))
    })
}

/// Whether the wallet's backup can be split between its signers: a `sortedmulti` in `wsh`, `sh`
/// or `sh(wsh)`, or Taproot's `tr(NUMS, sortedmulti_a)`, with a different seed for each key: the
/// wallets the split sheets rebuild (`faraday_intake::rebuild`, the rule the sheets are made by).
fn splits(policy: &WalletPolicy) -> bool {
    faraday_intake::rebuild::splits(policy)
}

/// The wallet's seed alone gives it back when Restore, made from that seed with nothing assumed
/// beyond its defaults, is that wallet: one plain Native SegWit key at account 0, the key's own
/// origin and no more. Another account or script type, a seed used for several keys and a
/// silent payments wallet need the description.
fn seed_alone_gives(policy: &WalletPolicy, network: Network) -> bool {
    if policy.silent().is_some() {
        return false;
    }
    if crate::brk("paper_only_keeps_the_sheet_where_the_seed_alone_does_not_give_the_wallet_back") {
        return true;
    }
    let Template::Single { script } = policy.template() else {
        return false;
    };
    let [key] = policy.keys() else {
        return false;
    };
    let Some(path) = key.path() else {
        return false;
    };
    let path = faraday_text::Text::replaced(&text!("{path}"), "h", "'");
    let standard = match network {
        Network::Mainnet => "84'/0'/0'",
        Network::Testnet | Network::Signet | Network::Regtest => "84'/1'/0'",
    };
    script == ScriptType::NativeSegwit && path.trim_start_matches("m/") == standard
}

/// What wallet `w`'s plan is for: its quorum, its seeds and whether its description splits.
pub(crate) fn shape_of(view: &View<'_>, w: &WalletView) -> Shape {
    let policy = &w.policy;
    let fps = seed_fingerprints(policy);
    let seeds: Vec<Seed> = fps
        .iter()
        .map(|&fp| {
            let key = kept_key(view, fp);
            let keys = view.session.keys();
            // An Electrum key's extension is its passphrase line (`docs/KEY-FORMS.md` §8.4).
            let extension = keys.position(fp).is_some_and(|i| keys.has_extension(i));
            Seed {
                name: Text::from_utf8_lossy(&fp.to_hex()),
                here: key.is_some(),
                shares: !crate::brk(
                    "a_key_loaded_without_words_gets_a_vault_and_is_not_on_its_own_device",
                ) && key.is_none()
                    && keys.all().any(|k| k.fingerprint == fp),
                passphrase: key.is_some_and(|k| k.has_passphrase) || extension,
                electrum: key.is_some_and(|k| k.electrum.is_some()),
            }
        })
        .collect();
    let (m, paths) = faraday_kernel::session::spend_ways(policy, &fps);
    // A silent payments wallet whose key is held for this backup is planned with its description
    // as the text file only: its picture is never made while the key is held.
    let text_files = policy.silent().is_some_and(|r| {
        held_for_backup(view, r.fingerprint)
            || crate::brk("a_held_silent_payments_wallet_is_planned_with_its_description_as_text")
                && kept_key(view, r.fingerprint).is_some()
    });
    Shape {
        paths,
        m: if crate::brk("a_taproot_multisig_is_planned_with_its_stated_quorum") {
            seeds.len()
        } else {
            m.clamp(1, seeds.len().max(1))
        },
        keys: policy.keys().len().max(1),
        seeds,
        splits: splits(policy),
        vaults: 0,
        seed_alone_fails: !seed_alone_gives(policy, view.mode.network),
        text_files,
        silent: policy.silent().is_some(),
        said: false,
    }
}
