//! The Inbox's loader of what the boot import brought (`main`'s `import_if_read` and
//! `import_load_after_pull`): each file put in the Inbox by the session owner's `PutInbox` (which
//! names a file that clashes with one in Files beside it), the wallets and seeds among them added
//! through `AddWallet` and `AddKey`, and what came in counted for the toast. The seeds are those
//! the session owner lists for the files (`Found`): a words file, a words file with its
//! passphrase file, the SLIP-39 shares or codex32 strings of a split seed, each read as the Found
//! panel's Load reads them (`together_load`); a file of one key line is listed and loads only when
//! opened (KEY-FORMS §6.3). A wallet of several keys the session holds back waits for its
//! confirmation sheet, one after the other, and is counted once its hold adds it. A Coldcard export
//! holding a single-sig and a silent payments account waits for the account sheet, and the account
//! chosen goes on as any wallet file's does (`faraday_present::account`). The bytes of a
//! file go into `PutInbox` at once and are read back by their handle when a key or wallet loads;
//! what a seed's files read is held, wiping, only until its one `AddKey`.

use faraday_bip::keys::Fingerprint;
use faraday_boot_import::{Brought, Unlock};
use faraday_kernel::feature::{UnlockAnswer, UnlockWhy};
use faraday_kernel::shared::session::{
    AddKey, AddRefusal, AddWallet, Arrival, Arrived, Confirm, ConfirmWallet, FileKind, FoundSeed,
    Landed, PutInbox, ReadFile, WalletSource,
};
use faraday_kernel::{
    AtLock, Ctx, Effects, FileId, KeyId, Public, Ticket, View, Waiting, WalletId,
};
use faraday_port::bytes::Bytes;
use faraday_present::account::{Account, AccountAsk, Wallet};
use faraday_present::confirm::{WalletConfirm, given_checksum};
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::for_key::not_the_slots;
use crate::together_load::{Part, Way, held, key_of, ways_of};
use crate::update::Refusal;
use crate::{KeyFor, Msg, Out, ReadBy};

/// A file of the Inbox that came with the import: the name Import read it as, the name the
/// Inbox keeps it under and the kind its contents are.
#[derive(Public)]
pub(crate) struct Came {
    pub(crate) asked: Text,
    pub(crate) kept: Text,
    pub(crate) file: FileId,
    pub(crate) kind: FileKind,
}

/// What the loader holds between messages: names and counts, and, for a seed being loaded, what
/// its files read until its one `AddKey`.
#[derive(AtLock, Default)]
pub(crate) struct Loader {
    /// Each file put, by the name Import read it as, until the stick is pulled (the pull's names
    /// are those of Import, and a clash may have renamed the file).
    #[lock(public)]
    held: Vec<Came>,
    /// Answers of the puts still awaited.
    #[lock(session)]
    puts: usize,
    /// The keys and wallets being read and added, each under its own ticket; what a seed's files
    /// read is in them until its `AddKey`, wiped at a lock.
    #[lock(typed)]
    loads: Vec<Load>,
    /// Mints the tickets of the loads; its count goes on over a lock, so an answer of a load
    /// asked before one is never taken for a load asked after.
    #[lock(session)]
    tickets: Waiting,
    /// The wallets the session held back for their confirmation sheet, the first one's sheet up.
    #[lock(session)]
    held_back: HeldBack,
    /// The Coldcard exports of two accounts waiting for the account sheet, the first one's up
    /// once no wallet waits for its confirmation sheet.
    #[lock(session)]
    asking: Asking,
    /// The hold's ask of the session, live until answered or a lock.
    #[lock(session)]
    confirming: Waiting,
    /// The name of the wallet the hold asked for, said if the session refuses it.
    #[lock(public)]
    confirming_name: Text,
    /// What read the description of the wallet the hold asked for, where no file is behind it: the
    /// wallet is landed on once added, and its refusal goes back there.
    #[lock(session)]
    confirming_read_by: Option<ReadBy>,
    /// The keys ticked on the sheet whose hold asked, until the session answers.
    #[lock(session)]
    confirming_ticked: Option<Ticked>,
    /// Keys, wallets and files that came in, and files not read, for the toast.
    #[lock(session)]
    keys: usize,
    #[lock(session)]
    wallets: usize,
    #[lock(session)]
    files: usize,
    #[lock(session)]
    failed: usize,
    /// The names of the files kept beside another of their names.
    #[lock(public)]
    renamed: Vec<Text>,
    /// No key loads now: a seed waits for the pull.
    #[lock(session)]
    keys_wait: bool,
    /// The files the import put, loaded once every put is answered.
    #[lock(public)]
    came: Vec<FileId>,
    /// Why a vault file was not read for memory, said after the count of files not read.
    #[lock(public)]
    why: Option<faraday_boot_import::Short>,
    /// A toast is due when the last answer comes in.
    #[lock(session)]
    said: bool,
    /// The keys the pull let load are being read and added: "Stick removed" waits for their
    /// count (`main`'s `sticks_changed_removed`).
    #[lock(session)]
    pull_loads: bool,
    /// The last stick went while those loads ran: its note is said with their count at the end.
    #[lock(session)]
    removed_waits: bool,
    /// The visit those loads are of was Add a key's: what it takes, and what loaded so far.
    #[lock(public)]
    for_key: Option<ForKey>,
    /// The vault owner's unlock of a vault the import brought: its ticket, live until it is
    /// answered, a second ask or a lock.
    #[lock(session)]
    unlock_ask: Waiting,
    /// The file that ask is for (not secret; with the ticket forgotten at a lock, it answers nothing).
    #[lock(public)]
    unlock_file: Option<(Ticket, FileId)>,
}

