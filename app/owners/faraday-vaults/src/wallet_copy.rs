//! A wallet's **Copy the key** (`docs/BACKUP-FLOW.md` §15.8): each vault added to the plan after
//! the lock takes from the vaults that hold the wallet's keys what the plan puts in it: each seed
//! as the plan wants it, the wallet's description, the plan. Everything is gathered and every
//! vault of the plan is known to take its result before a record is written: every added vault
//! has its share, or no vault is changed.

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_kernel::medium::Words;
use faraday_kernel::session::WalletView;
use faraday_kernel::shared::Changed;
use faraday_kernel::vaults::{
    self, Bars, CopyAsk, CopyStop, CopyVault, Known, KnownRecord, Name, Need, Part, Planned,
    PutRefusal, ShareText, Stays, Unread, VaultRecord, WalletCopied, WalletCopy, fingerprint, goes,
    read_vault, share_digest, stays, vault_bars, vault_holds, vault_needs, vault_others,
    wallet_same,
};
use faraday_kernel::{Ctx, Effects};
use faraday_keys::vault::{RecordView, Staged, VaultId, codex32_share_header};
use faraday_keys::{Part as Kept, Reveal, fp_text};
use faraday_plan::{At, Mapped, What};
use faraday_present::wallet_files;
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};
use faraday_vault_contents::room_after;
use faraday_vault_seal::plan::{PlanSource, build, refused};
use faraday_vault_seal::plan_copy::{answers_over, held_plan, places, room_for_seals};

use crate::backup_save::share_record;
use crate::save::key_record;
use crate::update::{put_refusal, put_told};
use crate::{Msg, Out, State};

/// What one vault takes: the records to put in, and the places of those to take out.
struct Work {
    vault: VaultId,
    add: Vec<Add>,
    out: Vec<usize>,
}

/// A record to put in; a seed's with its number and how it is written.
struct Add {
    staged: Staged,
    seed: Option<(usize, Want)>,
}

/// A seed as the plan wants it in the vaults.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Want {
    /// The fingerprint of its record: the seed's own where the passphrase goes with it, else its
    /// words' alone.
    fp: Fingerprint,
    /// Its passphrase goes with it.
    pass: bool,
}

/// The copy asked for, and what was read of the vaults for it.
struct Copy<'a> {
    ask: &'a WalletCopy,
    c: &'a Compute,
    /// The plan mapped.
    map: &'a Mapped,
    /// The wallets loaded: the person may bring the wallet back by a way that leaves no file.
    loaded: &'a [WalletView],
    /// The open vaults of the plan, those that hold the keys first: a thing moved from one vault of
    /// the round to another is read where it still is.
    holders: Vec<VaultId>,
    /// The records of each open vault of the plan.
    reads: Vec<(VaultId, Vec<VaultRecord>)>,
}

impl Copy<'_> {
    /// Whether `p` is the wallet's own policy, in any order of its keys (by its checksum for a flow
    /// that kept no other name of it).
    fn ours(&self, p: &WalletPolicy) -> bool {
        match &self.ask.same {
            Some(same) => *same == wallet_same(p),
            None => *self.ask.checksum == *p.checksum(),
        }
    }

    /// Whether `p` is the wallet's policy with its keys in the order the answers number its seeds in:
    /// a plan kept for another order is not written over as if it were in this one.
    fn in_order(&self, p: &WalletPolicy) -> bool {
        match self.ask.id {
            Some(id) => id == p.id(),
            None => *self.ask.checksum == *p.checksum(),
        }
    }

    /// The wallet as the files of Files describe it, and as it is loaded.
    fn described(&self) -> impl Iterator<Item = WalletPolicy> {
        let texts = self.ask.descriptions.iter();
        texts
            .filter_map(|t| faraday_intake::wallet::read_wallet(self.c, t).ok())
            .chain(self.loaded.iter().map(|w| w.policy.clone()))
            .filter(|p| self.ours(p))
    }

    /// The wallet, its keys in the order the answers number its seeds in: from any record of the
    /// plan's open vaults that describes it, else from Files or the wallets loaded.
    fn policy(&self) -> Option<WalletPolicy> {
        let records = self.reads.iter().flat_map(|(_, reads)| reads);
        let mut policies = records.filter_map(|r| r.policy.as_ref());
        let held = policies.find(|p| self.in_order(p)).cloned();
        held.or_else(|| self.described().find(|p| self.in_order(p)))
    }

    /// Whether open vault `v` is one the round fills.
    fn is_added(&self, state: &State, v: VaultId) -> bool {
        let id = state.open.store.vault_id(v);
        let mut added = self.ask.vaults.iter().filter(|a| a.added);
        added.any(|a| Some(a.id) == id)
    }

    fn reads(&self, v: VaultId) -> &[VaultRecord] {
        self.reads
            .iter()
            .find(|(id, _)| *id == v)
            .map_or(&[], |(_, reads)| reads.as_slice())
    }

    /// The fingerprints seed `s` is told by: its own, and its words' alone.
    fn names(&self, s: usize) -> Option<(Fingerprint, Fingerprint)> {
        let name = fingerprint(&self.ask.shape.seeds.get(s)?.name)?;
        let base = self.ask.base.get(s).and_then(fingerprint);
        Some((name, base.unwrap_or(name)))
    }

    /// Seed `s` as the plan wants it in its vault `n`: with its passphrase, or its words alone
    /// where the plan keeps that out of this vault, whatever another vault holds.
    fn want(&self, n: usize, s: usize) -> Option<Want> {
        let (name, base) = self.names(s)?;
        let pass = self.ask.shape.seeds.get(s)?.passphrase && self.map.vault_pass(n).contains(&s);
        Some(Want {
            fp: if pass { name } else { base },
            pass,
        })
    }

    /// What the person left out of the record written as `fp`.
    fn without(&self, fp: Fingerprint) -> Vec<u8> {
        self.ask
            .asked
            .iter()
            .filter(|(f, _)| *f == fp)
            .flat_map(|(_, fields)| fields.iter().copied())
            .collect()
    }
}

