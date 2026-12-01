use faraday_kernel::{AtLock, Carried, Ctx, Feature};

/// Whether a child is built: its `update`, `notice`, `refuses` and `carry` are no longer stubs.
/// A child that is not built is told nothing and answers nothing, so no message or notice of
/// its reaches a `todo!()`; the ticket that builds a child sets its line to `true` (09 §4.6).
pub(crate) mod built {
    pub(crate) const SPEND: bool = false;
    pub(crate) const DECODE: bool = true;
    pub(crate) const MESSAGES: bool = false;
}

#[derive(AtLock)]
pub struct State {
    #[lock(kept)]
    pub(crate) spend: faraday_spend::State,
    #[lock(kept)]
    pub(crate) decode: faraday_decode::State,
    #[lock(kept)]
    pub(crate) messages: faraday_messages::State,
    /// Decode's scan is in flight: the answer is its, once. A flag, no secret.
    #[lock(public)]
    pub(crate) decode_scan: bool,
}

impl State {
    /// Every child started from what the last build carried; what a child's start tells is
    /// nothing yet.
    pub(crate) fn start(carried: &mut Carried, cx: &Ctx<'_>) -> State {
        State {
            spend: <faraday_spend::Spend as Feature>::start(carried, cx).0,
            decode: <faraday_decode::Decode as Feature>::start(carried, cx).0,
            messages: <faraday_messages::Messages as Feature>::start(carried, cx).0,
            decode_scan: false,
        }
    }
}
