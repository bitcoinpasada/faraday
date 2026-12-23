//! The files a plan keeps on a stick at a place (`docs/BACKUP-FLOW.md` §17.12 item 6, `main`'s
//! `wallet_stick_files_make`): made at Lock and write, once the vaults are sealed and while the keys
//! are loaded, put in the Outbox and handed to the wallet's backup flow by name, each with the thing of
//! the plan it is. The plan is handed over with every one of them in the Outbox or not at all: a file
//! that does not come to be stops the lock, and what was put for it goes again.

use faraday_kernel::session::{Admit, PublicFile, PutOutbox, PutOutboxParts, RemoveFile};
use faraday_kernel::{Ctx, FileId, FlowFx, FlowMsg, Ticket};
use faraday_plan::{At, What, is_file};
use faraday_port::bytes::Bytes;
use faraday_present::wallet_files::{
    OnStick, ReadBack, StickFile, inputs_of, on_stick, sheet_admit,
};
use faraday_text::Text;

use crate::{BackUp, Handover, Out, Own, Refusal};

/// The files of a Lock and write under way, until each is in the Outbox.
pub(crate) struct Putting {
    /// What the flow is handed then.
    handover: Box<Handover>,
    /// What each ask is of the plan, as the plan names it.
    labels: Vec<Text>,
    /// The files put that were not in the Outbox before.
    put: Vec<FileId>,
    /// The files the Outbox held before.
    before: Vec<FileId>,
    /// The first file refused, as the plan names it.
    refused: Option<Text>,
    /// The backup was left meanwhile: nothing is handed over.
    left: bool,
}

impl Putting {
    /// The same once its backup is left.
    pub(crate) fn left(mut self) -> Putting {
        self.left = true;
        self
    }
}

/// Whether Lock and write makes `what` for the stick at `at`; a plan that keeps another file there is
/// refused with its name.
pub(crate) fn made_here(at: At, what: What) -> bool {
    let public = matches!(
        what,
        What::WalletFile(_) | What::ShareFile(..) | What::SoftwareFile
    );
    matches!(at, At::Stick(..)) && (public || what.seed_stick_file_seed().is_some())
}

impl BackUp {
    /// The things the plan keeps as files on sticks at places, each once.
    fn on_sticks(&self) -> Vec<What> {
        let Some(mapped) = self.kept_mapped() else {
            return Vec::new();
        };
        let mut all = Vec::new();
        let sticks = mapped.map.iter().filter(|s| matches!(s.at, At::Stick(..)));
        for (what, _) in sticks.flat_map(|s| &s.holds) {
            if is_file(*what) && !all.contains(what) {
                all.push(*what);
            }
        }
        all
    }

    /// Costs the files' making (`on_stick`, `plain_file`). What each thing the plan keeps on a stick is
    /// made as; the refusal names the first that does not come to be.
    fn stick_files(&self, cx: &Ctx<'_>) -> Result<Vec<(What, Made)>, Refusal> {
        let whats = self.on_sticks();
        if whats.is_empty() {
            return Ok(Vec::new());
        }
        let wallet = self.wallet().and_then(|id| cx.view.session.wallet(id));
        let wallet = wallet.ok_or(Refusal::NoWallet)?;
        let inputs = inputs_of(wallet, Some(self.answers().omit), cx);
        let software = &self.answers().software;
        let made = whats.into_iter().map(|what| {
            let made = if what.seed_stick_file_seed().is_some() {
                self.plain_file(what, cx)
                    .map(|(put, reads)| Made::Secret(put, reads))
            } else {
                on_stick(cx.compute, &inputs, what, software).map(Made::Public)
            };
            made.map(|f| (what, f))
                .ok_or_else(|| Refusal::FileNotMade(self.file_label(what)))
        });
        made.collect()
    }

    /// A file of the plan as the plan names it.
    pub(crate) fn file_label(&self, what: What) -> Text {
        what.label(self.kept_shape(), "")
    }