/// The text Faraday makes of a wallet it read, never the bytes the record held.
fn own_text(p: &WalletPolicy) -> Text {
    match p.silent() {
        Some(silent) => Text::of(&silent.to_text()),
        None => p.to_descriptor_checksummed(),
    }
}

/// Costs, per open vault of the plan, a PBKDF2 and two elliptic-curve multiplications per key
/// record, a description read per wallet, plan and share record, and the count of its room (a copy
/// of its document near its ceiling); and a map of the plan. The copy `ask` made, or why not a
/// byte of it was written.
pub(crate) fn copy(
    state: &mut State,
    ask: &WalletCopy,
    cx: &Ctx<'_>,
) -> (Result<WalletCopied, CopyStop>, Effects<Msg, Out>) {
    let map = Mapped::of(cx.compute, &ask.shape, &ask.answers);
    match gather(state, ask, &map, cx) {
        Ok((copied, work)) => {
            let fx = write(state, ask, &map, work, cx);
            (Ok(copied), fx)
        }
        Err(why) => (Err(why), Effects::none()),
    }
}

/// The open vault of identifier `id`.
fn open_as(state: &State, id: &[u8; 32]) -> Option<VaultId> {
    let store = &state.open.store;
    store
        .ids()
        .find(|&v| store.vault_id(v).as_ref() == Some(id))
}

fn stop(state: &State, v: VaultId, why: PutRefusal) -> CopyStop {
    CopyStop::Vault(state.open.label_of(v).unwrap_or_default(), why)
}

/// What every added vault takes, with every vault of the plan checked to take its result: nothing
/// is written here.
fn gather(
    state: &mut State,
    ask: &WalletCopy,
    map: &Mapped,
    cx: &Ctx<'_>,
) -> Result<(WalletCopied, Vec<Work>), CopyStop> {
    let c = cx.compute;
    let of = |added: bool| ask.vaults.iter().filter(move |v| v.added == added);
    let holders: Vec<VaultId> = of(false)
        .chain(of(true))
        .filter_map(|v| open_as(state, &v.id))
        .collect();
    let mut copy = Copy {
        ask,
        c,
        map,
        loaded: cx.view.session.wallets(),
        holders,
        reads: Vec::new(),
    };
    let plan = copy
        .holders
        .iter()
        .find_map(|&h| held_plan(&state.open.store, c, h, &|p| copy.in_order(p)));
    // Every added vault is open, and none keeps shares the copy would drop, before any is asked
    // about or read for what it lacks.
    let mut added = Vec::new();
    for v in ask.vaults.iter().filter(|v| v.added) {
        let Some(id) = open_as(state, &v.id) else {
            return Err(CopyStop::Locked(v.number));
        };
        if state.seal.sealing() || state.open.store.read_only(id).is_some() {
            return Err(stop(state, id, PutRefusal::Unwritable));
        }
        if let Some((_, policy)) = &plan
            && refused(&state.open.store, c, id, policy)
        {
            return Err(CopyStop::OtherOrder(
                state.open.label_of(id).unwrap_or_default(),
            ));
        }
        added.push((v, id));
    }
    let keys = cx.view.session.keys();
    for v in &ask.vaults {
        if let Some(id) = open_as(state, &v.id) {
            let read = read_vault(&state.open.store, c, keys, id, &|t| {
                faraday_intake::wallet::described(c, t)
            });
            copy.reads.push((id, read));
        }
    }
    // Where no vault of the plan has the plan any more, it is written from what the flow keeps of it.
    let plan = match plan {
        None if added.iter().any(|(v, _)| ask.answers.keeps_plan(v.number)) => {
            Some(plan_made(state, &copy, &added, cx)?)
        }
        plan => plan,
    };
    let mut copied = WalletCopied {
        before: Vec::new(),
        others: Vec::new(),
        shares: Vec::new(),
    };
    let same = ask
        .same
        .clone()
        .or_else(|| copy.policy().map(|p| wallet_same(&p)));
    let same = same.unwrap_or_default();
    let texts = share_texts(&copy, &added, cx)?;
    copied.shares = texts.iter().map(|t| Some(share_digest(&t.text))).collect();
    let planned = Planned {
        shape: &ask.shape,
        answers: &ask.answers,
        map,
        base: &ask.base,
        same: &same,
        shares: &copied.shares,
    };
    let mut rules = Vec::new();
    for (v, id) in added {
        let kept = ask.before.iter().find(|(salt, _)| *salt == v.id);
        let before = match kept {
            Some((_, tokens)) => tokens.clone(),
            None => {
                let all = vault_holds(copy.reads(id));
                all.iter().map(|h| h.name.to_text()).collect()
            }
        };
        let others = vault_others(copy.reads(id), &|p| copy.ours(p));
        copied.before.push((v.id, before.clone()));
        copied.others.push((v.id, others));
        rules.push(Rules {
            number: v.number,
            vault: id,
            needs: vault_needs(&planned, v.number),
            bars: vault_bars(&planned, v.number),
            before,
        });
    }
    // What nothing typed puts right is looked for in every vault before anything is asked for.
    for r in &rules {
        no_other_string(state, &copy, r)?;
    }
    let comes: Vec<Comes> = rules.iter().flat_map(|r| coming(&copy, r)).collect();
    let mut gone: Vec<(VaultId, usize)> = Vec::new();
    for r in &rules {
        goes_out(state, &copy, r, &comes, &mut gone, cx)?;
    }
    let mut work = Vec::new();
    for r in &rules {
        let of = gone.iter().filter(|(v, _)| *v == r.vault);
        let mut w = Work {
            vault: r.vault,
            add: Vec::new(),
            out: of.map(|(_, at)| *at).collect(),
        };
        seeds(state, &copy, r.number, &mut w, cx)?;
        description(state, &copy, r.number, &mut w)?;
        kept_apart(state, &copy, &r.needs, &texts, &mut w, cx)?;
        if let Some((record, policy)) = &plan {
            plan_record(state, &copy, r.number, (record, policy), &mut w);
        }
        work.push(w);
    }
    let asks = asks(&copy, &work);
    fits(state, &copy, &work)?;
    if asks.is_empty() {
        Ok((copied, work))
    } else {
        Err(CopyStop::Asks(asks))
    }
}

