use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_bip::silent_wallet::{MAX_LABELS, SilentWallet};
use faraday_kernel::session::{
    AddRefusal, AddWallet, Admit, PublicFile, PutOutbox, TakeFile, WaitingItem, WalletSource,
};
use faraday_kernel::shared::Changed;
use faraday_kernel::vaults::{self, LabelsRefusal, Put, PutRefusal, RaiseLabels, Unraised};
use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Ending, FileId, FlowFx, FlowMsg, Notice, Onward, Public,
    StepFlow, Steps, View,
};
use faraday_keys::silent::Receiver;
use faraday_keys::{Part, Reveal};
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::label::stepped;
use crate::payment::{Verdict, answer, is_transaction, read_with};
use crate::state::{Dns, DnsField, Gather, Shown, same_record};
use crate::{Out, Own, Press, Silent, Toast};
use faraday_kernel::shared::silent::{RecordCheck, check_record};

/// The flow's steps, in order.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {
    /// Which loaded key.
    Key,
    /// The address, and a label.
    Address,
    /// The scan key.
    ScanKey,
    /// Whether a transaction pays the page's key.
    Check,
}

const STEPS: [Step; 4] = [Step::Key, Step::Address, Step::ScanKey, Step::Check];

/// Why a step or a message is refused.
#[derive(Public)]
pub enum Refusal {
    /// Next on Key before a key is chosen.
    NoKey,
    /// The page has no address to work on: its key waits for its backup, its record differs, or
    /// no loaded key gives it.
    NoAddress,
    /// The press would make a secret a person could take away (A32).
    Practice,
    /// The wallet's page is its own wallet already.
    IsWallet,
    /// The session's answer to the wallet added is awaited.
    Adding,
    /// Add as a wallet with no record to add: no loaded key gives it (`main`'s "Load the key
    /// first").
    LoadTheKey,
}

/// The value an answered step shows in Your choices.
#[derive(Public)]
pub enum Answer {
    /// The key the step is about.
    Key(Fingerprint),
}

/// Whether the key waits for its backup.
pub(crate) fn held(view: &View<'_>, fp: Fingerprint) -> bool {
    view.session.waiting().iter().any(|w| match w {
        WaitingItem::Held(id) => view.session.key(*id).is_some_and(|k| k.fingerprint == fp),
        WaitingItem::Psbt(_) => false,
    })
}

impl Silent {
    /// The record of the wallet the flow is the page of.
    fn record(&self, view: &View<'_>) -> Option<SilentWallet> {
        let w = view.session.wallet(self.wallet?)?;
        w.policy.silent().cloned()
    }

    /// Costs what `check_record` costs on a wallet's page (a derivation per loaded key, four at
    /// an account other than 0), two on a key's page. The page's public values, and the receiver
    /// that gives the address, on a wallet's page only from a key that gives both the record's
    /// points (a fingerprint is four bytes; the wallet is the two points).
    fn work(&self, cx: &Ctx<'_>) -> (Shown, Option<Receiver>) {
        let view = &cx.view;
        let keys = view.session.keys();
        if self.wallet.is_some() {
            let Some(w) = self.record(view) else {
                return (empty(), None);
            };
            let (check, r) = check_record(cx.compute, keys, &w);
            let held = held(view, w.fingerprint);
            let address = if held || check == RecordCheck::Differs {
                None
            } else if let Some(r) = &r {
                r.address(self.label)
            } else if self.label == 0 {
                // Unchecked: the record's own address, which is the address without a label.
                Some(Text::of(&w.address()))
            } else {
                None
            };
            let dns = self.dns(address.as_ref());
            let shown = Shown {
                check: Some(check),
                address,
                keyed: r.is_some(),
                held,
                handed: self.counted(view, &w),
                record: Some(WalletPolicy::of_silent(w)),
                dns,
            };
            return (shown, r);
        }
        let Some(fp) = self.key else {
            return (empty(), None);
        };
        let held = held(view, fp);
        let r = keys
            .position(fp)
            .and_then(|place| keys.silent_receiver(cx.compute, place, 0));
        let address = if held {
            None
        } else {
            r.as_ref().and_then(|r| r.address(self.label))
        };
        // The record of this key at account 0: what the session's wallets, the open vaults' wallet
        // records and the pages so far have handed out for it, as `main`'s `silent_count_start`
        // took it.
        let record = r.as_ref().map(|r| SilentWallet {
            network: r.network(),
            fingerprint: fp,
            account: 0,
            scan: r.scan_public_key(),
            spend: r.spend_public_key(),
            labels: 0,
        });
        let handed = record.as_ref().map_or(0, |rec| self.counted(view, rec));
        let record = record.map(WalletPolicy::of_silent);
        let dns = self.dns(address.as_ref());
        let shown = Shown {
            check: None,
            address,
            keyed: r.is_some(),
            held,
            handed,
            record,
            dns,
        };
        (shown, r)
    }

