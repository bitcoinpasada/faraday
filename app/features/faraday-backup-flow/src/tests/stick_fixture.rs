//! Fixture sticks for the Write step's tests: a FAT32 image in memory that answers the storage
//! asks as the disk process does (its name rules for a taken name included), and the driver that
//! runs a flow's asks, its Outbox takes and its jobs against it. No write reaches a real disk.

use faraday_app_test::{TestView, asked, changed, seen, work};
use faraday_crypto::Secret;
use faraday_fat::Volume;
use faraday_fat::{Region, format32};
use faraday_kernel::session::{self, FileView};
use faraday_kernel::shared::{AnyChange, Done};
use faraday_kernel::{Ctx, FlowFx, FlowMsg, StepFlow};
use faraday_port::bytes::Bytes;
use faraday_port::storage::{
    Codes, OnTaken, Room, Sha256, StickId, StickInfo, StickMake, StorageAnswer, StorageAsk, Written,
};
use faraday_port::{Answer, Ask, Failure};
use faraday_text::Text;

use crate::kind::{Kind, Step};
use crate::plan::VaultPlan;
use crate::sticks::{Bound, Confirm, Sealed};
use crate::{BackupFlow, Own};

/// The vault file's name in the tests.
pub(crate) const VAULT: &str = "a.kdbx";

/// The SHA-256 of `b`, as the flow and the disk process compute it.
pub(crate) fn sha(b: &[u8]) -> [u8; 32] {
    faraday_crypto::sha256_whole(faraday_app_test::test_compute(), b)
}

/// A stick in a test: a FAT32 image, or none where it is not FAT32.
pub(crate) struct Fixture {
    /// Its id.
    pub(crate) id: &'static str,
    /// Its label.
    pub(crate) label: &'static str,
    /// The volume, `None` for a stick that is not FAT32.
    volume: Option<Volume<Vec<u8>>>,
    /// It takes no write.
    pub(crate) read_only: bool,
    /// Its files cannot be read for their hash, so a taken name comes without one.
    pub(crate) unreadable: bool,
    /// A file read back has its first byte changed.
    pub(crate) flips: bool,
    /// What the codes of its pictures read as, a picture read at a time; none once they run out.
    pub(crate) codes: Vec<Vec<Vec<u8>>>,
    /// How many writes it has room for.
    takes: usize,
    /// The names it was asked to write, in order.
    pub(crate) writes: Vec<(String, OnTaken)>,
}

impl Fixture {
    /// A FAT32 stick of about 35 MB with these files.
    pub(crate) fn fat(id: &'static str, label: &'static str, files: &[(&str, &[u8])]) -> Fixture {
        let sectors = 70_000u64;
        let mut img = vec![0u8; sectors as usize * 512];
        for r in format32(sectors, 0, 7, None).unwrap().regions() {
            if let Region::Bytes { at, data } = r {
                img[at as usize..at as usize + data.len()].copy_from_slice(&data);
            }
        }
        let mut volume = Volume::open(img).unwrap();
        for (n, b) in files {
            volume.create(n, b).unwrap();
        }
        volume.flush().unwrap();
        Fixture {
            id,
            label,
            volume: Some(volume),
            read_only: false,
            unreadable: false,
            flips: false,
            codes: Vec::new(),
            takes: usize::MAX,
            writes: Vec::new(),
        }
    }

    /// A stick whose partition is not FAT32: its image is all zeros, and does not open.
    pub(crate) fn not_fat(id: &'static str, label: &'static str) -> Fixture {
        assert!(Volume::open(vec![0u8; 70_000 * 512]).is_err());
        Fixture {
            id,
            label,
            volume: None,
            read_only: false,
            unreadable: false,
            flips: false,
            codes: Vec::new(),
            takes: usize::MAX,
            writes: Vec::new(),
        }
    }

    /// A FAT32 stick filled to all but 4 KiB.
    pub(crate) fn full(id: &'static str, label: &'static str) -> Fixture {
        let mut f = Fixture::fat(id, label, &[]);
        if let Some(v) = f.volume.as_mut() {
            let (free, _) = v.space().unwrap();
            v.create("filler.bin", &vec![7u8; (free - 4096) as usize])
                .unwrap();
            v.flush().unwrap();
        }
        f
    }

    /// A FAT32 stick that runs full after its first write.
    pub(crate) fn one_file_left(id: &'static str, label: &'static str) -> Fixture {
        let mut f = Fixture::fat(id, label, &[]);
        f.takes = 1;
        f
    }

    /// The stick as the disk process lists it.
    pub(crate) fn info(&mut self) -> StickInfo {
        let (serial, files): (Option<u32>, Vec<(Text, u64)>) = match self.volume.as_mut() {
            Some(v) => (
                v.serial(),
                v.list()
                    .unwrap()
                    .into_iter()
                    .filter(|e| !e.dir)
                    .map(|e| (e.name, u64::from(e.size)))
                    .collect(),
            ),
            None => (None, Vec::new()),
        };
        let vaults = files
            .iter()
            .filter(|(n, _)| n.ends_with(".kdbx"))
            .map(|(n, _)| n.clone())
            .collect();
        StickInfo {
            id: StickId(Text::of(self.id)),
            label: Text::of(self.label),
            boot: false,
            serial,
            files,
            vaults,
            make: StickMake::default(),
        }
    }

