use core::marker::PhantomData;

use faraday_strings::EN;
use faraday_text::Text;

use crate::entries::Entry;

/// What `present` works out for the screen (04 §2): every wallet known, and the one shown.
pub struct Model<'s> {
    /// The wallets of the list.
    pub entries: Vec<Entry>,
    /// The wallet shown, as an index into `entries`, held to the list.
    pub at: usize,
    /// The words the page draws (the page names no string).
    pub words: Words,
    /// Which of the page's ways in have their child built.
    pub ways: crate::Ways,
    pub(crate) held: PhantomData<&'s ()>,
}

/// The page's words: fixed labels, and the two made from what is shown.
pub struct Words {
    pub wallet: &'static str,
    pub no_plan: &'static str,
    pub no_wallet: &'static str,
    pub open_wallet: &'static str,
    pub back_up: &'static str,
    pub make: &'static str,
    pub restore: &'static str,
    pub previous: &'static str,
    pub next: &'static str,
    /// "Wallet 2 of 3".
    pub count: Text,
    /// "Unlock Main", for the wallet shown when a locked vault holds it.
    pub unlock: Option<Text>,
}

impl Model<'_> {
    /// The model of `entries` with the wallet at `at` shown, held to the list.
    pub(crate) fn of(entries: Vec<Entry>, at: usize, ways: crate::Ways) -> Model<'static> {
        let at = at.min(entries.len().saturating_sub(1));
        let words = Words {
            wallet: EN.backups_wallet,
            no_plan: EN.backups_no_backup_plan,
            no_wallet: EN.backups_no_wallet,
            open_wallet: EN.backups_open_wallet,
            back_up: EN.backups_back_up,
            make: EN.start_make_a_new_wallet,
            restore: EN.start_restore_an_existing,
            previous: EN.backups_previous,
            next: EN.backups_next,
            count: Text::fill(
                EN.backups_wallet_count,
                &[
                    Text::num(at as u64 + 1).as_str(),
                    Text::num(entries.len() as u64).as_str(),
                ],
            ),
            unlock: entries
                .get(at)
                .and_then(|e| e.unlock.as_ref())
                .map(|v| Text::fill(EN.step_unlock, &[v.as_str()])),
        };
        Model {
            entries,
            at,
            words,
            ways,
            held: PhantomData,
        }
    }
}