    /// A press, key or drawn line for one of the DNS record's fields, on the Address card only. A
    /// press on a box gives it the typing.
    fn typed(
        &mut self,
        field: DnsField,
        m: faraday_text_field::Msg,
        cx: &Ctx<'_>,
    ) -> FlowFx<Silent> {
        if self.at != Step::Address {
            return FlowFx::<Silent>::none();
        }
        if matches!(m, faraday_text_field::Msg::Press(_)) {
            self.focus = Some(field);
        }
        let state = match field {
            DnsField::Name => &mut self.name,
            DnsField::Domain => &mut self.domain,
        };
        let _ = faraday_text_field::update(state, m, cx);
        self.refresh(cx);
        FlowFx::<Silent>::none()
    }

    /// The DNS record the typed name and domain make of `address` (BIP-353): string formatting.
    /// A part is bad where it is typed and does not make a valid name; both fine alone but too
    /// long together, the domain is the one to shorten.
    fn dns(&self, address: Option<&Text>) -> Dns {
        use faraday_bip::silent::dns_record;
        let (n, d) = (self.name.read(0).text(), self.domain.read(0).text());
        let Some(address) = address else {
            return Dns::default();
        };
        let name_bad = !n.is_empty() && dns_record(n, "a", address.as_str()).is_err();
        let domain_bad = !d.is_empty() && dns_record("a", d, address.as_str()).is_err();
        let record = if n.is_empty() || d.is_empty() {
            None
        } else {
            dns_record(n, d, address.as_str())
                .ok()
                .map(|r| (Text::of(n), Text::of(d), Text::of(r.as_str())))
        };
        Dns {
            name_bad,
            domain_bad: domain_bad
                || (!name_bad && !n.is_empty() && !d.is_empty() && record.is_none()),
            record,
        }
    }

    /// Works the page out again if what it was derived from changed.
    fn refresh(&mut self, cx: &Ctx<'_>) {
        let of = self.shown_of(&cx.view);
        if self.shown.get(&of).is_some() {
            return;
        }
        let (shown, _) = self.work(cx);
        self.shown.put(of, shown);
    }

    /// The most labels `rec`'s record has handed out: in the session's wallets, in the open
    /// vaults' wallet records (03 §7.6) and by this session's pages.
    fn counted(&self, view: &View<'_>, rec: &SilentWallet) -> u32 {
        let session = view
            .session
            .wallets()
            .iter()
            .filter_map(|w| w.policy.silent())
            .filter(|w| same_record(w, rec))
            .map(|w| w.labels);
        let store = view.vaults.open();
        let vaults = store.ids().flat_map(|id| {
            store
                .records(id)
                .of(kind::WALLET)
                .filter_map(|(_, r)| r.public_text(field::WALLET).and_then(SilentWallet::parse))
                .filter(|w| same_record(w, rec))
                .map(|w| w.labels)
                .collect::<Vec<_>>()
        });
        session.chain(vaults).fold(self.count(rec), u32::max)
    }

    /// The most labels any record, session wallet, open vault or earlier press has handed out for
    /// the page. The vaults are read at the call, since the cache's key does not move when a vault
    /// opens, closes or changes (03 §7.6).
    fn handed(&self, view: &View<'_>) -> u32 {
        let record = self.record(view).map_or(0, |r| r.labels);
        let live = self
            .shown(view)
            .and_then(|s| s.record.as_ref())
            .and_then(WalletPolicy::silent)
            .map_or(0, |r| self.counted(view, r));
        record
            .max(live)
            .max(self.shown(view).map_or(0, |s| s.handed))
    }