    /// The bytes of `name` on the stick.
    pub(crate) fn file(&mut self, name: &str) -> Option<Vec<u8>> {
        self.volume.as_mut()?.read(name, u32::MAX).ok()
    }

    /// A file read back, its first byte changed on a stick that flips.
    fn read(&mut self, name: &str) -> Result<Bytes, Failure> {
        let mut bytes = self.file(name).ok_or(Failure::Gone)?;
        if let Some(first) = bytes.first_mut().filter(|_| self.flips) {
            *first ^= 0xff;
        }
        Ok(Secret::new(bytes))
    }

    /// A storage ask answered as the disk process answers it.
    pub(crate) fn answer(&mut self, ask: Ask) -> Answer {
        let Ask::Storage(ask) = ask else {
            panic!("only a storage ask goes to a stick");
        };
        Answer::Storage(match ask {
            StorageAsk::Space { .. } => StorageAnswer::Space(match self.volume.as_mut() {
                Some(v) => v
                    .space()
                    .map(|(free, size)| Room { free, size })
                    .map_err(|_| Failure::Adapter),
                None => Err(Failure::NotFat),
            }),
            StorageAsk::Read { name, .. } => StorageAnswer::Read(self.read(&name)),
            StorageAsk::ReadCodes { name, .. } => {
                let codes = (!self.codes.is_empty()).then(|| self.codes.remove(0));
                StorageAnswer::Codes(self.read(&name).map(|picture| Codes {
                    picture,
                    codes: codes.into_iter().flatten().map(Secret::new).collect(),
                }))
            }
            StorageAsk::Write {
                name,
                bytes,
                copies,
                on_taken,
                replace,
                ..
            } => {
                self.writes.push((name.as_str().to_string(), on_taken));
                // A file that is no vault goes over whatever has its name where it is to replace.
                let copies = match (replace && on_taken == OnTaken::Beside, self.file(&name)) {
                    (true, Some(there)) => vec![Sha256(sha(&there))],
                    _ => copies,
                };
                StorageAnswer::Written(self.write(&name, bytes.expose(), &copies, on_taken))
            }
            _ => panic!("the flow asked the stick for something else"),
        })
    }

    /// A write, by the disk process's rule: a file under the name is replaced only where it is
    /// one of `copies` or the one `Over` names; else the vault waits (`Ask`) or goes beside.
    fn write(
        &mut self,
        name: &str,
        bytes: &[u8],
        copies: &[Sha256],
        on_taken: OnTaken,
    ) -> Result<Written, Failure> {
        if self.read_only {
            return Err(Failure::ReadOnly);
        }
        if self.writes.len() > self.takes {
            return Err(Failure::NoRoom);
        }
        let there = self.file(name);
        let v = self.volume.as_mut().ok_or(Failure::NotFat)?;
        let put = |v: &mut Volume<Vec<u8>>, n: &str| -> Result<Written, Failure> {
            v.create(n, bytes).map_err(|_| Failure::NoRoom)?;
            v.flush().map_err(|_| Failure::Adapter)?;
            Ok(Written::Wrote {
                wrote_as: Text::of(n),
            })
        };
        let Some(old) = there else {
            return put(v, name);
        };
        let old_sha = Sha256(sha(&old));
        let over = match on_taken {
            OnTaken::Over(s) => s == old_sha,
            OnTaken::Ask | OnTaken::Beside => copies.contains(&old_sha),
        };
        if over {
            v.delete(name).map_err(|_| Failure::Adapter)?;
            return put(v, name);
        }
        match on_taken {
            OnTaken::Beside => {
                let listing: Vec<(Text, u64)> = v
                    .list()
                    .map_err(|_| Failure::Adapter)?
                    .into_iter()
                    .map(|e| (e.name, 0))
                    .collect();
                let free = crate::write::beside_name(name, &listing);
                put(v, &free)
            }
            OnTaken::Ask | OnTaken::Over(_) => Ok(Written::NameTaken {
                on_stick: Text::of(name),
                sha: (!self.unreadable).then_some(old_sha),
            }),
        }
    }
}

/// The Outbox's bytes, by name, that a take answers with.
pub(crate) struct Desk {
    /// The stick in.
    pub(crate) stick: Fixture,
    /// The Outbox's files: name and bytes.
    pub(crate) outbox: Vec<(&'static str, Vec<u8>)>,
}

impl Desk {
    /// Runs `fx` and everything it leads to: asks to the stick, takes from the Outbox, jobs
    /// inline, until the flow asks nothing more.
    pub(crate) fn run(&mut self, f: &mut BackupFlow, fx: FlowFx<BackupFlow>, cx: &Ctx<'_>) {
        self.run_to_write(f, fx, cx, usize::MAX);
    }

