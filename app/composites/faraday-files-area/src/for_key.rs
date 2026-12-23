//! What Add a key was begun for decides whether a key a file of its stick visit makes loads
//! (`main`'s `load_key_for`): a seed that is none of the wallet Restore's open slot is of, or not
//! the key of a wallet's one empty slot, is refused before it loads, as one typed is.

use faraday_kernel::Ctx;
use faraday_kernel::shared::session::KeyInput;
use faraday_keys::identity::{self, Material};
use faraday_strings::EN;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_ways_in::{SlotRefusal, Wants};

/// Costs what the key's own form costs to work out (a PBKDF2 for words, a recovery for shares),
/// and a key derivation for each slot of the seed's fingerprint, where a slot is checked. Why the
/// key `key` makes with `pass` is not taken for what `wants` says, in the person's words, if it is
/// not. Every kind a key is given as is named here, so one added later is checked too. What makes
/// no key is the session's to refuse, but for a codex32 set short of its count: an open vault's
/// strings could complete it there, into a key nobody checked, so it is refused here.
pub(crate) fn not_the_slots(
    wants: &Wants,
    key: &KeyInput,
    pass: &str,
    cx: &Ctx<'_>,
) -> Option<Text> {
    if !wants.checks() {
        return None;
    }
    let c = cx.compute;
    match key {
        KeyInput::Words(words) => {
            let words = faraday_keys::words::parse_in_any_list(c, words.as_str())?;
            refusal(wants, || Material::Words(&words), pass, cx)
        }
        KeyInput::Electrum(words) => {
            refusal(wants, || Material::Electrum(words.as_str()), pass, cx)
        }
        KeyInput::Xprv(line) => refusal(wants, || Material::Xprv(line.as_str().trim()), "", cx),
        KeyInput::Seed(seed) => refusal(wants, || Material::Seed(seed.expose()), "", cx),
        KeyInput::Shares(shares) if codex32(shares) => {
            let mut set = Vec::with_capacity(shares.len());
            for share in shares {
                set.push(faraday_intake::codex32::share(share.as_str()).ok()?);
            }
            match faraday_keys::operations::codex32_seed(&set) {
                Ok(seed) => refusal(wants, || Material::Seed(&seed), "", cx),
                Err(e) => Some(Text::fill(
                    EN.forms_the_strings_do,
                    &[&faraday_strings::bip::codex32_error(&e)],
                )),
            }
        }
        KeyInput::Shares(shares) => {
            let mut set = Vec::with_capacity(shares.len());
            for share in shares {
                set.push(faraday_intake::slip39_share(share.as_str()).ok()?);
            }
            let seed = faraday_keys::operations::slip39_seed(c, &set, pass.as_bytes()).ok()?;
            refusal(wants, || Material::Seed(&seed), "", cx)
        }
        // A corrected string's key is the key inside, checked as it is without its mark.
        KeyInput::Corrected(key, _) => not_the_slots(wants, key, pass, cx),
        // A set made on this device comes from no file.
        KeyInput::Codex32(_) => Some(Text::of(EN.app_not_wallet_key)),
    }
}

/// Whether the shares are codex32 strings, told as the session tells them.
fn codex32(shares: &[SecretText]) -> bool {
    shares.first().is_some_and(|s| {
        let s = s.as_str().trim();
        s.get(..3).is_some_and(|p| p.eq_ignore_ascii_case("ms1"))
    })
}

/// Costs what `material` costs to make a key of, twice where a slot names its fingerprint.
fn refusal<'a>(
    wants: &Wants,
    material: impl Fn() -> Material<'a>,
    pass: &str,
    cx: &Ctx<'_>,
) -> Option<Text> {
    let network = cx.view.session.keys().network();
    let got = identity::fingerprint(cx.compute, material(), pass, network)?;
    let at = |path: &faraday_bip::bitcoin::bip32::DerivationPath| {
        identity::xpub_at(cx.compute, material(), pass, network, path)
    };
    wants.refusal(got, Some(&at)).map(|why| {
        Text::of(match why {
            SlotRefusal::NotAKey => EN.app_not_wallet_key,
            SlotRefusal::EverySlot => EN.restore_refusal_every,
        })
    })
}
