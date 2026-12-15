//! The wallet of several seeds with no description to be had, shaped by hand (`main`'s seeds
//! piece, `SeedsState`'s shape): the signatures and keys, the cosigners' account keys whose seeds
//! are not here, the kind, the path, and the first address they make. Make the wallet adds it, and
//! Check the money tries the other kinds from the same form.

use faraday_bip::keys::{Fingerprint, Network};
use faraday_intake::wallet::CosignerRefusal;
use faraday_kernel::session::{ReadFile, WalletSource};
use faraday_kernel::{AtLock, Ctx, FileId, FlowFx, FlowMsg, Public, ScanFor, Ticket};
use faraday_keys::Spec;
use faraday_port::bytes::Bytes;
use faraday_strings::EN;
use faraday_text::{Text, text};
use faraday_text_field::{Last, Rules};

use crate::around::Around;
use crate::guess::{GuessWay, Kind, MULTI_ORDER};
use crate::opens::{Opens, descriptor, spec};
use crate::tab::{Came, Question};
use crate::{Out, Own, Refusal, SpendBackup};

type Fx = FlowFx<SpendBackup>;

/// The most keys a wallet of several is made of.
const MAX_KEYS: usize = 15;
/// The most an account number is.
const MOST_ACCOUNT: u32 = u32::MAX >> 1;
/// The most characters the field takes for a cosigner's key.
const KEY_MOST: usize = 400;
/// The most characters the field takes for a path: each step as long as one is written.
const PATH_MOST: usize = 1 + faraday_bip::keys::MAX_PATH_STEPS * 12;

/// What a press on the form does.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Form {
    /// One signature more is needed, or one fewer.
    Signatures(bool),
    /// The wallet has one key more, or one fewer.
    Keys(bool),
    /// The wallet is of this kind.
    Kind(Kind),
    /// The next account, or the one before.
    Account(bool),
    /// Type a path in place of the standard one.
    Path,
    /// Back to the kind's standard path.
    Standard,
    /// Type the next cosigner's account key.
    TypeKey,
    /// Scan the next cosigner's account key.
    ScanKey,
    /// Take the next cosigner's account key from this file of Files.
    FileKey(FileId),
    /// Type another account key in place of this cosigner's.
    Change(usize),
    /// Take what is typed, as Enter does.
    UseTyped,
    /// Make the wallet.
    Make,
}

/// What the form's one field is open for.
#[derive(Public, Copy, PartialEq, Eq)]
pub(crate) enum Typing {
    /// The account key of the cosigner at this place.
    Key(usize),
    /// The path.
    Path,
}

/// Why a cosigner's key was not taken.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum NotTaken {
    /// It is no account key.
    NotAKey,
    /// It names neither a fingerprint nor a path.
    NoOrigin,
    /// It is a key of another network.
    Network,
    /// The wallet has it already.
    InSet,
    /// The file holds no account key.
    NoneInFile,
}

/// What the form still lacks for a wallet.
#[derive(Public, PartialEq, Eq)]
pub enum Lacks {
    /// The path typed is none.
    Path,
    /// A seed is no longer loaded.
    Seed,
    /// The key at this place, counted from one, is not here yet.
    Key(usize),
    /// So many keys came in, of so many.
    Count(usize, usize),
    /// The keys make no wallet: why.
    Refused(Text),
}

/// What the form makes now.
#[derive(Public, PartialEq, Eq)]
pub(crate) enum First {
    /// Its first receive address.
    Address(Text),
    /// What it lacks.
    Lacks(Lacks),
}

/// A cosigner's account key taken.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct Cosigner {
    /// The key as a descriptor writes it.
    pub(crate) key: Text,
    /// The fingerprint it names and the key's ends.
    pub(crate) label: Text,
}

/// The form: public values, and the text being typed.
#[derive(AtLock)]
pub struct Several {
    /// The signatures needed.
    #[lock(public)]
    pub(crate) m: usize,
    /// The keys of the wallet.
    #[lock(public)]
    pub(crate) n: usize,
    /// The kind.
    #[lock(public)]
    pub(crate) kind: Kind,
    /// The account on the kind's standard path.
    #[lock(public)]
    pub(crate) account: u32,
    /// The path typed in place of the standard one.
    #[lock(public)]
    pub(crate) custom: Option<Text>,
    /// The seeds that came in and are held, in the order they came.
    #[lock(public)]
    seeds: Vec<Fingerprint>,
    /// A place for each key no seed here makes.
    #[lock(public)]
    pub(crate) cosigners: Vec<Option<Cosigner>>,
    /// What the field is open for.
    #[lock(public)]
    pub(crate) typing: Option<Typing>,
    /// The field: an account key or a path.
    #[lock(session)]
    pub(crate) field: faraday_text_field::State,
    /// Why the key typed was not taken.
    #[lock(public)]
    pub(crate) note: Option<NotTaken>,
    /// The first receive address the form makes, or what it lacks.
    #[lock(public)]
    pub(crate) first: First,
    /// `first` is of the form as it was.
    #[lock(public)]
    stale: bool,
}