/// An added vault and what the plan says of it.
struct Rules {
    number: usize,
    vault: VaultId,
    needs: Vec<Need>,
    bars: Bars,
    /// What it held before this backup first put anything in it, by name.
    before: Vec<Text>,
}

/// A secret the copy puts into a vault: a seed as the plan wants it, or what another record is
/// called.
struct Comes {
    vault: VaultId,
    seed: Option<(usize, Want)>,
    name: Option<Name>,
}

/// The secrets the plan puts in the vault of `r` and it does not hold. The copy puts each there or
/// writes nothing.
fn coming(copy: &Copy<'_>, r: &Rules) -> Vec<Comes> {
    let reads = copy.reads(r.vault);
    let held = vault_holds(reads);
    let one = |seed, name| Comes {
        vault: r.vault,
        seed,
        name,
    };
    r.needs
        .iter()
        .filter_map(|need| match need.part {
            Part::Seed(s) => {
                let want = copy.want(r.number, s)?;
                let is = |x: &VaultRecord| x.fp == Some(want.fp) && x.pass == want.pass;
                (!reads.iter().any(is)).then(|| one(Some((s, want)), None))
            }
            Part::Passphrase(_) | Part::String(..) => {
                (!need.is_there(&held)).then(|| one(None, need.is.clone()))
            }
            Part::OldString(..) | Part::Share(_) | Part::Wallet | Part::Plan => None,
        })
        .collect()
}

/// Whether this backup put what is called `name` in open vault `v`: the vault did not hold it before.
/// Not where nobody noted what it held.
fn put_there(state: &State, copy: &Copy<'_>, v: VaultId, name: &Name) -> bool {
    let id = state.open.store.vault_id(v);
    let before = copy.ask.before.iter().find(|(salt, _)| Some(*salt) == id);
    before.is_some_and(|(_, names)| !names.contains(&name.to_text()))
}

/// A codex32 string of the vault of `r`, one the plan puts there or in another of its vaults, of
/// which an open vault holds another than the key loaded: which of the two the plan means the person
/// says (`docs/CODEX32.md` §9.5), so the copy stops. Where this backup put that other there itself,
/// the key is of the wrong papers; where not, only a string the vault lacks and no vault of the plan
/// has for certain is in question.
fn no_other_string(state: &State, copy: &Copy<'_>, r: &Rules) -> Result<(), CopyStop> {
    let held = vault_holds(copy.reads(r.vault));
    let stop = |v: VaultId, part| {
        let label = state.open.label_of(v).unwrap_or_default();
        Err(CopyStop::Another(label, part))
    };
    let own = r
        .needs
        .iter()
        .filter(|n| matches!(n.part, Part::String(..)));
    let own = own.filter_map(|n| Some((n.part, n.is.as_ref()?)));
    let others = r.bars.strings.iter().map(|(part, name)| (*part, name));
    for (part, name) in own.chain(others) {
        let of = |(v, _, h): &(VaultId, usize, &KnownRecord)| {
            h.known == Known::Another && put_there(state, copy, *v, name)
        };
        if let Some((v, ..)) = called(copy, name).find(of) {
            return stop(v, part);
        }
    }
    let strings = r.needs.iter();
    let strings = strings.filter(|n| matches!(n.part, Part::String(..)) && !n.is_there(&held));
    for need in strings {
        let mut all: Vec<_> = named(copy, need).collect();
        if all.iter().any(|(.., h)| h.known == Known::Plans) {
            // The vault's own beside another: only its own is asked about.
            all.retain(|(v, ..)| *v == r.vault);
        }
        let another = all.iter().find(|(.., h)| h.known == Known::Another);
        if let Some((v, ..)) = another {
            return stop(*v, need.part);
        }
    }
    Ok(())
}

/// What goes from the vault of `r`, added to `gone`, by the rule a save into it goes by
/// (`needs.rs`): what this backup put there and the plan no longer does, and a codex32 string only
/// another vault is to hold or of a set rotated away. Each only while its secret is held elsewhere
/// too ([`stands`]), what goes counted no more. A vault that still holds what only another vault of
/// the plan is to hold is never the plan's, however it is sealed, and nothing past the lock names
/// what else stays: either stops the copy.
fn goes_out(
    state: &State,
    copy: &Copy<'_>,
    r: &Rules,
    comes: &[Comes],
    gone: &mut Vec<(VaultId, usize)>,
    cx: &Ctx<'_>,
) -> Result<(), CopyStop> {
    let fps: Vec<Text> = (0..copy.ask.shape.seeds.len())
        .filter_map(|s| copy.names(s))
        .flat_map(|(name, base)| [fp_text(name), fp_text(base)])
        .collect();
    let ours = |n: &Name| match n {
        Name::Key(fp, _) | Name::Passphrase(fp) => fps.contains(fp),
        Name::Wallet(same) | Name::Share(same, ..) => *same == r.bars.same,
        // A string the plan lists in no vault stays (`docs/CODEX32.md` §9.5); the plan's own record
        // is `plan_record`'s.
        Name::String(..) | Name::Plan(..) => false,
    };
    let first = |n: &Name| !r.before.contains(&n.to_text());
    let reads = copy.reads(r.vault);
    let wrote: Vec<Name> = vault_holds(reads)
        .into_iter()
        .map(|h| h.name)
        .filter(|n| ours(n) && first(n))
        .collect();
    let mut left: Vec<KnownRecord> = Vec::new();
    for x in reads {
        let Some(h) = &x.held else { continue };
        let mut h = h.clone();
        h.beside = stands(state, copy, (r.vault, x, &h), comes, gone, cx);
        if goes(&r.needs, &r.bars, &wrote, &h) {
            gone.push((r.vault, x.at));
        } else {
            left.push(h);
        }
    }
    let label = || state.open.label_of(r.vault).unwrap_or_default();
    if let Some(part) = r.bars.taken(&left, &[]) {
        return Err(CopyStop::Taken(label(), part));
    }
    // What the vault held before is the person's, and its item named a rotated set's string.
    for h in left.iter().filter(|h| first(&h.name)) {
        let what = stays(&r.needs, &r.bars, core::slice::from_ref(h), &wrote);
        match what.into_iter().next() {
            None | Some(Stays::Part(Part::OldString(..))) => {}
            Some(_) if h.beside => return Err(CopyStop::OtherWallet(r.number)),
            Some(what) => return Err(CopyStop::Stays(label(), what)),
        }
    }
    Ok(())
}