/// Add a key's visit, while the keys its pull let load are read and added (`main`'s
/// `load_after_pull`).
#[derive(Public)]
struct ForKey {
    /// What Add a key was begun for.
    of: KeyFor,
    /// The first key that loaded: it goes where Add a key's would, the others stay in the
    /// session.
    first: Option<Fingerprint>,
    /// A key was refused, and why is said.
    refused: bool,
}

/// A key or a wallet being loaded: its ticket, what it is called, and, for a seed, its files still
/// to read and what those read hold.
#[derive(AtLock)]
pub(crate) struct Load {
    #[lock(public)]
    ticket: Ticket,
    /// The seed's name as the session lists it, or the wallet file's name in the Inbox.
    #[lock(public)]
    name: Text,
    /// The wallet file, for a wallet; none for a seed.
    #[lock(public)]
    wallet: Option<FileId>,
    /// A seed's files still to read, in the session's order.
    #[lock(public)]
    left: Way,
    /// A seed's other ways, each tried once the one before it is refused.
    #[lock(public)]
    ways: Vec<Way>,
    /// What each file read holds, in the order read.
    #[lock(public)]
    parts: Vec<Part>,
    /// The checksum the wallet's text gave, which held (`given_checksum`): its sheet shows it.
    #[lock(public)]
    given: Option<Text>,
    #[lock(typed)]
    read: Vec<SecretText>,
    /// What read the wallet description, where no file is behind it: its row is landed on, and its
    /// refusal goes back there (`docs/SCANNING.md` §5.4).
    #[lock(public)]
    read_by: Option<ReadBy>,
    /// A file's own Load in its menu: its key is said by itself, and the wallets that name it
    /// load after it.
    #[lock(public)]
    by_menu: bool,
}

/// What the loader loads of a set of Inbox files.
enum Plan {
    /// A seed the session lists, by its name, with the ways to it: one loads it.
    Seed(Text, Vec<Way>),
    /// A wallet file, by its name in the Inbox.
    Wallet(FileId, Text),
}

/// What a hold of the sheet keeps until the session answers: the wallet it listed, the keys ticked
/// on it and how many stay unchecked. Public text only.
pub(crate) struct Ticked {
    from: Box<faraday_bip::policy::WalletPolicy>,
    ticks: Vec<bool>,
    unchecked: usize,
}

faraday_kernel::plain_at_lock!(Ticked);
faraday_kernel::plain_at_lock!(ReadBy);

/// The wallets the session held back for their sheet. Nothing of it is secret; a lock drops them
/// unadded, as it ends any sheet.
#[derive(Default)]
pub(crate) struct HeldBack {
    /// Each wallet, what read its description where no file is behind it, and the keys the person
    /// ticked on its sheet (one flag per key).
    waiting: Vec<(WalletConfirm, Option<ReadBy>, Vec<bool>)>,
    /// How many of this run of sheets were answered: none once no wallet waits.
    past: usize,
}

faraday_kernel::reset_at_lock!(HeldBack => HeldBack::default());

impl HeldBack {
    /// The first one's sheet is answered: the wallet is taken, and the next one's comes up.
    fn take(&mut self) -> Option<(WalletConfirm, Option<ReadBy>, Vec<bool>)> {
        if self.waiting.is_empty() {
            return None;
        }
        let first = self.waiting.remove(0);
        self.past = if self.waiting.is_empty() {
            0
        } else {
            self.past + 1
        };
        Some(first)
    }
}

/// The exports waiting for their account, each with its file. Nothing of it is secret (a silent
/// payments wallet's scan key sees payments and spends none, as its file does); a lock drops them
/// unadded, as it ends any sheet.
#[derive(Default)]
pub(crate) struct Asking(Vec<(FileId, AccountAsk)>);

faraday_kernel::reset_at_lock!(Asking => Asking(Vec::new()));

/// The session's `AddWallet` of `policy`, read from the Inbox file `name`, for the load of
/// `ticket`.
fn add_wallet(
    policy: faraday_bip::policy::WalletPolicy,
    name: Text,
    ticket: Ticket,
) -> Effects<Msg, Out> {
    Effects::none().change(
        AddWallet {
            policy,
            name: Some(wallet_name(name.as_str())),
            source: WalletSource::Named(name),
        },
        ticket,
        |ticket, done| Msg::WalletAdded(ticket, done.map_err(Box::new)),
    )
}

