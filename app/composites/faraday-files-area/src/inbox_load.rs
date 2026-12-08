//! The Inbox's loader of what the boot import brought (`main`'s `import_if_read` and
//! `import_load_after_pull`): each file put in the Inbox by the session owner's `PutInbox` (which
//! names a file that clashes with one in Files beside it), the wallets and keys among them added
//! through `AddKey` and `AddWallet`, and what came in counted for the toast. The bytes of a file go
//! into `PutInbox` at once and are read back by their handle when a key or wallet loads, so
//! nothing of a file is kept here, only names and counts.

use faraday_boot_import::{Brought, Unlock};
use faraday_kernel::feature::{UnlockAnswer, UnlockWhy};
use faraday_kernel::shared::session::{
    AddKey, AddWallet, Arrival, Arrived, FileKind, KeyInput, PutInbox, ReadFile, WalletSource,
};
use faraday_kernel::{AtLock, Ctx, Effects, FileId, Public, Ticket, Waiting};
use faraday_port::bytes::Bytes;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::update::Refusal;
use crate::{Msg, Out};

/// A file of the Inbox that came with the import: the name Import read it as, the name the
/// Inbox keeps it under and the kind its contents are.
#[derive(Public)]
pub(crate) struct Came {
    pub(crate) asked: Text,
    pub(crate) kept: Text,
    pub(crate) file: FileId,
    pub(crate) kind: FileKind,
}

/// What the loader holds between messages: names and counts, never a file's bytes.
#[derive(AtLock, Default)]
pub(crate) struct Loader {
    /// Each file put, by the name Import read it as, until the stick is pulled (the pull's names
    /// are those of Import, and a clash may have renamed the file).
    #[lock(public)]
    held: Vec<Came>,
    /// Answers of the puts still awaited.
    #[lock(session)]
    puts: usize,
    /// Answers of the reads and adds still awaited.
    #[lock(session)]
    loads: usize,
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
    /// The files to load once every put is answered.
    #[lock(public)]
    to_load: Vec<(FileId, FileKind)>,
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
    /// The vault owner's unlock of a vault the import brought: its ticket, live until it is
    /// answered, a second ask or a lock.
    #[lock(session)]
    unlock_ask: Waiting,
    /// The file that ask is for (not secret; with the ticket forgotten at a lock, it answers nothing).
    #[lock(public)]
    unlock_file: Option<FileId>,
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

/// Whether a file of this kind is read for a key or a wallet.
fn loads(kind: FileKind) -> bool {
    matches!(kind, FileKind::Words | FileKind::Wallet)
}

impl Loader {
    /// What Import brought: every file and vault put in the Inbox, the session owner naming one
    /// that clashes. A file that holds one xprv or one hex line is put and never loaded.
    pub(crate) fn brought(&mut self, b: Brought) -> Effects<Msg, Out> {
        self.puts = 0;
        self.loads = 0;
        self.keys = 0;
        self.wallets = 0;
        self.files = 0;
        self.failed = b.not_read;
        self.why = b.why;
        self.renamed.clear();
        self.to_load.clear();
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
            return fx.and(self.finish());
        }
        fx
    }

