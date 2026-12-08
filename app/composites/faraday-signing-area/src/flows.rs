//! The flows in progress the area holds, for the destinations' counts (`docs/FLOWS.md`, "Flows
//! in progress"): both stand under Wallets.

use crate::State;

impl State {
    /// Whether Spend is in progress: a transaction read, or something in on What do you have.
    #[must_use]
    pub fn spend_begun(&self) -> bool {
        self.spend.begun()
    }

    /// Whether Sign a message is in progress.
    #[must_use]
    pub fn sign_begun(&self) -> bool {
        self.messages.sign_begun()
    }
}
