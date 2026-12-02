use faraday_kernel::{AtLock, Carried, Ctx, Feature, Public};

/// The child whose scan is in flight: the camera's answer is its, once.
#[derive(Public, Copy, PartialEq, Eq)]
pub(crate) enum Asker {
    Decode,
    Message,
    CheckMessage,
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
    /// Every child started from what the last build carried; what a child's start tells is
    /// nothing yet.
    pub(crate) fn start(carried: &mut Carried, cx: &Ctx<'_>) -> State {
        State {
            spend: <faraday_spend::Spend as Feature>::start(carried, cx).0,
            decode: <faraday_decode::Decode as Feature>::start(carried, cx).0,
            messages: <faraday_messages::Messages as Feature>::start(carried, cx).0,
            scan: None,
        }
    }
}
