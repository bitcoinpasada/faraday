use faraday_kernel::AtLock;

use crate::flow::Flow;

/// The feature's state: the flow, while one is open.
#[derive(AtLock)]
pub struct State {
    /// The words, the passphrase and the key the check holds.
    #[lock(typed)]
    flow: Option<Flow>,
}

impl State {
    pub(crate) fn new() -> State {
        State { flow: None }
    }

    pub(crate) fn flow(&self) -> Option<&Flow> {
        self.flow.as_ref()
    }

    pub(crate) fn flow_mut(&mut self) -> Option<&mut Flow> {
        self.flow.as_mut()
    }

    pub(crate) fn begin(&mut self, flow: Flow) {
        self.flow = Some(flow);
    }

    /// The flow ends: the words, the passphrase and the key go.
    pub(crate) fn end(&mut self) {
        if let Some(mut f) = self.flow.take() {
            AtLock::at_lock(&mut f);
        }
    }
}