/// Whether the secret of record `x` of vault `v`, known as `h`, is held elsewhere once the copy is
/// made: beside now, in what the copy puts in (`comes`), or a seed's words in one place and its
/// passphrase in another. What goes (`gone`) holds nothing.
fn stands(
    state: &State,
    copy: &Copy<'_>,
    (v, x, h): (VaultId, &VaultRecord, &KnownRecord),
    comes: &[Comes],
    gone: &[(VaultId, usize)],
    cx: &Ctx<'_>,
) -> bool {
    if !matches!(x.kind, kind::KEY | kind::PASSPHRASE | kind::CODEX32_SHARE) {
        return h.beside;
    }
    let others = || {
        let all = copy.reads.iter();
        all.flat_map(|(o, reads)| reads.iter().map(move |y| (*o, y)))
            .filter(|(o, y)| (*o, y.at) != (v, x.at))
    };
    let stays = |(o, y): &(VaultId, &VaultRecord)| !gone.contains(&(*o, y.at));
    let its = |(_, y): &(VaultId, &VaultRecord)| {
        let y = y.held.as_ref();
        y.is_some_and(|y| y.name == h.name && y.known == h.known)
    };
    // Held beside as the vaults were read, by a record that goes or by one that does not.
    let elsewhere = |o: &(VaultId, &VaultRecord)| o.0 != v && its(o);
    if h.beside {
        let (mut left, mut any) = (false, false);
        for o in others().filter(elsewhere) {
            any = true;
            left |= stays(&o);
        }
        if left || !any {
            return true;
        }
    }
    if comes.iter().any(|c| c.vault != v && covers(copy, c, x)) {
        return true;
    }
    let record = state.open.store.records(v).get(x.at);
    // Electrum's words and its extension are one secret: no record of either alone gives them back.
    let one = |r: RecordView<'_>| r.has(field::KEY_ELECTRUM) || r.has(field::KEY_EXTENSION);
    if record.is_none_or(one) {
        return false;
    }
    let keys = cx.view.session.keys();
    let seeds = 0..copy.ask.shape.seeds.len();
    let words = |s: usize| {
        let Some((name, base)) = copy.names(s) else {
            return false;
        };
        let of = |fp: Fingerprint| fp == name || fp == base;
        others()
            .filter(stays)
            .any(|(_, y)| y.kind == kind::KEY && y.fp.is_some_and(of))
            || comes.iter().any(|c| c.seed.is_some_and(|(t, _)| t == s))
            || keys.all().any(|k| of(k.fingerprint) && k.has_words())
    };
    let pass = |s: usize| {
        let Some((name, _)) = copy.names(s) else {
            return false;
        };
        let alone = Name::Passphrase(fp_text(name));
        let holds = |(_, y): (VaultId, &VaultRecord)| match y.kind {
            kind::KEY => y.pass && y.fp == Some(name),
            _ => {
                let y = y.held.as_ref();
                y.is_some_and(|y| y.name == alone && y.known != Known::Another)
            }
        };
        let come = |c: &Comes| {
            let with = c.seed.is_some_and(|(_, w)| w.pass && w.fp == name);
            with || c.name.as_ref() == Some(&alone)
        };
        others().filter(stays).any(holds)
            || comes.iter().any(come)
            || keys
                .all()
                .any(|k| k.fingerprint == name && k.has_passphrase)
            || on_paper(copy, s)
    };
    let name = |s: usize| copy.names(s).map(|(name, _)| name);
    match &h.name {
        Name::Key(..) if x.pass => {
            let its = |s: &usize| x.fp.is_some() && name(*s) == x.fp;
            seeds.clone().any(|s| its(&s) && words(s) && pass(s))
        }
        Name::Key(..) => {
            let its = |s: usize| {
                let of = copy.names(s);
                of.is_some_and(|(name, base)| x.fp == Some(name) || x.fp == Some(base))
            };
            seeds.clone().any(|s| its(s) && words(s))
        }
        Name::Passphrase(fp) if h.known != Known::Another => {
            let its = |s: usize| name(s).is_some_and(|n| fp_text(n) == *fp);
            seeds.clone().any(|s| its(s) && pass(s))
        }
        _ => false,
    }
}

/// Whether the passphrase of seed `s` is on paper: where the plan keeps it so and it was typed back
/// from there before the lock, after which no paper is made. One nobody checked is no place.
fn on_paper(copy: &Copy<'_>, s: usize) -> bool {
    let mut places = copy.map.map.iter().filter(|x| matches!(x.at, At::Place(_)));
    copy.ask.phrased.contains(&s)
        && places.any(|x| x.holds.iter().any(|(w, _)| *w == What::Passphrase(s)))
}