/// A majority of `n`: 2 of 2, 2 of 3, 3 of 5.
fn majority(n: usize) -> usize {
    if n <= 1 { 1 } else { n / 2 + 1 }
}

/// The path keys of the kind are taken at, as written.
fn standard(kind: Kind, network: Network, account: u32) -> Text {
    let coin = network.coin_type();
    match kind {
        Kind::NativeSegwit => text!("m/84'/{coin}'/{account}'"),
        Kind::Taproot => text!("m/86'/{coin}'/{account}'"),
        Kind::NestedSegwit => text!("m/49'/{coin}'/{account}'"),
        Kind::Legacy => text!("m/44'/{coin}'/{account}'"),
        Kind::Multi => text!("m/48'/{coin}'/{account}'/2'"),
        Kind::MultiNested => text!("m/48'/{coin}'/{account}'/1'"),
        Kind::TapMulti => text!("m/48'/{coin}'/{account}'/3'"),
        Kind::MultiLegacy => Text::of("m/45'"),
    }
}

/// A path as typed, with or without its `m`, its hardened steps under any of their marks.
fn read_path(typed: &str) -> Option<faraday_bip::bitcoin::bip32::DerivationPath> {
    let t: Text = typed
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| if c == 'H' { 'h' } else { c })
        .collect();
    let steps = t
        .trim_start_matches(['m', 'M'])
        .trim_matches('/');
    let path = faraday_bip::origin::Path::parse_steps(steps).ok()?;
    (path.len() <= faraday_bip::keys::MAX_PATH_STEPS).then(|| path.as_derivation_path().clone())
}

/// The extended key of a key expression, with no origin: what tells two spellings of one key.
fn bare(key: &str) -> &str {
    key.rsplit_once(']').map_or(key, |(_, k)| k)
}

/// The purpose and, for BIP-48, the script step of a path: what says its kind.
fn shape(path: &str) -> (Option<&str>, Option<&str>) {
    let step = |n: usize| {
        path.trim_start_matches(['m', '/'])
            .split('/')
            .nth(n)
            .map(|s| s.trim_end_matches(['\'', 'h']))
    };
    let purpose = step(0);
    (purpose, step(3).filter(|_| purpose == Some("48")))
}

impl Several {
    /// The form at its defaults: as many keys as seeds, a majority of them to sign, the usual kind.
    fn new(seeds: usize) -> Several {
        let n = seeds.clamp(1, MAX_KEYS);
        Several {
            m: majority(n),
            n,
            kind: MULTI_ORDER[0],
            account: 0,
            custom: None,
            seeds: Vec::new(),
            cosigners: Vec::new(),
            typing: None,
            field: faraday_text_field::State::new(Rules::public().capped(KEY_MOST)),
            note: None,
            first: First::Lacks(Lacks::Seed),
            stale: true,
        }
    }

    /// The fewest keys the form takes.
    fn least(&self) -> usize {
        self.seeds.len().clamp(2, MAX_KEYS)
    }

    /// Whether one key more or one fewer can be asked for.
    pub(crate) fn keys_go(&self, more: bool) -> bool {
        if more {
            self.n < MAX_KEYS
        } else {
            self.n > self.least()
        }
    }

    /// Whether one signature more or one fewer can be asked for.
    pub(crate) fn signatures_go(&self, more: bool) -> bool {
        if more { self.m < self.n } else { self.m > 1 }
    }

    /// Whether the next account or the one before can be asked for.
    pub(crate) fn account_goes(&self, more: bool) -> bool {
        if more {
            self.account < MOST_ACCOUNT
        } else {
            self.account > 0
        }
    }

    /// The number of keys, at least the seeds here: a majority signs again unless the person
    /// chose otherwise, and there is a place for each key no seed makes.
    fn set_keys(&mut self, n: usize) {
        let n = n.clamp(self.least(), MAX_KEYS);
        if n != self.n && (self.m == majority(self.n) || self.m > n) {
            self.m = majority(n);
        }
        self.n = n;
        self.cosigners
            .resize_with(n.saturating_sub(self.seeds.len()), || None);
        if matches!(self.typing, Some(Typing::Key(at)) if at >= self.cosigners.len()) {
            self.close_field();
        }
        self.stale = true;
    }

