//! A wallet made of a seed no wallet here names, or of an account key no wallet here uses, from
//! its row of the Found panel (`main`'s `Potential` and its sheet). A seed's file is read once as
//! the sheet opens and its text held, wiping, for as long as the sheet is up; a passphrase, typed
//! twice, is held by the passphrase field alone. Make loads the key with that passphrase, then the
//! wallets of the Inbox that name the key, or else a single-key wallet of the kind chosen. An
//! account key makes a watch-only wallet and nothing secret is read. Every way the sheet ends
//! drops it whole, and an answer that comes after is dropped by its ticket.

use faraday_bip::keys::{Fingerprint, ScriptType};
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_kernel::session::{
    AddKey, AddRefusal, AddWallet, FileKind, FoundSeed, ReadFile, WalletSource,
};
use faraday_kernel::{
    AtLock, Ctx, Effects, FileId, Job, JobKind, KeyId, Public, Ticket, View, Waiting, WalletId,
};
use faraday_keys::identity::{self, Material};
use faraday_keys::texts::Spec;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, Typed};
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::potential_words as words;
use crate::together_load::{Part, held, key_of};
use crate::update::Refusal;
use crate::{Msg, Out, State};

/// The job that works out the key a seed and the passphrase typed make.
pub(crate) const WITH_PASSPHRASE: JobKind = JobKind("files.with_passphrase");

/// The single-key kinds such a wallet may be, the most common first.
#[derive(Public, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    /// Native SegWit.
    #[default]
    NativeSegwit,
    /// Taproot.
    Taproot,
    /// Nested SegWit.
    NestedSegwit,
    /// Legacy.
    Legacy,
}

impl Kind {
    /// The kinds, in the order the sheet lists them.
    pub(crate) const ALL: [Kind; 4] = [
        Kind::NativeSegwit,
        Kind::Taproot,
        Kind::NestedSegwit,
        Kind::Legacy,
    ];

    fn script(self) -> ScriptType {
        match self {
            Kind::NativeSegwit => ScriptType::NativeSegwit,
            Kind::Taproot => ScriptType::Taproot,
            Kind::NestedSegwit => ScriptType::NestedSegwit,
            Kind::Legacy => ScriptType::Legacy,
        }
    }

    /// The kind an account path's purpose says (BIP 44, 49, 84 and 86); `None` for another.
    fn of_path(path: &str) -> Option<Kind> {
        let purpose = path.strip_prefix("m/")?.split('/').next()?;
        match purpose.trim_end_matches(['h', '\'']) {
            "44" => Some(Kind::Legacy),
            "49" => Some(Kind::NestedSegwit),
            "84" => Some(Kind::NativeSegwit),
            "86" => Some(Kind::Taproot),
            _ => None,
        }
    }

    /// The descriptor of the single-key wallet of this kind of the account key `key`
    /// (`[fingerprint/path]xpub`): receive and change.
    fn descriptor(self, key: &str) -> Text {
        match self {
            Kind::NativeSegwit => Text::formatted(format_args!("wpkh({key}/<0;1>/*)")),
            Kind::Taproot => Text::formatted(format_args!("tr({key}/<0;1>/*)")),
            Kind::NestedSegwit => Text::formatted(format_args!("sh(wpkh({key}/<0;1>/*))")),
            Kind::Legacy => Text::formatted(format_args!("pkh({key}/<0;1>/*)")),
        }
    }
}

/// The passphrase a seed takes: BIP 39's with words, SLIP-39's own with its shares.
#[derive(Public, Copy, PartialEq, Eq)]
pub(crate) enum Takes {
    Bip39,
    Slip39,
}

/// What the wallet is made of.
#[derive(Public, PartialEq, Eq)]
pub(crate) enum Of {
    /// The seed the Inbox's file gives, by its fingerprint with no passphrase.
    Seed {
        fingerprint: Fingerprint,
        part: Part,
    },
    /// An account key, as `[fingerprint/path]xpub`, and whether its path says the kind.
    Account {
        fingerprint: Fingerprint,
        key: Text,
        fixed: bool,
    },
}

