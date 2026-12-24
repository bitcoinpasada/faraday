//! The wallet opened from what came in: a description in Files, split sheets put together, or the
//! seeds alone (`main`'s `spend_backup_use_wallet_in`, `spend_backup_rebuild`,
//! `spend_backup_words_trial`, `spend_backup_seeds_kind`, `spend_backup_intake_file`). The session
//! holds the files, the keys and the wallets: each read and each wallet added is a change it
//! answers, under the ticket of the ask.

use faraday_bip::keys::{Fingerprint, MultisigScriptType, ScriptType};
use faraday_bip::policy::WalletPolicy;
use faraday_codec::pieces::Pieces;
use faraday_kernel::session::{
    AddRefusal, AddWallet, Arrived, ConfirmWallet, FileKind, PutInbox, ReadFile, RemoveWallet,
    WalletSource, WalletView,
};
use faraday_kernel::{Ctx, FileId, FlowFx, FlowMsg, Public, Ticket, View, WalletId, plain_at_lock};
use faraday_keys::Spec;
use faraday_port::bytes::Bytes;
use faraday_present::account::Account;
use faraday_present::confirm::WalletConfirm;
use faraday_strings::EN;
use faraday_text::{Text, text};

use crate::around::{Around, strays};
use crate::guess::{Guess, GuessWay, Kind};
use crate::intake::{AutoOpen, FileTaken, WalletFile, auto_open, file_taken, may_rebuild};
use crate::tab::{Came, Open, Page};
use crate::{Own, Refusal, SpendBackup};

type Fx = FlowFx<SpendBackup>;

/// What the wallet on its way to the session is made from.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Opens {
    /// A description in Files: the flow starts again on it where `fresh` and it is another wallet.
    File {
        /// The file.
        file: FileId,
        /// The flow was started on this file.
        fresh: bool,
    },
    /// The split sheets in Files, put together.
    Sheets,
    /// The seeds alone, this way.
    Seeds(GuessWay),
}

/// The wallet of several keys the session held back for its sheet, its rows worked out once:
/// public text only.
pub struct Sheet(pub(crate) WalletConfirm);

/// What a file read on What do you have? came to, where the list of what came in does not tell it
/// (`main`'s `spend_backup_intake_file`).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Said {
    /// A wallet's description, with a described wallet open already: it was not used.
    DescriptionNotUsed,
    /// A public key: it shows the wallet and cannot sign.
    PublicKey,
    /// A split sheet, the wallet not whole yet.
    PartRead {
        /// How many sheets are read.
        part: usize,
        /// How many of the wallet's keys they hold.
        have: usize,
        /// How many keys the wallet has.
        of: usize,
    },
}

/// The split sheets of Files read so far, put together as they come.
#[derive(Default)]
pub struct Sheets {
    read: Vec<FileId>,
    pieces: Pieces,
    /// A sheet that is not of the same wallet as the others, or no sheet at all.
    mixed: bool,
}

plain_at_lock!(Sheet, Sheets);

impl Sheets {
    /// The whole description, once every sheet it needs is in and none is another wallet's.
    pub(crate) fn whole(&self) -> Option<Text> {
        if self.mixed {
            None
        } else {
            self.pieces.whole()
        }
    }
}

impl SpendBackup {
    /// A code the intake scanner read that is kept in Files: a description, a split sheet or a
    /// PSBT. A PSBT is filed under the name a scan gives one; the others as Home's Scan names what
    /// it read.
    pub(crate) fn file_scanned(&mut self, psbt: bool, bytes: Bytes) -> Fx {
        let name = Text::of(if psbt {
            EN.scan_psbt_file
        } else {
            EN.decode_scanned_source
        });
        Fx::none().change(
            PutInbox {
                name,
                bytes,
                scanned: true,
            },
            (),
            |(), done| FlowMsg::Own(Own::Filed(done.ok().map(|a: Arrived| a.file))),
        )
    }

