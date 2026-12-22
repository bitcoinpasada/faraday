//! What a visit ticks on its own, and which stick files are not read.

use faraday_kernel::Ctx;
use faraday_kernel::session::FileKind;
use faraday_port::storage::{StickId, StickInfo};
use faraday_text::Text;

use crate::arrive::is_settings;
use crate::state::{Reading, State};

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

/// The stick `on`, while it is the one shown: what is ticked to come in is its files.
pub(crate) fn shown<'a>(state: &State, on: &StickId, cx: &'a Ctx<'_>) -> Option<&'a StickInfo> {
    let stick = cx.view.facts.sticks.listed.get(state.shown)?;
    (stick.id == *on).then_some(stick)
}

/// The stick in this place of the listing is shown, with the ticks a visit gives it. A file of it
/// that is being read has the tick its read goes by, so that taking it off keeps the file out.
pub(crate) fn show(state: &mut State, cx: &Ctx<'_>, at: usize) {
    state.shown = at;
    state.inn.clear();
    state.inn_own.clear();
    let Some(stick) = cx.view.facts.sticks.listed.get(at) else {
        return;
    };
    state.inn = default_in(cx, stick);
    for r in state.reading.iter().filter(|r| r.ask.stick == stick.id) {
        let name = &r.ask.name;
        if r.unticked {
            state.inn.retain(|n| n != name);
        } else if stick.files.iter().any(|(n, _)| n == name) && !state.inn.contains(name) {
            state.inn.push(name.clone());
        }
    }
}

/// The person ticks (`on`) or unticks a file of the stick shown: the two lists stay paired, and a
/// read of it under way brings it in or not as the tick now says.
pub(crate) fn tick(state: &mut State, stick: &StickId, name: &Text, on: bool) {
    state.inn.retain(|n| n != name);
    state.inn_own.retain(|n| n != name);
    if on {
        state.inn.push(name.clone());
        state.inn_own.push(name.clone());
    }
    let this = |r: &&mut Reading| r.ask.stick == *stick && r.ask.name == *name;
    for r in state.reading.iter_mut().filter(this) {
        r.own = on;
        r.unticked = !on;
    }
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
