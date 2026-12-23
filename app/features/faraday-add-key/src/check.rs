//! Restore's check on a key before anything loads: the seed must fill a slot of the wallet, and
//! where the slot names a fingerprint it must be that one (`main`'s `restore_refusal_typed`,
//! `restore_refusal_of`, `form_restore_refusal`, and `WrongKey` for a wanted fingerprint). What
//! the slots want is Restore's, handed in by `Begin`; the rule itself is `faraday_ways_in::Wants`.
//!
//! The check runs on the typed material and passphrase, at the press that would add the key. A
//! key refused is not sent, and its words, parts and passphrase stay on the form, so the person
//! sees what was typed (`main`'s fix 8ee16fe78).

use faraday_bip::bip39::Mnemonic;
use faraday_bip::codex32::Codex32;
use faraday_forms::Form;
use faraday_kernel::Ctx;
use faraday_keys::Refusal;
use faraday_keys::identity::{self, Material};
use faraday_text::Text;

use crate::state::{Back, Problem, State};

/// Costs a PBKDF2, and a key derivation for each slot of the seed's fingerprint. Why the slot does
/// not take the key `material` makes with `pass`, if it does not.
fn refusal<'a>(
    state: &State,
    cx: &Ctx<'_>,
    material: impl Fn() -> Material<'a>,
    pass: &str,
) -> Option<Problem> {
    let begun = &state.begun;
    if !applies(state) {
        return None;
    }
    let network = cx.view.session.keys().network();
    // A key that cannot be read has no fingerprint: the session refuses it with its own words.
    let got = identity::fingerprint(cx.compute, material(), pass, network)?;
    if let Some(wanted) = begun.wanted
        && wanted != got
    {
        return Some(Problem::WrongKey { wanted, got });
    }
    let at = |path: &faraday_bip::bitcoin::bip32::DerivationPath| {
        identity::xpub_at(cx.compute, material(), pass, network, path)
    };
    let why = begun.wants.refusal(got, Some(&at))?;
    Some(match begun.wallet.and_then(|w| cx.view.session.wallet(w)) {
        Some(w) => Problem::NotOfWallet {
            got,
            wallet: w.name.clone(),
        },
        None => Problem::Slot(why),
    })
}

/// Whether the key is checked here: Restore's open slot, with what it wants or a fingerprint it
/// names, and Check a signer's seed step, which names the fingerprint the seed must make
/// (`docs/SIGNER-CHECK.md` §12).
fn applies(state: &State) -> bool {
    let begun = &state.begun;
    match begun.back {
        Back::Restore | Back::Spend | Back::EmptySlot => {
            begun.wants.checks() || begun.wanted.is_some()
        }
        Back::SignerCheck => begun.wanted.is_some(),
        Back::Nowhere
        | Back::SpendBackup
        | Back::Wallets
        | Back::Create
        | Back::ChildSeeds
        | Back::CreateSlot(_)
        | Back::Other => false,
    }
}

/// Costs the seed the strings carry and its fingerprint. Why Practice takes no set these codex32
/// strings are of: it is not a published one.
pub(crate) fn practice(strings: &[Codex32], cx: &Ctx<'_>) -> Option<Refusal> {
    let keys = cx.view.session.keys();
    let seed = faraday_keys::operations::codex32_seed(strings).ok()?;
    let fp = identity::fingerprint(cx.compute, Material::Seed(&seed), "", keys.network())?;
    (!keys.is_public(fp)).then(|| Refusal::NotAllowed(Text::formatted(format_args!("{fp}"))))
}

/// The words typed, with the passphrase typed beside them.
pub(crate) fn words(state: &State, cx: &Ctx<'_>, m: &Mnemonic) -> Option<Problem> {
    refusal(
        state,
        cx,
        || Material::Words(m),
        state.pass.secret().as_str(),
    )
}

/// Electrum's words typed, with the extension typed beside them.
pub(crate) fn electrum(state: &State, cx: &Ctx<'_>, words: &str) -> Option<Problem> {
    refusal(
        state,
        cx,
        || Material::Electrum(words),
        state.pass.secret().as_str(),
    )
}

/// The parts or the line typed on a form other than words, put together as the key they make.
pub(crate) fn form(state: &State, cx: &Ctx<'_>) -> Option<Problem> {
    // The seed a share set makes costs work: none is done where no slot is checked.
    if !applies(state) {
        return None;
    }
    let pass = state.pass.secret().as_str();
    match state.form() {
        Form::Slip39 => {
            let seed = faraday_keys::operations::slip39_seed(
                cx.compute,
                state.parts.slip39(),
                pass.as_bytes(),
            )
            .ok()?;
            refusal(state, cx, || Material::Seed(&seed), "")
        }
        Form::Codex32 => {
            let seed = faraday_keys::operations::codex32_seed(state.parts.codex32()).ok()?;
            refusal(state, cx, || Material::Seed(&seed), "")
        }
        Form::Xor => {
            let m = state.parts.xor_words().ok()?;
            refusal(state, cx, || Material::Words(&m), pass)
        }
        Form::Xprv => refusal(state, cx, || Material::Xprv(state.line().trim()), ""),
        Form::HexSeed => {
            let seed = faraday_keys::xprv::parse_hex_seed(state.line().trim()).ok()?;
            refusal(state, cx, || Material::Seed(&seed), "")
        }
        // Words and Electrum's words are checked against the slot as they are added.
        Form::Words | Form::Krux | Form::Electrum => None,
    }
}
