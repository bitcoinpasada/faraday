//! The Inbox and the Outbox: the files the session holds (`main`'s `item.rs` and the lists of
//! `inbox.rs`). A file's bytes are in a wiping buffer, never copied by mistake and never shown;
//! `FileView` is its name, its kind and whether it holds a secret.

use faraday_crypto::sha256;
use faraday_crypto::work::Compute;
use faraday_kernel::session::{FileKind, FileView};
use faraday_kernel::{AtLock, Carried, FileBox, FileId, Holds};
use faraday_keys::Refusal;
use faraday_port::bytes::Bytes;
use faraday_port::storage::Sha256;
use faraday_text::Text;

/// One list of files: the views and, at the same places, the bytes.
#[derive(Default)]
struct List {
    views: Vec<FileView>,
    bytes: Vec<Bytes>,
}

impl List {
    fn place(&self, id: FileId) -> Option<usize> {
        self.views.iter().position(|v| v.id == id)
    }

    /// The place of the file named `name`, in letters of either case.
    fn named(&self, name: &str) -> Option<usize> {
        self.views
            .iter()
            .position(|v| v.name.as_str().eq_ignore_ascii_case(name))
    }

    fn push(&mut self, view: FileView, bytes: Bytes) {
        self.views.push(view);
        self.bytes.push(bytes);
    }

    fn remove(&mut self, at: usize) {
        self.views.remove(at);
        self.bytes.remove(at);
    }
}

/// Where a file is: the list and its place in it.
fn lists(files: &Files, id: FileId) -> Option<(&List, usize)> {
    [&files.inbox, &files.outbox]
        .into_iter()
        .find_map(|l| l.place(id).map(|at| (l, at)))
}

/// The files the session holds, and the count of handles it has minted.
#[derive(Default)]
pub(crate) struct Files {
    inbox: List,
    outbox: List,
    next: u32,
}

/// Whether a file of this kind may hold a secret: the secret kinds, and text or a file Faraday
/// does not read, which it cannot tell. A lock drops these from the Inbox (`main`'s
/// `FileKind::may_be_secret`).
pub(crate) fn may_be_secret(kind: FileKind) -> bool {
    matches!(
        kind,
        FileKind::Words
            | FileKind::SeedPart
            | FileKind::KeyLine
            | FileKind::SecretWallet
            | FileKind::KeyWithSecret
            | FileKind::KruxCode
            | FileKind::Entries
            | FileKind::CoreWallet
            | FileKind::Text
            | FileKind::Other
    )
}

/// Costs a header read, a PSBT parse or a wallet read. What the file is, as far as the session
/// reads it: a sealed vault, a PSBT, a wallet's description. Anything else is `Other`, which may
/// hold a secret, so a lock drops it from the Inbox. The full classification (`main`'s
/// `classify_read`) belongs to `faraday-secrets`, which is not built.
fn kind_of(c: &Compute, bytes: &[u8]) -> FileKind {
    if faraday_vault::file::inspect(bytes).is_ok() {
        return FileKind::Vault;
    }
    if faraday_psbt::Psbt::parse_bytes(c, bytes).is_ok() {
        return FileKind::Psbt;
    }
    if let Ok(text) = core::str::from_utf8(bytes)
        && !faraday_intake::wallet::holds_secret(text)
        && faraday_intake::wallet::read_wallet(c, text).is_ok()
    {
        return FileKind::Wallet;
    }
    FileKind::Other
}

/// `name` as a free name in `list`: itself, or `stem-2.ext`, `stem-3.ext` (`main`'s one
/// case-insensitive name finder).
fn free_name(list: &List, name: &str) -> Text {
    if list.named(name).is_none() {
        return Text::of(name);
    }
    let (stem, ext) = match name.rfind('.') {
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    };
    let mut n: u32 = 2;
    loop {
        let candidate = format!("{stem}-{n}{ext}");
        if list.named(&candidate).is_none() {
            return Text::of(&candidate);
        }
        n = n.saturating_add(1);
    }
}

impl Files {
    pub(crate) fn inbox(&self) -> &[FileView] {
        &self.inbox.views
    }

    pub(crate) fn outbox(&self) -> &[FileView] {
        &self.outbox.views
    }

    fn mint(&mut self) -> FileId {
        let id = FileId::minted(self.next);
        self.next = self.next.saturating_add(1);
        id
    }

    /// Takes the files the last build carried, each read again once: the Inbox's only of kinds
    /// that cannot hold a secret, every one of the Outbox.
    pub(crate) fn carried(c: &Compute, from: &mut Carried) -> Files {
        let mut files = Files::default();
        for (name, bytes) in from.take_files(FileBox::Inbox) {
            let kind = kind_of(c, bytes.expose());
            // What was carried was public; a file that now reads as one that may hold a secret
            // is not kept.
            if !may_be_secret(kind) {
                files.add(FileBox::Inbox, name, bytes, kind);
            }
        }
        for (name, bytes) in from.take_files(FileBox::Outbox) {
            let kind = kind_of(c, bytes.expose());
            files.add(FileBox::Outbox, name, bytes, kind);
        }
        files
    }

