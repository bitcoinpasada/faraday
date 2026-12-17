//! The account sheet (`docs/INTEROP.md` §5, BIP-392 sp(); `main`'s account dialog): a Coldcard
//! export holding a single-sig account and a silent payments account, and which of the two
//! loads. Neither is the default; Cancel, Escape and the scrim add neither. Whoever reads a
//! wallet file that can be such an export reads it through [`read`] (or [`ask_of`], where the
//! text may be a piece of a wallet and not a wallet), which answers one wallet or the ask; the
//! one that holds the ask places [`dialog`] among its sheets (a step flow declares it as
//! `ShowFlow::account_line`), so no screen builds one of its own.

use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_intake::wallet::Account as Read;
use faraday_kernel::Public;
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{ButtonModel, ButtonsModel, ChoiceModel, Offered, OptionRow, Shown, Style};
use faraday_port::Text;
use faraday_port::values::Anchor;
use faraday_strings::Strings;

/// Where the account sheet's scroll stands.
pub const SCROLL: Anchor = Anchor {
    scope: "silent account",
    n: 0,
};

/// Which of the export's two accounts loads.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Account {
    /// Its single-sig account: BIP-84's, else 86's, 49's, 44's.
    SingleSig,
    /// Its silent payments account, BIP-352's.
    Silent,
}

/// An export waiting for its account: what it is called, both wallets, read once, and the
/// single-sig one's BIP as the sheet names it. Nothing here is a secret: the silent payments
/// wallet carries its scan key, which sees payments and spends none, as its file does.
#[derive(Public)]
pub struct AccountAsk {
    name: Text,
    single: WalletPolicy,
    single_bip: Text,
    silent: WalletPolicy,
}

impl AccountAsk {
    /// The ask of the export called `name` whose accounts are `read`: `None` unless they are
    /// one single-sig account and one silent payments account, an export of one account loading
    /// with no sheet.
    #[must_use]
    pub fn of(name: Text, read: Vec<Read>) -> Option<AccountAsk> {
        let mut single = None;
        let mut silent = None;
        for a in read {
            if a.policy.silent().is_some() {
                silent = Some(a.policy);
            } else {
                single = Some((a.policy, a.bip));
            }
        }
        let ((single, single_bip), silent) = (single?, silent?);
        Some(AccountAsk {
            name,
            single,
            single_bip,
            silent,
        })
    }

    /// The export's name, the file it came in.
    #[must_use]
    pub fn name(&self) -> &Text {
        &self.name
    }

    /// The single-sig account's wallet: what the export is known by.
    #[must_use]
    pub fn single(&self) -> &WalletPolicy {
        &self.single
    }

    /// The wallet of `account`, the ask ended.
    #[must_use]
    pub fn chosen(self, account: Account) -> WalletPolicy {
        match account {
            Account::SingleSig => self.single,
            Account::Silent => self.silent,
        }
    }
}

/// What a wallet file read for its accounts came to.
#[derive(Public)]
pub enum Wallet {
    /// One wallet: the file holds one account, or is no export of two.
    One(Box<WalletPolicy>),
    /// A Coldcard export of a single-sig and a silent payments account: the person is asked
    /// which loads.
    Ask(Box<AccountAsk>),
}

/// Costs what `faraday_intake::wallet::coldcard_accounts` costs for an export. The ask of the
/// Coldcard export `text`, called `name`: `Some` for an export of a single-sig and a silent
/// payments account, `None` for any other text, which the caller reads as it reads any text.
/// The one place a wallet file's two accounts are told.
///
/// # Errors
///
/// The refusal of an export one of whose accounts is refused: the file is refused, with that
/// account's line, where [`faraday_intake::wallet::read_wallet`] would take the single-sig one.
pub fn ask_of(
    c: &Compute,
    name: &Text,
    text: &str,
) -> Result<Option<AccountAsk>, faraday_intake::wallet::Refusal> {
    match faraday_intake::wallet::coldcard_accounts(c, text) {
        Some(Err(why)) => Err(why),
        Some(Ok(read)) => Ok(AccountAsk::of(name.clone(), read)),
        None => Ok(None),
    }
}

/// Costs what `faraday_intake::wallet::read_wallet` costs, and a read of both accounts of a
/// Coldcard export. The wallet file `text`, called `name`: its wallet, or the ask where it holds
/// two accounts.
///
/// # Errors
///
/// The refusal of what is no wallet this build reads, or of an export one of whose accounts is
/// refused.
pub fn read(
    c: &Compute,
    name: &Text,
    text: &str,
) -> Result<Wallet, faraday_intake::wallet::Refusal> {
    match ask_of(c, name, text)? {
        Some(ask) => Ok(Wallet::Ask(Box::new(ask))),
        None => faraday_intake::wallet::read_wallet(c, text).map(|p| Wallet::One(Box::new(p))),
    }
}

/// The dialog of `ask` (Material 3's basic dialog): the head, the line naming the export, the
/// two accounts as a list of options neither of which is on, each sending `choose` of its
/// account where `enabled`; Cancel is the dialog's action and its close, `cancel`. A lookup.
#[must_use]
pub fn dialog<'s, A: Clone>(
    ask: &AccountAsk,
    s: &'static Strings,
    (choose, enabled): (impl Fn(Account) -> A, bool),
    cancel: A,
) -> DialogModel<'s, A> {
    let row = |name: Text, account: Account| OptionRow {
        name: Shown::made(name),
        line: Shown::plain(""),
        on: false,
        press: choose(account),
        tip: None,
    };
    // A text read off a scan came in no file: the line naming the export is left out.
    let named = (!ask.name.is_empty()).then(|| Block::Fact {
        label: Shown::plain(s.wallet_account_line),
        value: Shown::made(Text::of(ask.name.as_str())),
        mono: false,
    });
    let body: Vec<_> = core::iter::once(Block::Headline(Shown::plain(s.wallet_account_head)))
        .chain(named)
        .chain(core::iter::once(Block::Choose(ChoiceModel {
            rows: vec![
                row(
                    Text::fill(s.wallet_account_single, &[ask.single_bip.as_str()]),
                    Account::SingleSig,
                ),
                row(Text::of(s.wallet_account_silent), Account::Silent),
            ],
            more: None,
            enabled,
        })))
        .collect();
    DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(body),
            foot: ButtonsModel::row(vec![ButtonModel::new(
                Shown::plain(s.wallet_account_cancel),
                Style::Text,
                Offered::Yes(cancel.clone()),
            )]),
            beside: Some(cancel.clone()),
            close: faraday_organisms::Close::Press(cancel),
            scroll: SCROLL,
        },
        want: 0.0,
    }
}
