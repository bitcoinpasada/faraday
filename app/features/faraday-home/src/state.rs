use faraday_kernel::AtLock;

/// What Home keeps: nothing. The jobs and the flows in progress are the frame's facts, read as it
/// hands them in.
#[derive(AtLock)]
pub struct State {}

impl State {
    pub(crate) fn new() -> State {
        State {}
    }
}