/// What the Inbox files of a visit's Import and load (`load`) give to load now: the keys and
/// wallets among them that the Inbox still holds, where keys may load, none otherwise.
fn visit_plans(load: &[FileId], view: &View<'_>) -> Vec<Plan> {
    if !view.facts.may_load_keys() {
        return Vec::new();
    }
    let kept: Vec<(FileId, FileKind, Text)> = view
        .session
        .inbox()
        .iter()
        .filter(|f| load.contains(&f.id))
        .map(|f| (f.id, f.kind, f.name.clone()))
        .collect();
    plan(view, &kept, true, true)
}

/// What the files `ids` (each with its kind and name in the Inbox) give to load. With `seeds`:
/// each seed not loaded that the session lists (`Found`) with one of them among its files, a copy
/// or a spare share too, read as
/// the Found panel's Load reads it, so a words file paired with its passphrase file loads once,
/// with it; then each words file the session lists in no seed, alone. A seed of key lines alone
/// is none (KEY-FORMS §6.3). With `wallets`, each wallet file among them. Compares only.
fn plan(
    view: &View<'_>,
    ids: &[(FileId, FileKind, Text)],
    seeds: bool,
    wallets: bool,
) -> Vec<Plan> {
    let mut out = Vec::new();
    if wallets {
        out.extend(
            ids.iter()
                .filter(|(_, kind, _)| *kind == FileKind::Wallet)
                .map(|(id, _, name)| Plan::Wallet(*id, name.clone())),
        );
    }
    if !seeds {
        return out;
    }
    let found = view.session.found();
    let ours = |s: &FoundSeed| s.files().any(|f| ids.iter().any(|(id, ..)| *id == f));
    for seed in found.seeds.iter().filter(|s| !s.loaded && ours(s)) {
        let ways = ways_of(view, seed);
        if !ways.is_empty() {
            out.push(Plan::Seed(seed.label.clone(), ways));
        }
    }
    let listed = |id: &FileId| found.seeds.iter().any(|s| s.files().any(|f| f == *id));
    out.extend(
        ids.iter()
            .filter(|(id, kind, _)| *kind == FileKind::Words && !listed(id))
            .map(|(id, _, name)| Plan::Seed(stem(name.as_str()), vec![vec![(*id, Part::Words)]])),
    );
    out
}

/// A file's name without its extension: a seed's name where the session lists none.
fn stem(name: &str) -> Text {
    match name.rfind('.') {
        Some(i) if i > 0 => Text::of(&name[..i]),
        _ => Text::of(name),
    }
}

/// The visit's "Stick removed", with the keys the pull loaded.
fn removed(keys: usize) -> Msg {
    Msg::StickVisit(faraday_stick_visit::Msg::Removed { keys })
}

/// A wallet's name from its file's: the stem, its words capitalised (`main`'s `name_of_file`).
fn wallet_name(file: &str) -> Text {
    let stem = match file.rfind('.') {
        Some(i) if i > 0 => &file[..i],
        _ => file,
    };
    let words: Vec<String> = stem
        .strip_suffix("-wallet")
        .unwrap_or(stem)
        .split(['-', '_'])
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        })
        .collect();
    Text::of(&words.join(" "))
}

/// The session's words for a key or wallet it did not take.
fn words_of(why: &faraday_keys::Refusal) -> Text {
    faraday_present::refused::refusal_words(&faraday_strings::EN, why)
}

impl Loader {
    /// What Import brought: every file and vault put in the Inbox, the session owner naming one
    /// that clashes. A file that holds one xprv or one hex line is put and never loaded.
    pub(crate) fn brought(&mut self, b: Brought) -> Effects<Msg, Out> {
        self.puts = 0;
        self.keys = 0;
        self.wallets = 0;
        self.files = 0;
        self.failed = b.not_read;
        self.why = b.why;
        self.renamed.clear();
        self.came.clear();
        self.keys_wait = b.keys_wait;
        self.said = true;
        // The secrets the import left on the stick are noted on the stick's card.
        let left = (!b.secrets.is_empty()).then(|| {
            Msg::StickVisit(faraday_stick_visit::Msg::Unprotected {
                stick: b.stick.clone(),
                label: b.label.clone(),
                names: b.secrets.clone(),
            })
        });
        let mut fx = match left {
            Some(left) => Effects::none().then(left),
            None => Effects::none(),
        };
        for f in b.files.into_iter().chain(b.vaults) {
            self.puts += 1;
            fx = fx.change(
                PutInbox {
                    name: f.name.clone(),
                    bytes: f.bytes,
                    scanned: false,
                },
                (f.name, f.kind),
                |(asked, kind), done| {
                    Msg::Put(
                        asked,
                        kind,
                        done.map_err(|r| r.file_text().unwrap_or_default()),
                    )
                },
            );
        }
        if self.puts == 0 {
            return fx.and(self.settle());
        }
        fx
    }

