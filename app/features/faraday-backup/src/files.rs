//! The checklist's wallet sheets and public files (`docs/WALLETS.md` §13): **Make it** (the
//! wallet's backup sheet) or **Make them** (its split sheets, or the public files the plan's
//! software reads) asks Public files to make them into the Outbox, and the item is done while
//! every file it put there is in the Outbox (`main`'s rule).

use faraday_kernel::{Ctx, FlowFx, JobKind, View, WalletId};
use faraday_plan::Item;
use faraday_text::Text;

use crate::{BackUp, Out, Refusal};

/// The job Public files makes a wallet's files on, whose busy line the flow draws.
pub(crate) const MAKE: JobKind = JobKind("public_files.make");

/// Whether a wallet's files are being made.
pub(crate) fn making(view: &View<'_>) -> bool {
    view.running.iter().any(|j| j.kind == MAKE)
}

/// What an item's Make is called: one file, or several.
pub(crate) enum Make {
    /// The wallet's backup sheet.
    It,
    /// The split sheets, or the public files.
    Them,
}

impl BackUp {
    /// Whether `item`'s row is done.
    pub(crate) fn item_done(&self, item: Item) -> bool {
        self.index_of(item)
            .and_then(|n| self.rows().get(n))
            .is_some_and(|r| r.done)
    }

    /// Whether `item`'s Make makes one file or several.
    pub(crate) fn files_make(&self, item: Item) -> Make {
        if item == Item::Sheets && !(self.answers().split && self.shape().splits) {
            Make::It
        } else {
            Make::Them
        }
    }

    /// Why `item`'s Make does not start: the wallet is gone, or the item waits for another.
    pub(crate) fn files_refusal(&self, item: Item, view: &View<'_>) -> Option<Refusal> {
        if self.index_of(item).is_none_or(|n| !self.reachable(n)) {
            return self.open_refusal(item);
        }
        self.wallet()
            .filter(|&id| view.session.wallet(id).is_some())
            .is_none()
            .then_some(Refusal::NoWallet)
    }

    /// **Make it** or **Make them** on `item`: Public files makes its files as the answers stand.
    pub(crate) fn make_files(&self, item: Item, cx: &Ctx<'_>) -> Result<FlowFx<BackUp>, Refusal> {
        if let Some(why) = self.files_refusal(item, &cx.view) {
            return Err(why);
        }
        if making(&cx.view) {
            return Ok(FlowFx::<BackUp>::none());
        }
        let wallet = self.wallet().ok_or(Refusal::NoWallet)?;
        let a = self.answers();
        Ok(FlowFx::<BackUp>::none().out(Out::MakeFiles {
            wallet,
            item,
            split: a.split && self.shape().splits,
            software: a.software,
            form: a.form_in(self.shape()),
            omit: a.omit,
        }))
    }

    /// Public files put `item`'s files for `wallet` in the Outbox under `names`: they are what
    /// the item is read done by, from now on.
    pub(crate) fn files_listed(
        &mut self,
        wallet: WalletId,
        item: Item,
        names: Vec<Text>,
        cx: &Ctx<'_>,
    ) {
        if self.wallet() != Some(wallet) || !matches!(item, Item::Sheets | Item::PublicFiles) {
            return;
        }
        let marks = self.marks_mut();
        marks.files.retain(|(i, _)| *i != item);
        marks.files.push((item, names));
        self.files_reread(cx);
    }

    /// The items done by their files: those whose files are each in the Outbox now.
    pub(crate) fn files_reread(&mut self, cx: &Ctx<'_>) {
        let outbox = cx.view.session.outbox();
        let mut out: Vec<Item> = self
            .marks()
            .files
            .iter()
            .filter(|(_, names)| {
                !names.is_empty()
                    && names
                        .iter()
                        .all(|n| outbox.iter().any(|f| f.name.as_str() == n.as_str()))
            })
            .map(|(i, _)| *i)
            .collect();
        // The seeds' files are named by the seed: each in the Outbox as a secret.
        if self.seed_files_out(&cx.view) {
            out.push(Item::SeedFiles);
        }
        if out != self.marks().out {
            self.marks_mut().out = out;
            self.remark();
        }
    }
}