    /// A file the scanner filed came in: a wallet opens from it, a sheet is put together with the
    /// others, a PSBT starts the spend where the tab stands at one (`main`'s
    /// `spend_backup_intake_file`, `spend_backup_arrived`).
    pub(crate) fn filed(&mut self, file: FileId, cx: &Ctx<'_>) -> Fx {
        let Some(kind) = cx
            .view
            .session
            .inbox()
            .iter()
            .find(|f| f.id == file)
            .map(|f| f.kind)
        else {
            return Fx::none();
        };
        self.came_in(Came::File(file));
        let a = Around::of(self, &cx.view);
        if kind == FileKind::Psbt
            && (a.ready || self.route().is_some())
            && self.open_page() == self.bring_page()
        {
            return Fx::none().then(FlowMsg::Own(Own::UsePsbt(file)));
        }
        match file_taken(kind, a.ready, a.described) {
            FileTaken::UseWallet => self.use_file(file, false, cx),
            // A transaction shows the kind one seed alone opens as.
            FileTaken::Transaction => self.by_transaction(file, cx),
            // The sheets are read as they come (`sheets_follow`) and open the wallet once whole.
            FileTaken::Sheet | FileTaken::InFiles => Fx::none(),
            FileTaken::DescriptionRead => Fx::none().note(Said::DescriptionNotUsed),
            FileTaken::PublicKey => Fx::none().note(Said::PublicKey),
        }
    }

    /// Open the wallet in this file of Files: its bytes are asked for.
    pub(crate) fn use_file(&mut self, file: FileId, fresh: bool, cx: &Ctx<'_>) -> Fx {
        if !cx.view.session.inbox().iter().any(|f| f.id == file) {
            return Fx::none();
        }
        self.error = None;
        // Files' offer is listed once it is read: it may be another wallet's, and wait on Start
        // over's question.
        if !fresh {
            self.came_in(Came::File(file));
        }
        self.opens = Some(Opens::File { file, fresh });
        let ticket = self.reading.begin();
        Fx::none().change(ReadFile(file), ticket, |ticket, done| {
            FlowMsg::Own(Own::Read {
                ticket,
                got: done.ok(),
            })
        })
    }

    /// With no wallet open, the one description that came in opens by itself (`main`'s
    /// `spend_backup_auto_wallet`): after a lock, whose new session holds no wallet, and as the tab
    /// is shown after its wallet left. With a vault's seeds in and no wallet in any open vault, the
    /// one description of all Files does. Split sheets open theirs once read whole. Nothing where
    /// one is on its way.
    pub(crate) fn opens_itself(&mut self, cx: &Ctx<'_>) -> Fx {
        if self.on_its_way() {
            return Fx::none();
        }
        let session = cx.view.session;
        let inbox = session.inbox();
        let seeds = faraday_present::vault_keys::only_seeds(&cx.view);
        let sheet_came = self.came().iter().any(|c| match c {
            Came::File(id) => self.sheets.read.contains(id),
            Came::Seed(_) => false,
        });
        let files = session.found().wallets.iter().enumerate();
        let files = files
            .flat_map(|(same, w)| w.files.iter().map(move |id| (same, *id)))
            .filter_map(|(same, id)| {
                let index = inbox
                    .iter()
                    .position(|f| f.id == id && f.kind == FileKind::Wallet)?;
                let came = self.came().contains(&Came::File(id));
                Some(WalletFile { index, same, came })
            })
            .collect();
        match auto_open(self.route(), !session.wallets().is_empty(), seeds, files) {
            AutoOpen::Use(at) => match inbox.get(at).map(|f| f.id) {
                Some(file) => self.use_file(file, false, cx),
                None => Fx::none(),
            },
            AutoOpen::Rebuild if self.rebuilds() && (sheet_came || self.vault_lacks_wallet(cx)) => {
                self.rebuild(cx)
            }
            AutoOpen::Rebuild | AutoOpen::Nothing => Fx::none(),
        }
    }

    /// A wallet is on its way to the session, or waits on the sheet that shows its keys.
    pub(crate) fn on_its_way(&self) -> bool {
        self.reading.live() || self.adding.live() || self.sheet_up()
    }

    /// A sheet over the tab waits for its answer: the wallet's keys, or which account of an export.
    fn sheet_up(&self) -> bool {
        self.confirm.is_some() || self.accounts.asked().is_some()
    }