    /// As [`Desk::run`], stopped once the stick has taken `writes` writes, the last not read back.
    pub(crate) fn run_to_write(
        &mut self,
        f: &mut BackupFlow,
        fx: FlowFx<BackupFlow>,
        cx: &Ctx<'_>,
        writes: usize,
    ) {
        let mut todo = vec![fx];
        while self.stick.writes.len() < writes
            && let Some(fx) = todo.pop()
        {
            let s = seen(fx);
            let mut msgs = Vec::new();
            for a in s.asks {
                let (ask, reply) = asked(a);
                msgs.push(reply(self.stick.answer(ask)).0);
            }
            for c in s.changes {
                let (what, reply) = changed(c);
                // At Done the files written move to Files.
                if let AnyChange::Session(session::Change::ToFiles(_)) = what {
                    msgs.push(reply(Done::Session(session::Done::ToFiles(Ok(())))).0);
                    continue;
                }
                // The last stick written releases the keys that are not here.
                if let AnyChange::Session(session::Change::ReleaseAway(_)) = what {
                    msgs.push(reply(Done::Session(session::Done::ReleaseAway(()))).0);
                    continue;
                }
                let AnyChange::Session(session::Change::TakeFile(take)) = what else {
                    panic!(
                        "the flow changed something other than a take, a move to Files or a release"
                    );
                };
                let name = outbox_name(cx, take.0);
                let bytes = self
                    .outbox
                    .iter()
                    .find(|(n, _)| *n == name.as_str())
                    .map(|(_, b)| Secret::new(b.clone()))
                    .unwrap();
                msgs.push(reply(Done::Session(session::Done::TakeFile(Ok(bytes)))).0);
            }
            for j in s.jobs {
                msgs.push(work(j).1);
            }
            msgs.extend(s.thens);
            for m in msgs {
                if let FlowMsg::Own(o) = m {
                    todo.push(f.own(o, cx));
                }
            }
        }
    }

    /// The sticks changed: the flow is told, and what it asks is run.
    pub(crate) fn notice(&mut self, f: &mut BackupFlow, cx: &Ctx<'_>) {
        let fx = f.notice(
            &faraday_kernel::Notice::Facts(faraday_kernel::FactsChanged::Sticks),
            cx,
        );
        self.run(f, fx, cx);
    }
}

/// The name of the Outbox file `id`.
fn outbox_name(cx: &Ctx<'_>, id: faraday_kernel::FileId) -> Text {
    cx.view
        .session
        .outbox()
        .iter()
        .find(|f: &&FileView| f.id == id)
        .map(|f| f.name.clone())
        .unwrap()
}

/// A GPG key's flow at Write, made, with `places` places that each keep vault 0 (an existing
/// vault, sealed as `vault`'s bytes); each place's stick bound to `label` where given.
pub(crate) fn at_write(places: usize, vault: &[u8], bound: &[Option<&str>]) -> BackupFlow {
    let mut f = BackupFlow::new(Kind::Gpg);
    f.plan.places = vec![vec![0]; places];
    f.plan.vaults = vec![VaultPlan {
        existing: true,
        file: Some(Text::of(VAULT)),
        ..VaultPlan::default()
    }];
    f.sync_slots();
    f.made = true;
    f.made_in = vec![0];
    f.sealing.push(Sealed {
        vault: 0,
        name: Text::of(VAULT),
        len: vault.len(),
        sha: sha(vault),
    });
    for (k, label) in bound.iter().enumerate() {
        if let (Some(label), Some(slot)) = (label, f.slots.get_mut(k)) {
            slot.bound = Some(Bound {
                label: Text::of(label),
                make: StickMake::default(),
                serial: Some(7),
                listing: Vec::new(),
                vaults: Vec::new(),
                free: None,
                at: None,
                confirm: Confirm::Tap,
                picks: Vec::new(),
                declined: Vec::new(),
                boot: false,
            });
        }
    }
    f.step = Step::Write;
    f
}

/// The view with `stick` in and the vault waiting in the Outbox.
pub(crate) fn view_with(stick: &mut Fixture) -> TestView {
    TestView::device()
        .with_outbox_vault(VAULT)
        .with_sticks(vec![stick.info()])
}

/// The flow's step-flow press of Continue, run against the desk.
pub(crate) fn forward(desk: &mut Desk, f: &mut BackupFlow, cx: &Ctx<'_>) -> bool {
    match f.forward(cx) {
        Ok(fx) => {
            desk.run(f, fx, cx);
            true
        }
        Err(_) => false,
    }
}

/// A press of the flow's own, run against the desk.
pub(crate) fn press(desk: &mut Desk, f: &mut BackupFlow, o: Own, cx: &Ctx<'_>) {
    let fx = f.own(o, cx);
    desk.run(f, fx, cx);
}

/// The vault's bytes as sealed, in the tests.
pub(crate) const BYTES: &[u8] = b"the vault as sealed at the lock";

/// A desk with `stick` in and the vault in the Outbox.
pub(crate) fn desk(stick: Fixture) -> Desk {
    Desk {
        stick,
        outbox: vec![(VAULT, BYTES.to_vec())],
    }
}
