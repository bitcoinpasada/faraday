//! The flows in progress the area holds, for the destinations' counts (`docs/FLOWS.md`, "Flows
//! in progress"): both stand under Wallets.

use crate::State;

/// Costs a PSBT's parse and what a script's derivation costs. The name of the loaded wallet the PSBT
/// `code` spends from.
#[must_use]
pub fn spends_from(cx: &faraday_kernel::Ctx<'_>, code: &[u8]) -> Option<faraday_text::Text> {
    faraday_spend::spends_from(cx, code)
}

/// Whether Sign a message has a wallet to offer now: single-key, its key loaded and not waiting for
/// its backup (`main`'s `message_offered`). A lookup.
#[must_use]
pub fn offers_message(view: &faraday_kernel::View<'_>) -> bool {
    faraday_messages::offers(view)
}

impl State {
    /// Whether Sign a message can begin with `text` and lose nothing.
    ///
    /// # Errors
    /// Why it cannot.
    pub fn takes_message(
        &self,
        text: &faraday_text::secret::SecretText,
    ) -> Result<(), faraday_messages::SignRefusal> {
        self.messages.takes_text(text)
    }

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

impl State {
    /// The spend under way, as the session's needs count it (`wallets_needing`).
    #[must_use]
    pub fn spending(&self) -> Option<faraday_kernel::session::SpendUnder> {
        self.spend.inner().under_way()
    }

    /// The open spend, finished or not, as Spend from a backup follows it.
    #[must_use]
    pub fn spend_open(&self) -> Option<faraday_kernel::session::SpendOpen> {
        self.spend.inner().spends()
    }

    /// Costs a PSBT's parse. The spend under way, when `bytes` read as another device's copy of
    /// its transaction (Home's Scan of a PSBT adds it to the signatures).
    #[must_use]
    pub fn spend_copy(
        &self,
        cx: &faraday_kernel::Ctx<'_>,
        bytes: &[u8],
    ) -> Option<faraday_kernel::session::SpendUnder> {
        let spend = self.spend.inner();
        spend.holds_copy(cx, bytes).then(|| spend.under_way())?
    }
}