    /// Costs two reads of a wallet description. The file's bytes came: the wallet they describe goes
    /// to the session under the name the description carries, else the file's; one the scanner read
    /// has no file of its own to be named for, and the session names it as Home's Scan's.
    pub(crate) fn read(&mut self, ticket: Ticket, got: Option<Bytes>, cx: &Ctx<'_>) -> Fx {
        if !self.reading.take(ticket) {
            return Fx::none();
        }
        let Some(Opens::File { file, fresh }) = self.opens else {
            return Fx::none();
        };
        let held = cx.view.session.inbox().iter().find(|f| f.id == file);
        let (Some(bytes), Some(held)) = (got, held) else {
            return Fx::none();
        };
        let text = Text::from_utf8_lossy(bytes.expose());
        let two = crate::accounts::two_accounts(cx.compute, &held.name, &text);
        if fresh {
            // An export of two accounts may give the other one, unless the single-sig one is
            // settled.
            let differs = two
                .as_ref()
                .is_some_and(|ask| self.accounts.settled(ask) != Some(Account::SingleSig));
            // The file is taken when it is offered again, with the spend given up.
            if self.spend_begun() && (differs || !self.spend_is_of(&text, cx)) {
                self.opens = None;
                self.ask_start_over(true);
                return Fx::none();
            }
            self.came_in(Came::File(file));
        }
        let name = faraday_bip::multisig_config::parse_named(cx.compute, &text)
            .ok()
            .and_then(|(_, name)| name)
            .or_else(|| (!scanned(&held.name)).then(|| stem(&held.name)));
        let source = WalletSource::Named(held.name.clone());
        match two {
            Some(ask) => self.add_account(ask, name, source),
            None => self.add(&text, name, source, cx),
        }
    }

    /// Costs a read of a wallet description. Whether the open spend is of the wallet `text`
    /// describes; a text that describes none takes nothing from it, and is refused as it is read.
    fn spend_is_of(&self, text: &Text, cx: &Ctx<'_>) -> bool {
        let Ok(policy) = faraday_intake::wallet::read_wallet(cx.compute, text) else {
            return true;
        };
        self.spend()
            .and_then(|s| s.wallet)
            .and_then(|id| cx.view.session.wallet(id))
            .is_some_and(|w| w.policy.same_text() == policy.same_text())
    }

    /// The next split sheet of Files not read yet is asked for, one at a time; a sheet that went
    /// has them all read again. Asks nothing while one is on its way.
    pub(crate) fn sheets_follow(&mut self, cx: &Ctx<'_>) -> Fx {
        let inbox = cx.view.session.inbox();
        let held = |id: &FileId| {
            inbox
                .iter()
                .any(|f| f.id == *id && f.kind == FileKind::Share)
        };
        if !self.sheets.read.iter().all(held) {
            self.sheets = Sheets::default();
            self.sheet_asked.forget();
        }
        if self.sheet_asked.live() {
            return Fx::none();
        }
        let next = inbox
            .iter()
            .filter(|f| f.kind == FileKind::Share)
            .map(|f| f.id)
            .find(|id| !self.sheets.read.contains(id));
        let Some(file) = next else {
            return Fx::none();
        };
        let ticket = self.sheet_asked.begin();
        Fx::none().change(ReadFile(file), (ticket, file), |(ticket, file), done| {
            FlowMsg::Own(Own::SheetRead {
                ticket,
                file,
                got: done.ok(),
            })
        })
    }

    /// Costs a read of a split sheet. It is put together with the others; the last one of those
    /// that came in here opens the wallet by itself, where none is open.
    pub(crate) fn sheet_read(
        &mut self,
        ticket: Ticket,
        file: FileId,
        got: Option<Bytes>,
        cx: &Ctx<'_>,
    ) -> Fx {
        if !self.sheet_asked.take(ticket) {
            return Fx::none();
        }
        self.sheets.read.push(file);
        let added = got.is_some_and(|bytes| {
            let text = Text::from_utf8_lossy(bytes.expose());
            faraday_intake::wallet::read_piece(&text)
                .is_ok_and(|p| self.sheets.pieces.add(p).is_ok())
        });
        self.sheets.mixed |= !added;
        let ready = Around::of(self, &cx.view).ready;
        if (self.came().contains(&Came::File(file)) || self.vault_lacks_wallet(cx))
            && may_rebuild(ready, self.sheets.whole().is_some())
            && !self.adding.live()
            && !self.sheet_up()
        {
            return self.rebuild(cx);
        }
        let (came, quorum) = (
            self.came().contains(&Came::File(file)),
            self.sheets.pieces.quorum(),
        );
        match quorum {
            Some((_, of)) if came && added && !ready => Fx::none().note(Said::PartRead {
                part: self.sheets.read.len(),
                have: self.sheets.pieces.keys().len(),
                of,
            }),
            _ => Fx::none(),
        }
    }

