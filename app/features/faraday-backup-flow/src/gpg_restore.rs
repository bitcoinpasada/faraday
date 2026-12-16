//! A GPG key restored from its paperkey by the flow (`docs/GPG-PAPERKEY.md` §4.2): the public key
//! chosen is read through its file's handle, and the flow that restores its key is shown, its
//! unfinished one or a new one at Where.

use faraday_kernel::session::ReadFile;
use faraday_kernel::{FileId, FlowFx, FlowMsg, Ticket};
use faraday_paperkey::RestoreFrom;
use faraday_port::bytes::Bytes;

use crate::kind::Kind;
use crate::{BackupFlow, Out, Own};

impl BackupFlow {
    /// A public key of Files was chosen to restore from: its file is read.
    pub(crate) fn choose_restore(&mut self, file: FileId) -> FlowFx<BackupFlow> {
        let ticket = self.live.chosen.begin();
        FlowFx::<BackupFlow>::none().change(ReadFile(file), ticket, |ticket, done| {
            FlowMsg::Own(Own::RestoreRead(ticket, done.map_err(|_| ())))
        })
    }

    /// Costs a SHA-1 of each key. The file chosen was read, for the ticket that asked: the flow
    /// that restores its key is shown. A file gone since, or one that is no certificate Faraday
    /// restores, begins nothing (the sheet lists none).
    pub(crate) fn restore_read(
        &mut self,
        ticket: Ticket,
        read: Result<Bytes, ()>,
    ) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        if !self.live.chosen.take(ticket) || self.live.writing.is_some() {
            return none;
        }
        let Some(from) = read
            .ok()
            .and_then(|bytes| RestoreFrom::read(bytes.expose()).ok())
        else {
            return none;
        };
        self.begin_restore(from);
        none.out(Out::Open)
    }

    /// The flow that restores the key `from` is for is the one shown: its unfinished one where it
    /// is, else a new one at Where (`main`'s `restore_flow`).
    pub(crate) fn begin_restore(&mut self, from: RestoreFrom) {
        let is = |f: &BackupFlow| {
            !f.made
                && f.restore
                    .as_ref()
                    .is_some_and(|r| r.fingerprint == from.fingerprint)
        };
        if !is(self) {
            let next = match self.beside.iter().position(is) {
                Some(at) => self.beside.remove(at),
                None => {
                    let mut fresh = BackupFlow::new(Kind::Gpg);
                    fresh.restore = Some(from);
                    fresh
                }
            };
            self.swap_in(next);
        }
        self.on_screen = true;
    }
}