    pub(crate) fn add(&mut self, to: FileBox, name: Text, bytes: Bytes, kind: FileKind) -> FileId {
        let id = self.mint();
        let list = match to {
            FileBox::Inbox => &mut self.inbox,
            FileBox::Outbox => &mut self.outbox,
        };
        let name = free_name(list, name.as_str());
        list.push(
            FileView {
                id,
                name,
                kind,
                secret: false,
            },
            bytes,
        );
        id
    }

    /// Costs a classification. A file waiting to go to a stick. One of the same name, in letters
    /// of either case, is replaced by it (`main`'s `put_item`); the same file again is not
    /// listed twice.
    pub(crate) fn put_outbox(&mut self, c: &Compute, name: &Text, bytes: Bytes) -> FileId {
        if let Some(at) = self.outbox.named(name.as_str()) {
            if self.outbox.bytes[at].expose() == bytes.expose() {
                return self.outbox.views[at].id;
            }
            self.outbox.remove(at);
        }
        let kind = kind_of(c, bytes.expose());
        self.add(FileBox::Outbox, name.clone(), bytes, kind)
    }

    /// The bytes of file `id`, in a wiping buffer of their own; the file stays. `None` for a file
    /// that is not here.
    pub(crate) fn take(&self, id: FileId) -> Option<Bytes> {
        let (list, at) = lists(self, id)?;
        Some(Bytes::new(list.bytes[at].expose().clone()))
    }

    /// File `id` goes, its bytes wiped. Whether it was here.
    pub(crate) fn remove(&mut self, id: FileId) -> bool {
        for list in [&mut self.inbox, &mut self.outbox] {
            if let Some(at) = list.place(id) {
                list.remove(at);
                return true;
            }
        }
        false
    }

    /// File `id` is called `name` from now on: refused for a file that is not here, and for a
    /// name another file of its list has, in letters of either case. The syntax of a name is
    /// the Files feature's.
    pub(crate) fn rename(&mut self, id: FileId, name: &Text) -> Result<(), Refusal> {
        for list in [&mut self.inbox, &mut self.outbox] {
            let Some(at) = list.place(id) else {
                continue;
            };
            if list.named(name.as_str()).is_some_and(|other| other != at) {
                return Err(Refusal::NotAWallet(name.clone()));
            }
            list.views[at].name = name.clone();
            return Ok(());
        }
        Err(Refusal::NotAWallet(name.clone()))
    }

    /// Outbox file `id` was written to the stick as `sha` says: it goes from the Outbox, its bytes
    /// wiped. Refused when the bytes held are not those written.
    pub(crate) fn mark_written(&mut self, id: FileId, sha: &Sha256) -> Result<(), Refusal> {
        let Some(at) = self.outbox.place(id) else {
            return Err(Refusal::NotAWallet(Text::new()));
        };
        if sha256(self.outbox.bytes[at].expose()) != sha.0 {
            return Err(Refusal::NotAWallet(self.outbox.views[at].name.clone()));
        }
        self.outbox.remove(at);
        Ok(())
    }

    /// Whether the Outbox holds a sealed vault: the only copy of what the vault holds.
    pub(crate) fn holds_sealed_vault(&self) -> bool {
        self.outbox.views.iter().any(|v| v.kind == FileKind::Vault)
    }

    /// What one build leaves the next: each file of the Outbox, and each of the Inbox of a kind
    /// that cannot hold a secret, its bytes moved. The Inbox's other files are dropped, wiped
    /// (`main`'s `dropped_at_lock`).
    pub(crate) fn carry(&mut self, into: &mut Carried) {
        let inbox = core::mem::take(&mut self.inbox);
        for (view, bytes) in inbox.views.into_iter().zip(inbox.bytes) {
            if !may_be_secret(view.kind) && !view.secret {
                into.put_file(FileBox::Inbox, view.name, bytes);
            }
        }
        let outbox = core::mem::take(&mut self.outbox);
        for (view, bytes) in outbox.views.into_iter().zip(outbox.bytes) {
            into.put_file(FileBox::Outbox, view.name, bytes);
        }
    }
}

impl AtLock for Files {
    /// A file of the Inbox that a lock drops is something the lock loses.
    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: false,
            session: self
                .inbox
                .views
                .iter()
                .any(|v| may_be_secret(v.kind) || v.secret),
            asks_first: None,
        }
    }

    fn hide(&mut self) {}

    /// Every file of both lists goes, its bytes wiped: what is to cross the lock was moved into
    /// the carry first.
    fn at_lock(&mut self) {
        self.inbox = List::default();
        self.outbox = List::default();
    }
}
