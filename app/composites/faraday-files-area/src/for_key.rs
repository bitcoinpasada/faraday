//! What Add a key was begun for decides whether a key file brought in from its stick visit loads
//! (`main`'s `load_key_for`): a seed that is none of the wallet Restore's open slot is of is
//! refused before it loads, as one typed is.

use faraday_kernel::Ctx;
use faraday_kernel::shared::session::KeyInput;
use faraday_keys::identity::{self, Material};
use faraday_strings::EN;
use faraday_text::Text;
use faraday_ways_in::{SlotRefusal, Wants};

/// Costs a PBKDF2, and a key derivation for each slot of the seed's fingerprint, where a slot is
/// checked. Why the words of `key` with `pass` are not taken for what `wants` says, in the
/// person's words, if they are not. Words that do not read are the session's to refuse.
pub(crate) fn not_the_slots(
    wants: &Wants,
    key: &KeyInput,
    pass: &str,
    cx: &Ctx<'_>,
) -> Option<Text> {
    let KeyInput::Words(words) = key else {
        return None;
    };
    if !wants.checks() {
        return None;
    }
    let words = faraday_keys::words::parse_in_any_list(cx.compute, words.as_str())?;
    let network = cx.view.session.keys().network();
    let got = identity::fingerprint(cx.compute, Material::Words(&words), pass, network)?;
    let at = |path: &faraday_bip::bitcoin::bip32::DerivationPath| {
        identity::xpub_at(cx.compute, Material::Words(&words), pass, network, path)
    };
    wants.refusal(got, Some(&at)).map(|why| {
        Text::of(match why {
            SlotRefusal::NotAKey => EN.app_not_wallet_key,
            SlotRefusal::EverySlot => EN.restore_refusal_every,
        })
    })
}
