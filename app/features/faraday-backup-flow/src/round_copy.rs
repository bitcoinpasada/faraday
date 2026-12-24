//! The round's **Copy the key** for a wallet (`docs/BACKUP-FLOW.md` §15.8): each vault the round
//! fills takes what the plan now puts in it, in one change the vault owner makes whole or not at
//! all (`vaults::WalletCopy`). No wallet is loaded after the lock, so what no vault holds of its
//! description is read from the wallet files Files keeps, and the copy is asked again with them.

use faraday_bip::policy::WalletId;
use faraday_forms::Form;
use faraday_kernel::session::{FileKind, ReadFile, WantedString};
use faraday_kernel::vaults::{
    CopyAsk, CopyStop, CopyVault, Name, Part, Stays, WalletCopied, WalletCopy,
};
use faraday_kernel::{Ctx, FileId, FlowFx, FlowMsg, Public, Ticket, View, plain_at_lock};
use faraday_port::bytes::Bytes;
use faraday_present::keep::KeepAsk;
use faraday_text::Text;

use crate::make::{Asked, MakeWhy};
use crate::{BackupFlow, KeepPress, Own, Step};

/// The wallet files of Files read for a copy that found no description in a vault.
#[derive(Public)]
pub struct Described {
    /// Those read so far, as text.
    texts: Vec<Text>,
    /// Those still to read.
    left: Vec<FileId>,
}

plain_at_lock!(Described);

/// What Add a key is opened for from the round's Make card.
pub(crate) enum FromCopy {
    /// A key, on this form where one is told.
    Key(Option<Form>),
    /// One codex32 string of a key loaded.
    String(WantedString),
}

/// The public wallet files of the inbox and the outbox.
fn wallet_files(view: &View<'_>) -> Vec<FileId> {
    let files = view.session.inbox().iter().chain(view.session.outbox());
    files
        .filter(|f| f.kind == FileKind::Wallet && !f.secret)
        .map(|f| f.id)
        .collect()
}

/// A seed the copy asks about, each field of its record kept until it is unticked.
fn kept_until_unticked(ask: CopyAsk) -> KeepAsk {
    KeepAsk {
        fp: ask.fingerprint,
        label: ask.label,
        keeps: ask.fields.into_iter().map(|n| (n, true)).collect(),
    }
}

impl BackupFlow {
    /// **Copy the key** on a wallet's round.
    pub(crate) fn copy_wallet(&mut self) -> FlowFx<BackupFlow> {
        self.live.described = None;
        self.live.make_why = None;
        self.live.asked = Some(Asked {
            now: 0,
            user_id: Text::new(),
            expiry: 0,
            into: self.round_vaults(),
            subject: None,
        });
        self.send_copy()
    }

    /// What the vault owner is asked: the plan as it is now, each vault of it by its identifier,
    /// and what the flow kept of the wallet and of its vaults over the lock.
    fn wallet_copy(&self) -> Option<WalletCopy> {
        let part = self.wallet.as_ref()?;
        let vaults = self.plan.used_vaults().into_iter().map(|number| {
            Some(CopyVault {
                number,
                id: self.plan.vaults.get(number)?.salt?,
                added: !self.made_in.contains(&number),
            })
        });
        Some(WalletCopy {
            checksum: part.checksum.clone()?,
            id: part.id.as_ref().and_then(|id| WalletId::from_hex(id)),
            same: part.same.clone(),
            name: part.name.clone(),
            vaults: vaults.collect::<Option<_>>()?,
            shape: part.shape.shape(),
            answers: part.answers()?,
            base: part.base.clone(),
            before: part.before.clone(),
            phrased: part.marks.phrased.clone(),
            asked: self.live.keeps.answers(),
            descriptions: self
                .live
                .described
                .as_ref()
                .map_or_else(Vec::new, |d| d.texts.clone()),
        })
    }

