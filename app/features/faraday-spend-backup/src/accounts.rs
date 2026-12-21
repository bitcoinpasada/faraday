//! A Coldcard export of a single-sig and a silent payments account, taken on the tab: which of the
//! two loads is the person's choice, asked on the account sheet and kept for the session
//! (`main`'s `account_of`, `account_may_differ`).

use faraday_crypto::work::Compute;
use faraday_kernel::session::WalletSource;
use faraday_kernel::{FlowFx, plain_at_lock};
use faraday_present::account::{Account, AccountAsk, ask_of};
use faraday_text::Text;

use crate::SpendBackup;

type Fx = FlowFx<SpendBackup>;

/// The export that waits for its account, and the accounts chosen here in this session. Public
/// text only.
#[derive(Default)]
pub struct Accounts {
    waits: Option<Waits>,
    /// Each choice, by the single-sig account's descriptor.
    chosen: Vec<(Text, Account)>,
}

struct Waits {
    ask: AccountAsk,
    name: Option<Text>,
    source: WalletSource,
}

plain_at_lock!(Accounts);

impl Accounts {
    /// The export the account sheet asks about.
    pub(crate) fn asked(&self) -> Option<&AccountAsk> {
        self.waits.as_ref().map(|w| &w.ask)
    }

    /// The sheet goes with nothing chosen; whether one was up.
    pub(crate) fn forget_asked(&mut self) -> bool {
        self.waits.take().is_some()
    }

    /// The choices alone, for a tab begun again in the same session.
    pub(crate) fn carry(&mut self) -> Accounts {
        Accounts {
            waits: None,
            chosen: core::mem::take(&mut self.chosen),
        }
    }

    /// The account chosen before for the export of `ask`.
    pub(crate) fn settled(&self, ask: &AccountAsk) -> Option<Account> {
        let key = ask.single().same_text();
        let kept = self.chosen.iter().find(|(k, _)| *k == key);
        kept.map(|(_, account)| *account)
    }
}

/// Costs what `ask_of` costs. The question of the export `text`, called `name`: none for any other
/// file, nor where one of the two accounts is refused, which leaves the file to the one reader of
/// wallet files: it takes the single-sig account, or refuses the file.
pub(crate) fn two_accounts(c: &Compute, name: &Text, text: &Text) -> Option<AccountAsk> {
    ask_of(c, name, text).ok().flatten()
}

impl SpendBackup {
    /// Costs what `add_policy` costs. The wallet of an export of two accounts: the account chosen
    /// before in this session, else the export waits on the account sheet.
    pub(crate) fn add_account(
        &mut self,
        ask: AccountAsk,
        name: Option<Text>,
        source: WalletSource,
    ) -> Fx {
        match self.accounts.settled(&ask) {
            Some(account) => self.add_policy(ask.chosen(account), name, source),
            None => {
                self.accounts.waits = Some(Waits { ask, name, source });
                Fx::none()
            }
        }
    }

    /// An account is chosen on the sheet: it is kept for the session, and its wallet goes to the
    /// session.
    pub(crate) fn account_chosen(&mut self, account: Account) -> Fx {
        let Some(Waits { ask, name, source }) = self.accounts.waits.take() else {
            return Fx::none();
        };
        let key = ask.single().same_text();
        self.accounts.chosen.push((key, account));
        self.add_policy(ask.chosen(account), name, source)
    }
}