/// Whether what comes into another vault, `x`, holds the secret of record `r`.
fn covers(copy: &Copy<'_>, x: &Comes, r: &VaultRecord) -> bool {
    if let Some((s, want)) = x.seed {
        let of = copy.names(s).map(|(name, base)| [name, base]);
        let its = r.fp.zip(of).is_some_and(|(fp, of)| of.contains(&fp));
        return its && (want.pass || !r.pass);
    }
    let held = r.held.as_ref().filter(|h| h.known != Known::Another);
    held.is_some_and(|h| x.name.as_ref() == Some(&h.name))
}

/// Costs what `vault_shares` costs where a vault of `added` takes a share. The shares of the
/// wallet's description, made as the plan splits it now.
fn share_texts(
    copy: &Copy<'_>,
    added: &[(&CopyVault, VaultId)],
    cx: &Ctx<'_>,
) -> Result<Vec<ShareText>, CopyStop> {
    let takes = |(v, _): &(&CopyVault, VaultId)| !copy.map.vault_shares(v.number).is_empty();
    if !added.iter().any(takes) {
        return Ok(Vec::new());
    }
    let policy = copy.policy().ok_or(CopyStop::NoDescription)?;
    let quorum = wallet_files::quorum_keys(&policy);
    let inputs = wallet_files::Inputs::new(
        &copy.ask.name,
        policy,
        cx.view.session.keys().network(),
        Vec::new(),
        "",
        quorum,
        Some(copy.ask.answers.omit),
        false,
        false,
    );
    Ok(wallet_files::vault_shares(copy.c, &inputs))
}

/// Each passphrase kept alone, codex32 string and share of the description that `needs` puts in the
/// vault of `w` and it does not hold: from an open vault of the plan, else from the key loaded; a
/// share is made from the description. A string goes only where it is known to be the plan's, so
/// its key is loaded: the lock after the copy asks no less of it.
fn kept_apart(
    state: &State,
    copy: &Copy<'_>,
    needs: &[Need],
    texts: &[ShareText],
    w: &mut Work,
    cx: &Ctx<'_>,
) -> Result<(), CopyStop> {
    let held = vault_holds(copy.reads(w.vault));
    for need in needs {
        if need.is_there(&held) {
            continue;
        }
        let staged = match need.part {
            Part::Seed(_) | Part::Wallet | Part::Plan | Part::OldString(..) => continue,
            Part::Passphrase(s) => passphrase(state, copy, s, need, cx),
            Part::String(s, j) => string(state, copy, (s, j), need, cx)?,
            Part::Share(j) => {
                let made = texts.get(j).ok_or(CopyStop::NoDescription)?;
                Some(Staged::Made(share_record(made)))
            }
        };
        w.add.push(Add {
            staged: staged.ok_or(CopyStop::NotHere(need.part))?,
            seed: None,
        });
    }
    Ok(())
}

/// Where the open vaults of the plan hold a record called as `need` is.
fn named<'a>(
    copy: &'a Copy<'_>,
    need: &'a Need,
) -> impl Iterator<Item = (VaultId, usize, &'a KnownRecord)> {
    need.is.iter().flat_map(|name| called(copy, name))
}

/// Where the open vaults of the plan hold a record called `name`.
fn called<'a>(
    copy: &'a Copy<'_>,
    name: &'a Name,
) -> impl Iterator<Item = (VaultId, usize, &'a KnownRecord)> {
    copy.reads.iter().flat_map(move |(v, reads)| {
        let held = reads.iter().filter_map(|r| Some((r.at, r.held.as_ref()?)));
        held.filter(|(_, h)| h.name == *name)
            .map(move |(at, h)| (*v, at, h))
    })
}

/// The passphrase of seed `s` alone: from a record of it, from the seed's record that stores it, or
/// from the key loaded with it.
fn passphrase(
    state: &State,
    copy: &Copy<'_>,
    s: usize,
    need: &Need,
    cx: &Ctx<'_>,
) -> Option<Staged> {
    let (fp, _) = copy.names(s)?;
    let store = &state.open.store;
    let alone = named(copy, need)
        .filter(|(.., h)| h.known != Known::Another)
        .find_map(|(v, at, _)| store.stage(v, at, &[], cx.view.mode.online));
    let with_words = || {
        copy.reads.iter().find_map(|(v, reads)| {
            let mut its = reads.iter().filter(|r| r.pass && r.fp == Some(fp));
            its.find_map(|r| store.stage_passphrase(*v, r.at, &fp.0))
        })
    };
    let loaded = || {
        let keys = cx.view.session.keys();
        let record =
            keys.passphrase_record(keys.position(fp)?, Reveal::VaultEntry(Kept::Passphrase));
        record.map(Staged::Held)
    };
    alone.or_else(with_words).or_else(loaded)
}

/// String `j` of seed `s`'s set as the plan has it: from a vault whose string is known to be the
/// plan's while its key is loaded, or from that key. One that is there and cannot be told stops the
/// copy, with why.
fn string(
    state: &State,
    copy: &Copy<'_>,
    (s, j): (usize, usize),
    need: &Need,
    cx: &Ctx<'_>,
) -> Result<Option<Staged>, CopyStop> {
    let store = &state.open.store;
    let known = named(copy, need)
        .filter(|(.., h)| h.known == Known::Plans && h.loaded)
        .find_map(|(v, at, _)| store.stage(v, at, &[], cx.view.mode.online));
    let loaded = || {
        let (fp, _) = copy.names(s)?;
        let index = u8::try_from(faraday_plan::codex32::index_char(j)).ok()?;
        let record = Staged::Held(crate::backup_save::string(fp, index, cx)?);
        let (k, id, index) = codex32_share_header(record.view())?;
        let its = Name::string(&fp_text(fp), k, id, index);
        (need.is.as_ref() == Some(&its)).then_some(record)
    };
    if let Some(record) = known.or_else(loaded) {
        return Ok(Some(record));
    }
    let mut unread = named(copy, need).filter_map(|(.., h)| match h.known {
        Known::Unknown(why) => Some(why),
        Known::Plans if !h.loaded => Some(Unread::NoKey),
        Known::Plans | Known::Another => None,
    });
    match unread.next() {
        Some(why) => Err(CopyStop::Unread(need.part, why)),
        None => Ok(None),
    }
}

