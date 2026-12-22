//! A new wallet made from one already held (`main`'s `create_from.rs`): its kind, quorum and
//! keys, at the next account its keys and kind do not use.

use std::collections::BTreeSet;

use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::WalletView;
use faraday_kernel::{Ctx, WalletId};
use faraday_text::Text;

use crate::draft::{Draft, FromWallet, Source};
use crate::kind::{MOST_ACCOUNT, NewKind, account_of, bip87_of, quorum_of};
use crate::state::MakeWallet;
use crate::steps::Step;

/// The lowest account no held wallet of `kind` over the keys `fps` uses; the search is capped at
/// 2^31.
pub(crate) fn free_account(kind: NewKind, fps: &[Fingerprint], wallets: &[WalletView]) -> u32 {
    let want: BTreeSet<[u8; 4]> = fps.iter().map(|f| f.0).collect();
    let used: BTreeSet<u32> = wallets
        .iter()
        .filter(|w| NewKind::of(&w.policy) == Some(kind))
        .filter(|w| {
            w.policy
                .keys()
                .iter()
                .filter_map(|k| k.fingerprint())
                .map(|f| f.0)
                .collect::<BTreeSet<[u8; 4]>>()
                == want
        })
        .map(|w| account_of(&w.policy))
        .collect();
    (0..=MOST_ACCOUNT).find(|a| !used.contains(a)).unwrap_or(0)
}

impl MakeWallet {
    /// New wallet from this one: a creation filled from wallet `id`, its kind, quorum and keys, at
    /// the lowest account its keys and kind do not use, opened on the first card that needs
    /// something. A key the wallet has in the session fills its slot; the others wait for the
    /// cosigner's xpub the wallet holds. The wallet is not changed.
    pub(crate) fn begin_from(&mut self, id: WalletId, cx: &Ctx<'_>) {
        let Some(w) = cx.view.session.wallet(id) else {
            return;
        };
        let Some(kind) = NewKind::of(&w.policy) else {
            return;
        };
        let keys = cx.view.session.keys();
        let account = account_of(&w.policy);
        let bip87 = kind.has_bip87() && bip87_of(&w.policy);
        let (m, _) = quorum_of(&w.policy);
        let held: Vec<(Option<Fingerprint>, Text)> = w
            .policy
            .keys()
            .iter()
            .map(|k| (k.fingerprint(), Text::of(&k.key_text())))
            .collect();
        let n = held.len().max(1);
        let mut slots = Vec::new();
        let mut xpubs = Vec::new();
        for (fp, text) in &held {
            match fp {
                Some(fp) if keys.position(*fp).is_some() => {
                    slots.push(Source::Here(*fp));
                    xpubs.push(None);
                }
                _ => {
                    slots.push(Source::Empty);
                    xpubs.push(Some(text.clone()));
                }
            }
        }
        let fps: Vec<Fingerprint> = held.iter().filter_map(|(fp, _)| *fp).collect();
        let next = free_account(kind, &fps, cx.view.session.wallets());
        // The keys not held here, by their slots: those an open vault keeps load into them.
        let wanted = (0..)
            .zip(&held)
            .filter_map(|(slot, (fp, _))| {
                fp.filter(|fp| keys.position(*fp).is_none())
                    .map(|fp| (slot, fp))
            })
            .collect();
        let from = FromWallet {
            name: w.name.clone(),
            kind,
            account,
            bip87,
            xpubs,
        };
        faraday_kernel::AtLock::at_lock(self);
        self.draft = Draft {
            kind,
            unchosen: false,
            backup: Some(faraday_forms::Form::Words),
            m: if kind.all_sign() { n } else { m.clamp(1, n) },
            n,
            slots,
            account: next,
            bip87,
            from: Some(from),
            more_kinds: !matches!(kind, NewKind::NativeSegwit | NewKind::Multi),
            vault: faraday_present::vault_first::VaultFirst::without(),
            ..Draft::new()
        };
        self.draft.refresh_from();
        self.flight.wanted = wanted;
        // Vault, Kind, Quorum and the backup form are answered: the wallet's keys are loaded, so
        // no vault on a stick can be opened (F351 point 10), and the Vault row still opens its
        // step for a vault already open. Keys is the first card that needs something.
        self.at = Step::Keys;
    }

    /// Make a wallet from this key (`main`'s `KeyWallet`): a single key's native SegWit wallet with
    /// the held key `fp` in its slot, at the lowest account that kind does not use over that key,
    /// opened on Keys, the first card that needs something. Back to Kind and another kind keeps
    /// the key in the first slot. With `keys` above one (`main`'s `KeyWallet(fp, n)`, Start a
    /// multisig wallet with this key): a multisig of that many keys, the key in the first slot and
    /// the others empty.
    pub(crate) fn begin_from_key(&mut self, fp: Fingerprint, keys: u8, cx: &Ctx<'_>) {
        let kind = if keys > 1 {
            NewKind::Multi
        } else {
            NewKind::NativeSegwit
        };
        let account = free_account(kind, &[fp], cx.view.session.wallets());
        faraday_kernel::AtLock::at_lock(self);
        self.draft = Draft {
            kind,
            unchosen: false,
            backup: Some(faraday_forms::Form::Words),
            // A majority, as `main`'s `default_m`: a single key signs alone, two of two.
            m: usize::from(keys) / 2 + 1,
            n: usize::from(keys.max(1)),
            slots: std::iter::once(Source::Here(fp))
                .chain(std::iter::repeat_n(
                    Source::Empty,
                    usize::from(keys.max(1)) - 1,
                ))
                .collect(),
            account,
            vault: faraday_present::vault_first::VaultFirst::without(),
            ..Draft::new()
        };
        self.draft.refresh_from();
        self.at = Step::Keys;
    }

    /// The account a slot left for a cosigner needs its xpub at, when the creation was started
    /// from a wallet that has the cosigner's key at another account or script type; none for a
    /// path with no account.
    pub(crate) fn slot_needs(&self, slot: usize) -> Option<u32> {
        let from = self.draft.from.as_ref()?;
        if self.draft.slots.get(slot)? != &Source::Later {
            return None;
        }
        from.xpubs.get(slot)?.as_ref()?;
        self.draft.has_account().then_some(self.draft.account)
    }
}
