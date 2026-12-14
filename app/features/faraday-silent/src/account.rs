//! The account sheet (`docs/INTEROP.md` §5, BIP-392 sp(); `main`'s account dialog): a Coldcard
//! export holding a single-sig account and a silent payments account, and which of the two
//! loads. Neither is the default; Cancel, Escape and the scrim add neither. The loader that met
//! the export holds the ask and places [`dialog`] among its sheets, so no screen builds one of
//! its own.

use faraday_bip::policy::WalletPolicy;
use faraday_intake::wallet::Account as Read;
use faraday_kernel::Public;
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{ButtonModel, ButtonsModel, ChoiceModel, Offered, OptionRow, Shown, Style};
use faraday_port::Text;
use faraday_port::values::Anchor;
use faraday_strings::Strings;

/// Where the account sheet's scroll stands.
pub(crate) const SCROLL: Anchor = Anchor {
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

    /// The wallet of `account`, the ask ended.
    #[must_use]
    pub fn chosen(self, account: Account) -> WalletPolicy {
        match account {
            Account::SingleSig => self.single,
            Account::Silent => self.silent,
        }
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
    let body = vec![
        Block::Headline(Shown::plain(s.wallet_account_head)),
        Block::Fact {
            label: Shown::plain(s.wallet_account_line),
            value: Shown::made(Text::of(ask.name.as_str())),
            mono: false,
        },
        Block::Choose(ChoiceModel {
            rows: vec![
                row(
                    Text::fill(s.wallet_account_single, &[ask.single_bip.as_str()]),
                    Account::SingleSig,
                ),
                row(Text::of(s.wallet_account_silent), Account::Silent),
            ],
            more: None,
            enabled,
        }),
    ];
    DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(body),
            foot: ButtonsModel::row(vec![ButtonModel {
                label: Shown::plain(s.wallet_account_cancel),
                style: Style::Text,
                offered: Offered::Yes(cancel.clone()),
                chosen: false,
                icon: None,
            }]),
            beside: Some(cancel.clone()),
            close: faraday_organisms::Close::Press(cancel),
            scroll: SCROLL,
        },
        want: 0.0,
    }
}