    /// The session's answer to a put. Once every put is answered, the wallets among the files
    /// load, and the seeds they give, where keys may load now.
    pub(crate) fn put(
        &mut self,
        asked: Text,
        kind: FileKind,
        answer: Result<Arrived, Text>,
        view: &View<'_>,
    ) -> Effects<Msg, Out> {
        self.puts = self.puts.saturating_sub(1);
        match answer {
            Ok(a) => {
                // A file the Inbox held already did not come in: it is not counted, and what it
                // gives loads all the same (`main`).
                if a.how != Arrival::Already {
                    self.files += 1;
                }
                if a.name.as_str() != asked.as_str() {
                    self.renamed.push(a.name.clone());
                }
                self.came.push(a.file);
                self.held.retain(|h| h.asked.as_str() != asked.as_str());
                self.held.push(Came {
                    asked,
                    kept: a.name,
                    file: a.file,
                    kind,
                });
            }
            Err(_) => self.failed += 1,
        }
        if self.puts > 0 {
            return Effects::none();
        }
        let came = std::mem::take(&mut self.came);
        let ids = self.ids(|h| came.contains(&h.file));
        let fx = self.start(plan(view, &ids, !self.keys_wait, true));
        fx.and(self.settle())
    }

    /// Keys may load now: the seeds of the files Import named, under the names it read them as,
    /// whatever the Inbox kept them as.
    pub(crate) fn after_pull(&mut self, names: &[Text], view: &View<'_>) -> Effects<Msg, Out> {
        self.said = false;
        let wanted = self.ids(|h| names.iter().any(|n| n.as_str() == h.asked.as_str()));
        let plans = plan(view, &wanted, true, false);
        self.keys = 0;
        self.pull_loads = !plans.is_empty();
        self.removed_waits = false;
        self.start(plans)
    }

    /// The import's page unlocks the vault it read as `unlock.vault`: the file of the Inbox that
    /// name was kept as is the one asked for, whatever the stick called it. A vault the Inbox
    /// does not hold under that name (not put yet, or put and gone) is not unlocked, and the
    /// passphrase is wiped as it drops.
    pub(crate) fn unlock(&mut self, mut unlock: Unlock) -> Effects<Msg, Out> {
        let came = self
            .held
            .iter()
            .find(|h| h.kind == FileKind::Vault && h.asked.as_str() == unlock.vault.as_str());
        let Some(came) = came else {
            // The Inbox put was refused or the file is gone: the import is told at once, so its
            // Unlock comes back.
            AtLock::at_lock(&mut unlock.passphrase);
            return Effects::none().then(Msg::BootImport(faraday_boot_import::Msg::NotUnlocked(
                unlock.vault.clone(),
                faraday_boot_import::Declined::Refused(UnlockWhy::VaultGone),
            )));
        };
        let file = came.file;
        unlock.vault = came.kept.clone();
        // A second ask makes the first stale: its answer is dropped.
        let ticket = self.unlock_ask.begin();
        self.unlock_file = Some((ticket, file));
        Effects::none().out(Out::Unlock(ticket, file, unlock))
    }

    /// The import's Cancel of the unlock under way: the vault owner is told to stop it, and its
    /// answer, should one be on its way, is no longer waited for.
    pub(crate) fn unlock_stop(&mut self) -> Effects<Msg, Out> {
        match self.unlock_file.take() {
            Some((ticket, _)) if self.unlock_ask.take(ticket) => {
                Effects::none().out(Out::UnlockStop(ticket))
            }
            Some(_) | None => Effects::none(),
        }
    }

    /// The vault owner answered the unlock asked with this ticket: the import is told, by the name
    /// it read the file as. An answer of any other ticket (an ask since replaced, or ended by a
    /// lock) is dropped.
    pub(crate) fn answered(&mut self, ticket: Ticket, answer: UnlockAnswer) -> Effects<Msg, Out> {
        if !self.unlock_ask.awaits(ticket) {
            return Effects::none();
        }
        let Some((_, file)) = self.unlock_file else {
            return Effects::none();
        };
        // The vault owner asks the person something: the ask stays out for the answer that follows.
        if !matches!(answer, UnlockAnswer::Asks) {
            self.unlock_ask.forget();
            self.unlock_file = None;
        }
        let Some(came) = self.held.iter().find(|h| h.file == file) else {
            return Effects::none();
        };
        let name = came.asked.clone();
        let told = match answer {
            UnlockAnswer::Opened => faraday_boot_import::Msg::Unlocked(name),
            UnlockAnswer::Asks => faraday_boot_import::Msg::Asks(name),
            UnlockAnswer::Wrong => {
                faraday_boot_import::Msg::NotUnlocked(name, faraday_boot_import::Declined::Wrong)
            }
            // The import asks for no one vault, so its file is never another, and is told of
            // Keep locked that the try ended.
            UnlockAnswer::Ended | UnlockAnswer::Another | UnlockAnswer::KeptLocked => {
                faraday_boot_import::Msg::NotUnlocked(name, faraday_boot_import::Declined::Ended)
            }
            UnlockAnswer::Refused(why) => faraday_boot_import::Msg::NotUnlocked(
                name,
                faraday_boot_import::Declined::Refused(why),
            ),
        };
        Effects::none().then(Msg::BootImport(told))
    }

    /// The files put that `which` picks, each with its kind and the name the Inbox kept it under.
    fn ids(&self, which: impl Fn(&Came) -> bool) -> Vec<(FileId, FileKind, Text)> {
        self.held
            .iter()
            .filter(|h| which(h))
            .map(|h| (h.file, h.kind, h.kept.clone()))
            .collect()
    }

