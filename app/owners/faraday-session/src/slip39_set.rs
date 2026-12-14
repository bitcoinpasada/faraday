//! `HoldShare`, `ForgetSet`: the shares of a SLIP-39 set typed into Convert, held as its source
//! (03 §7.3; `main`'s `Keys::slip39_set_hold` and `slip39_set_forget` as Convert called them).
//!
//! Holding a share is no job: nothing is stretched or decrypted, so the answer is at once. The
//! typed shares live in the key store (`Keys::slip39_set_hold`), never as a key of the session and
//! never in a state of this owner, which keeps nothing: a lock wipes them with the keys.

use faraday_crypto::Zeroizing;
use faraday_kernel::session::{self, ForgetSet, HoldShare, ShareRefusal};
use faraday_kernel::{ChangeId, Ctx, Effects};
use faraday_keys::slip39_set::SetRefused;
use faraday_text::Text;

use crate::{Msg, Out, State};
use faraday_kernel::medium::stick_in_the_way;

/// The refusal as `main`'s Convert worded it.
fn worded(why: &SetRefused) -> Text {
    let s = &faraday_strings::EN;
    match why {
        SetRefused::SelfTest => Text::of(s.vault_load_after_selftest),
        SetRefused::Stick(noun) => Text::fill(s.stick_keys_keys_load, &[noun]),
        SetRefused::Practice => Text::of(s.practice_refused),
        SetRefused::Sample => Text::of(s.published_sample_line),
        SetRefused::Share(e) => faraday_strings::bip::slip39_error(e),
        SetRefused::NotGiven => Text::of(s.convert_not_given),
        SetRefused::NoRandomness => Text::of(s.no_randomness),
        SetRefused::SameIdentifier | SetRefused::NotSameSet => Text::of(s.convert_not_same_set),
    }
}

/// A moving session takes no share.
pub(crate) fn moving(id: ChangeId) -> Effects<Msg, Out> {
    crate::update::answer(id, session::Done::HoldShare(Err(ShareRefusal::Moving)))
}

/// A share: trimmed and lowercased as `main` did, then held with the shares before it. Refused
/// before any work with a stick attached or the self-test not passed, as every way a key comes in
/// is; what the keys refuse is worded, and what was held stays.
pub(crate) fn hold(
    state: &mut State,
    id: ChangeId,
    change: HoldShare,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let refusal = if let Some(noun) = stick_in_the_way(cx.view.facts) {
        Some(Text::fill(
            faraday_strings::EN.stick_keys_keys_load,
            &[noun],
        ))
    } else if !cx.view.facts.may_load_keys() {
        Some(Text::of(faraday_strings::EN.vault_load_after_selftest))
    } else {
        None
    };
    let answer = match refusal {
        Some(line) => Err(ShareRefusal::Refused(line)),
        None => {
            let typed: Zeroizing<String> = Zeroizing::new(
                change
                    .share
                    .as_str()
                    .trim()
                    .chars()
                    .flat_map(char::to_lowercase)
                    .collect(),
            );
            state
                .store
                .keys_mut()
                .slip39_set_hold(&typed)
                .map(|_| ())
                .map_err(|why| ShareRefusal::Refused(worded(&why)))
        }
    };
    crate::update::answer(id, session::Done::HoldShare(answer))
}

/// A forget: the set held is wiped and dropped.
pub(crate) fn forget(state: &mut State, id: ChangeId, _: ForgetSet) -> Effects<Msg, Out> {
    state.store.keys_mut().slip39_set_forget();
    crate::update::answer(id, session::Done::ForgetSet(()))
}