    /// Each record with labels counted, once, at its highest count: the session's wallets and
    /// what this session's pages handed out (`main`'s catch-up at a vault opening, 03 §7.6).
    fn held(&self, view: &View<'_>) -> Vec<WalletPolicy> {
        let mut held: Vec<WalletPolicy> = Vec::new();
        let session = view
            .session
            .wallets()
            .iter()
            .filter_map(|w| w.policy.silent());
        let handed = self.handed_out.iter().filter_map(WalletPolicy::silent);
        for rec in session.chain(handed).filter(|w| w.labels > 0) {
            match held
                .iter()
                .position(|p| p.silent().is_some_and(|w| same_record(w, rec)))
            {
                Some(i) => {
                    if held[i].silent().is_some_and(|w| w.labels < rec.labels) {
                        held[i] = WalletPolicy::of_silent(rec.clone());
                    }
                }
                None => held.push(WalletPolicy::of_silent(rec.clone())),
            }
        }
        held
    }

    /// Sends again each raise a vault could not take for want of memory, while it was being sealed
    /// or because a seal could not write it, as `main` did at every press and storage event.
    fn again(&self, fx: FlowFx<Silent>) -> FlowFx<Silent> {
        self.pending
            .iter()
            .fold(fx, |fx, sent| raise(fx, sent.clone()))
    }

    /// The vault owner's answer to the count `sent`: each refusal is told once (a read-only or
    /// full vault, until its version moves; another, until the count is raised in that record
    /// again); one that memory, a seal under way or a seal that could not write caused is kept for
    /// its record and sent again.
    fn raised(
        &mut self,
        sent: WalletPolicy,
        done: Result<(), LabelsRefusal>,
        view: &View<'_>,
    ) -> FlowFx<Silent> {
        let same = |a: &WalletPolicy, b: &WalletPolicy| match (a.silent(), b.silent()) {
            (Some(a), Some(b)) => same_record(a, b),
            _ => false,
        };
        let labels = |p: &WalletPolicy| p.silent().map(|w| w.labels);
        let refused = match done {
            Ok(()) => {
                self.told.retain(|(_, _, _, t)| !same(t, &sent));
                self.pending
                    .retain(|p| !(same(p, &sent) && labels(p) <= labels(&sent)));
                return FlowFx::<Silent>::none();
            }
            // No open vault holds the record any more (the one that refused closed): nothing
            // waits for it; a vault that opens later is raised at `Changed::Opened`.
            Err(LabelsRefusal::NoVault) => {
                self.pending.retain(|p| !same(p, &sent));
                return FlowFx::<Silent>::none();
            }
            Err(LabelsRefusal::NotAll(refused)) => refused,
        };
        if refused.iter().any(|r| {
            matches!(
                r.why,
                Unraised::Short(_) | Unraised::Unwritable | Unraised::Sealing
            )
        }) {
            match self.pending.iter_mut().find(|p| same(p, &sent)) {
                Some(p) if labels(p) < labels(&sent) => *p = sent.clone(),
                Some(_) => {}
                None => self.pending.push(sent.clone()),
            }
        } else {
            self.pending
                .retain(|p| !(same(p, &sent) && labels(p) <= labels(&sent)));
        }
        let store = view.vaults.open();
        let mut tell = Vec::new();
        for r in refused {
            let held = matches!(r.why, Unraised::ReadOnly | Unraised::NoRoom);
            let version = store.version(r.vault);
            let told = self.told.iter().position(|(v, n, h, t)| {
                *v == r.vault
                    && *h == held
                    && if held {
                        same(t, &sent) && *n == version
                    } else {
                        *t == sent
                    }
            });
            if told.is_some() {
                continue;
            }
            if held {
                self.told
                    .retain(|(v, _, h, t)| !(*v == r.vault && *h && same(t, &sent)));
            }
            self.told.push((r.vault, version, held, sent.clone()));
            let name = store
                .records(r.vault)
                .of(kind::SLOT_LABEL)
                .find_map(|(_, rec)| rec.public_text(field::LABEL))
                .filter(|l| !l.is_empty())
                .map(Text::of);
            tell.push((name, r.why));
        }
        if tell.is_empty() {
            FlowFx::<Silent>::none()
        } else {
            FlowFx::<Silent>::none().note(Toast::NotSaved(tell))
        }
    }

    /// Costs what `work` costs. The record the page gives, as the record file and its code
    /// carry it: none where no loaded key gives it.
    fn recorded(&self, cx: &Ctx<'_>) -> Option<SilentWallet> {
        let (_, r) = self.work(cx);
        r.and_then(|r| self.wallet_of(&cx.view, &r))
    }