    /// Costs what `hand_over` and the files' making cost, and a hash of each. The vaults are sealed: the
    /// sticks' files are made and put in the Outbox, and the checklist is handed over once each is there;
    /// at once where the plan keeps none.
    pub(crate) fn make_stick_files(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<BackUp>, Refusal> {
        let mut fx = FlowFx::<BackUp>::none();
        let mut handover = Box::new(self.hand_over(cx)?);
        let made = self.stick_files(cx)?;
        if made.is_empty() {
            return Ok(fx.out(Out::LockAndWrite(handover)));
        }
        let (mut labels, mut asks) = (Vec::new(), Vec::new());
        for (what, made) in made {
            let label = self.file_label(what);
            let OnStick {
                texts,
                pictures,
                reads,
            } = match made {
                Made::Public(files) => files,
                Made::Secret(put, reads) => {
                    let name = put.name.clone();
                    handover.stick_files.push(StickFile {
                        what,
                        name,
                        sha: None,
                        reads,
                    });
                    asks.push(Ask::One(put));
                    labels.push(label);
                    continue;
                }
            };
            let reads = texts
                .iter()
                .map(|_| None)
                .chain(reads.into_iter().map(Some));
            for ((name, bytes), reads) in texts.iter().chain(&pictures).zip(reads) {
                let sha = faraday_crypto::sha256_whole(cx.compute, bytes.expose());
                // It would take the place of the checklist's own file of that name.
                let mut public = handover.public.iter();
                if public.any(|(n, s)| n == name && *s != sha) {
                    return Err(Refusal::FileNotMade(label));
                }
                handover.stick_files.push(StickFile {
                    what,
                    name: name.clone(),
                    sha: Some(sha),
                    reads,
                });
            }
            for (name, bytes) in texts {
                let admit = Admit::Public(sheet_admit(&name));
                asks.push(Ask::One(PutOutbox { name, bytes, admit }));
            }
            asks.extend(picture(pictures));
            labels.resize(asks.len(), label);
        }
        let outbox = cx.view.session.outbox().iter();
        let puts = self.putting_begins(Putting {
            handover,
            labels,
            put: Vec::new(),
            before: outbox.map(|f| f.id).collect(),
            refused: None,
            left: false,
        });
        for (at, ask) in asks.into_iter().enumerate() {
            let ticket = puts.begin(at);
            fx = match ask {
                Ask::One(put) => fx.change(put, ticket, |ask, done| {
                    let done = done.map(|file| vec![file]).map_err(|_| ());
                    FlowMsg::Own(Own::StickFilesPut(ask, done))
                }),
                Ask::Parts(put) => fx.change(put, ticket, |ask, done| {
                    FlowMsg::Own(Own::StickFilesPut(ask, done.map_err(|_| ())))
                }),
            };
        }
        Ok(fx)
    }

    /// The Outbox's answer to one ask. After the last the checklist is handed over; or, where one was
    /// refused or the backup was left meanwhile, what this Lock and write put goes again and nothing is
    /// locked.
    pub(crate) fn stick_files_put(
        &mut self,
        ask: Ticket,
        done: Result<Vec<FileId>, ()>,
    ) -> FlowFx<BackUp> {
        let mut fx = FlowFx::<BackUp>::none();
        let Some((at, mut putting)) = self.put_answered(ask) else {
            return fx;
        };
        match done {
            Ok(files) => {
                let new = files.into_iter().filter(|f| !putting.before.contains(f));
                putting.put.extend(new);
            }
            Err(()) if putting.refused.is_none() => {
                putting.refused = putting.labels.get(at).cloned();
            }
            Err(()) => {}
        }
        if self.putting() {
            self.putting_goes_on(putting);
            return fx;
        }
        if putting.refused.is_none() && !putting.left {
            return fx.out(Out::LockAndWrite(putting.handover));
        }
        for file in putting.put {
            fx = fx.change(RemoveFile(file), (), |(), _| {
                FlowMsg::Own(Own::StickFileGone)
            });
        }
        match putting.refused {
            Some(label) if !putting.left => fx.note(Refusal::FileNotMade(label)),
            _ => fx,
        }
    }
}

/// What a thing of the plan is made as.
enum Made {
    /// Public files.
    Public(OnStick),
    /// A seed's file, with the hold that lets it out, and what its code must read back as where it is a
    /// picture.
    Secret(PutOutbox, Option<ReadBack>),
}

/// What is asked of the Outbox at once.
enum Ask {
    One(PutOutbox),
    /// The parts of one text: one of them says nothing of it, so they go in together.
    Parts(PutOutboxParts),
}

/// The ask for a picture's `files`, where there is one.
fn picture(mut files: Vec<(Text, Bytes)>) -> Option<Ask> {
    if files.len() > 1 {
        return Some(Ask::Parts(PutOutboxParts { files }));
    }
    let (name, bytes) = files.pop()?;
    let admit = Admit::Public(PublicFile::Picture);
    Some(Ask::One(PutOutbox { name, bytes, admit }))
}