/// Why Make made nothing, or a key was not taken, until the next press or key.
#[derive(Public, PartialEq, Eq)]
pub(crate) enum Problem {
    /// The passphrase field did not take the key typed.
    Typing(faraday_pass_field::Refused),
    /// In words, as the one who refused it says it.
    Said(Text),
}

/// The sheet while it is up.
#[derive(AtLock)]
pub(crate) struct Potential {
    #[lock(public)]
    pub(crate) file: FileId,
    #[lock(public)]
    pub(crate) of: Of,
    #[lock(public)]
    pub(crate) kind: Kind,
    /// The passphrase its seed takes: known once its file is read, none for a seed that takes none.
    #[lock(public)]
    pub(crate) takes: Option<Takes>,
    /// The seed's file as read, wiped with the sheet.
    #[lock(session)]
    seed: Option<SecretText>,
    /// The passphrase and the one again.
    #[lock(typed)]
    pub(crate) pass: faraday_pass_field::State,
    /// Typing goes to the fields: once one is pressed, so no keyboard rises over the sheet before.
    #[lock(public)]
    pub(crate) typing: bool,
    /// The key the seed makes with the passphrase in the first field, once worked out.
    #[lock(public)]
    pub(crate) with: Option<Fingerprint>,
    #[lock(public)]
    pub(crate) problem: Option<Problem>,
    /// The passphrase changed while the job ran: it runs again on what stands now.
    #[lock(public)]
    again: bool,
    /// The wallet's name, said once it is made.
    #[lock(public)]
    name: Text,
    #[lock(session)]
    reading: Waiting,
    #[lock(session)]
    working: Waiting,
    /// Make's ask of the session, of the key and then of the wallet.
    #[lock(session)]
    making: Waiting,
}

/// The seed of fingerprint `of` the session lists that file `id` alone gives, with what the file holds. `None` for a
/// seed several files make, which loads by its own row.
fn seed_of<'a>(view: &View<'a>, id: FileId, of: Fingerprint) -> Option<(&'a FoundSeed, Part)> {
    let kind = view.session.inbox().iter().find(|f| f.id == id)?.kind;
    let part = match kind {
        FileKind::Words => Part::Words,
        FileKind::KeyLine => Part::Line,
        FileKind::SeedPart => Part::Share,
        _ => return None,
    };
    let found = view.session.found();
    let seed = found
        .potential()
        .into_iter()
        .find(|s| s.fingerprint == of && s.files().eq([id]))?;
    Some((seed, part))
}

/// Whether file `id` gives a seed the sheet opens on.
pub(crate) fn has_seed(view: &View<'_>, id: FileId, of: Fingerprint) -> bool {
    seed_of(view, id, of).is_some()
}

/// Whether file `id` gives an account key the sheet opens on.
pub(crate) fn has_account(view: &View<'_>, id: FileId) -> bool {
    let found = view.session.found();
    found.xpubs.iter().any(|x| x.files.contains(&id))
}

/// The name of the wallet here, in the Inbox or loaded, that names the key `fp`.
fn wallet_of(view: &View<'_>, fp: Fingerprint) -> Option<Text> {
    let found = view.session.found();
    found
        .wallets
        .iter()
        .find(|w| w.keys.contains(&fp))
        .map(|w| w.name.clone())
}

/// The job's input, wiped as it ends.
struct Work {
    ticket: Ticket,
    takes: Takes,
    seed: SecretText,
    passphrase: SecretText,
}

/// Costs a PBKDF2 (SLIP-39's Feistel rounds of it for a share) and an elliptic-curve
/// multiplication.
fn work(w: Work, c: &Compute) -> Msg {
    let (seed, pass) = (w.seed.as_str(), w.passphrase.as_str());
    let made = match w.takes {
        Takes::Bip39 => identity::fingerprint_of_words(c, seed, pass),
        Takes::Slip39 => match faraday_intake::part_of(seed) {
            Some(faraday_intake::Part::Slip39(share)) => identity::fingerprint(
                c,
                Material::Slip39(&[share]),
                pass,
                faraday_bip::keys::Network::Mainnet,
            ),
            _ => None,
        }
        .ok_or_else(Text::new),
    };
    Msg::PotentialWorked(w.ticket, made)
}