    /// The session's answer to a put.
    pub(crate) fn put(
        &mut self,
        asked: Text,
        kind: FileKind,
        answer: Result<Arrived, Text>,
    ) -> Effects<Msg, Out> {
        self.puts = self.puts.saturating_sub(1);
        match answer {
            Ok(a) => {
                // A file the Inbox held already did not come in: it is not counted.
                if a.how != Arrival::Already {
                    self.files += 1;
                }
                if a.name.as_str() != asked.as_str() {
                    self.renamed.push(a.name.clone());
                }
                if loads(kind) && !(self.keys_wait && kind == FileKind::Words) {
                    self.to_load.push((a.file, kind));
                }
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
        let load = std::mem::take(&mut self.to_load);
        let mut fx = Effects::none();
        for (id, kind) in load {
            fx = fx.and(self.read(id, kind));
        }
        if self.loads == 0 { self.finish() } else { fx }
    }

    /// Keys may load now: the seeds of the files Import named, under the names it read them as,
    /// whatever the Inbox kept them as.
    pub(crate) fn after_pull(&mut self, names: &[Text]) -> Effects<Msg, Out> {
        let mut fx = Effects::none();
        self.said = false;
        let wanted: Vec<(FileId, FileKind)> = names
            .iter()
            .filter_map(|n| self.held.iter().find(|h| h.asked.as_str() == n.as_str()))
            .map(|h| (h.file, h.kind))
            .filter(|(_, k)| *k == FileKind::Words)
            .collect();
        self.keys = 0;
        self.pull_loads = !wanted.is_empty();
        self.removed_waits = false;
        for (id, kind) in wanted {
            fx = fx.and(self.read(id, kind));
        }
        fx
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
        self.unlock_file = Some(file);
        Effects::none().out(Out::Unlock(ticket, file, unlock))
    }

    /// The vault owner answered the unlock asked with this ticket: the import is told, by the name
    /// it read the file as. An answer of any other ticket (an ask since replaced, or ended by a
    /// lock) is dropped.
    pub(crate) fn answered(&mut self, ticket: Ticket, answer: UnlockAnswer) -> Effects<Msg, Out> {
        if !self.unlock_ask.take(ticket) {
            return Effects::none();
        }
        let Some(file) = self.unlock_file.take() else {
            return Effects::none();
        };
        let Some(came) = self.held.iter().find(|h| h.file == file) else {
            return Effects::none();
        };
        let name = came.asked.clone();
        let told = match answer {
            UnlockAnswer::Opened => faraday_boot_import::Msg::Unlocked(name),
            UnlockAnswer::Wrong => {
                faraday_boot_import::Msg::NotUnlocked(name, faraday_boot_import::Declined::Wrong)
            }
            UnlockAnswer::Ended => {
                faraday_boot_import::Msg::NotUnlocked(name, faraday_boot_import::Declined::Ended)
            }
            UnlockAnswer::Refused(why) => faraday_boot_import::Msg::NotUnlocked(
                name,
                faraday_boot_import::Declined::Refused(why),
            ),
        };
        Effects::none().then(Msg::BootImport(told))
    }

    fn read(&mut self, id: FileId, kind: FileKind) -> Effects<Msg, Out> {
        self.loads += 1;
        Effects::none().change(ReadFile(id), (id, kind), |(id, kind), done| {
            Msg::Fetched(
                id,
                kind,
                done.map_err(|r| r.file_text().unwrap_or_default()),
            )
        })
    }

    /// A file read back: its words are added as a key, or its wallet as a wallet.
    pub(crate) fn fetched(
        &mut self,
        id: FileId,
        kind: FileKind,
        answer: Result<Bytes, Text>,
        cx: &Ctx<'_>,
    ) -> Effects<Msg, Out> {
        let Ok(bytes) = answer else {
            return self.loaded(kind, false);
        };
        match kind {
            FileKind::Words => {
                let mut words = SecretText::new();
                if let Ok(text) = std::str::from_utf8(bytes.expose()) {
                    for (i, w) in text.split_whitespace().enumerate() {
                        if i > 0 {
                            words.push(' ');
                        }
                        words.push_str(w);
                    }
                }
                Effects::none().change(
                    AddKey {
                        key: KeyInput::Words(words),
                        passphrase: None,
                    },
                    (),
                    |(), done| Msg::Loaded(FileKind::Words, done.is_ok()),
                )
            }
            FileKind::Wallet => {
                let text = Text::from_utf8_lossy(bytes.expose());
                let Ok(policy) = faraday_intake::wallet::read_wallet(cx.compute, &text) else {
                    return self.loaded(kind, false);
                };
                // The name the Inbox keeps it under: the import's, else the Inbox's own (a file
                // the stick visit's Import and load brought).
                let name = self
                    .held
                    .iter()
                    .find(|h| h.file == id)
                    .map(|h| h.kept.clone())
                    .or_else(|| {
                        let inbox = cx.view.session.inbox();
                        inbox.iter().find(|f| f.id == id).map(|f| f.name.clone())
                    })
                    .unwrap_or_default();
                Effects::none().change(
                    AddWallet {
                        policy,
                        name: Some(wallet_name(name.as_str())),
                        source: WalletSource::Named(name),
                    },
                    (),
                    |(), done| Msg::Loaded(FileKind::Wallet, done.is_ok()),
                )
            }
            _ => self.loaded(kind, false),
        }
    }

    /// The session's answer to an add of a key or a wallet.
    pub(crate) fn loaded(&mut self, kind: FileKind, ok: bool) -> Effects<Msg, Out> {
        self.loads = self.loads.saturating_sub(1);
        if ok {
            match kind {
                FileKind::Words => self.keys += 1,
                _ => self.wallets += 1,
            }
        }
        if self.loads == 0 && self.puts == 0 {
            return self.finish();
        }
        Effects::none()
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
    /// to load it is said at once.
    pub(crate) fn visit_pulled(
        &mut self,
        load: &[FileId],
        view: &faraday_kernel::View<'_>,
    ) -> Effects<Msg, Out> {
        let wanted: Vec<(FileId, FileKind)> = if view.facts.may_load_keys() {
            let inbox = view.session.inbox();
            inbox
                .iter()
                .filter(|f| load.contains(&f.id) && loads(f.kind))
                .map(|f| (f.id, f.kind))
                .collect()
        } else {
            Vec::new()
        };
        if wanted.is_empty() {
            return self.pulled();
        }
        self.said = false;
        self.keys = 0;
        self.pull_loads = true;
        self.removed_waits = true;
        let mut fx = Effects::none();
        for (id, kind) in wanted {
            fx = fx.and(self.read(id, kind));
        }
        fx
    }

    /// Every answer is in: what came in is said once (`main`'s `import_toast`); the loads a pull
    /// let go on are said with the stick's removal, when it waited for them.
    fn finish(&mut self) -> Effects<Msg, Out> {
        if std::mem::take(&mut self.pull_loads) && std::mem::take(&mut self.removed_waits) {
            return Effects::none().then(removed(self.keys));
        }
        if !std::mem::take(&mut self.said) {
            return Effects::none();
        }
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