    /// Each key and wallet of `plans` begun: its first file read back under a ticket of its own.
    fn start(&mut self, plans: Vec<Plan>) -> Effects<Msg, Out> {
        let mut fx = Effects::none();
        for p in plans {
            let ticket = self.tickets.begin();
            let load = match p {
                Plan::Seed(name, mut ways) => Load {
                    ticket,
                    name,
                    wallet: None,
                    left: if ways.is_empty() {
                        Way::new()
                    } else {
                        ways.remove(0)
                    },
                    ways,
                    parts: Vec::new(),
                    read: Vec::new(),
                    given: None,
                    read_by: None,
                    by_menu: false,
                },
                Plan::Wallet(id, name) => Load {
                    ticket,
                    name,
                    wallet: Some(id),
                    left: Vec::new(),
                    ways: Vec::new(),
                    parts: Vec::new(),
                    read: Vec::new(),
                    given: None,
                    read_by: None,
                    by_menu: false,
                },
            };
            let Some(id) = load.wallet.or_else(|| load.left.first().map(|(id, _)| *id)) else {
                continue;
            };
            self.loads.push(load);
            fx = fx.and(read(ticket, id));
        }
        fx
    }

    /// A file of a load read back: a seed's next file is read, and with every one in its one key
    /// is asked for; a wallet's file is read as a wallet and added. A refused read goes on to the
    /// seed's next way; with none left it ends that load, said with its name, as a file that reads
    /// as no wallet does. An answer of no load (ended by
    /// a lock) is dropped, its bytes wiped as they drop.
    pub(crate) fn fetched(
        &mut self,
        ticket: Ticket,
        answer: Result<Bytes, Text>,
        cx: &Ctx<'_>,
    ) -> Effects<Msg, Out> {
        let Some(at) = self.loads.iter().position(|l| l.ticket == ticket) else {
            return Effects::none();
        };
        let bytes = match answer {
            Ok(bytes) => bytes,
            Err(why) => {
                if let Some(fx) = self.next_way(at) {
                    return fx;
                }
                let mut load = self.loads.remove(at);
                let name = load.name.clone();
                AtLock::at_lock(&mut load);
                return Effects::none()
                    .note(Refusal::NotLoaded(name, why))
                    .and(self.settle());
            }
        };
        let load = &mut self.loads[at];
        if let Some(file) = load.wallet {
            let name = load.name.clone();
            let text = Text::from_utf8_lossy(bytes.expose());
            load.given = given_checksum(text.as_str());
            // A Coldcard export of a single-sig and a silent payments account waits for the
            // account sheet; one of them refused refuses the file, with its line.
            return match faraday_present::account::read(cx.compute, &name, &text) {
                Ok(Wallet::One(policy)) => add_wallet(*policy, name, ticket),
                Ok(Wallet::Ask(ask)) => {
                    self.loads.remove(at);
                    self.asking.0.push((file, *ask));
                    self.settle()
                }
                Err(why) => {
                    self.loads.remove(at);
                    Effects::none()
                        .note(Refusal::NotLoaded(name, why.text()))
                        .and(self.settle())
                }
            };
        }
        if load.left.is_empty() {
            return Effects::none();
        }
        let (_, part) = load.left.remove(0);
        load.parts.push(part);
        load.read.push(held(part, &bytes));
        if let Some((next, _)) = load.left.first() {
            return read(ticket, *next);
        }
        let (key, passphrase) = key_of(
            std::mem::take(&mut load.parts),
            std::mem::take(&mut load.read),
        );
        let slot = self.for_key.as_ref().and_then(|f| {
            let pass = passphrase.as_ref().map_or("", |p| p.as_str());
            not_the_slots(&f.of.wants, &key, pass, cx)
        });
        if let Some(why) = slot {
            let name = self.loads.remove(at).name;
            return self.refused(name, why).and(self.settle());
        }
        Effects::none().change(AddKey { key, passphrase }, ticket, |ticket, done| {
            Msg::Loaded(ticket, done)
        })
    }

    /// The way load `at` is on is refused: what it read goes, wiped, and the seed's next way is
    /// begun; `None` where it has no other.
    fn next_way(&mut self, at: usize) -> Option<Effects<Msg, Out>> {
        let load = &mut self.loads[at];
        if load.ways.is_empty() {
            return None;
        }
        AtLock::at_lock(&mut load.read);
        load.parts.clear();
        load.left = load.ways.remove(0);
        let (first, _) = load.left.first()?;
        Some(read(load.ticket, *first))
    }

    /// The session's answer to a seed's `AddKey`: counted, or, once no way to it is left, said with
    /// the seed's name and why.
    pub(crate) fn loaded(
        &mut self,
        ticket: Ticket,
        done: Result<KeyId, faraday_keys::Refusal>,
        view: &View<'_>,
    ) -> Effects<Msg, Out> {
        let Some(at) = self.loads.iter().position(|l| l.ticket == ticket) else {
            return Effects::none();
        };
        if done.is_err()
            && let Some(fx) = self.next_way(at)
        {
            return fx;
        }
        let load = self.loads.remove(at);
        let fx = match done {
            Ok(id) if load.by_menu => self.key_loaded(id, view),
            Ok(id) => {
                self.keys += 1;
                if let Some(f) = self.for_key.as_mut().filter(|f| f.first.is_none()) {
                    f.first = view.session.key(id).map(|k| k.fingerprint);
                }
                Effects::none()
            }
            Err(why) => self.refused(load.name, words_of(&why)),
        };
        fx.and(self.settle())
    }

