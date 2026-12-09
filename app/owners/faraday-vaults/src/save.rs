//! Vaults' Save under a row "Not saved" of the session pane (`docs/SESSION-PANE.md` §2, Vaults'
//! mode): a session key or wallet put into the one open vault with every check of a put
//! (`put_staged`), and a refused put said in the frame's note, as is a silent payments record a
//! loaded key contradicts, which is not saved.

use faraday_kernel::vaults::PutRefusal;
use faraday_kernel::{Ctx, Effects, Line, Public, Show, Worded};
use faraday_keys::vault::VaultId;
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::update::{put_staged, put_told};
use crate::{Msg, Out, State};

/// Why a Save under a row wrote nothing, said in the frame's note: the vault has no room for the
/// record, memory is short for the count of its room, the vault is being sealed by a lock, or it
/// cannot be written as it is, or the wallet is a silent payments record a loaded key contradicts.
/// Public words only.
#[derive(Public, PartialEq, Eq)]
pub(crate) enum Unsaved {
    /// The put's own refusal.
    Put(PutRefusal),
    /// A lock is sealing the vault.
    Sealing,
    /// The loaded key of this fingerprint gives another scan or spend point than the record's.
    SilentDiffers([u8; 4]),
}

impl Worded for Unsaved {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match *self {
            Unsaved::Sealing => Line::Fixed(s.vault_save_sealing),
            Unsaved::SilentDiffers(fp) => Line::Filled(Text::fill(
                s.wallet_silent_differs,
                &[&faraday_organisms::fp_text(fp)],
            )),
            Unsaved::Put(why) => match why {
                PutRefusal::NoRoom => Line::Fixed(s.vaults_slot_too_small),
                PutRefusal::Short(need) => {
                    Line::Filled(faraday_present::memory_short(s, need, None))
                }
                PutRefusal::Unwritable => Line::Fixed(s.vaults_cannot_write),
                PutRefusal::Holds => Line::Filled(Text::fill(s.vault_holds_key, &[s.vaults_vault])),
                // A key or wallet record is never a codex32 share, so it is never asked for first;
                // the words are the share's all the same.
                PutRefusal::AsksFirst => {
                    Line::Filled(Text::fill(s.vault_holds_share, &[s.vaults_vault]))
                }
                PutRefusal::NoVault => Line::Fixed(s.bip85_no_vault_is_open),
            },
        }
    }
}

/// The one open vault Save writes into, or none while no vault or several are open (no Save is
/// drawn then).
fn one(state: &State) -> Option<VaultId> {
    match state.open.each() {
        [o] => Some(o.id),
        _ => None,
    }
}

/// A put's answer: the watchers told where it was written, else its refusal in the note (the
/// sealing of a lock said as such).
fn answered(
    state: &mut State,
    written: Result<VaultId, PutRefusal>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    match written {
        Ok(v) => put_told(state, Some(v), cx),
        Err(PutRefusal::Unwritable) if state.seal.sealing() => {
            Effects::none().note(Unsaved::Sealing)
        }
        Err(why) => Effects::none().note(Unsaved::Put(why)),
    }
}

/// Vaults' Save under a key's row "Not saved": session key `key`, while it is still the key whose
/// fingerprint was marked, saved as a key record into the one open vault with the checks of every
/// put (`put_staged`). The record says its backup is not done while the key is held, and that it
/// was written on an online computer where it was (`faraday-secrets`' Save). Its words move into
/// the store in their guard and nothing of them is kept here. With no vault or several open,
/// nothing is written; a put refused (no room, memory short, the vault sealing or not writable)
/// writes nothing and says why.
pub(crate) fn key(
    state: &mut State,
    key: faraday_kernel::KeyId,
    fp: faraday_bip::keys::Fingerprint,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let Some(v) = one(state) else {
        return Effects::none();
    };
    let Some(record) = key_record(key, fp, false, cx) else {
        return Effects::none();
    };
    let written = put_staged(
        state,
        Some(v),
        faraday_keys::vault::Staged::Held(record),
        false,
        cx,
    );
    answered(state, written, cx)
}

