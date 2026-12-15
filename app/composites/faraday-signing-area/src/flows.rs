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

impl State {
    /// The spend under way, as the session's needs count it (`wallets_needing`).
    #[must_use]
    pub fn spending(&self) -> Option<faraday_kernel::session::SpendUnder> {
        self.spend.inner().under_way()
    }

    /// The open spend: the wallet it spends from, where one is loaded, and whether its
    /// transaction is finished.
    #[must_use]
    pub fn spend_open(&self) -> Option<(Option<faraday_kernel::WalletId>, bool)> {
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