    /// A file's Load in its menu (`main`'s `LoadKey`): the words or the key line it holds, alone,
    /// with no passphrase. `main` read a key line as words and so refused every one; here it loads
    /// as KEY-FORMS §6.3 has it.
    pub(crate) fn load_key(&mut self, id: FileId, view: &View<'_>) -> Effects<Msg, Out> {
        let Some(file) = view.session.inbox().iter().find(|f| f.id == id) else {
            return Effects::none();
        };
        let part = match file.kind {
            FileKind::KeyLine => Part::Line,
            _ => Part::Words,
        };
        let plan = Plan::Seed(stem(file.name.as_str()), vec![vec![(id, part)]]);
        let fx = self.start(vec![plan]);
        if let Some(load) = self.loads.last_mut() {
            load.by_menu = true;
        }
        fx
    }

    /// The key of a file's Load is in: said, the wallets page shown, and each wallet of the Inbox
    /// that names it and is not loaded loads too (`main`'s `inbox_load_named`).
    fn key_loaded(&mut self, id: KeyId, view: &View<'_>) -> Effects<Msg, Out> {
        let Some(fp) = view.session.key(id).map(|k| k.fingerprint) else {
            return Effects::none().out(Out::KeyLoaded);
        };
        Effects::none()
            .note(Refusal::KeyAdded(Text::formatted(format_args!("{fp}"))))
            .out(Out::KeyLoaded)
            .and(self.load_named(fp, view))
    }

    /// The wallets of the Inbox that name the key `fp` and are not loaded load (`main`'s
    /// `inbox_load_named`).
    pub(crate) fn load_named(&mut self, fp: Fingerprint, view: &View<'_>) -> Effects<Msg, Out> {
        let inbox = view.session.inbox();
        let wallets = view.session.found().wallets.iter();
        let named = wallets
            .filter(|w| w.loaded.is_none() && w.keys.contains(&fp))
            .filter_map(|w| inbox.iter().find(|f| w.files.contains(&f.id)))
            .map(|f| Plan::Wallet(f.id, f.name.clone()))
            .collect();
        self.start(named)
    }

    /// Costs what the sheet's rows cost. A wallet the session holds back waits here for its
    /// confirmation sheet, after those that wait already.
    pub(crate) fn hold_back(&mut self, confirm: Confirm, cx: &Ctx<'_>) {
        let sheet = WalletConfirm::of(cx, confirm);
        let ticks = vec![false; sheet.keys().len()];
        self.held_back.waiting.push((sheet, None, ticks));
    }

    /// A key of the load `name` is not taken, said with why.
    fn refused(&mut self, name: Text, why: Text) -> Effects<Msg, Out> {
        if let Some(f) = self.for_key.as_mut() {
            f.refused = true;
        }
        Effects::none().note(Refusal::NotLoaded(name, why))
    }

    /// The session's answer to a wallet's `AddWallet`: counted; held back for its confirmation
    /// sheet, whose keys are worked out now, once (the sheet's rows are a lookup); or said with
    /// the file's name and why.
    pub(crate) fn wallet_added(
        &mut self,
        ticket: Ticket,
        done: Result<WalletId, Box<AddRefusal>>,
        cx: &Ctx<'_>,
    ) -> Effects<Msg, Out> {
        let Some(at) = self.loads.iter().position(|l| l.ticket == ticket) else {
            return Effects::none();
        };
        let load = self.loads.remove(at);
        let fx = match done.map_err(|b| *b) {
            Ok(id) if load.read_by.is_some() => scanned_in(id, 0, cx),
            Ok(_) => {
                self.wallets += 1;
                Effects::none()
            }
            Err(AddRefusal::Unconfirmed(confirm)) => {
                let sheet = WalletConfirm::of(cx, confirm).with_given(load.given);
                let ticks = vec![false; sheet.keys().len()];
                self.held_back.waiting.push((sheet, load.read_by, ticks));
                Effects::none()
            }
            Err(AddRefusal::Refused(why)) => match load.read_by {
                // What read the description says why, and stays (F356 point 9).
                Some(by) => Effects::none().out(Out::ScanRefused(by, words_of(&why))),
                None => Effects::none().note(Refusal::NotLoaded(load.name, words_of(&why))),
            },
        };
        fx.and(self.settle())
    }