    /// Whether the split sheets in Files add up to a wallet: Rebuild is drawn only then.
    #[must_use]
    pub fn rebuilds(&self) -> bool {
        self.sheets.whole().is_some()
    }

    /// Costs a read of a wallet description. The wallet rebuilt from the split sheets, under the
    /// sheets' own name (never one read back out of the rebuilt text, which is the rebuild's own
    /// filler where the sheets carry none).
    pub(crate) fn rebuild(&mut self, cx: &Ctx<'_>) -> Fx {
        let Some(whole) = self.sheets.whole() else {
            return Fx::none();
        };
        for file in self.sheets.read.clone() {
            self.came_in(Came::File(file));
        }
        self.error = None;
        self.opens = Some(Opens::Sheets);
        let name = Text::of(
            self.sheets
                .pieces
                .name()
                .unwrap_or(EN.spend_backup_restored_wallet),
        );
        let name = Some(name);
        let source = WalletSource::Named(Text::of(EN.spend_backup_its_shares));
        self.add(&whole, name, source, cx)
    }

    /// Costs an account key of each seed, and a read of the descriptor they make. The wallet made
    /// again from the seeds alone, as `way`: of one seed, the one the guess is made from; of
    /// several, those of the wallet that stands.
    pub(crate) fn remake(&mut self, way: GuessWay, key: Option<Fingerprint>, cx: &Ctx<'_>) -> Fx {
        if several(way.kind) {
            // The same signatures and keys for every kind, the cosigners' among them.
            let standing = self.wallet().and_then(|id| cx.view.session.wallet(id));
            let name = standing.map(|w| w.name.clone());
            return self.make_several(way, name, cx);
        }
        // A guess's own key, and no other once that one is gone.
        let Some(key) = key else {
            return Fx::none();
        };
        let name = Text::fill(
            EN.spend_backup_words,
            &[crate::present::kind_name(&EN, way.kind)],
        );
        let keys = cx.view.session.keys();
        let made = keys.position(key).and_then(|place| {
            let spec = spec(way.kind, keys.network(), 0)?;
            keys.key_text(cx.compute, place, &spec)
        });
        match made {
            Some(Ok(text)) => {
                self.opens = Some(Opens::Seeds(way));
                let text = descriptor(way.kind, 1, &[text]);
                self.add(&text, Some(name), WalletSource::TypedWords, cx)
            }
            Some(Err(why)) => {
                self.error = Some(Refusal::not_added(faraday_keys::Refusal::NotAWallet(why)));
                Fx::none()
            }
            // The seed went: there is nothing to make the wallet from.
            None => Fx::none(),
        }
    }

    /// The session is asked to add the wallet `text` describes.
    pub(crate) fn add(
        &mut self,
        text: &Text,
        name: Option<Text>,
        source: WalletSource,
        cx: &Ctx<'_>,
    ) -> Fx {
        let policy = match faraday_intake::wallet::read_wallet(cx.compute, text) {
            Ok(policy) => policy,
            Err(faraday_intake::wallet::Refusal::NotAWallet(why)) => {
                self.error = Some(Refusal::not_added(faraday_keys::Refusal::NotAWallet(why)));
                return Fx::none();
            }
        };
        self.add_policy(policy, name, source)
    }

    /// The session is asked to add this wallet.
    pub(crate) fn add_policy(
        &mut self,
        policy: WalletPolicy,
        name: Option<Text>,
        source: WalletSource,
    ) -> Fx {
        self.confirm = None;
        let ticket = self.adding.begin();
        Fx::none().change(
            AddWallet {
                policy,
                name,
                source,
            },
            ticket,
            |ticket, done| {
                FlowMsg::Own(Own::Added {
                    ticket,
                    done: done.map_err(Box::new),
                })
            },
        )
    }

    /// Costs what `WalletConfirm::of` costs. The wallet was added, refused, or held back for the
    /// sheet that shows its keys (F254), where it waits for its hold.
    pub(crate) fn added(
        &mut self,
        ticket: Ticket,
        done: Result<WalletId, Box<AddRefusal>>,
        cx: &Ctx<'_>,
    ) -> Fx {
        if !self.adding.take(ticket) {
            return Fx::none();
        }
        match done.map_err(|boxed| *boxed) {
            Ok(id) => self.opened(id, cx),
            Err(AddRefusal::Unconfirmed(confirm)) => {
                self.guess_waits();
                self.confirm = Some(Sheet(WalletConfirm::of(cx, confirm)));
                Fx::none()
            }
            Err(AddRefusal::Refused(why)) => {
                self.error = Some(Refusal::not_added(why));
                Fx::none()
            }
        }
    }

