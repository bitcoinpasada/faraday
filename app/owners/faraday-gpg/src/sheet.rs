//! **Restore a GPG key**: the sheet of Files' public keys a restore begins from
//! (`docs/GPG-PAPERKEY.md` §4.1). Every file Files reads as a GPG file is read once as the sheet
//! opens; a row is one that reads as a certificate, with its first user ID and its fingerprint.
//! Public, all of it.

use faraday_kernel::shared::session::{FileKind, FileView};
use faraday_kernel::{FileId, Public, Ticket};
use faraday_pgp::{Certificate, fingerprint_text};
use faraday_port::Text;

/// One public key of Files, as the sheet lists it.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct Row {
    /// Its file.
    pub(crate) id: FileId,
    /// Its first user ID.
    pub(crate) user_id: Text,
    /// Its fingerprint in groups of four.
    pub(crate) fingerprint: Text,
}

/// The sheet up: the reads asked and the rows read.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct Sheet {
    /// The listing asked: an answer of another ticket is not this sheet's.
    pub(crate) listing: Ticket,
    /// The files asked and not answered.
    pub(crate) pending: Vec<FileId>,
    /// The public keys read, in the Inbox's order once every read is in.
    pub(crate) rows: Vec<Row>,
}

impl Sheet {
    /// The files of the Inbox the sheet reads: those Files reads as GPG files.
    pub(crate) fn files(inbox: &[FileView]) -> impl Iterator<Item = FileId> + '_ {
        inbox
            .iter()
            .filter(|f| f.kind == FileKind::Gpg && !f.secret)
            .map(|f| f.id)
    }

    /// Costs a SHA-1 of each key. A file read: listed where it is a certificate Faraday reads,
    /// left out where it is not (`Certificate::read` refuses it). Rows keep the Inbox's order.
    pub(crate) fn read(&mut self, id: FileId, bytes: &[u8], inbox: &[FileView]) {
        self.pending.retain(|p| *p != id);
        let Ok(cert) = Certificate::read(bytes) else {
            return;
        };
        self.rows.retain(|r| r.id != id);
        self.rows.push(Row {
            id,
            user_id: cert
                .user_ids()
                .first()
                .map(Text::duplicate)
                .unwrap_or_default(),
            fingerprint: fingerprint_text(&cert.fingerprint()),
        });
        let at = |id: FileId| inbox.iter().position(|f| f.id == id).unwrap_or(usize::MAX);
        self.rows.sort_by_key(|r| at(r.id));
    }

    /// The file listed at place `k`, while it is still in the Inbox.
    pub(crate) fn file(&self, k: u32, inbox: &[FileView]) -> Option<FileId> {
        let row = self.rows.get(k as usize)?;
        inbox.iter().any(|f| f.id == row.id).then_some(row.id)
    }
}