/// Each seed the plan puts in added vault number `n`, as the plan wants it: from a vault that holds
/// it, from the vault itself, or from the key loaded.
fn seeds(
    state: &State,
    copy: &Copy<'_>,
    n: usize,
    w: &mut Work,
    cx: &Ctx<'_>,
) -> Result<(), CopyStop> {
    let ask = copy.ask;
    let here = ask.answers.vault_seeds(&ask.shape, n);
    let wanted: Vec<(usize, Want)> = here
        .into_iter()
        .map(|s| Ok((s, copy.want(n, s).ok_or(CopyStop::OnPaper(s))?)))
        .collect::<Result<_, CopyStop>>()?;
    let own = copy.reads(w.vault);
    let is = |r: &VaultRecord, want: Want| r.fp == Some(want.fp) && r.pass == want.pass;
    for (i, &(s, want)) in wanted.iter().enumerate() {
        // Two seeds of the same words want one record of them.
        let twice = wanted.iter().take(i).any(|(_, x)| *x == want);
        if twice || own.iter().any(|r| is(r, want)) {
            continue;
        }
        let left = copy.without(want.fp);
        let staged = from_vaults(state, copy, w.vault, s, want, &left, cx)
            .or_else(|| from_session(copy, s, want, &left, cx))
            .ok_or(CopyStop::OnPaper(s))?;
        w.add.push(Add {
            staged,
            seed: Some((s, want)),
        });
    }
    Ok(())
}

/// The record of seed `s` as wanted, from a vault that holds it or from the added vault `v` itself,
/// its passphrase taken off where the plan keeps that apart. An Electrum seed's extension goes with
/// Electrum's words, which without it make another seed: its master seed alone is left.
fn from_vaults(
    state: &State,
    copy: &Copy<'_>,
    v: VaultId,
    s: usize,
    want: Want,
    left: &[u8],
    cx: &Ctx<'_>,
) -> Option<Staged> {
    let (name, base) = copy.names(s)?;
    // The vault's own before another vault of the round, whose copy of it goes.
    let (keep, round): (Vec<VaultId>, Vec<VaultId>) = copy
        .holders
        .iter()
        .partition(|h| !copy.is_added(state, **h));
    let from = keep.into_iter().chain([v]).chain(round);
    from.into_iter().find_map(|h| {
        copy.reads(h)
            .iter()
            .filter(|r| r.fp == Some(name) || r.fp == Some(base))
            .filter(|r| r.pass || !want.pass)
            .find_map(|r| {
                let mut without = left.to_vec();
                if r.pass && !want.pass {
                    without.extend([
                        field::KEY_PASSPHRASE,
                        field::KEY_EXTENSION,
                        field::KEY_ELECTRUM,
                    ]);
                }
                state
                    .open
                    .store
                    .stage(h, r.at, &without, cx.view.mode.online)
            })
    })
}

/// The record of seed `s` as wanted, from the key loaded: the one of the fingerprint wanted or,
/// for the words alone, the key loaded with its passphrase, which is not written with them. A key
/// kept as shares has no words and is written as it is where the seed has no passphrase.
fn from_session(
    copy: &Copy<'_>,
    s: usize,
    want: Want,
    left: &[u8],
    cx: &Ctx<'_>,
) -> Option<Staged> {
    let (name, _) = copy.names(s)?;
    let seed_pass = copy.ask.shape.seeds.get(s)?.passphrase;
    let session = cx.view.session;
    let held = |fp: Fingerprint| {
        session.keys().all().any(|k| {
            let words = k.has_words() || k.electrum.is_some();
            k.fingerprint == fp && (words || !seed_pass)
        })
    };
    let fp = [Some(want.fp), (!want.pass).then_some(name)]
        .into_iter()
        .flatten()
        .find(|&fp| held(fp))?;
    let key = session
        .key_ids()
        .into_iter()
        .find(|&k| session.key(k).is_some_and(|k| k.fingerprint == fp))?;
    key_record(key, fp, want.pass, left, cx).map(Staged::Held)
}

/// The wallet's description where the plan puts it in added vault number `n`: from each vault that
/// holds it, as the text Faraday makes of it, else as Files or the wallet loaded has it.
fn description(state: &State, copy: &Copy<'_>, n: usize, w: &mut Work) -> Result<(), CopyStop> {
    let store = &state.open.store;
    let of = |v: VaultId| {
        copy.reads(v)
            .iter()
            .filter(|r| r.kind == kind::WALLET)
            .filter_map(move |r| {
                let p = r.policy.as_ref().filter(|p| copy.ours(p))?;
                let record = store.records(v).get(r.at)?;
                Some((r.at, own_text(p), record))
            })
    };
    if !copy.ask.answers.wallet_in_vault(n) {
        return Ok(());
    }
    // A record whose text is not the one Faraday makes does not stop a clean copy beside it.
    let mut texts: Vec<Text> = of(w.vault)
        .filter(|(_, own, r)| r.public_text(field::WALLET) == Some(&**own))
        .map(|(_, own, _)| own)
        .collect();
    for &h in &copy.holders {
        // Of records that read to one text, the one already stored as it goes first.
        let mut found: Vec<_> = of(h)
            .map(|(_, own, r)| (r.public_text(field::WALLET) != Some(&*own), own, r))
            .collect();
        found.sort_by_key(|(raw, ..)| *raw);
        for (_, own, r) in found {
            if texts.contains(&own) {
                continue;
            }
            let Some(mut record) = r.to_public() else {
                continue;
            };
            record.set(field::WALLET, own.as_bytes());
            w.add.push(Add {
                staged: Staged::Made(record),
                seed: None,
            });
            texts.push(own);
        }
    }
    if !texts.is_empty() {
        return Ok(());
    }
    let own = copy
        .described()
        .next()
        .map(|p| own_text(&p))
        .ok_or(CopyStop::NoDescription)?;
    w.add.push(Add {
        staged: Staged::Made(
            Record::new(kind::WALLET)
                .with(field::WALLET, own.as_bytes())
                .with(field::WALLET_NAME, copy.ask.name.as_bytes()),
        ),
        seed: None,
    });
    Ok(())
}