    /// The sheet's hold: the session checks the wallet again and adds it.
    pub(crate) fn confirm_sheet(&mut self) -> Fx {
        let Some(Sheet(sheet)) = self.confirm.take() else {
            return Fx::none();
        };
        let ticket = self.adding.begin();
        Fx::none().change(
            ConfirmWallet(sheet.into_confirm()),
            ticket,
            |ticket, done| FlowMsg::Own(Own::Confirmed { ticket, done }),
        )
    }

    /// The session answered the hold.
    pub(crate) fn confirmed(
        &mut self,
        ticket: Ticket,
        done: Result<WalletId, faraday_keys::Refusal>,
        cx: &Ctx<'_>,
    ) -> Fx {
        if !self.adding.take(ticket) {
            return Fx::none();
        }
        match done {
            Ok(id) => self.opened(id, cx),
            Err(why) => {
                self.error = Some(Refusal::not_added(why));
                Fx::none()
            }
        }
    }

    /// The wallet is in the session: it is chosen, the guess it takes the place of goes, and the
    /// next page opens, unless a seed that came in is none of its keys, which What do you have?
    /// says (`main`'s `spend_backup_opened`).
    fn opened(&mut self, id: WalletId, cx: &Ctx<'_>) -> Fx {
        let Some(opens) = self.opens.take() else {
            return Fx::none();
        };
        self.wallet_comes_back(cx);
        if self.wallet().is_none() && self.lasting.waits_for_wallet() {
            // Not the wallet the lock found chosen: its pages say nothing of this one.
            self.another_than_kept();
        }
        let before = self.wallet();
        let mut fx = Fx::none();
        match opens {
            Opens::File { file, fresh } => {
                if fresh {
                    self.fresh_for(id, file);
                    // Another wallet's spend does not stay beside the one taken.
                    if self.spend().is_some_and(|s| s.wallet != Some(id)) {
                        fx = fx.out(crate::Out::GiveUp);
                    }
                }
                self.choose(id);
                self.described_in();
                fx = drop_typed(fx, &cx.view, id);
            }
            Opens::Sheets => {
                self.choose(id);
                self.described_in();
                fx = drop_typed(fx, &cx.view, id);
            }
            Opens::Seeds(way) => {
                self.choose(id);
                if several(way.kind) && !self.guess_goes_to(way) {
                    self.guess_start(Guess::several(way.kind));
                }
                if several(way.kind) {
                    // The guess before goes, unless the session answered with the same wallet.
                    let guessed = before
                        .filter(|b| *b != id)
                        .and_then(|b| cx.view.session.wallet(b))
                        .filter(|w| matches!(w.source, WalletSource::TypedSeeds));
                    if let Some(w) = guessed {
                        fx = remove(fx, w.id);
                    }
                } else {
                    fx = drop_typed(fx, &cx.view, id);
                }
            }
        }
        self.onto_the_money(cx);
        fx
    }

    /// With a wallet open, What do you have? gives way to the next page, unless a seed that came
    /// in is none of its keys.
    pub(crate) fn onto_the_money(&mut self, cx: &Ctx<'_>) {
        let a = Around::of(self, &cx.view);
        if a.ready
            && SpendBackup::open(self) == Some(Open::Page(Page::Holding))
            && strays(self, &cx.view).is_empty()
        {
            self.advance(Page::Holding, &a);
        }
    }

    /// The guess is given up: the wallet it made leaves the session (`main`'s
    /// `spend_backup_drop_guess`).
    pub(crate) fn guess_wallet_goes(&self, view: &View<'_>) -> Fx {
        let typed = |w: &&WalletView| {
            matches!(w.source, WalletSource::TypedWords)
                || (matches!(w.source, WalletSource::TypedSeeds) && self.wallet() == Some(w.id))
        };
        view.session
            .wallets()
            .iter()
            .filter(typed)
            .fold(Fx::none(), |fx, w| remove(fx, w.id))
    }

    /// Everything on its way and the sheet shown go: their answers are stale.
    pub(crate) fn forget_opening(&mut self) {
        self.opens = None;
        self.reading.forget();
        self.adding.forget();
        self.confirm = None;
        self.accounts.forget_asked();
    }
}

