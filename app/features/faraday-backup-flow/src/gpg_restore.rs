//! A GPG key restored from its paperkey by the flow (`docs/GPG-PAPERKEY.md` §4.2): the public key
//! chosen is read through its file's handle, and the flow that restores its key is shown, its
//! unfinished one or a new one at Where.

use faraday_kernel::medium::stick_in_the_way;
use faraday_kernel::session::ReadFile;
use faraday_kernel::vaults::{EveryKey, PutEvery};
use faraday_kernel::{Ctx, FileId, FlowFx, FlowMsg, ScanFor, Ticket, View};
use faraday_paperkey::{Fault, RestoreFrom};
use faraday_port::bytes::Bytes;

use crate::kind::Kind;
use crate::make::{Asked, hex, record_in};
use crate::msg::LinePress;
use crate::sticks::Subject;
use crate::{BackupFlow, Out, Own, Step};

impl BackupFlow {
    /// A public key of Files was chosen to restore from: its file is read.
    pub(crate) fn choose_restore(&mut self, file: FileId) -> FlowFx<BackupFlow> {
        let ticket = self.live.chosen.begin();
        FlowFx::<BackupFlow>::none().change(ReadFile(file), ticket, |ticket, done| {
            FlowMsg::Own(Own::RestoreRead(ticket, done.map_err(|_| ())))
        })
    }

    /// Costs a SHA-1 of each key. The file chosen was read, for the ticket that asked: the flow
    /// that restores its key is shown. A file gone since begins nothing; one that is no
    /// certificate Faraday restores shows the sheet, which says why.
    pub(crate) fn restore_read(
        &mut self,
        ticket: Ticket,
        read: Result<Bytes, ()>,
    ) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        if !self.live.chosen.take(ticket) {
            return none;
        }
        // As a way in: under a write the flow being written is shown, unchanged.
        if self.live.writing.is_some() {
            return none.out(Out::Open);
        }
        let Ok(bytes) = read else {
            return none;
        };
        let Ok(from) = RestoreFrom::read(bytes.expose()) else {
            return none.out(Out::PublicKeys);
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
        self.restore_ready();
        self.on_screen = true;
    }

    /// The flow restores a key and has not yet.
    pub(crate) fn restoring(&self) -> bool {
        self.restore.is_some() && !self.made
    }

    /// Costs a SHA-1 of each key, where the lines are not held yet. A restore on show holds its
    /// lines, none typed.
    pub(crate) fn restore_ready(&mut self) {
        if !self.restoring() || self.live.restoring.is_some() {
            return;
        }
        self.live.restoring = self
            .restore
            .as_ref()
            .and_then(|from| faraday_paperkey::Live::new(&from.file).ok());
    }

    /// A restore whose paperkey is not all typed back.
    pub(crate) fn lines_missing(&self) -> bool {
        self.restoring() && !self.live.restoring.as_ref().is_some_and(|l| l.complete())
    }

    /// The lines, while the Make card takes them: the card on show is the flow's step and nothing
    /// is being kept.
    fn lines(&mut self) -> Option<&mut faraday_paperkey::Live> {
        let takes = self.step == Step::Make
            && self.shown() == Step::Make
            && self.restoring()
            && !self.live.wait.live();
        self.live.restoring.as_mut().filter(|_| takes)
    }

    /// A press or a key on the lines. Why the last make kept nothing goes with a line cleared.
    pub(crate) fn line(&mut self, line: LinePress, cx: &Ctx<'_>) {
        let Some(live) = self.lines() else {
            return;
        };
        match line {
            LinePress::At(Some(at)) => live.place(at, cx),
            // Typing goes to the one line there is.
            LinePress::At(None) => {}
            LinePress::Key(typed) => live.key(typed.key, cx),
            LinePress::Next => live.hand_in(false),
            LinePress::Again(n) => {
                live.again(n);
                self.live.make_why = None;
            }
        }
    }

    /// **Scan the paperkey**: the camera is asked for its code.
    pub(crate) fn scan_paperkey(&mut self) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        let Some(live) = self.lines().filter(|l| !l.complete()) else {
            return none;
        };
        live.ask_code();
        none.out(Out::Scan(ScanFor::Paperkey))
    }

    /// Costs what `Live::code` costs. The paperkey's code read: every line of it is taken, or why
    /// not is said under the line. One this restore did not ask for is dropped, and so is one
    /// that comes with a stick in, which is said.
    pub(crate) fn paperkey_scanned(&mut self, code: &Bytes, view: &View<'_>) {
        let Some(live) = self.lines().filter(|l| !l.complete()) else {
            return;
        };
        if !live.code_asked() {
            return;
        }
        if stick_in_the_way(view.facts).is_some() {
            live.refuse(Fault::RemoveFirst);
        } else {
            live.code(code.expose());
        }
    }

    /// Costs two Ed25519 public keys of each GPG record in the open vaults, and what
    /// `Live::finish` costs. **Restore the key**: refused where an open vault holds the key
    /// already, naming it; else the key made from the lines goes into every vault of the plan,
    /// all or none (`main`'s `restore_finish`). The lines stay until the vault owner answers.
    pub(crate) fn restore_key(&mut self, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        let into = self.plan.used_vaults();
        let Some(vaults) = self.open_ids(&into) else {
            return none;
        };
        self.live.make_why = None;
        let Some(live) = self.live.restoring.as_mut() else {
            return none;
        };
        let subject = Subject {
            id: hex(live.fingerprint()),
            name: live.user_id().duplicate(),
        };
        let open = cx.view.vaults.open();
        let held = open
            .ids()
            .find(|id| record_in(open, *id, Kind::Gpg, &subject).is_some());
        if let Some(id) = held {
            live.refuse(Fault::InVault(id));
            return none;
        }
        let Some(restored) = live.finish(|set| set.finish(cx.compute)) else {
            return none;
        };
        self.live.asked = Some(Asked {
            now: 0,
            user_id: subject.name.clone(),
            expiry: 0,
            into,
            subject: Some(subject),
        });
        let ticket = self.live.wait.begin();
        none.change(
            PutEvery {
                vaults,
                key: EveryKey::Made(restored.made.key),
            },
            ticket,
            |t, put| FlowMsg::Own(Own::Put(t, put)),
        )
    }
}