/// Costs what `plan::build` costs. The plan's record as the flow keeps the plan, for a round none of
/// whose vaults has one; the same refusal of an added vault that keeps the plan in another order of
/// the keys as where one has it.
fn plan_made(
    state: &State,
    copy: &Copy<'_>,
    added: &[(&CopyVault, VaultId)],
    cx: &Ctx<'_>,
) -> Result<(Record, WalletPolicy), CopyStop> {
    let store = &state.open.store;
    let keeps = |x: &&(&CopyVault, VaultId)| copy.ask.answers.keeps_plan(x.0.number);
    let first = added.iter().find(keeps);
    let label = first.and_then(|(_, id)| state.open.label_of(*id));
    let answers = &copy.ask.answers;
    // Where the description itself is to go in, that is what is missing.
    let takes = added.iter().any(|(v, _)| answers.wallet_in_vault(v.number));
    let policy = copy.policy().ok_or(if takes {
        CopyStop::NoDescription
    } else {
        CopyStop::NoPlan(label.unwrap_or_default())
    })?;
    let ids = added.iter().map(|(_, id)| *id);
    if let Some(id) = ids.clone().find(|&id| refused(store, copy.c, id, &policy)) {
        let label = state.open.label_of(id).unwrap_or_default();
        return Err(CopyStop::OtherOrder(label));
    }
    let text = own_text(&policy);
    let source = PlanSource {
        wallet_text: &text,
        policy: &policy,
        held: Vec::new(),
        shape: copy.ask.shape.clone(),
        medium: Words::of(&faraday_strings::EN, cx.view.facts.medium).cap(),
        answers: &copy.ask.answers,
        names: &[],
        extras: &[],
        notes: None,
        edits: &[],
        replaced: &[],
        seen: &[],
    };
    let made = ids
        .filter_map(|id| build(store, copy.c, id, &source))
        .next();
    let record = made.ok_or(CopyStop::NoDescription)?.record;
    Ok((record, policy))
}

/// The plan goes with the keys, so the next backup finds it: the holder's record whole. A record
/// of the wallet in this key order is the vault's own and stays; with one in another order, the
/// vault's records of the wallet all go and the holder's takes their place, whether or not the
/// wallet is loaded. A vault the plan leaves out of keeping it is given none, and those it kept go.
fn plan_record(
    state: &State,
    copy: &Copy<'_>,
    n: usize,
    (record, policy): (&Record, &WalletPolicy),
    w: &mut Work,
) {
    let ours = |p: &WalletPolicy| copy.in_order(p);
    let there = places(&state.open.store, copy.c, w.vault, policy, &ours);
    let keeps = copy.ask.answers.keeps_plan(n);
    let stale = !keeps || there.iter().any(|(_, other)| *other);
    if stale {
        w.out.extend(there.iter().map(|(at, _)| *at));
    }
    if (there.is_empty() || stale)
        && keeps
        && let Some(record) = RecordView::of(record).to_public()
    {
        w.add.push(Add {
            staged: Staged::Made(record),
            seed: None,
        });
    }
}

/// The seeds whose records would hold a codex32 set or a BIP-85 origin the person was not asked
/// about, each once.
fn asks(copy: &Copy<'_>, work: &[Work]) -> Vec<CopyAsk> {
    let mut out: Vec<CopyAsk> = Vec::new();
    for add in work.iter().flat_map(|w| &w.add) {
        let Some((_, Want { fp, .. })) = add.seed else {
            continue;
        };
        let r = add.staged.view();
        let fields: Vec<u8> = [field::KEY_CODEX32, field::KEY_CHILD]
            .into_iter()
            .filter(|&n| r.has(n))
            .collect();
        if fields.is_empty() || copy.ask.asked.iter().any(|(f, _)| *f == fp) {
            continue;
        }
        // Another record of the seed in another vault: one ask, for what either holds.
        if let Some(ask) = out.iter_mut().find(|a| a.fingerprint == fp) {
            for n in fields {
                if !ask.fields.contains(&n) {
                    ask.fields.push(n);
                }
            }
            continue;
        }
        out.push(CopyAsk {
            fingerprint: fp,
            label: r
                .public_text(field::KEY_LABEL)
                .map_or_else(|| fp_text(fp), Text::of),
            fields,
        });
    }
    out
}

/// The plan's answers now, over those record `at` of open vault `v` keeps; `None` where it is not
/// this wallet's plan or says them already.
fn rewritten(state: &State, copy: &Copy<'_>, v: VaultId, at: usize, text: &str) -> Option<Text> {
    let r = state.open.store.records(v).get(at)?;
    let d = WalletPolicy::parse_any(copy.c, r.public_text(field::PLAN_WALLET)?).ok()?;
    if r.kind() != kind::PLAN || !copy.in_order(&d) {
        return None;
    }
    let old = r.public_text(field::PLAN_ANSWERS);
    let new = answers_over(text, old);
    (old != Some(&*new)).then_some(new)
}