impl Potential {
    fn new(file: FileId, of: Of, kind: Kind) -> Potential {
        let with = match &of {
            Of::Seed { fingerprint, .. } => Some(*fingerprint),
            Of::Account { .. } => None,
        };
        Potential {
            file,
            of,
            kind,
            takes: None,
            seed: None,
            pass: faraday_pass_field::State::pair(
                faraday_pass_field::Kind::Bip39,
                faraday_pass_field::Where::InboxWallet,
            )
            .waiting_for_eye(),
            typing: false,
            with,
            problem: None,
            again: false,
            name: Text::new(),
            reading: Waiting::default(),
            working: Waiting::default(),
            making: Waiting::default(),
        }
    }

    /// Whether the wallet is made of a seed, which no stick may see.
    pub(crate) fn of_seed(&self) -> bool {
        matches!(self.of, Of::Seed { .. })
    }

    /// The wallet here that the key made is one of, by its name: Make loads that wallet.
    pub(crate) fn matched(&self, view: &View<'_>) -> Option<Text> {
        self.with.and_then(|fp| wallet_of(view, fp))
    }

    /// Whether the two passphrases differ, one of them empty included.
    pub(crate) fn differs(&self) -> bool {
        self.of_seed() && self.pass.differ()
    }

    /// Whether Make has nothing to make yet: the two fields differ, what a hardware keyboard typed
    /// was not shown once, or the key they make is not worked out.
    pub(crate) fn waits(&self) -> bool {
        self.making.live()
            || (self.of_seed()
                && (self.seed.is_none()
                    || self.with.is_none()
                    || self.differs()
                    || self.pass.waits()))
    }

    /// The passphrase changed: the key shown is the one what stands in the first field makes. One
    /// job runs at a time, and runs again if more was typed meanwhile.
    fn refresh(&mut self) -> Effects<Msg, Out> {
        let Of::Seed { fingerprint, .. } = &self.of else {
            return Effects::none();
        };
        if self.pass.is_empty() {
            self.with = Some(*fingerprint);
            self.again = false;
            self.working.forget();
            return Effects::none();
        }
        self.with = None;
        if self.working.live() {
            self.again = true;
            return Effects::none();
        }
        let (Some(takes), Some(seed)) = (self.takes, self.seed.as_ref()) else {
            return Effects::none();
        };
        let work_in = Work {
            ticket: self.working.begin(),
            takes,
            seed: SecretText::of(seed.as_str()),
            passphrase: self.pass.job_copy(),
        };
        Effects::none().job(Job::new(WITH_PASSPHRASE, work_in, work))
    }

    /// A key of the fields, or a press on them.
    fn field(&mut self, msg: faraday_pass_field::Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        use faraday_pass_field::Last;
        let pressed = !matches!(msg, faraday_pass_field::Msg::Key(..));
        let before = self.pass.job_copy(); // wiped as it drops
        let _ = faraday_pass_field::update(&mut self.pass, msg, cx);
        self.typing |= pressed;
        if !pressed {
            match self.pass.last() {
                Last::Refused(why) => {
                    self.problem = Some(Problem::Typing(why));
                    return Effects::none();
                }
                Last::Typed => self.problem = None,
                Last::Nothing | Last::Moved | Last::Enter | Last::Escape | Last::Ignored => {}
            }
        }
        if before.ct_eq(self.pass.secret()) {
            return Effects::none();
        }
        self.refresh()
    }

    /// The sheet's Make: a seed's key is asked of the session with the passphrase in the fields,
    /// an account key's wallet at once.
    fn make(&mut self, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        if self.waits() {
            return Effects::none();
        }
        self.problem = None;
        let part = match &self.of {
            Of::Account {
                fingerprint, key, ..
            } => {
                let name = words::watch_only_name(*fingerprint, self.kind);
                let descriptor = self.kind.descriptor(key.as_str());
                return self.add_wallet(name, &descriptor, words::account_source(), cx);
            }
            Of::Seed { part, .. } => *part,
        };
        let Some(seed) = self.seed.as_ref() else {
            return Effects::none();
        };
        let (key, _) = key_of(vec![part], vec![SecretText::of(seed.as_str())]);
        let passphrase =
            (self.takes.is_some() && !self.pass.is_empty()).then(|| self.pass.job_copy());
        let ticket = self.making.begin();
        Effects::none().change(AddKey { key, passphrase }, ticket, Msg::PotentialKey)
    }