    /// The record of the key the page gives, as a wallet.
    fn wallet_of(&self, view: &View<'_>, r: &Receiver) -> Option<SilentWallet> {
        let fingerprint = self.key?;
        let account = self.record(view).map_or(0, |w| w.account);
        Some(SilentWallet {
            network: r.network(),
            fingerprint,
            account,
            scan: r.scan_public_key(),
            spend: r.spend_public_key(),
            labels: self.handed(view).max(self.label),
        })
    }

    /// A file's bytes came for the check under way; with the last one, the check is worked out.
    fn taken(&mut self, id: FileId, got: Option<Bytes>, cx: &Ctx<'_>) -> FlowFx<Silent> {
        let Some(gather) = self.gather.as_mut() else {
            return FlowFx::<Silent>::none();
        };
        gather.waiting = gather.waiting.saturating_sub(1);
        if let Some(bytes) = got {
            gather.ids.push(id);
            gather.bytes.push(bytes);
        }
        if gather.waiting > 0 {
            return FlowFx::<Silent>::none();
        }
        let Some(gather) = self.gather.take() else {
            return FlowFx::<Silent>::none();
        };
        let Some(at) = gather.ids.iter().position(|f| *f == gather.chosen) else {
            return FlowFx::<Silent>::none().note(Toast::NotATransaction);
        };
        let others = gather
            .bytes
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != at)
            .map(|(_, b)| b.expose().as_slice());
        let Some(spending) = read_with(gather.bytes[at].expose(), others) else {
            return FlowFx::<Silent>::none().note(Toast::NotATransaction);
        };
        self.refresh(cx);
        let receiver = self.work(cx).1;
        let checked = answer(&spending, receiver.as_ref(), self.handed(&cx.view));
        let needs = spending
            .waiting_for()
            .map(|t| Text::formatted(format_args!("{}", t)));
        self.answered = Some(Verdict {
            name: gather.name.clone(),
            checked,
            needs,
        });
        FlowFx::<Silent>::none()
    }

    fn press(&mut self, press: Press, cx: &Ctx<'_>) -> FlowFx<Silent> {
        match press {
            Press::Key(fp) => {
                self.answered = None;
                self.gather = None;
                if cx.view.session.keys().position(fp).is_none() {
                    return FlowFx::<Silent>::none();
                }
                self.key = Some(fp);
                self.wallet = None;
                self.label = 0;
                self.at = Step::Address;
                self.refresh(cx);
                FlowFx::<Silent>::none()
            }
            Press::LabelUp | Press::LabelDown => {
                let delta = if press == Press::LabelUp { 1 } else { -1 };
                self.refresh(cx);
                let before = self.handed(&cx.view);
                // The page's record, read while the page is still of the label it was worked out
                // for.
                let page = self
                    .shown(&cx.view)
                    .and_then(|s| s.record.as_ref())
                    .and_then(WalletPolicy::silent)
                    .cloned();
                self.label = stepped(self.label, before, delta);
                // A label past the count is handed out: kept for the session whichever page is
                // open next, and raised in the open vaults' records so that a restart does not
                // give it again (03 §7.6).
                let raised = page
                    .filter(|_| self.label > before)
                    .map(|rec| SilentWallet {
                        labels: self.label,
                        ..rec
                    });
                if let Some(rec) = &raised {
                    self.keep(rec);
                }
                let fx = match &raised {
                    // The session's own wallet of the record is raised too (03 §7.6).
                    Some(rec) => raise(
                        counted_in_session(FlowFx::<Silent>::none(), &cx.view, rec),
                        WalletPolicy::of_silent(rec.clone()),
                    ),
                    None => FlowFx::<Silent>::none(),
                };
                self.refresh(cx);
                fx
            }
            Press::Code => {
                let (Some(fp), Some(shown)) = (self.key, self.shown(&cx.view)) else {
                    return FlowFx::<Silent>::none();
                };
                match &shown.address {
                    Some(address) => FlowFx::<Silent>::none().out(Out::Code(
                        faraday_kernel::CodeOf::SilentAddress(fp.0),
                        address.clone(),
                    )),
                    None => FlowFx::<Silent>::none(),
                }
            }
            Press::RecordCode => match (self.key, self.recorded(cx)) {
                (Some(fp), Some(w)) => FlowFx::<Silent>::none().out(Out::Code(
                    faraday_kernel::CodeOf::SilentRecord(fp.0),
                    Text::of(&w.to_text()),
                )),
                _ => FlowFx::<Silent>::none(),
            },
            Press::DnsCode => {
                let record = self
                    .shown(&cx.view)
                    .filter(|s| s.address.is_some())
                    .and_then(|s| s.dns.record.as_ref())
                    .map(|(_, _, record)| record.clone());
                match (self.key, record) {
                    (Some(fp), Some(record)) => FlowFx::<Silent>::none()
                        .out(Out::Code(faraday_kernel::CodeOf::SilentDns(fp.0), record)),
                    _ => FlowFx::<Silent>::none(),
                }
            }
            Press::Record => {
                let Some(w) = self.recorded(cx) else {
                    return FlowFx::<Silent>::none();
                };
                // A file's name is the record's content, formed here as the Outbox's other names
                // are (`sweep-final.txn`), not a screen's text.
                let name = Text::fill("silent-{}.txt", &[&crate::state::fp_name(w.fingerprint)]);
                FlowFx::<Silent>::none().change(
                    PutOutbox {
                        name: name.clone(),
                        bytes: Bytes::new(w.to_text().into_bytes()),
                        admit: Admit::Public(PublicFile::Wallet),
                    },
                    name,
                    |name, done| FlowMsg::Own(Own::Written(name, done.is_ok())),
                )
            }
            Press::Write => {
                let Some(file) = self.record.as_mut().filter(|_| self.at == Step::Check) else {
                    return FlowFx::<Silent>::none();
                };
                let names = faraday_present::take_away::waiting([&file.name], &cx.view);
                if names.is_empty() {
                    return FlowFx::<Silent>::none();
                }
                file.wrote = true;
                FlowFx::<Silent>::none().out(Out::Write(names))
            }
            // The flow begins again at its key; the record file stays in the Outbox.
            Press::Another => {
                if self.at == Step::Check && self.record.is_some() {
                    self.another();
                }
                FlowFx::<Silent>::none()
            }
            Press::ScanVault => {
                let (_, r) = self.work(cx);
                let (Some(r), Some(fp)) = (r, self.key) else {
                    return FlowFx::<Silent>::none();
                };
                // The note's title line and the key are made by the keys' own function.
                let Some(note) = r.scan_key_note(Reveal::VaultEntry(Part::ScanKey), fp) else {
                    return FlowFx::<Silent>::none();
                };
                FlowFx::<Silent>::none().change(
                    Put {
                        vault: None,
                        record: Record::new(kind::NOTE).with(field::NOTE, note.as_bytes()),
                        also: false,
                    },
                    fp,
                    |fp, done| FlowMsg::Own(Own::Put(fp, done)),
                )
            }
            // A press on a DNS box is the field's message, made so by `From<Press> for Own`.
            Press::Name(_) | Press::Domain(_) | Press::Typing(..) => FlowFx::<Silent>::none(),
            Press::ScanOut => {
                let (_, r) = self.work(cx);
                let (Some(r), Some(fp)) = (r, self.key) else {
                    return FlowFx::<Silent>::none();
                };
                let Some(key) = r.scan_key(Reveal::OutboxFile(Part::ScanKey)) else {
                    return FlowFx::<Silent>::none();
                };
                let name = Text::fill("spscan-{}.txt", &[&crate::state::fp_name(fp)]);
                let out = crate::out::scan_key(name.as_str(), key.as_str());
                FlowFx::<Silent>::none().out(Out::Secret(Box::new(out)))
            }
            // No vault open: the vaults page, to make one or unlock one; the flow keeps its
            // choices for the way back.
            Press::Vault => {
                if cx.view.vaults.current().is_none() {
                    return FlowFx::<Silent>::none().out(Out::Go(faraday_kernel::Tool::Vaults));
                }
                FlowFx::<Silent>::none()
            }
            Press::DescriptorOut => {
                let (_, r) = self.work(cx);
                let Some(fp) = self.key else {
                    return FlowFx::<Silent>::none();
                };
                // A wallet whose key is not loaded has no scan key to write.
                let Some(r) = r else {
                    return FlowFx::<Silent>::none().note(Toast::NeedsKey(fp));
                };
                let account = self.record(&cx.view).map_or(0, |w| w.account);
                let Some(d) = r.descriptor(Reveal::OutboxFile(Part::ScanKey), fp, account) else {
                    return FlowFx::<Silent>::none();
                };
                let name = Text::fill("{}-sp-descriptor.txt", &[&crate::state::fp_name(fp)]);
                let out = crate::out::descriptor(name.as_str(), d.as_str());
                FlowFx::<Silent>::none().out(Out::Secret(Box::new(out)))
            }
            Press::Check(file) => {
                if self.gather.is_some() {
                    return FlowFx::<Silent>::none();
                }
                let inbox = cx.view.session.inbox();
                let Some(chosen) = inbox.iter().find(|f| f.id == file) else {
                    return FlowFx::<Silent>::none();
                };
                // The chosen file, and every other transaction or PSBT the Inbox holds: a previous
                // transaction of it may be among them.
                let mut fx = FlowFx::<Silent>::none();
                let mut waiting = 0;
                let ids = core::iter::once(file).chain(
                    inbox
                        .iter()
                        .filter(|f| f.id != file && is_transaction(f.kind))
                        .map(|f| f.id),
                );
                for id in ids {
                    waiting += 1;
                    fx = fx.change(TakeFile(id), id, |id, done| {
                        FlowMsg::Own(Own::Taken(id, done.ok()))
                    });
                }
                self.gather = Some(Gather {
                    chosen: file,
                    name: chosen.name.clone(),
                    waiting,
                    ids: Vec::new(),
                    bytes: Vec::new(),
                });
                self.answered = None;
                fx
            }
            Press::AddWallet => {
                if self.adding {
                    return FlowFx::<Silent>::none();
                }
                let Some(w) = self.recorded(cx) else {
                    return FlowFx::<Silent>::none();
                };
                let name = crate::state::fp_name(w.fingerprint);
                self.adding = true;
                FlowFx::<Silent>::none().change(
                    AddWallet {
                        policy: WalletPolicy::of_silent(w),
                        name: None,
                        source: WalletSource::Named(name),
                    },
                    (),
                    |(), done| FlowMsg::Own(Own::Added(done.map_err(Box::new))),
                )
            }
        }
    }
}

