//! What a visit ticks on its own, and which stick files are not read.

use faraday_kernel::Ctx;
use faraday_kernel::session::FileKind;
use faraday_port::storage::StickInfo;
use faraday_text::Text;

use crate::arrive::is_settings;
use crate::state::State;

/// The most a vault file is read where the memory free is not known (`docs/VAULT.md` §3.1).
const UNKNOWN_FREE_MAX: u64 = 4 * 1024 * 1024;

/// Why a stick file is listed and not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    /// Over what the disk process reads: a frame's limit, or a vault file's own longest.
    TooLarge,
    /// A vault file over what is read where this computer does not say what memory it has free.
    /// The memory free is the vaults owner's, which `View` does not give, so it is never known
    /// here: a vault over the limit is refused as `main` refused it with the memory unknown.
    MemoryUnknown,
}

/// Why the file listed as `name`, of `size` bytes, is not read in; `None` when it is.
#[must_use]
pub fn unread_why(stick: &StickInfo, name: &str, size: u64) -> Option<Unread> {
    let vault = stick.vaults.iter().any(|v| faraday_fat::same_name(v, name));
    let limit = if vault {
        faraday_codec::vault_file::MAX_FILE_LEN
    } else {
        faraday_codec::MAX_READ
    };
    if size > limit {
        return Some(Unread::TooLarge);
    }
    (vault && size > UNKNOWN_FREE_MAX).then_some(Unread::MemoryUnknown)
}

/// A file named as Faraday names a seed it writes out: its words, its SeedQR, a BIP-85 child.
/// Such a file comes in only through its own tick.
fn seed_by_name(name: &str) -> bool {
    let lower = Text::ascii_lowercase(name);
    lower.ends_with("words.txt") || lower.ends_with("seedqr.png") || lower.starts_with("bip85-")
}

/// What a visit ticks to come in: every file of the stick shown that Faraday reads, but a seed's
/// by its name, one Files holds already under its name (the Inbox gives no size to tell it by),
/// and the settings file.
pub(crate) fn default_in(cx: &Ctx<'_>, stick: &StickInfo) -> Vec<Text> {
    let held = cx.view.session.inbox();
    stick
        .files
        .iter()
        .filter(|(n, size)| {
            !is_settings(n)
                && unread_why(stick, n, *size).is_none()
                && !seed_by_name(n)
                && !held.iter().any(|f| faraday_fat::same_name(&f.name, n))
        })
        .map(|(n, _)| n.clone())
        .collect()
}

/// What a visit ticks to go out: every Outbox file but an unprotected secret and, with several
/// vault files waiting, one vault for this stick: the first the last write did not write. The
/// rest wait for the next stick.
pub(crate) fn default_out(state: &State, cx: &Ctx<'_>) -> Vec<Text> {
    let outbox = cx.view.session.outbox();
    let mut out: Vec<Text> = outbox
        .iter()
        .filter(|f| !f.secret)
        .filter(|f| !cx.view.facts.held_files.holds(&f.name))
        .map(|f| f.name.clone())
        .collect();
    let vaults: Vec<&Text> = outbox
        .iter()
        .filter(|f| f.kind == FileKind::Vault && !f.secret)
        .map(|f| &f.name)
        .collect();
    if vaults.len() > 1 {
        // The receipt holds a file by its name: the session gives no hash to tell a vault
        // changed since from the one written.
        let written = |n: &Text| {
            state.receipt.as_ref().is_some_and(|r| {
                r.files
                    .iter()
                    .any(|f| f.failed.is_none() && faraday_fat::same_name(&f.name, n))
            })
        };
        let one = vaults
            .iter()
            .find(|n| !written(n))
            .or(vaults.first())
            .copied();
        out.retain(|n| !vaults.contains(&n) || Some(n) == one);
    }
    out
}

/// A signed message's file held back while its key waits for its backup (`main`'s
/// `message_file_waits_now`): Messages names it in the held files until the backup is written.
pub(crate) fn message_held(
    view: &faraday_kernel::View<'_>,
    f: &faraday_kernel::session::FileView,
) -> bool {
    f.kind == FileKind::Message && view.facts.held_files.holds(&f.name)
}

/// The Inbox's files the stick shown holds already, by name: their rows cannot be ticked.
pub(crate) fn held_on_stick(
    state: &State,
    view: &faraday_kernel::View<'_>,
) -> Vec<faraday_text::Text> {
    let Some(stick) = view.facts.sticks.listed.get(state.shown) else {
        return Vec::new();
    };
    view.session
        .inbox()
        .iter()
        .filter(|f| {
            stick
                .files
                .iter()
                .any(|(n, _)| faraday_fat::same_name(n, &f.name))
        })
        .map(|f| f.name.clone())
        .collect()
}

/// The one PSBT ticked alone to come in, by its name (`main`'s `visit_sign_file`): Import and
/// load is Import and sign then. Any other ticks, or none, give none.
pub(crate) fn sign_one(inn: &[Text]) -> Option<&Text> {
    match inn {
        [one] if Text::ascii_lowercase(one).ends_with(".psbt") => Some(one),
        _ => None,
    }
}