    /// The seeds that came in: the form keeps a place for each.
    fn fit(&mut self, seeds: Vec<Fingerprint>) {
        if self.seeds != seeds {
            self.seeds = seeds;
            self.set_keys(self.n);
        }
    }

    /// The path the keys are taken at, as written.
    pub(crate) fn path(&self, network: Network) -> Text {
        match &self.custom {
            Some(typed) => typed.clone(),
            None => standard(self.kind, network, self.account),
        }
    }

    /// The first cosigner without a key.
    pub(crate) fn open_place(&self) -> Option<usize> {
        self.cosigners.iter().position(Option::is_none)
    }

    /// The place a scanned key, a file's or a typed one goes to: the one typed for, else the first
    /// without a key.
    fn waiting_place(&self) -> Option<usize> {
        match self.typing {
            Some(Typing::Key(at)) => Some(at),
            Some(Typing::Path) | None => self.open_place(),
        }
    }

    /// How many keys the wallet's keys count before the cosigners': the seeds here.
    pub(crate) fn seeds_here(&self) -> usize {
        self.seeds.len()
    }

    fn open_field(&mut self, typing: Typing, network: Network) {
        self.close_field();
        self.field = match typing {
            Typing::Path => faraday_text_field::State::filled(
                Rules::public().capped(PATH_MOST),
                &self.path(network),
            ),
            Typing::Key(_) => {
                faraday_text_field::State::new(Rules::public().capped(KEY_MOST))
            }
        };
        self.typing = Some(typing);
    }

    fn close_field(&mut self) {
        AtLock::at_lock(&mut self.field);
        self.typing = None;
        self.note = None;
    }

    /// Costs an account key of each seed. The key texts of the seeds at the form's path, or the
    /// kind's where it has none typed.
    fn seed_keys(&self, kind: Kind, cx: &Ctx<'_>) -> Result<Vec<Text>, Lacks> {
        let keys = cx.view.session.keys();
        let spec = match &self.custom {
            Some(typed) => read_path(typed).map(Spec::Path),
            None => spec(kind, keys.network(), self.account),
        }
        .ok_or(Lacks::Path)?;
        self.seeds
            .iter()
            .map(|fp| {
                keys.position(*fp)
                    .and_then(|place| keys.key_text(cx.compute, place, &spec))
                    .ok_or(Lacks::Seed)?
                    .map_err(Lacks::Refused)
            })
            .collect()
    }

    /// Costs an account key of each seed. The descriptor the form makes as `kind`, or what it
    /// lacks: the same signatures, account and keys for every kind (`main`'s `seeds_descriptor`).
    pub(crate) fn descriptor(&self, kind: Kind, cx: &Ctx<'_>) -> Result<Text, Lacks> {
        let mut texts = self.seed_keys(kind, cx)?;
        for cosigner in &self.cosigners {
            match cosigner {
                Some(cosigner) => texts.push(cosigner.key.clone()),
                None => return Err(Lacks::Key(texts.len() + 1)),
            }
        }
        if texts.len() != self.n {
            return Err(Lacks::Count(texts.len(), self.n));
        }
        Ok(descriptor(kind, self.m, &texts))
    }

    /// Costs an account key of each seed, a read of the descriptor they make and an address, once
    /// for each change of the form: never while drawing.
    fn work_out(&mut self, cx: &Ctx<'_>) {
        if !core::mem::take(&mut self.stale) {
            return;
        }
        let first = self.descriptor(self.kind, cx).and_then(|text| {
            let policy = faraday_intake::wallet::read_wallet(cx.compute, &text)
                .map_err(|faraday_intake::wallet::Refusal::NotAWallet(why)| Lacks::Refused(why))?;
            policy
                .address_at(cx.compute, cx.view.session.keys().network(), false, 0)
                .map(|address| text!("{address}"))
                .map_err(|why| Lacks::Refused(faraday_strings::bip::policy_error(&why)))
        });
        self.first = first.map_or_else(First::Lacks, First::Address);
    }