/// `fx` and the count `rec` hands out raised in each of the session's wallets of the same record
/// that holds fewer: the session keeps its own wallet's count, raised by `AddWallet` sent again
/// (03 §7.6, `main`'s `silent_handed.raise`). The answer is told to no one.
fn counted_in_session(fx: FlowFx<Silent>, view: &View<'_>, rec: &SilentWallet) -> FlowFx<Silent> {
    view.session
        .wallets()
        .iter()
        .filter_map(|w| w.policy.silent())
        .filter(|held| same_record(held, rec) && held.labels < rec.labels)
        .fold(fx, |fx, held| {
            fx.change(
                AddWallet {
                    policy: WalletPolicy::of_silent(SilentWallet {
                        labels: rec.labels,
                        ..held.clone()
                    }),
                    name: None,
                    source: WalletSource::Named(crate::state::fp_name(held.fingerprint)),
                },
                (),
                |(), _| FlowMsg::Own(Own::Counted),
            )
        })
}

/// `fx` and the raise of `sent`'s count in the open vaults' records.
fn raise(fx: FlowFx<Silent>, sent: WalletPolicy) -> FlowFx<Silent> {
    let labels = sent.silent().map_or(0, |w| w.labels);
    fx.change(
        RaiseLabels {
            labels,
            policy: sent.clone(),
        },
        sent,
        |sent, done| FlowMsg::Own(Own::Raised(Box::new(sent), done)),
    )
}