/// The vaults whose `seals` line the wallet's plan in vault `v` can take before it is sealed: each
/// open vault of the plan and each other vault, open or seen sealed, that holds the wallet or keeps
/// its plan. None for a read-only vault, which is closed as it is.
fn sealed_beside(state: &State, copy: &Copy<'_>, v: VaultId, wallets: &[Text]) -> Vec<[u8; 32]> {
    let store = &state.open.store;
    if store.read_only(v).is_some() {
        return Vec::new();
    }
    let mut out: Vec<[u8; 32]> = copy
        .reads
        .iter()
        .filter_map(|(o, _)| store.vault_id(*o))
        .collect();
    for s in state.summaries.all() {
        if (s.seen.is_some() || open_as(state, &s.id).is_some())
            && s.wallets.iter().any(|w| wallets.contains(w))
            && !out.contains(&s.id)
        {
            out.push(s.id);
        }
    }
    let own = store.vault_id(v);
    out.retain(|id| Some(*id) != own);
    out
}

/// Whether every open vault of the plan takes what the copy leaves in it: the records put in and
/// taken out, and its plan record as it is written after them, with room for the seal counts it is
/// given at the lock. The first that does not is named.
fn fits(state: &mut State, copy: &Copy<'_>, work: &[Work]) -> Result<(), CopyStop> {
    // The summaries say which wallets each open vault holds now.
    let _ = crate::seals::known(state, copy.c);
    let text = copy.ask.answers.to_text();
    let hex: Vec<Text> = copy
        .reads
        .iter()
        .flat_map(|(_, reads)| reads)
        .filter_map(|r| r.policy.as_ref())
        .filter(|p| copy.ours(p))
        .map(|p| p.id().to_hex())
        .collect();
    for (v, reads) in &copy.reads {
        let v = *v;
        let mine = work.iter().find(|w| w.vault == v);
        let mut out: Vec<usize> = mine.map(|w| w.out.clone()).unwrap_or_default();
        let beside = sealed_beside(state, copy, v, &hex);
        let with_room = |mut r: Record| {
            let new = answers_over(&text, r.text(field::PLAN_ANSWERS));
            r.set(field::PLAN_ANSWERS, new.as_bytes());
            room_for_seals(&mut r, &beside);
            Staged::Made(r)
        };
        let mut made: Vec<Staged> = Vec::new();
        for r in reads.iter().filter(|r| r.kind == kind::PLAN) {
            let ours = r.policy.as_ref().is_some_and(|p| copy.in_order(p));
            if !ours || out.contains(&r.at) {
                continue;
            }
            if beside.is_empty() && rewritten(state, copy, v, r.at, &text).is_none() {
                continue;
            }
            let record = state.open.store.records(v).get(r.at);
            if let Some(record) = record.and_then(|r| r.to_public()) {
                out.push(r.at);
                made.push(with_room(record));
            }
        }
        let mut add: Vec<&Staged> = Vec::new();
        for staged in mine.iter().flat_map(|w| &w.add).map(|a| &a.staged) {
            match staged.view().to_public() {
                Some(plan) if plan.kind == kind::PLAN => made.push(with_room(plan)),
                _ => add.push(staged),
            }
        }
        add.extend(&made);
        if add.is_empty() && out.is_empty() {
            continue;
        }
        out.sort_unstable();
        out.dedup();
        if let Some(why) = room_after(&state.open.store, copy.c, v, &out, &add) {
            return Err(stop(state, v, put_refusal(state, v, why)));
        }
    }
    Ok(())
}

/// What was gathered, written: in every added vault the records that come, then those that go, so
/// that what moves from one to another is never in neither; then the plan of every open vault of the
/// plan says the answers as they are now. Each vault changed is told once, and an added vault counts
/// as changed whether or not it took anything: its file is no copy of the backup until it is sealed
/// again.
fn write(
    state: &mut State,
    ask: &WalletCopy,
    map: &Mapped,
    work: Vec<Work>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let c = cx.compute;
    let copy = Copy {
        ask,
        c,
        map,
        loaded: &[],
        holders: Vec::new(),
        reads: Vec::new(),
    };
    let mut changed: Vec<VaultId> = Vec::new();
    let mut goes: Vec<(VaultId, Vec<usize>)> = Vec::new();
    for w in work {
        changed.push(w.vault);
        goes.push((w.vault, w.out));
        for add in w.add {
            // Every vault was checked to take its records: none is refused here. Each stands after
            // those the vault holds, whose places stay as they were read.
            state.open.store.insert(w.vault, add.staged);
        }
    }
    for (v, mut out) in goes {
        out.sort_unstable();
        out.dedup();
        for at in out.into_iter().rev() {
            state.open.store.remove(v, at);
        }
    }
    let text = ask.answers.to_text();
    let plan: Vec<VaultId> = ask
        .vaults
        .iter()
        .filter_map(|v| open_as(state, &v.id))
        .collect();
    for &v in &plan {
        let edits: Vec<(usize, Text)> = state
            .open
            .store
            .records(v)
            .of(kind::PLAN)
            .filter_map(|(at, _)| Some((at, rewritten(state, &copy, v, at, &text)?)))
            .collect();
        for (at, new) in edits {
            let store = &mut state.open.store;
            if store.set_public(v, at, field::PLAN_ANSWERS, new.as_bytes()) && !changed.contains(&v)
            {
                changed.push(v);
            }
        }
    }
    let seen = crate::seals::known(state, c);
    for &v in &plan {
        if faraday_vault_seal::seals::write(&mut state.open.store, c, v, &seen)
            && !changed.contains(&v)
        {
            changed.push(v);
        }
    }
    for &v in &changed {
        state.open.edited(v);
    }
    let last = changed.pop();
    let mut fx = Effects::none();
    for v in changed {
        fx = fx.out(Out::Shared(Changed::Vaults(vaults::Changed::Edited(v))));
    }
    fx.and(put_told(state, last, cx))
}