    /// Costs a parse of the descriptor. The wallet is asked of the session.
    fn add_wallet(
        &mut self,
        name: Text,
        descriptor: &Text,
        source: WalletSource,
        cx: &Ctx<'_>,
    ) -> Effects<Msg, Out> {
        let policy = match WalletPolicy::parse_any(cx.compute, descriptor) {
            Ok(policy) => policy,
            Err(e) => {
                self.problem = Some(Problem::Said(words::policy(&e)));
                return Effects::none();
            }
        };
        self.name = name.clone();
        let ticket = self.making.begin();
        Effects::none().change(
            AddWallet {
                policy,
                name: Some(name),
                source,
            },
            ticket,
            |ticket, done| Msg::PotentialWallet(ticket, done.map_err(Box::new)),
        )
    }
}

/// Opens the sheet on the seed file `id` gives, and reads the file.
pub(crate) fn open_seed(
    state: &mut State,
    id: FileId,
    of: Fingerprint,
    view: &View<'_>,
) -> Effects<Msg, Out> {
    let Some((seed, part)) = seed_of(view, id, of) else {
        return Effects::none();
    };
    let of = Of::Seed {
        fingerprint: seed.fingerprint,
        part,
    };
    state.menus.close();
    let sheet = state
        .menus
        .potential
        .insert(Potential::new(id, of, Kind::default()));
    let ticket = sheet.reading.begin();
    Effects::none().change(ReadFile(id), ticket, |ticket, done| {
        Msg::PotentialRead(ticket, done.map_err(|r| r.file_text().unwrap_or_default()))
    })
}

/// Opens the sheet on the account key file `id` gives.
pub(crate) fn open_account(state: &mut State, id: FileId, view: &View<'_>) {
    let found = view.session.found();
    let Some(x) = found.xpubs.iter().find(|x| x.files.contains(&id)) else {
        return;
    };
    let kind = Kind::of_path(x.path.as_str());
    let of = Of::Account {
        fingerprint: x.fingerprint,
        key: x.key.clone(),
        fixed: kind.is_some(),
    };
    state.menus.close();
    state.menus.potential = Some(Potential::new(id, of, kind.unwrap_or_default()));
}

/// The seed's file is read: held for Make, and what passphrase it takes is known.
pub(crate) fn read(state: &mut State, ticket: Ticket, answer: Result<Bytes, Text>) {
    let Some(p) = state.menus.potential.as_mut() else {
        return;
    };
    if !p.reading.take(ticket) {
        return;
    }
    let Of::Seed { part, .. } = &p.of else {
        return;
    };
    let text = match answer {
        Ok(bytes) => held(*part, &bytes),
        Err(why) => {
            p.problem = Some(Problem::Said(why));
            return;
        }
    };
    p.takes = match part {
        Part::Words => Some(Takes::Bip39),
        Part::Share => matches!(
            faraday_intake::part_of(text.as_str()),
            Some(faraday_intake::Part::Slip39(_))
        )
        .then_some(Takes::Slip39),
        Part::Passphrase | Part::Line => None,
    };
    p.seed = Some(text);
}

/// The key the passphrase makes is worked out, or why none is.
pub(crate) fn worked(
    state: &mut State,
    ticket: Ticket,
    made: Result<Fingerprint, Text>,
) -> Effects<Msg, Out> {
    let Some(p) = state.menus.potential.as_mut() else {
        return Effects::none();
    };
    if !p.working.take(ticket) {
        return Effects::none();
    }
    if std::mem::take(&mut p.again) {
        return p.refresh();
    }
    match made {
        Ok(fp) => p.with = Some(fp),
        Err(why) => p.problem = (!why.is_empty()).then_some(Problem::Said(why)),
    }
    Effects::none()
}

/// The kind pressed.
pub(crate) fn kind(state: &mut State, kind: Kind) {
    if let Some(p) = state.menus.potential.as_mut() {
        p.kind = kind;
        p.problem = None;
    }
}

/// A press on the passphrase fields.
pub(crate) fn pressed(
    state: &mut State,
    press: faraday_pass_field::Press,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    match state.menus.potential.as_mut() {
        Some(p) => p.field(faraday_pass_field::Msg::Press(press), cx),
        None => Effects::none(),
    }
}