fn empty() -> Shown {
    Shown {
        check: None,
        address: None,
        keyed: false,
        held: false,
        handed: 0,
        record: None,
        dns: Dns::default(),
    }
}

impl StepFlow for Silent {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;
    const JOBS: &'static [faraday_kernel::JobKind] = &[];

    fn steps(&self) -> Steps<Step> {
        Steps {
            list: STEPS.to_vec(),
            known: true,
        }
    }

    fn at(&self) -> Step {
        self.at
    }

    /// Each step's section of the Guide.
    fn guide_part(&self, s: Step) -> Option<&'static str> {
        Some(match s {
            Step::Key => "silent.key",
            Step::Address => "silent.address",
            Step::ScanKey => "silent.scan",
            Step::Check => "silent.check",
        })
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        match s {
            Step::Key => self.key.map(Answer::Key),
            Step::Address | Step::ScanKey | Step::Check => None,
        }
    }

    fn back_stop(&self) -> Option<Step> {
        None
    }

    fn running(&self) -> bool {
        false
    }

    fn begun(&self) -> bool {
        self.key.is_some()
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::Now
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (Silent, FlowFx<Silent>) {
        (Silent::new(), FlowFx::<Silent>::none())
    }

    fn forward(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<Silent>, Refusal> {
        match self.at {
            Step::Key => {
                if self.key.is_none() {
                    return Err(Refusal::NoKey);
                }
                self.at = Step::Address;
                self.refresh(cx);
                Ok(FlowFx::<Silent>::none())
            }
            Step::Address => {
                self.at = Step::ScanKey;
                Ok(FlowFx::<Silent>::none())
            }
            Step::ScanKey => {
                self.at = Step::Check;
                Ok(FlowFx::<Silent>::none())
            }
            Step::Check => Ok(FlowFx::<Silent>::none().out(Out::Leave(Ending::Finished))),
        }
    }

    fn onward(&self, _view: &View<'_>) -> Onward<Refusal> {
        match self.at {
            // One choice: a press on a key opens Address.
            Step::Key => Onward::Hidden,
            Step::Address | Step::ScanKey | Step::Check => Onward::Ready,
        }
    }

    fn back(&mut self) -> Back {
        match self.at {
            Step::Key => Back::Leave,
            Step::Address => {
                self.at = Step::Key;
                Back::Stepped
            }
            Step::ScanKey => {
                self.at = Step::Address;
                Back::Stepped
            }
            Step::Check => {
                self.at = Step::ScanKey;
                Back::Stepped
            }
        }
    }

    fn open(&mut self, s: Step) -> bool {
        if s != Step::Key && self.key.is_none() {
            return false;
        }
        self.at = s;
        true
    }

    /// A worker's answer sends a waiting count again too (03 §7.6): memory may have come or a seal
    /// ended with no change the vault shows. The answer to a raise is not one, or a refusal that
    /// holds would send itself again at once.
    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<Silent> {
        let answer = matches!(
            m,
            Own::Put(..) | Own::Memory(..) | Own::Written(..) | Own::Taken(..) | Own::Added(..)
        );
        let fx = match m {
            Own::Press(p) => {
                if self.refuses(&Own::Press(p.clone()), &cx.view).is_some() {
                    return FlowFx::<Silent>::none();
                }
                let fx = self.press(p, cx);
                self.again(fx)
            }
            Own::Wallet(id) => {
                self.answered = None;
                self.gather = None;
                let Some(w) = cx
                    .view
                    .session
                    .wallet(id)
                    .and_then(|w| w.policy.silent().cloned())
                else {
                    return FlowFx::<Silent>::none();
                };
                self.key = Some(w.fingerprint);
                self.wallet = Some(id);
                self.label = 0;
                self.at = Step::Address;
                self.refresh(cx);
                FlowFx::<Silent>::none().out(Out::Open)
            }
            Own::Name(m) => self.typed(DnsField::Name, m, cx),
            Own::Domain(m) => self.typed(DnsField::Domain, m, cx),
            Own::Typed(field, typed) => {
                self.typed(field, faraday_text_field::Msg::Key(typed.key), cx)
            }
            Own::Taken(id, got) => self.taken(id, got, cx),
            Own::Raised(sent, done) => self.raised(*sent, done, &cx.view),
            Own::Written(name, true) => {
                self.record = Some(crate::state::RecordFile {
                    name: name.clone(),
                    wrote: false,
                });
                FlowFx::<Silent>::none().note(Toast::Waits(name, cx.view.facts.medium))
            }
            Own::Written(_, false) => FlowFx::<Silent>::none(),
            Own::Put(fp, Ok(())) => FlowFx::<Silent>::none().note(Toast::InVault(fp)),
            // Short of memory, the toast waits for what this computer has free.
            Own::Put(_, Err(PutRefusal::Short(need))) => {
                FlowFx::<Silent>::none().ask(faraday_port::ask::Memory, need, |need, free| {
                    FlowMsg::Own(Own::Memory(need, free))
                })
            }
            Own::Put(_, Err(why)) => FlowFx::<Silent>::none().note(put_refused(why, &cx.view)),
            Own::Memory(need, free) => FlowFx::<Silent>::none().note(Toast::Short(need, free)),
            Own::Counted => FlowFx::<Silent>::none(),
            Own::Added(done) => {
                self.adding = false;
                FlowFx::<Silent>::none().note(match done {
                    Ok(_) => Toast::Added,
                    Err(e) => not_added(*e),
                })
            }
        };
        if answer { self.again(fx) } else { fx }
    }

    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<Silent> {
        match n {
            Notice::Shared(changed) => {
                self.refresh(cx);
                let fx = self.again(FlowFx::<Silent>::none());
                // A vault opened: the counts this session raised while it was not open are written
                // into its record (03 §7.6, `main`'s catch-up), the ones already waiting aside.
                return match changed {
                    Changed::Vaults(vaults::Changed::Opened(_)) => {
                        let held = self.held(&cx.view);
                        held.iter().fold(fx, |fx, sent| {
                            let labels = sent.silent().map_or(0, |w| w.labels);
                            let waits = self.pending.iter().any(|p| {
                                p.silent().is_some_and(|w| {
                                    sent.silent().is_some_and(|s| same_record(w, s))
                                        && w.labels >= labels
                                })
                            });
                            if labels == 0 || waits {
                                fx
                            } else {
                                raise(fx, sent.clone())
                            }
                        })
                    }
                    _ => fx,
                };
            }
            // A lock stopped at the seal: a vault being sealed is open again, and what it refused
            // while it was sealed is sent again.
            Notice::LockStopped => return self.again(FlowFx::<Silent>::none()),
            // A page left keeps the flow; the files being read for a check are let go.
            Notice::Left => self.gather = None,
            Notice::Hide | Notice::Facts(_) => {}
        }
        FlowFx::<Silent>::none()
    }

    /// The person ended the flow: the transaction files being read for a check go.
    fn discard(&mut self) {
        self.gather = None;
    }

    fn refuses(&self, m: &Own, view: &View<'_>) -> Option<Refusal> {
        let Own::Press(p) = m else {
            return None;
        };
        let shown = self.shown(view);
        let usable = shown.is_some_and(|s| s.keyed && !s.held);
        match p {
            Press::Key(_) => None,
            Press::LabelUp => (!usable || self.label >= MAX_LABELS).then_some(Refusal::NoAddress),
            Press::LabelDown => (!usable || self.label == 0).then_some(Refusal::NoAddress),
            Press::Record | Press::Code | Press::RecordCode => {
                (!usable).then_some(Refusal::NoAddress)
            }
            Press::DnsCode => (!usable || shown.is_none_or(|s| s.dns.record.is_none()))
                .then_some(Refusal::NoAddress),
            Press::Check(_)
            | Press::Name(_)
            | Press::Domain(_)
            | Press::Typing(..)
            | Press::Write
            | Press::Another => None,
            Press::Vault => None,
            Press::ScanOut => {
                if view.mode.practice {
                    Some(Refusal::Practice)
                } else {
                    (!usable).then_some(Refusal::NoAddress)
                }
            }
            // A key waiting for its backup, or a record a loaded key contradicts, goes out by no
            // tool; an unchecked record is left to the press, which names the key to load.
            Press::DescriptorOut => {
                if view.mode.practice {
                    Some(Refusal::Practice)
                } else {
                    shown
                        .is_none_or(|s| s.held || s.check == Some(RecordCheck::Differs))
                        .then_some(Refusal::NoAddress)
                }
            }
            Press::ScanVault => {
                if view.mode.practice {
                    Some(Refusal::Practice)
                } else {
                    (!usable).then_some(Refusal::NoAddress)
                }
            }
            Press::AddWallet => {
                if self.wallet.is_some() {
                    Some(Refusal::IsWallet)
                } else if self.adding {
                    Some(Refusal::Adding)
                } else {
                    (!usable).then_some(Refusal::LoadTheKey)
                }
            }
        }
    }

    fn cancelled(&mut self) -> Ending {
        Ending::Cancelled
    }
}

/// The toast of a wallet the session refused: its own refusal, so the words are `main`'s.
pub(crate) fn not_added(refusal: AddRefusal) -> Toast {
    Toast::NotAdded(Box::new(match refusal {
        AddRefusal::Refused(why) => why,
        // The wallet waits for its confirmation: the keys' own refusal for that.
        AddRefusal::Unconfirmed(_) => faraday_keys::Refusal::Unconfirmed,
    }))
}

/// What a refused Save says, one answer for each way the vault refuses.
pub(crate) fn put_refused(why: PutRefusal, view: &View<'_>) -> Toast {
    match why {
        PutRefusal::NoVault => Toast::NoVault,
        PutRefusal::Short(need) => Toast::Short(need, None),
        why => Toast::Refused(why, faraday_present::vault_put::vault_label(view)),
    }
}