    /// Costs a base58 decode, and an account key of each seed. A cosigner's account key as it
    /// came, taken for the place that waits for one, or why it is not.
    fn take_key(&mut self, came: &str, cx: &Ctx<'_>) -> Result<(), NotTaken> {
        let Some(at) = self.waiting_place() else {
            return Ok(());
        };
        let key = faraday_intake::wallet::cosigner_key(came).map_err(|why| match why {
            CosignerRefusal::NotAKey => NotTaken::NotAKey,
            CosignerRefusal::NoOrigin => NotTaken::NoOrigin,
        })?;
        let network = cx.view.session.keys().network();
        if faraday_intake::wallet::network_of_key(&key, network) != network {
            return Err(NotTaken::Network);
        }
        let written = Text::of(&key.key_text());
        let seeds = self.seed_keys(self.kind, cx).unwrap_or_default();
        let others = self.cosigners.iter().enumerate();
        let others = others.filter_map(|(k, c)| c.as_ref().filter(|_| k != at).map(|c| &c.key));
        if seeds
            .iter()
            .chain(others)
            .any(|k| bare(k) == bare(&written))
        {
            return Err(NotTaken::InSet);
        }
        let label = match key.fingerprint() {
            Some(fp) => text!(
                "{} · {}",
                faraday_keys::fp_text(fp).as_str(),
                ends(bare(&written)).as_str()
            ),
            None => ends(bare(&written)),
        };
        if let Some(place) = self.cosigners.get_mut(at) {
            *place = Some(Cosigner {
                key: written,
                label,
            });
        }
        self.close_field();
        self.stale = true;
        Ok(())
    }
}

/// A key's two ends, its middle left out.
fn ends(key: &str) -> Text {
    let n = key.chars().count();
    if n <= 20 {
        return Text::of(key);
    }
    let head: Text = key.chars().take(10).collect();
    let tail: Text = key.chars().skip(n - 6).collect();
    text!("{}…{}", head.as_str(), tail.as_str())
}

impl SpendBackup {
    /// Keeps the form while the wallet of several seeds is to be shaped: begun at its defaults
    /// when I can't find one is pressed, a place for each seed that comes in after.
    pub(crate) fn shape_follows(&mut self, cx: &Ctx<'_>) {
        let a = Around::of(self, &cx.view);
        if self.question(a.asked()) != Question::Shape {
            return;
        }
        let keys = cx.view.session.keys();
        let seeds: Vec<Fingerprint> = self
            .came()
            .iter()
            .filter_map(|c| match c {
                Came::Seed(fp) => keys.find(*fp).map(|_| *fp),
                Came::File(_) => None,
            })
            .collect();
        let form = self
            .several
            .get_or_insert_with(|| Several::new(seeds.len()));
        form.fit(seeds);
        form.work_out(cx);
    }

    /// Costs an account key of each seed and a read of the descriptor, for Make. A press on the
    /// form.
    pub(crate) fn form(&mut self, press: Form, cx: &Ctx<'_>) -> Fx {
        self.error = None;
        let network = cx.view.session.keys().network();
        let Some(form) = self.several.as_mut() else {
            return Fx::none();
        };
        let step = |v: usize, more: bool| {
            if more {
                v.saturating_add(1)
            } else {
                v.saturating_sub(1)
            }
        };
        match press {
            Form::Signatures(more) if form.signatures_go(more) => {
                form.m = step(form.m, more);
                form.stale = true;
            }
            Form::Keys(more) if form.keys_go(more) => form.set_keys(step(form.n, more)),
            Form::Account(more) if form.account_goes(more) => {
                form.custom = None;
                form.account = if more {
                    form.account + 1
                } else {
                    form.account - 1
                };
                form.stale = true;
            }
            Form::Signatures(_) | Form::Keys(_) | Form::Account(_) => {}
            Form::Kind(kind) => {
                form.kind = kind;
                form.stale = true;
            }
            Form::Path => form.open_field(Typing::Path, network),
            Form::Standard => {
                form.custom = None;
                form.stale = true;
            }
            Form::TypeKey => {
                if let Some(at) = form.open_place() {
                    form.open_field(Typing::Key(at), network);
                }
            }
            Form::Change(at) => {
                if let Some(place) = form.cosigners.get_mut(at) {
                    *place = None;
                    form.stale = true;
                    form.open_field(Typing::Key(at), network);
                }
            }
            Form::ScanKey => return Fx::none().out(Out::Scan(ScanFor::Cosigner)),
            Form::FileKey(file) => {
                let ticket = self.key_asked.begin();
                return Fx::none().change(ReadFile(file), ticket, |ticket, done| {
                    FlowMsg::Own(Own::KeyRead {
                        ticket,
                        got: done.ok(),
                    })
                });
            }
            Form::UseTyped => self.take_typed(cx),
            Form::Make => {
                let way = form_way(form.kind);
                return self.make_several(way, None, cx);
            }
        }
        Fx::none()
    }