    /// Costs a read of a wallet description. `by` read one: it is loaded as a wallet, held back
    /// for its confirmation sheet where the session asks for it, and landed on once it is held
    /// (`docs/SCANNING.md` §5.4); one that does not load is said where it was read. One the
    /// session holds already is landed on, not loaded twice (its answer is the held wallet's).
    pub(crate) fn described(&mut self, text: &Text, by: ReadBy, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match faraday_intake::wallet::read_wallet(cx.compute, text) {
            Ok(policy) => {
                let ticket = self.tickets.begin();
                self.loads.push(Load {
                    ticket,
                    name: Text::default(),
                    wallet: None,
                    left: Vec::new(),
                    ways: Vec::new(),
                    parts: Vec::new(),
                    read: Vec::new(),
                    given: given_checksum(text.as_str()),
                    read_by: Some(by),
                    by_menu: false,
                });
                Effects::none().change(
                    AddWallet {
                        policy,
                        name: None,
                        source: WalletSource::Named(Text::of(
                            faraday_strings::EN.decode_scanned_source,
                        )),
                    },
                    ticket,
                    |ticket, done| Msg::WalletAdded(ticket, done.map_err(Box::new)),
                )
            }
            // What read it says why, and stays (F356 point 9).
            Err(why) => Effects::none().out(Out::ScanRefused(by, why.text())),
        }
    }

    /// The wallet whose confirmation sheet is up, the first one held back, and which of the run of
    /// sheets it is, from 1, of how many.
    pub(crate) fn sheet(&self) -> Option<(&WalletConfirm, (usize, usize))> {
        let HeldBack { waiting, past } = &self.held_back;
        let (sheet, ..) = waiting.first()?;
        Some((sheet, (past + 1, past + waiting.len())))
    }

    /// The keys ticked on the sheet that is up, one flag per key of it.
    pub(crate) fn sheet_ticks(&self) -> &[bool] {
        self.held_back
            .waiting
            .first()
            .map_or(&[], |(_, _, ticks)| ticks.as_slice())
    }

    /// The person pressed key `key` of the sheet that is up: ticked, or unticked, where the key
    /// is theirs to tick.
    pub(crate) fn tick(&mut self, key: u8) {
        if let Some((sheet, _, ticks)) = self.held_back.waiting.first_mut() {
            sheet.tick(ticks, usize::from(key));
        }
    }

    /// The sheet's hold, held through: the session checks the wallet again and adds it. Nothing
    /// while a hold's ask is under way.
    pub(crate) fn hold(&mut self) -> Effects<Msg, Out> {
        if self.confirming.live() {
            return Effects::none();
        }
        let Some((sheet, read_by, ticks)) = self.held_back.take() else {
            return Effects::none();
        };
        let unchecked = sheet.unchecked(&ticks);
        let confirm = sheet.into_confirm();
        self.confirming_ticked = Some(Ticked {
            from: Box::new(confirm.policy.clone()),
            ticks,
            unchecked,
        });
        self.confirming_read_by = read_by;
        self.confirming_name = confirm.name.clone().unwrap_or_default();
        let ticket = self.confirming.begin();
        Effects::none().change(ConfirmWallet(confirm), ticket, |ticket, done| {
            Msg::WalletConfirmed(ticket, done)
        })
    }

    /// The sheet's Cancel: that wallet is not added, and the next one's sheet comes up.
    pub(crate) fn cancel(&mut self) -> Effects<Msg, Out> {
        if self.confirming.live() || self.held_back.take().is_none() {
            return Effects::none();
        }
        self.settle()
    }

    /// The export whose account sheet is up: the first one waiting, once no wallet waits for its
    /// confirmation sheet.
    pub(crate) fn account_sheet(&self) -> Option<&AccountAsk> {
        if !self.held_back.waiting.is_empty() {
            return None;
        }
        self.asking.0.first().map(|(_, ask)| ask)
    }

    /// The account sheet's choice: that account of the export is added as the file's wallet, and
    /// goes on as any wallet file's does (its confirmation sheet, where the session holds it
    /// back); the other is not.
    pub(crate) fn account(&mut self, account: Account) -> Effects<Msg, Out> {
        if self.account_sheet().is_none() {
            return Effects::none();
        }
        let (file, ask) = self.asking.0.remove(0);
        let name = ask.name().clone();
        let ticket = self.tickets.begin();
        self.loads.push(Load {
            ticket,
            name: name.clone(),
            wallet: Some(file),
            left: Vec::new(),
            ways: Vec::new(),
            parts: Vec::new(),
            read: Vec::new(),
            given: None,
            read_by: None,
            by_menu: false,
        });
        add_wallet(ask.chosen(account), name, ticket)
    }

    /// The account sheet's Cancel: neither account is added, and the next sheet comes up.
    pub(crate) fn account_cancel(&mut self) -> Effects<Msg, Out> {
        if self.account_sheet().is_none() {
            return Effects::none();
        }
        self.asking.0.remove(0);
        self.settle()
    }