/// Practice's **Use faraday**: the sample passphrase in both fields.
pub(crate) fn sample(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match state.menus.potential.as_mut() {
        Some(p) => p.field(faraday_pass_field::Msg::UseFaraday, cx),
        None => Effects::none(),
    }
}

/// A key while the sheet is up: Escape ends it; Enter in a first field with something in it moves
/// to the one again, and otherwise makes the wallet; any other is the fields', once one is pressed.
pub(crate) fn typed(state: &mut State, typed: Typed, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    use faraday_pass_field::{Msg as Pass, Which};
    let Some(p) = state.menus.potential.as_mut() else {
        return Effects::none();
    };
    match typed.key {
        Key::Escape => {
            state.menus.close();
            Effects::none()
        }
        Key::Enter if p.typing && !p.pass.on_again() && !p.pass.is_empty() => {
            p.field(Pass::Focus(Which::Again), cx)
        }
        Key::Enter => make(state, cx),
        key if p.typing && p.takes.is_some() => p.field(Pass::Key(key, typed.by.into()), cx),
        _ => Effects::none(),
    }
}

/// Make, by its button or Enter: nothing for a seed while no key can load.
pub(crate) fn make(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match state.menus.potential.as_mut() {
        Some(p) if !p.of_seed() || crate::update::keys_wait(&cx.view).is_none() => p.make(cx),
        _ => Effects::none(),
    }
}

/// The session's answer to the key: with a wallet here that names it, that wallet loads; else the
/// single-key wallet of the kind chosen is asked for. A key held already is the key.
pub(crate) fn key_added(
    state: &mut State,
    ticket: Ticket,
    done: Result<KeyId, faraday_keys::Refusal>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let view = &cx.view;
    let Some(p) = state.menus.potential.as_mut() else {
        return Effects::none();
    };
    if !p.making.take(ticket) {
        return Effects::none();
    }
    let added = match done {
        Ok(id) => view.session.key(id).map(|k| k.fingerprint),
        Err(faraday_keys::Refusal::Duplicate(fp)) => Some(fp),
        Err(why) => {
            p.problem = Some(Problem::Said(words::refused(&why)));
            return Effects::none();
        }
    };
    let Some(fp) = added else {
        return Effects::none();
    };
    if wallet_of(view, fp).is_some() {
        state.menus.close();
        return Effects::none()
            .note(Refusal::KeyWithWallet(words::fingerprint(fp)))
            .and(state.loader.load_named(fp, view));
    }
    let keys = view.session.keys();
    let spec = Spec::Single(p.kind.script(), 0);
    let text = keys
        .position(fp)
        .and_then(|at| keys.key_text(cx.compute, at, &spec));
    match text {
        Some(Ok(key)) => {
            let name = words::wallet_name(fp, p.kind);
            let descriptor = p.kind.descriptor(key.as_str());
            p.add_wallet(name, &descriptor, words::seed_source(), cx)
        }
        Some(Err(why)) => {
            p.problem = Some(Problem::Said(why));
            Effects::none()
        }
        None => Effects::none(),
    }
}

/// The session's answer to the wallet: said made, held back for its confirmation sheet (the
/// loader's), or why not, on the sheet.
pub(crate) fn wallet_added(
    state: &mut State,
    ticket: Ticket,
    done: Result<WalletId, Box<AddRefusal>>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let Some(p) = state.menus.potential.as_mut() else {
        return Effects::none();
    };
    if !p.making.take(ticket) {
        return Effects::none();
    }
    match done.map_err(|boxed| *boxed) {
        Ok(id) => {
            let name = std::mem::take(&mut p.name);
            state.menus.close();
            Effects::none()
                .note(Refusal::IsAWallet(name))
                .out(Out::WalletMade(id))
        }
        Err(AddRefusal::Unconfirmed(confirm)) => {
            state.menus.close();
            state.loader.hold_back(confirm, cx);
            Effects::none()
        }
        Err(AddRefusal::Refused(why)) => {
            p.problem = Some(Problem::Said(words::refused(&why)));
            Effects::none()
        }
    }
}