    /// A key or a press on the form's field. Enter takes what is typed as the button under it
    /// does; Escape closes the field.
    pub(crate) fn form_field(&mut self, msg: faraday_text_field::Msg, cx: &Ctx<'_>) -> Fx {
        let Some(form) = self.several.as_mut().filter(|f| f.typing.is_some()) else {
            return Fx::none();
        };
        let fx = faraday_text_field::update(&mut form.field, msg, cx)
            .lift(|m| FlowMsg::Own(Own::Field(m)), |never| match never {});
        match form.field.last() {
            Last::Enter => self.take_typed(cx),
            Last::Escape => form.close_field(),
            Last::Typed => form.note = None,
            Last::Nothing | Last::Moved | Last::Refused(_) | Last::Ignored => {}
        }
        fx
    }

    /// What is typed, taken: a path whether it reads or not (the form says where it does not), a
    /// cosigner's key where it is one, else why not under the field.
    fn take_typed(&mut self, cx: &Ctx<'_>) {
        let Some(form) = self.several.as_mut() else {
            return;
        };
        match form.typing {
            Some(Typing::Path) => {
                let typed = Text::of(form.field.secret().as_str().trim());
                form.close_field();
                let network = cx.view.session.keys().network();
                let same = standard(form.kind, network, form.account) == typed;
                form.custom = (!same).then_some(typed);
                form.stale = true;
            }
            Some(Typing::Key(_)) => {
                let typed = Text::of(form.field.secret().as_str());
                form.note = form.take_key(&typed, cx).err();
            }
            None => {}
        }
    }

    /// A cosigner's account key the scanner read.
    pub(crate) fn key_scanned(&mut self, text: &str, cx: &Ctx<'_>) {
        if let Some(form) = self.several.as_mut() {
            self.error = form.take_key(text, cx).err().map(Refusal::Cosigner);
        }
    }

    /// A file of account keys was read: the key of the form's own path where the file has several,
    /// else the first (`main`'s `seeds_take_file`).
    pub(crate) fn key_read(&mut self, ticket: Ticket, got: Option<Bytes>, cx: &Ctx<'_>) {
        if !self.key_asked.take(ticket) {
            return;
        }
        let (Some(form), Some(bytes)) = (self.several.as_mut(), got) else {
            return;
        };
        let keys = core::str::from_utf8(bytes.expose())
            .map(faraday_secrets::read_keys)
            .unwrap_or_default();
        let path = form.path(cx.view.session.keys().network());
        let at = |key: &Text| {
            let origin = key.split_once(']').and_then(|(o, _)| o.split_once('/'));
            origin.is_some_and(|(_, p)| shape(p) == shape(&path))
        };
        let key = keys.iter().find(|k| at(k)).or(keys.first());
        self.error = match key {
            Some(key) => form.take_key(key, cx).err(),
            None => Some(NotTaken::NoneInFile),
        }
        .map(Refusal::Cosigner);
    }

    /// Costs an account key of each seed, and a read of the descriptor they make. The wallet the
    /// form describes, made as `way`: in place of the one that stands under its name, or as a new
    /// one named for where it came from (`main`'s `seeds_make`, `spend_backup_seeds_kind`).
    pub(crate) fn make_several(&mut self, way: GuessWay, name: Option<Text>, cx: &Ctx<'_>) -> Fx {
        let Some(form) = self.several.as_ref() else {
            return Fx::none();
        };
        match form.descriptor(way.kind, cx) {
            Ok(text) => {
                self.opens = Some(Opens::Seeds(way));
                let name = name.unwrap_or_else(|| free_name(cx));
                self.add(&text, Some(name), WalletSource::TypedSeeds, cx)
            }
            Err(why) => {
                self.error = Some(Refusal::Lacks(why));
                Fx::none()
            }
        }
    }
}

/// The way a wallet of several keys is made: no passphrase is asked for one.
fn form_way(kind: Kind) -> GuessWay {
    GuessWay {
        kind,
        passphrase: false,
    }
}

/// The name of a wallet made from typed seeds, numbered where the session has one.
fn free_name(cx: &Ctx<'_>) -> Text {
    let taken = |name: &Text| cx.view.session.wallets().iter().any(|w| w.name == *name);
    let base = EN.seeds_typed_seeds;
    core::iter::once(Text::of(base))
        .chain((2..=u32::MAX).map(|k| text!("{base} {k}")))
        .find(|name| !taken(name))
        .unwrap_or_else(|| Text::of(base))
}