/// Session key `key`, while it is still the key whose fingerprint was offered, as a key record
/// with its passphrase where `with_passphrase`: the record says its backup is not done while the
/// key is held, and that it was written on an online computer where it was. Its words leave
/// `faraday-keys` only in their guard, by the reveal named for a vault's entry.
pub(crate) fn key_record(
    key: faraday_kernel::KeyId,
    fp: faraday_bip::keys::Fingerprint,
    with_passphrase: bool,
    cx: &Ctx<'_>,
) -> Option<faraday_keys::Held<Record>> {
    let view = cx.view.session.key(key).filter(|k| k.fingerprint == fp)?;
    let keys = cx.view.session.keys();
    let at = keys.position(fp)?;
    let flags =
        faraday_kernel::session::key_record_flags(view.held, view.made_online, cx.view.mode);
    keys.key_record(
        cx.compute,
        at,
        flags,
        with_passphrase,
        &[],
        faraday_keys::Reveal::VaultEntry(faraday_keys::Part::Words),
    )
}

/// Costs a parse of each wallet record of the open vault, and for a silent payments wallet two
/// key derivations per loaded key (`faraday_silent::record_check`). Vaults' Save under a wallet's row "Not
/// saved": session wallet `wallet` saved as a wallet record into the one open vault with the
/// checks of every put (`main`'s `vault_save_wallet`): its descriptor with its checksum (a silent
/// payments wallet's record, which no descriptor reads back as) and its name. A vault that holds
/// the wallet already, its keys in whatever order, is not written again. The person's key ticks
/// stay the wallet page's: the record takes none. With no vault or several open, or the wallet
/// gone, nothing is written; a silent payments record a loaded key contradicts is not written and
/// the note says which key (`main`'s `differs_line`); a put refused writes nothing and says why.
pub(crate) fn wallet(
    state: &mut State,
    wallet: faraday_kernel::WalletId,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let Some(v) = one(state) else {
        return Effects::none();
    };
    let record = match wallet_record(state, v, wallet, cx) {
        Ok(Some(record)) => record,
        Ok(None) => return Effects::none(),
        Err(why) => return Effects::none().note(why),
    };
    let written = put_staged(
        state,
        Some(v),
        faraday_keys::vault::Staged::Made(record),
        false,
        cx,
    );
    answered(state, written, cx)
}

/// Costs what [`wallet`] costs. Session wallet `wallet` as the wallet record open vault `v` takes:
/// its descriptor with its checksum (a silent payments wallet's record) and its name. `None` where
/// the vault holds the wallet already, its keys in whatever order, or the wallet is gone; a silent
/// payments record a loaded key contradicts is refused.
pub(crate) fn wallet_record(
    state: &State,
    v: VaultId,
    wallet: faraday_kernel::WalletId,
    cx: &Ctx<'_>,
) -> Result<Option<Record>, Unsaved> {
    let Some(w) = cx.view.session.wallets().iter().find(|w| w.id == wallet) else {
        return Ok(None);
    };
    let same = w.policy.same_text();
    let held = state
        .open
        .store
        .records(v)
        .of(kind::WALLET)
        .filter_map(|(_, r)| r.public_text(field::WALLET))
        .filter_map(|t| faraday_bip::policy::WalletPolicy::parse_any(cx.compute, t).ok())
        .any(|p| *p.same_text() == *same);
    if held {
        return Ok(None);
    }
    if let Some(silent) = w.policy.silent()
        && faraday_silent::record_check(cx.compute, cx.view.session.keys(), silent)
            == faraday_silent::RecordCheck::Differs
    {
        return Err(Unsaved::SilentDiffers(silent.fingerprint.0));
    }
    let text = match w.policy.silent() {
        Some(silent) => Text::of(&silent.to_text()),
        None => w.policy.to_descriptor_checksummed(),
    };
    Ok(Some(
        Record::new(kind::WALLET)
            .with(field::WALLET, text.as_bytes())
            .with(field::WALLET_NAME, w.name.as_bytes()),
    ))
}
