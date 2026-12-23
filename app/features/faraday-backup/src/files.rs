//! The checklist's wallet sheets and public files (`docs/WALLETS.md` §13): **Make it** (the
//! wallet's backup sheet) or **Make them** (its split sheets, or the public files the plan's
//! software reads) asks Public files to make them into the Outbox. The item is done while the files
//! the plan and the wallet ask for now are in the Outbox, each as it was made (`main`'s rule, but
//! for a file written out on a stick visit, which `main` counts): files made for other answers, for
//! the wallet's old name or before another of its keys was loaded are not they, nor is a file
//! renamed or replaced since. Lock and write looks for them again and hands over their names.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::{Ctx, FileId, FlowFx, JobKind, View, WalletId};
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

/// The items done by their files.
pub(crate) const FILE_ITEMS: [Item; 3] = [Item::Sheets, Item::PublicFiles, Item::SeedFiles];

/// What of the plan a wallet's files are made by: files made for another answer are not the
/// plan's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FilesFor {
    /// The sheet of the wallet of this name whole, or its split sheets with this many keys left off
    /// each.
    Sheets(Text, Option<usize>),
    /// The files of the wallet of this name that this software reads, in this form, and the account
    /// key files of these keys.
    Public(Text, [bool; 5], [bool; 2], Vec<Fingerprint>),
}

/// The files one Make of an item put in the Outbox.
#[derive(Debug, Clone)]
pub(crate) struct MadeFiles {
    /// The item.
    item: Item,
    /// What they were made for.
    made_for: FilesFor,
    /// Each file's name, and which file of the Outbox it is.
    files: Vec<(Text, FileId)>,
}

impl FilesFor {
    /// Whether files made for this are what `now` asks for: the same, but that a key which has left
    /// since asks for nothing.
    pub(crate) fn serves(&self, now: &FilesFor) -> bool {
        match (self, now) {
            (FilesFor::Public(n, s, f, made), FilesFor::Public(name, software, form, keys)) => {
                (n, s, f) == (name, software, form) && keys.iter().all(|k| made.contains(k))
            }
            _ => self == now,
        }
    }
}

impl BackUp {
    /// What `item`'s files are made by, as the answers, the wallet's name and the keys loaded stand.
    fn files_for(&self, item: Item, view: &View<'_>) -> FilesFor {
        let a = self.answers();
        let name = self.wallet_name(view).cloned().unwrap_or_default();
        if item != Item::PublicFiles {
            return FilesFor::Sheets(name, (a.split && self.shape().splits).then_some(a.omit));
        }
        // A wallet of one key has no account key file.
        let seeds = (0..self.shape().seeds.len()).filter(|_| self.shape().multi());
        let keys = seeds
            .filter_map(|i| self.fingerprint_of(i))
            .filter(|&fp| view.session.keys().position(fp).is_some())
            .collect();
        FilesFor::Public(name, a.software, a.form_in(self.shape()), keys)
    }

    /// The names of `item`'s files in the Outbox: every file the plan asks for now, each as it was
    /// made, under the name it was made under. None while one is missing, was made for something
    /// else, or was replaced or renamed since.
    pub(crate) fn files_out(&self, item: Item, view: &View<'_>) -> Option<Vec<Text>> {
        if item == Item::SeedFiles {
            return self.seed_files_out(view);
        }
        let now = self.files_for(item, view);
        let outbox = view.session.outbox();
        let there = |(name, id): &(Text, FileId)| {
            let mut files = outbox.iter();
            files.any(|f| f.id == *id && f.name.as_str() == name.as_str())
        };
        let mut made = self.marks().files.iter();
        made.find(|m| {
            m.item == item
                && m.made_for.serves(&now)
                && !m.files.is_empty()
                && m.files.iter().all(there)
        })
        .map(|m| m.files.iter().map(|(n, _)| n.clone()).collect())
    }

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
    pub(crate) fn make_files(
        &mut self,
        item: Item,
        cx: &Ctx<'_>,
    ) -> Result<FlowFx<BackUp>, Refusal> {
        if let Some(why) = self.files_refusal(item, &cx.view) {
            return Err(why);
        }
        if making(&cx.view) {
            return Ok(FlowFx::<BackUp>::none());
        }
        let wallet = self.wallet().ok_or(Refusal::NoWallet)?;
        self.marks_mut().asked = Some((item, self.files_for(item, &cx.view)));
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
    /// the item is read done by, from now on, while the plan is what they were made for. Files
    /// this backup did not ask for are not known to be the plan's.
    pub(crate) fn files_listed(
        &mut self,
        wallet: WalletId,
        item: Item,
        names: Vec<Text>,
        cx: &Ctx<'_>,
    ) {
        if self.wallet() != Some(wallet) {
            return;
        }
        let marks = self.marks_mut();
        let Some((_, made_for)) = marks.asked.take_if(|(i, _)| *i == item) else {
            return;
        };
        let outbox = cx.view.session.outbox();
        let files = names.into_iter().map(|n| {
            let mut all = outbox.iter();
            let id = all.find(|f| f.name.as_str() == n.as_str())?.id;
            Some((n, id))
        });
        // One that did not go out leaves the item to do.
        let files = files.collect::<Option<Vec<_>>>().unwrap_or_default();
        marks
            .files
            .retain(|m| m.item != item || m.made_for != made_for);
        marks.files.push(MadeFiles {
            item,
            made_for,
            files,
        });
        self.files_reread(cx);
    }

    /// The items done by their files: those whose files, made for the plan as it stands, are each
    /// in the Outbox now.
    pub(crate) fn files_reread(&mut self, cx: &Ctx<'_>) {
        let out: Vec<Item> = FILE_ITEMS
            .into_iter()
            .filter(|&i| self.files_out(i, &cx.view).is_some())
            .collect();
        if out != self.marks().out {
            self.marks_mut().out = out;
            self.remark();
        }
    }
}
