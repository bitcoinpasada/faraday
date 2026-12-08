use faraday_kernel::{AtLock, Carried, Ctx, Feature, Public};

/// What Spend's start tells, in its own messages: after a move, its page and the PSBT it carried.
pub(crate) type SpendFx = faraday_kernel::Effects<
    <faraday_spend::Spend as Feature>::Msg,
    <faraday_spend::Spend as Feature>::Out,
>;

/// The child whose scan is in flight: the camera's answer is its, once.
#[derive(Public, Copy, PartialEq, Eq)]
pub(crate) enum Asker {
    Decode,
    /// Check a signer's Sent or Returned card.
    Signer,
    Message,
    CheckMessage,
    /// Spend's Collect: another device's copy of the PSBT.
    Spend,
}

/// The area's state.
#[derive(AtLock)]
pub struct State {
    #[lock(kept)]
    pub(crate) spend: faraday_spend::State,
    #[lock(kept)]
    pub(crate) decode: faraday_decode::State,
    #[lock(kept)]
    pub(crate) messages: faraday_messages::State,
    /// A scan is in flight: the answer is its asker's, once. A name, no secret.
    #[lock(public)]
    pub(crate) scan: Option<Asker>,
}

impl State {
    /// Every child started from what the last build carried, and what Spend's start tells: after
    /// a move, its page and the PSBT it carried. The other children's starts tell nothing yet.
    pub(crate) fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, SpendFx) {
        let (spend, spend_fx) = <faraday_spend::Spend as Feature>::start(carried, cx);
        let state = State {
            spend,
            decode: <faraday_decode::Decode as Feature>::start(carried, cx).0,
            messages: <faraday_messages::Messages as Feature>::start(carried, cx).0,
            scan: None,
        };
        (state, spend_fx)
    }
}
