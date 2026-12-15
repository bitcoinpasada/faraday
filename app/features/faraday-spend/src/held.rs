//! What the spend reads of the session: its keys and wallets, as the inspection and the
//! signing tally need them (`main`'s `Session::inspect`, `wallet_for`, `wallets_of_open_inputs`).

use faraday_bip::bitcoin::ScriptBuf;
use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::WalletView;
use faraday_kernel::{Ctx, WalletId};
use faraday_keys::Keys;
use faraday_psbt::{Context, Inspection, KeyRef, OwnWallet, Psbt};

use crate::table::Pays;

/// The most key places read across one PSBT (`main`'s `MAX_PSBT_PLACES`): once the places read so
/// far reach it, no further input has a wallet, so a PSBT stuffed with inputs that each state
/// many places cannot make a check derive in proportion to its size.
pub(crate) const MAX_PSBT_PLACES: usize = 8192;

/// The most distinct key places one input states before none is read (`main`'s
/// `MAX_INPUT_PLACES`).
pub(crate) const MAX_INPUT_PLACES: usize = 20;

/// The session's keys and wallets for one piece of work: the key references and the policies are
/// worked out once, so an inspection and a tally do not derive them again.
pub(crate) struct Held<'a> {
    keys: &'a Keys,
    wallets: &'a [WalletView],
    refs: Vec<KeyRef>,
    policies: Vec<WalletPolicy>,
}

impl<'a> Held<'a> {
    /// Costs a key derivation per key held (`Keys::key_refs`).
    pub(crate) fn of(cx: &Ctx<'a>) -> Held<'a> {
        let keys = cx.view.session.keys();
        let wallets = cx.view.session.wallets();
        Held {
            keys,
            wallets,
            refs: keys.key_refs(cx.compute),
            policies: wallets.iter().map(|w| w.policy.clone()).collect(),
        }
    }

    pub(crate) fn keys(&self) -> &'a Keys {
        self.keys
    }

    pub(crate) fn wallets(&self) -> &'a [WalletView] {
        self.wallets
    }

    pub(crate) fn network(&self) -> Network {
        self.keys.network()
    }

    /// The wallet at place `w`.
    pub(crate) fn policy(&self, w: usize) -> Option<&'a WalletPolicy> {
        self.wallets.get(w).map(|w| &w.policy)
    }

    /// The handle of the wallet at place `w`.
    pub(crate) fn id(&self, w: usize) -> Option<WalletId> {
        self.wallets.get(w).map(|w| w.id)
    }

    /// Costs an inspection: `psbt` against the session's network, keys and wallets.
    pub(crate) fn inspect(&self, cx: &Ctx<'_>, psbt: &Psbt) -> Inspection {
        faraday_psbt::inspect(
            cx.compute,
            psbt,
            &Context {
                network: self.network(),
                keys: &self.refs,
                wallets: &self.policies,
                musig_session: None,
            },
        )
    }

    /// Costs what `script_at` costs, once per place. The first wallet whose script at one of
    /// `places` is `spk`.
    fn wallet_at(&self, cx: &Ctx<'_>, spk: &ScriptBuf, places: &[(bool, u32)]) -> Option<usize> {
        self.wallets.iter().position(|w| {
            places.iter().any(|(change, index)| {
                w.policy
                    .script_at(cx.compute, *change, *index)
                    .ok()
                    .as_ref()
                    == Some(spk)
            })
        })
    }

    /// Costs what `script_at` costs. The loaded wallet whose script the transaction's first input
    /// spends, found by re-deriving each wallet's script at the places the input's own key
    /// origins state (`main`'s `wallet_for`: the first input's script only).
    pub(crate) fn wallet_for(&self, cx: &Ctx<'_>, psbt: &Psbt) -> Option<usize> {
        let (spk, places) = input_place(psbt.inner(), 0)?;
        self.wallet_at(cx, &spk, &places)
    }

    /// Costs what `script_at` costs, for at most [`MAX_PSBT_PLACES`] places in all. For each input
    /// of `inner` not yet final, the loaded wallet whose script it spends, by the places that
    /// input's own key origins state (each input has its own wallet); an input of no known owner
    /// has none, and so has every input once the places read so far reach the bound.
    pub(crate) fn wallets_of_open_inputs(
        &self,
        cx: &Ctx<'_>,
        inner: &faraday_bip::bitcoin::Psbt,
    ) -> Vec<Option<usize>> {
        let mut room = MAX_PSBT_PLACES;
        (0..inner.inputs.len())
            .map(|i| {
                let input = &inner.inputs[i];
                if input.final_script_sig.is_some() || input.final_script_witness.is_some() {
                    return None;
                }
                let (spk, places) = input_place(inner, i)?;
                if places.len() > room {
                    room = 0;
                    return None;
                }
                room -= places.len();
                self.wallet_at(cx, &spk, &places)
            })
            .collect()
    }

    /// The wallet of the person's `own` is, as `main`'s `own_wallet_name` names it: a loaded
    /// wallet by its name (an account's, where a loaded wallet is that account), else the key
    /// whose account it is. A lookup.
    pub(crate) fn pays(&self, own: &OwnWallet) -> Option<Pays> {
        match own {
            OwnWallet::Registered(i) => self
                .wallets
                .get(*i)
                .map(|w| Pays::Wallet(w.name.as_str().to_string())),
            OwnWallet::Account { key, path } => {
                if let Some(w) = self
                    .wallets
                    .iter()
                    .find(|w| OwnWallet::account_of_wallet(&w.policy).as_ref() == Some(own))
                {
                    return Some(Pays::Wallet(w.name.as_str().to_string()));
                }
                let label = self.keys.key_label(*key).unwrap_or("");
                let key = faraday_keys::key_line(*key, label).as_str().to_owned();
                let purpose = path.as_ref().first().map(|n| u32::from(*n));
                Some(Pays::Account { key, purpose })
            }
        }
    }

    /// The master fingerprints of the keys held, in the session's order.
    pub(crate) fn fingerprints(&self) -> Vec<Fingerprint> {
        self.refs.iter().map(|r| r.fingerprint).collect()
    }

    /// Whether the key `fp` is held in this session.
    pub(crate) fn holds(&self, fp: Fingerprint) -> bool {
        self.keys.position(fp).is_some()
    }
}

/// The script the input `i` spends and the (change, index) places its key origins state, at most
/// [`MAX_INPUT_PLACES`] of them: more than that, none are read.
pub(crate) fn input_place(
    inner: &faraday_bip::bitcoin::Psbt,
    i: usize,
) -> Option<(ScriptBuf, Vec<(bool, u32)>)> {
    let input = inner.inputs.get(i)?;
    let spk = faraday_psbt::verify::spent_output_of(inner, i)?.script_pubkey;
    let mut places: Vec<(bool, u32)> = Vec::new();
    let paths = input
        .bip32_derivation
        .values()
        .map(|(_, p)| p.clone())
        .chain(input.tap_key_origins.values().map(|(_, (_, p))| p.clone()));
    for path in paths {
        let n: Vec<u32> = path.into_iter().map(|c| u32::from(*c)).collect();
        if n.len() >= 2 {
            let (chain, index) = (n[n.len() - 2], n[n.len() - 1]);
            if chain <= 1 && !places.contains(&(chain == 1, index)) {
                if places.len() == MAX_INPUT_PLACES {
                    return Some((spk, Vec::new()));
                }
                places.push((chain == 1, index));
            }
        }
    }
    Some((spk, places))
}
