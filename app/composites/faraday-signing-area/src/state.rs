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
    /// Whether `page`'s step has a press that draws the system's randomness.
    #[must_use]
    pub fn draws_at_press(&self, page: crate::Page) -> bool {
        match page {
            crate::Page::Spend => self.spend.inner().draws_at_press(),
            _ => false,
        }
    }

    /// The number of the step an open spend stands at, and its steps' numbers in order; none with
    /// no spend open.
    #[must_use]
    pub fn spend_step(&self) -> Option<(u8, Vec<u8>)> {
        self.spend.inner().step_numbers()
    }

    /// The guide's section of the card the page on show stands at: the open flow's step, none
    /// where the guide's page has no section for it.
    #[must_use]
    pub fn guide_part(&self, page: crate::Page) -> Option<&'static str> {
        use crate::Page as P;
        match page {
            P::Spend => self.spend.guide_part(),
            P::Decode => self.decode.decode_guide_part(),
            P::NonceCheck => self.decode.nonce_guide_part(),
            P::SignerCheck => self.decode.signer_guide_part(),
            P::Message => self.messages.sign_guide_part(),
            P::CheckMessage => self.messages.check_guide_part(),
        }
    }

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
