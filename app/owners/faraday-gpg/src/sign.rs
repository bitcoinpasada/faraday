//! Sign a file (`main`'s `gpg_files`, `gpg_tick`, `gpg_sign_sheet_open` and `gpg_sign_ticked`): the
//! files of the Inbox the key may sign, listed by their hash, ticked by name and hash, and signed
//! one detached signature each into the Outbox after the hold. A file's bytes are read from the
//! session by its handle (`ReadFile`), hashed and let go; only its hash and, for a small text,
//! the text stay on the page, and go with it at a lock. Each signature written stays on the page
//! too, so that **Show as QR** shows it as one code (`docs/QR.md` §4).

use faraday_codec::qr::QrMatrix;
use faraday_kernel::session::FileView;
use faraday_kernel::{FileId, Ticket};
use faraday_keys::vault::VaultId;
use faraday_port::Text;

use crate::told::Told;

/// A file of the Inbox the page has read: what the page shows of it.
pub(crate) struct Listed {
    pub(crate) id: FileId,
    pub(crate) name: Text,
    pub(crate) size: usize,
    pub(crate) hash: [u8; 32],
    /// The file as text, when it is small and plain (`rules::small_text`).
    pub(crate) text: Option<Text>,
}

/// A signature the signing put in the Outbox, as its code shows it: all of it public.
pub(crate) struct Written {
    /// The file it signs.
    pub(crate) file: Text,
    /// The armoured signature: the bytes of `{file}.asc`.
    pub(crate) armored: Text,
}

/// The signing under way after the hold: each ticked file is read again, so that a file whose
/// bytes changed since it was ticked is not signed.
pub(crate) struct Run {
    pub(crate) ticket: Ticket,
    pub(crate) now: u32,
    /// The files read and not answered, by name and the hash they were ticked with.
    pub(crate) waiting: Vec<(Text, [u8; 32])>,
    /// The signatures offered to the Outbox and not answered.
    pub(crate) placing: usize,
    /// Each signature offered to the Outbox, by the place its answer names; taken out when it is
    /// answered.
    pub(crate) offered: Vec<Option<Written>>,
    pub(crate) written: usize,
    /// The first thing that stopped a file from being signed.
    pub(crate) failure: Option<Told>,
}

impl Run {
    /// Nothing is awaited any more.
    pub(crate) fn done(&self) -> bool {
        self.waiting.is_empty() && self.placing == 0
    }
}

/// The signing page of the key shown: its files, its ticks and the sheet over it.
pub(crate) struct Page {
    pub(crate) vault: VaultId,
    pub(crate) record: usize,
    pub(crate) key: [u8; 20],
    /// The listing asked: an answer of another ticket is not this page's.
    pub(crate) listing: Ticket,
    /// Files asked for and not yet answered.
    pub(crate) pending: Vec<FileId>,
    /// Files whose read a trip to Set the time dropped, by handle only: asked for again on the
    /// way back (F63).
    pub(crate) dropped: Vec<FileId>,
    pub(crate) files: Vec<Listed>,
    /// Ticked by name and hash, so a file a stick visit replaced is not ticked.
    pub(crate) ticks: Vec<(Text, [u8; 32])>,
    /// Hashes whose text is shown.
    pub(crate) shown: Vec<[u8; 32]>,
    /// **Sign with {key}** is up over the page.
    pub(crate) sheet: bool,
    /// The default ticks (the only file ticked) are made once the listing is whole.
    pub(crate) defaults: bool,
    pub(crate) run: Option<Run>,
    /// The signatures the last signing put in the Outbox, in the order they went in; the next
    /// signing replaces them.
    pub(crate) written: Vec<Written>,
    /// The code of the signature at this place of `written`, while it is shown (F32: a
    /// signature's code follows its file). Made in `update`, with the compute.
    pub(crate) code: Option<(usize, QrMatrix)>,
}

impl Page {
    pub(crate) fn new(
        vault: VaultId,
        record: usize,
        key: [u8; 20],
        listing: Ticket,
        pending: Vec<FileId>,
    ) -> Page {
        Page {
            vault,
            record,
            key,
            listing,
            defaults: true,
            pending,
            dropped: Vec::new(),
            files: Vec::new(),
            ticks: Vec::new(),
            shown: Vec::new(),
            sheet: false,
            run: None,
            written: Vec::new(),
            code: None,
        }
    }

    /// The listed files in the Inbox's order.
    pub(crate) fn rows<'a>(&'a self, inbox: &[FileView]) -> Vec<&'a Listed> {
        inbox
            .iter()
            .filter_map(|f| self.files.iter().find(|l| l.id == f.id))
            .collect()
    }

    pub(crate) fn ticked(&self, f: &Listed) -> bool {
        self.ticks.iter().any(|(n, h)| *n == f.name && *h == f.hash)
    }

    /// The files ticked, in the Inbox's order.
    pub(crate) fn chosen<'a>(&'a self, inbox: &[FileView]) -> Vec<&'a Listed> {
        self.rows(inbox)
            .into_iter()
            .filter(|f| self.ticked(f))
            .collect()
    }

    /// The listing is whole: the only file is ticked, none of several (`main`'s
    /// `gpg_default_ticks`).
    pub(crate) fn listed_all(&mut self, inbox: &[FileView]) {
        if !self.pending.is_empty() || !std::mem::take(&mut self.defaults) {
            return;
        }
        if let [one] = self.rows(inbox).as_slice() {
            self.ticks = vec![(one.name.clone(), one.hash)];
        }
    }

    /// Ticks or unticks the file listed at `k`.
    pub(crate) fn tick(&mut self, k: usize, inbox: &[FileView]) {
        let Some(tick) = self.rows(inbox).get(k).map(|f| (f.name.clone(), f.hash)) else {
            return;
        };
        match self.ticks.iter().position(|t| *t == tick) {
            Some(at) => {
                self.ticks.remove(at);
            }
            None => self.ticks.push(tick),
        }
    }

    /// Ticks every listed file, or none when every one is ticked.
    pub(crate) fn tick_all(&mut self, inbox: &[FileView]) {
        let all: Vec<(Text, [u8; 32])> = self
            .rows(inbox)
            .into_iter()
            .map(|f| (f.name.clone(), f.hash))
            .collect();
        if all.iter().all(|t| self.ticks.contains(t)) {
            self.ticks.clear();
        } else {
            self.ticks = all;
        }
    }

    /// Shows the text of the file listed at `k`, or hides it again.
    pub(crate) fn toggle_text(&mut self, k: usize, inbox: &[FileView]) {
        let Some(hash) = self.rows(inbox).get(k).map(|f| f.hash) else {
            return;
        };
        match self.shown.iter().position(|h| *h == hash) {
            Some(at) => {
                self.shown.remove(at);
            }
            None => self.shown.push(hash),
        }
    }

    /// A file went from the Inbox: it is neither listed nor ticked nor waited for.
    pub(crate) fn gone(&mut self, id: FileId) {
        self.pending.retain(|p| *p != id);
        self.dropped.retain(|p| *p != id);
        if let Some(at) = self.files.iter().position(|f| f.id == id) {
            let f = self.files.remove(at);
            self.ticks.retain(|(n, h)| !(*n == f.name && *h == f.hash));
            self.shown.retain(|h| *h != f.hash);
        }
    }
}

/// The files of the Inbox the page lists: everything but a signature (`.asc`).
pub(crate) fn signable(inbox: &[FileView]) -> impl Iterator<Item = &FileView> {
    inbox.iter().filter(|f| !f.name.as_str().ends_with(".asc"))
}