    /// The session's answer to the hold: the wallet counted (and said added where no toast of
    /// the import is due), or said not loaded with why, where its description was read if no file is
    /// behind it.
    pub(crate) fn confirmed(
        &mut self,
        ticket: Ticket,
        done: Result<WalletId, faraday_keys::Refusal>,
        cx: &Ctx<'_>,
    ) -> Effects<Msg, Out> {
        if !self.confirming.take(ticket) {
            return Effects::none();
        }
        let name = std::mem::take(&mut self.confirming_name);
        let read_by = self.confirming_read_by.take();
        let ticked = self.confirming_ticked.take();
        let unchecked = ticked.as_ref().map_or(0, |t| t.unchecked);
        let added = done.as_ref().ok().copied();
        let fx = match done {
            Ok(id) if read_by.is_some() => scanned_in(id, unchecked, cx),
            Ok(_) if self.said => {
                self.wallets += 1;
                Effects::none()
            }
            Ok(_) => Effects::none().note(Refusal::WalletAdded(name, unchecked)),
            Err(why) => match read_by {
                // What read the description says why, and stays (F356 point 9).
                Some(by) => Effects::none().out(Out::ScanRefused(by, words_of(&why))),
                None => Effects::none().note(Refusal::NotLoaded(name, words_of(&why))),
            },
        };
        // The keys ticked on the sheet are the wallet's key checks (F286).
        let ticked = match (added, ticked) {
            (Some(id), Some(t)) if t.ticks.contains(&true) => Effects::none().out(Out::Ticked {
                wallet: id,
                from: t.from,
                ticks: t.ticks,
            }),
            _ => Effects::none(),
        };
        fx.and(ticked).and(self.settle())
    }

    /// The last stick went: "Stick removed" is said now, or, while the keys its pull let load are
    /// still being read and added, once they are in, with how many loaded. The boot import hears
    /// a fact before the visit does, so its loads have begun by the time this comes.
    pub(crate) fn pulled(&mut self) -> Effects<Msg, Out> {
        if self.pull_loads {
            self.removed_waits = true;
            return Effects::none();
        }
        Effects::none().then(removed(0))
    }

    /// The stick visit's last stick went, with the Inbox files its Import and load brought: the
    /// keys and wallets among them that the Inbox still holds load now, where keys may load (the
    /// self-test passed), and "Stick removed" waits for them with how many keys loaded. With none
    /// to load it is said at once. With `for_key`, the visit was Add a key's, which takes such a
    /// key: `Out::KeyCame` says which came once they are in.
    pub(crate) fn visit_pulled(
        &mut self,
        load: &[FileId],
        for_key: Option<KeyFor>,
        view: &View<'_>,
    ) -> Effects<Msg, Out> {
        let plans = visit_plans(load, view);
        if plans.is_empty() {
            let over = match for_key {
                Some(_) => Effects::none().out(Out::KeyCame(None)),
                None => Effects::none(),
            };
            return self.pulled().and(over);
        }
        self.for_key = for_key.map(|of| ForKey {
            of,
            first: None,
            refused: false,
        });
        self.said = false;
        self.keys = 0;
        self.pull_loads = true;
        self.removed_waits = true;
        self.start(plans)
    }

    /// The Inbox files the visit's Import and load brought and kept until the self-test passed,
    /// handed on now: the keys and wallets among them that the Inbox still holds load, as a pull's
    /// do, but the stick went before, so "Stick removed" is not said again (`pull_loads` and
    /// `removed_waits` stay as they are: what loaded is said once, as any import's).
    pub(crate) fn visit_loaded(&mut self, load: &[FileId], view: &View<'_>) -> Effects<Msg, Out> {
        let plans = visit_plans(load, view);
        if plans.is_empty() {
            return Effects::none();
        }
        self.said = false;
        self.keys = 0;
        self.start(plans)
    }

    /// An answer is in: once nothing is read or added any more, the loads a pull let go on are
    /// said with the stick's removal, when it waited for them; and once no wallet waits for its
    /// sheet either, what came in is said once (`main`'s `import_toast`).
    fn settle(&mut self) -> Effects<Msg, Out> {
        if self.puts > 0 || !self.loads.is_empty() {
            return Effects::none();
        }
        if std::mem::take(&mut self.pull_loads) && std::mem::take(&mut self.removed_waits) {
            return match self.for_key.take() {
                // A key refused says why, and a key that fills a slot says so there: that the stick
                // was removed is not said over either.
                Some(f) if f.refused || (f.of.slot && f.first.is_some()) => {
                    Effects::none().out(Out::KeyCame(f.first))
                }
                Some(f) => Effects::none()
                    .then(removed(self.keys))
                    .out(Out::KeyCame(f.first)),
                None => Effects::none().then(removed(self.keys)),
            };
        }
        if !self.held_back.waiting.is_empty()
            || !self.asking.0.is_empty()
            || self.confirming.live()
            || !self.said
        {
            return Effects::none();
        }
        self.said = false;
        Effects::none().note(Refusal::Imported {
            wallets: self.wallets,
            keys: self.keys,
            files: self.files,
            failed: self.failed,
            why: self.why,
            renamed: self.renamed.clone(),
        })
    }
}

/// A wallet Home's Scan read is held now: said added, and landed on.
fn scanned_in(id: WalletId, unchecked: usize, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let name = cx
        .view
        .session
        .wallet(id)
        .map(|w| w.name.clone())
        .unwrap_or_default();
    Effects::none()
        .note(Refusal::WalletAdded(name, unchecked))
        .out(Out::Landed(Landed::Wallet(id)))
}

/// The read of file `id` for the load of `ticket`.
fn read(ticket: Ticket, id: FileId) -> Effects<Msg, Out> {
    Effects::none().change(ReadFile(id), ticket, |ticket, done| {
        Msg::Fetched(ticket, done.map_err(|r| r.file_text().unwrap_or_default()))
    })
}
