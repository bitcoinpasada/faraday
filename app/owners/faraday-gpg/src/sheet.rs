//! **Restore a GPG key**: the sheet of Files' public keys a restore begins from
//! (`docs/GPG-PAPERKEY.md` §4.1). Every file Files reads as a GPG file is read once as the sheet
//! opens; a row is a public key in armour, with its first user ID and its fingerprint, or, under
//! those, one Faraday does not restore, by its file's name with why (`main`'s `sheet_rows`).
//! Public, all of it.

use faraday_kernel::shared::session::{FileKind, FileView};
use faraday_kernel::{FileId, Public, Ticket};
use faraday_paperkey::Fault;
use faraday_pgp::{Armor, Certificate, fingerprint_text, read_public_armor};
use faraday_port::Text;

/// One public key of Files, as the sheet lists it.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct Row {
    /// Its file.
    pub(crate) id: FileId,
    /// Its first user ID; its file's name where it is not restored here.
    pub(crate) user_id: Text,
    /// Its fingerprint in groups of four.
    pub(crate) fingerprint: Text,
    /// Why it is not restored here.
    pub(crate) refused: Option<Fault>,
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

    /// Costs a SHA-1 of each key. A file read: listed where it is a public key, with why where
    /// Faraday does not restore it; any other GPG file is left out. Rows keep the Inbox's order,
    /// those not restored under the others.
    pub(crate) fn read(&mut self, id: FileId, bytes: &[u8], inbox: &[FileView]) {
        self.pending.retain(|p| *p != id);
        if read_public_armor(bytes) != Some(Armor::PublicKey) {
            return;
        }
        let row = match Certificate::read(bytes) {
            Ok(cert) => Row {
                id,
                user_id: cert
                    .user_ids()
                    .first()
                    .map(Text::duplicate)
                    .unwrap_or_default(),
                fingerprint: fingerprint_text(&cert.fingerprint()),
                refused: None,
            },
            Err(why) => Row {
                id,
                user_id: inbox
                    .iter()
                    .find(|f| f.id == id)
                    .map(|f| f.name.duplicate())
                    .unwrap_or_default(),
                fingerprint: Text::new(),
                refused: Some(Fault::of(&why)),
            },
        };
        self.rows.retain(|r| r.id != id);
        self.rows.push(row);
        let at = |id: FileId| inbox.iter().position(|f| f.id == id).unwrap_or(usize::MAX);
        self.rows.sort_by_key(|r| (r.refused.is_some(), at(r.id)));
    }

    /// The file listed at place `k`, while it is still in the Inbox; none for one not restored.
    pub(crate) fn file(&self, k: u32, inbox: &[FileView]) -> Option<FileId> {
        let row = self.rows.get(k as usize).filter(|r| r.refused.is_none())?;
        inbox.iter().any(|f| f.id == row.id).then_some(row.id)
    }
}
