//! A register sheet's ticks for a wallet the Wallets feature does not hold yet (spec 03's wallets
//! area): the session adds a registered wallet, and the Wallets feature holds it only once its
//! `WalletCame` reaches it, so ticks sent before that would be refused as `Gone` and lost. They
//! wait here and go to the Wallets feature as the wallet comes; a wallet that leaves first takes
//! its ticks with it, and a lock loses them all.

use faraday_kernel::{AtLock, WalletId, plain_at_lock};

/// A register sheet's ticks for one wallet, as the Wallets feature's own message.
struct Waiting {
    wallet: WalletId,
    ticked: faraday_wallets::Msg,
}

// A wallet's id and the keys a sheet ticked hold no secret; the list that holds them is emptied
// at a lock.
plain_at_lock!(Waiting);

/// The ticks waiting, in the order they came. Nothing here is secret; a lock loses it.
#[derive(Default, AtLock)]
pub(crate) struct TicksWaiting {
    #[lock(session)]
    waiting: Vec<Waiting>,
}

impl TicksWaiting {
    /// The ticks of `msg` wait for wallet `wallet` to come.
    pub(crate) fn hold(&mut self, wallet: WalletId, msg: faraday_wallets::Msg) {
        self.waiting.push(Waiting {
            wallet,
            ticked: msg,
        });
    }

    /// Wallet `wallet` came: the ticks that waited for it, in the order they came, taken out.
    pub(crate) fn came(&mut self, wallet: WalletId) -> Vec<faraday_wallets::Msg> {
        let (now, rest): (Vec<Waiting>, Vec<Waiting>) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|w| w.wallet == wallet);
        self.waiting = rest;
        now.into_iter().map(|w| w.ticked).collect()
    }

    /// Wallet `wallet` left: the ticks that waited for it go.
    pub(crate) fn gone(&mut self, wallet: WalletId) {
        self.waiting.retain(|w| w.wallet != wallet);
    }

    /// How many register sheets' ticks wait.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.waiting.len()
    }
}