    fn send_copy(&mut self) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        let Some(ask) = self.wallet_copy() else {
            self.live.asked = None;
            self.live.make_why = Some(MakeWhy::NoCopy);
            return none;
        };
        let ticket = self.live.wait.begin();
        none.change(ask, ticket, |t, done| {
            FlowMsg::Own(Own::Copied(t, Box::new(done)))
        })
    }

    /// The vault owner's answer: the vaults of the round hold what the plan puts in them, and the
    /// flow goes on to the lock; or none was changed and the Make card says why.
    pub(crate) fn copied(
        &mut self,
        ticket: Ticket,
        done: Result<WalletCopied, CopyStop>,
        cx: &Ctx<'_>,
    ) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        if !self.live.wait.take(ticket) {
            return none;
        }
        let Some(asked) = self.live.asked.take() else {
            return none;
        };
        match done {
            Ok(copied) => {
                self.keep_copied(copied, &asked.into);
                self.live.described = None;
                self.key_is_in(asked);
                none
            }
            Err(CopyStop::NoDescription | CopyStop::NoPlan(_)) if self.live.described.is_none() => {
                self.live.asked = Some(asked);
                self.live.described = Some(Described {
                    texts: Vec::new(),
                    left: wallet_files(&cx.view),
                });
                self.read_next()
            }
            Err(CopyStop::Asks(asks)) => {
                self.live.keeping = asks.into_iter().map(kept_until_unticked).collect();
                none
            }
            Err(why) => {
                self.live.described = None;
                self.live.make_why = Some(MakeWhy::Copy(Box::new(why)));
                none
            }
        }
    }

    /// The way in that types back what the last copy stopped for: Add a key, on its codex32 form for
    /// a string, and for that string alone where its key is loaded, as a key loaded already is not
    /// added again; `None` where nothing on paper is what it lacks.
    pub(crate) fn typed_back(&self, view: &View<'_>) -> Option<FromCopy> {
        let Some(MakeWhy::Copy(stop)) = &self.live.make_why else {
            return None;
        };
        let stop = match &**stop {
            CopyStop::Stays(_, what) => CopyStop::NotHere(self.stays_part(what)?),
            CopyStop::NotHere(part) => CopyStop::NotHere(*part),
            CopyStop::Unread(part, why) => CopyStop::Unread(*part, *why),
            CopyStop::OnPaper(i) => CopyStop::OnPaper(*i),
            _ => return None,
        };
        match stop {
            CopyStop::NotHere(Part::String(i, j)) | CopyStop::Unread(Part::String(i, j), _) => {
                let string = self.wanted(i, j);
                let loaded = |w: &WantedString| view.session.keys().find(w.key).is_some();
                Some(match string.filter(loaded) {
                    Some(string) => FromCopy::String(string),
                    None => FromCopy::Key(Some(Form::Codex32)),
                })
            }
            CopyStop::OnPaper(_)
            | CopyStop::NotHere(Part::Passphrase(_) | Part::Seed(_))
            | CopyStop::Unread(Part::Passphrase(_) | Part::Seed(_), _) => Some(FromCopy::Key(None)),
            _ => None,
        }
    }

    /// The last copy stopped for a codex32 string.
    pub(crate) fn waits_for_string(&self) -> bool {
        let Some(MakeWhy::Copy(stop)) = &self.live.make_why else {
            return false;
        };
        matches!(
            **stop,
            CopyStop::NotHere(Part::String(..))
                | CopyStop::Unread(Part::String(..), _)
                | CopyStop::Stays(_, Stays::Part(Part::String(..)))
        )
    }

    /// The part of the plan that a vault still holds and the plan no longer puts there; `None` for a
    /// record the flow knows no seed of.
    pub(crate) fn stays_part(&self, what: &Stays) -> Option<Part> {
        let of = |fp: &Text| {
            let part = self.wallet.as_ref()?;
            let is = |x: &Text| x.eq_ignore_ascii_case(fp);
            let named = part.shape.seeds.iter().position(|x| is(&x.name));
            named.or_else(|| part.base.iter().position(is))
        };
        Some(match what {
            Stays::WithWords(s) => Part::Passphrase(*s),
            Stays::Part(part) => *part,
            Stays::Record(Name::Key(fp, _)) => Part::Seed(of(fp)?),
            Stays::Record(Name::Passphrase(fp)) => Part::Passphrase(of(fp)?),
            Stays::Record(Name::Share(_, n, _)) => Part::Share(usize::from(*n).checked_sub(1)?),
            Stays::Record(Name::Wallet(_)) => Part::Wallet,
            Stays::Record(Name::String(..) | Name::Plan(..)) => return None,
        })
    }

    /// String `j` of seed `i`'s codex32 set, as the plan has it.
    pub(crate) fn wanted(&self, i: usize, j: usize) -> Option<WantedString> {
        let part = self.wallet.as_ref()?;
        let answers = part.answers()?;
        let set = answers.c32(i)?;
        let letter = |j: usize| faraday_plan::codex32::CHARSET.get(j).copied();
        Some(WantedString {
            key: faraday_kernel::vaults::fingerprint(&part.shape.seeds.get(i)?.name)?,
            threshold: set.k,
            identifier: Text::from_utf8_lossy(&set.identifier),
            length: set.length,
            unknown: set.unknown,
            indices: set.indices.iter().filter_map(|&j| letter(j)).collect(),
            index: letter(j)?,
        })
    }

    /// The copy goes on by itself, once what it stopped for is there or its question is answered and
    /// where the round still stands at it: refused, in words, for what its button is refused for.
    pub(crate) fn copy_on(&mut self, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        if self.step != Step::Make || !self.adding || self.live.wait.live() {
            return none;
        }
        match self.make(cx) {
            Ok(fx) => fx,
            Err(why) => none.note(why),
        }
    }

    /// A press on the sheet that asks what the seeds' records keep. Save asks the copy again with
    /// the answers; Cancel copies nothing.
    pub(crate) fn keep_press(&mut self, press: KeepPress, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        if self.live.keeping.is_empty() {
            return none;
        }
        match press {
            KeepPress::Tick(i, n) => {
                let ask = self.live.keeping.get_mut(i);
                if let Some(field) = ask.and_then(|a| a.keeps.get_mut(n)) {
                    field.1 = !field.1;
                }
                none
            }
            KeepPress::Cancel => {
                self.live.keeping.clear();
                none
            }
            KeepPress::Save => {
                let asks = core::mem::take(&mut self.live.keeping);
                self.live.keeps.answered(&asks);
                self.copy_on(cx)
            }
        }
    }

    /// The next wallet file read; the copy asked again once each is.
    fn read_next(&mut self) -> FlowFx<BackupFlow> {
        let next = self.live.described.as_mut().and_then(|d| d.left.pop());
        let Some(file) = next else {
            return self.send_copy();
        };
        let ticket = self.live.wait.begin();
        FlowFx::<BackupFlow>::none().change(ReadFile(file), ticket, |t, read| {
            FlowMsg::Own(Own::DescriptionRead(t, read))
        })
    }

    /// A wallet file's bytes for the copy; one that is gone or is no text is passed over.
    pub(crate) fn description_read(
        &mut self,
        ticket: Ticket,
        read: Result<Bytes, faraday_keys::Refusal>,
    ) -> FlowFx<BackupFlow> {
        if !self.live.wait.take(ticket) {
            return FlowFx::<BackupFlow>::none();
        }
        if let (Ok(bytes), Some(d)) = (read, self.live.described.as_mut())
            && let Ok(text) = core::str::from_utf8(bytes.expose())
        {
            d.texts.push(Text::of(text));
        }
        self.read_next()
    }

    /// The person moved the record told by `name` into the open vault of identifier `salt`. Where
    /// the flow has noted what that vault held before the backup, this is the person's too, over a
    /// lock as the rest is: no copy takes it out (`main`'s `held_before_add`). A vault with no such
    /// list yet is read whole at the first copy into it.
    pub(crate) fn moved_in(&mut self, salt: [u8; 32], name: &Text) {
        let before = self.wallet.as_mut().map(|w| w.before.iter_mut());
        let held = before.and_then(|mut all| all.find(|(s, _)| *s == salt));
        if let Some((_, held)) = held
            && !held.contains(name)
        {
            held.push(name.clone());
        }
    }

    /// What the copy wrote into the vaults `into`, for the rounds after it: what each holds of the
    /// plan, what it held before the backup first put anything in it, kept from the first copy, and
    /// the keys another wallet there names, as they are now.
    fn keep_copied(&mut self, copied: WalletCopied, into: &[usize]) {
        let Some(part) = self.wallet.as_mut() else {
            return;
        };
        for (id, held) in copied.before {
            if !part.before.iter().any(|(b, _)| *b == id) {
                part.before.push((id, held));
            }
        }
        for (id, fps) in copied.others {
            part.others.retain(|(o, _)| *o != id);
            part.others.push((id, fps));
        }
        if !copied.shares.is_empty() {
            part.shares = copied.shares;
        }
        for &v in into {
            let takes = part.takes.iter().find(|(u, _)| *u == v);
            let marks = takes.map_or_else(Vec::new, |(_, marks)| marks.clone());
            part.sealed.retain(|(u, _)| *u != v);
            part.sealed.push((v, marks));
            part.put.retain(|(u, _)| *u != v);
            if !self.live.unsealed.contains(&v) {
                self.live.unsealed.push(v);
            }
        }
    }
}