/// The wallets the typed words made leave the session, but the one that stands: a wallet a file
/// named stays, whatever seed is typed after it.
fn drop_typed(fx: Fx, view: &View<'_>, stands: WalletId) -> Fx {
    view.session
        .wallets()
        .iter()
        .filter(|w| matches!(w.source, WalletSource::TypedWords) && w.id != stands)
        .fold(fx, |fx, w| remove(fx, w.id))
}

/// The wallet leaves the session.
pub(crate) fn remove(fx: Fx, id: WalletId) -> Fx {
    fx.change(RemoveWallet(id), (), |(), _| FlowMsg::Own(Own::Marked))
}

/// Whether a file of Files is one the intake scanner filed, under the scan's own name (numbered
/// where Files held one already).
fn scanned(name: &Text) -> bool {
    name.as_str()
        .strip_prefix(EN.decode_scanned_source)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
}

/// A file's name with no ending, for a wallet whose description carries none.
fn stem(name: &Text) -> Text {
    Text::of(
        name.rsplit_once('.')
            .map_or(name.as_str(), |(stem, _)| stem),
    )
}

/// Whether the kind is a wallet of several keys.
fn several(kind: Kind) -> bool {
    match kind {
        Kind::NativeSegwit | Kind::Taproot | Kind::NestedSegwit | Kind::Legacy => false,
        Kind::Multi | Kind::TapMulti | Kind::MultiNested | Kind::MultiLegacy => true,
    }
}

/// The key text a seed gives for the kind, at this account.
pub(crate) fn spec(kind: Kind, network: faraday_bip::keys::Network, account: u32) -> Option<Spec> {
    let coin = u32::from(network != faraday_bip::keys::Network::Mainnet);
    Some(match kind {
        Kind::NativeSegwit => Spec::Single(ScriptType::NativeSegwit, account),
        Kind::Taproot => Spec::Single(ScriptType::Taproot, account),
        Kind::NestedSegwit => Spec::Single(ScriptType::NestedSegwit, account),
        Kind::Legacy => Spec::Single(ScriptType::Legacy, account),
        Kind::Multi => Spec::Multisig(MultisigScriptType::NativeSegwit, account),
        Kind::MultiNested => Spec::Multisig(MultisigScriptType::NestedSegwit, account),
        Kind::MultiLegacy => Spec::Path("m/45'".parse().ok()?),
        Kind::TapMulti => Spec::Path(
            faraday_bip::origin::Path::hardened(&[48, coin, account, 3])
                .ok()?
                .as_derivation_path()
                .clone(),
        ),
    })
}

/// Costs an account key. The descriptor of the single-key wallet of this kind the seed makes, at
/// its first account; none when the seed went.
pub(crate) fn single(kind: Kind, seed: Fingerprint, cx: &Ctx<'_>) -> Option<Text> {
    let keys = cx.view.session.keys();
    let text = keys
        .key_text(
            cx.compute,
            keys.position(seed)?,
            &spec(kind, keys.network(), 0)?,
        )?
        .ok()?;
    Some(descriptor(kind, 1, &[text]))
}

/// The descriptor of the kind over these key texts, `m` of them signing.
pub(crate) fn descriptor(kind: Kind, m: usize, keys: &[Text]) -> Text {
    let mut list = Text::new();
    for (i, k) in keys.iter().enumerate() {
        if i > 0 {
            list.push(',');
        }
        list.push_str(&text!("{}/<0;1>/*", k.as_str()));
    }
    let list = list.as_str();
    match kind {
        Kind::NativeSegwit => text!("wpkh({list})"),
        Kind::Taproot => text!("tr({list})"),
        Kind::NestedSegwit => text!("sh(wpkh({list}))"),
        Kind::Legacy => text!("pkh({list})"),
        Kind::Multi => text!("wsh(sortedmulti({m},{list}))"),
        Kind::MultiNested => text!("sh(wsh(sortedmulti({m},{list})))"),
        Kind::MultiLegacy => text!("sh(sortedmulti({m},{list}))"),
        Kind::TapMulti => {
            let mut nums = Text::new();
            for b in faraday_bip::tapmulti::NUMS {
                nums.push_str(&text!("{b:02x}"));
            }
            text!("tr({},sortedmulti_a({m},{list}))", nums.as_str())
        }
    }
}
