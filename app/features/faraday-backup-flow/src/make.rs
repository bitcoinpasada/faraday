//! The Make card's presses (`docs/BACKUP-FLOW.md` §4.4, §4.8, §15.8): a GPG key made from its
//! name, email and term as a job, from bytes the session draws, and written into every vault of
//! the plan at once through the vault owner (`vaults::PutEvery`), all or none; and, in the round
//! for a vault added after the key was made, **Copy the key**: the record an open vault holds is
//! copied into the round's vaults, all or none.
//!
//! Secure Boot keys are made by the Secure Boot feature (its make job): the Make card asks it for
//! the owner typed (`Out::MakeSecureBoot`), and its answer (`Own::KeysMade`) is written into every
//! vault of the plan as a GPG key is, its enrolment files then put in the Outbox, public, for the
//! last stick (`main`'s `flow_make_work` and `flow_save_built`).

use faraday_crypto::Zeroizing;
use faraday_crypto::work::Compute;
use faraday_kernel::medium::stick_in_the_way;
use faraday_kernel::session::{Admit, Draw, FileKind, NoRandomness, PublicFile, PutOutbox};
use faraday_kernel::vaults::{CopyStop, EveryKey, PutEvery, PutEveryRefused};
use faraday_kernel::{
    AtLock, Ctx, FlowFx, FlowMsg, JobKind, Public, SelfTest, Ticket, View, plain_at_lock,
};
use faraday_keys::gpg;
use faraday_keys::vault::{OpenVaults, RecordView, VaultId, gpg_facts, sb_field};
use faraday_pgp::{Armor, armor};
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, Typed};
use faraday_text::Text;
use faraday_text_field::{Msg as FieldMsg, Rules, State as TextField};

use crate::kind::Kind;
use crate::msg::Said;
use crate::sticks::Subject;
use crate::{BackupFlow, Out, Own, Refusal, Step};

/// The job that makes a GPG key from the bytes drawn for it.
pub const MAKE: JobKind = JobKind("backup_flow.make");

/// Seconds in a year, as a GPG key's term counts them.
const YEAR: u32 = 31_536_000;

/// The terms a GPG key is made with, in years; 0 is never.
pub(crate) const TERMS: [u32; 5] = [1, 2, 3, 5, 0];

/// The term a GPG key is made with until another is chosen, in years.
pub(crate) const DEFAULT_TERM: u32 = 3;

/// The most characters a name or an email takes.
const ENTRY_CHARS: usize = 256;

/// The bytes drawn for a GPG key: its primary key's seed, then its subkey's.
const DRAWN: usize = 64;

/// A field of the GPG key's user ID on the Make card.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Entry {
    /// The name.
    Name,
    /// The email.
    Email,
}

/// Why the last make or copy wrote nothing, said under the Make card.
#[derive(Public, PartialEq, Eq)]
pub enum MakeWhy {
    /// The session drew no randomness: no key was made.
    NoRandomness,
    /// A vault refused its copy of the key: none was written.
    Refused(PutEveryRefused),
    /// No open vault holds the key the round copies.
    NoCopy,
    /// The clock is not known: no Secure Boot keys were made (`secureboot_this_computer`).
    Clock,
    /// The Secure Boot keys could not be made (`secureboot_error_key`).
    KeyFailed,
    /// The copy of a wallet into the round's vaults stopped: no vault was changed.
    Copy(Box<CopyStop>),
}

/// Secure Boot keys made by the Secure Boot feature for the Make card: the record every vault of
/// the plan takes, the owner GUID that names them, the owner as typed (or the GUID) and the
/// enrolment files for the Outbox, which are public. Never `Clone` and never printed: the record
/// holds the private keys, and wipes when it drops.
pub struct MadeKeys {
    /// The record every vault of the plan takes.
    pub record: faraday_keys::vault::MadeKey,
    /// The owner GUID.
    pub subject: Vec<u8>,
    /// The owner as typed, or the GUID when none was.
    pub name: Text,
    /// The enrolment files, each with its name.
    pub public: Vec<(Text, Vec<u8>)>,
}

/// Why the Secure Boot feature made no keys for the Make card.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum KeysNotMade {
    /// The time was not yet asked: Set the time is open, and the person presses Make again.
    TimeAsked,
    /// The clock is not known.
    Clock,
    /// The system gave none of the randomness.
    NoRandomness,
    /// A stick was put in since the press.
    PullFirst,
    /// A lock stopped before the keys came.
    Stopped,
    /// The keys could not be made.
    Failed,
}

/// The key being made or copied, while the Make card waits on it (`Live::wait`): what it is made
/// with, where it goes and what it is known by.
#[derive(Public, PartialEq, Eq)]
pub struct Asked {
    /// When the key is made, Unix seconds.
    pub(crate) now: u32,
    /// The GPG key's user ID.
    pub(crate) user_id: Text,
    /// The GPG key's term, seconds after it is made; 0 for never.
    pub(crate) expiry: u32,
    /// The vaults the key goes into, by plan index.
    pub(crate) into: Vec<usize>,
    /// What the key is known by, once made.
    pub(crate) subject: Option<Subject>,
}

/// What the make job takes: the ask's ticket, the bytes drawn, the time, the user ID and the term.
struct Input {
    ticket: Ticket,
    drawn: Bytes,
    now: u32,
    user_id: Text,
    expiry: u32,
}

plain_at_lock!(Entry, MakeWhy, Asked, KeysNotMade);

/// The GPG key's name or email as typed on the Make card: a text field, empty until typed in.
#[derive(AtLock)]
pub struct Entered(#[lock(typed)] pub(crate) TextField);

impl Default for Entered {
    fn default() -> Self {
        Entered(TextField::new(Rules::public().capped(ENTRY_CHARS)))
    }
}

/// The make job: the GPG key made from the bytes drawn (`gpg::create`).
fn work(input: Input, _c: &Compute) -> FlowMsg<Step, Own> {
    let mut primary = Zeroizing::new([0u8; 32]);
    let mut subkey = Zeroizing::new([0u8; 32]);
    let drawn = input.drawn.expose();
    if let (Some(a), Some(b)) = (drawn.get(..32), drawn.get(32..DRAWN)) {
        primary.copy_from_slice(a);
        subkey.copy_from_slice(b);
    }
    let made = gpg::create(&primary, &subkey, input.now, input.user_id, input.expiry);
    FlowMsg::Own(Own::Made(input.ticket, Box::new(made)))
}

/// `bytes` as hex, upper case: a GPG fingerprint as GnuPG shows it.
pub(crate) fn hex(bytes: &[u8]) -> Text {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    let mut t = Text::with_room(bytes.len() * 2);
    for b in bytes {
        t.push(char::from(DIGITS[usize::from(b >> 4)]));
        t.push(char::from(DIGITS[usize::from(b & 0x0f)]));
    }
    t
}

/// `id`, a subject's hex, names `bytes`: the same digits, of either case, a dash skipped.
pub(crate) fn names(id: &str, bytes: &[u8]) -> bool {
    let digits: Vec<char> = id.chars().filter(|c| *c != '-').collect();
    let want = hex(bytes);
    digits.len() == want.len()
        && digits
            .iter()
            .zip(want.as_str().chars())
            .all(|(a, b)| a.eq_ignore_ascii_case(&b))
}

/// What a GPG or Secure Boot record is known by: the GPG primary key's fingerprint, the Secure
/// Boot owner GUID.
fn known_by(r: RecordView<'_>) -> Option<Vec<u8>> {
    match r.kind() {
        faraday_vault::records::kind::GPG => gpg_facts(r).map(|f| f.fingerprint.to_vec()),
        faraday_vault::records::kind::SECURE_BOOT => r.public(sb_field::OWNER).map(<[u8]>::to_vec),
        _ => None,
    }
}

/// The place of the record of `kind` known by `subject` in open vault `id`, where it holds one
/// (`main`'s `record_in`).
pub(crate) fn record_in(
    open: &OpenVaults,
    id: VaultId,
    kind: Kind,
    subject: &Subject,
) -> Option<usize> {
    open.records(id)
        .of(kind.record_kind())
        .find(|(_, r)| known_by(*r).is_some_and(|k| names(subject.id.as_str(), &k)))
        .map(|(i, _)| i)
}

/// Why no key is made now, whatever the plan: the self-test, then a stick in.
fn key_refusal(view: &View<'_>) -> Option<Refusal> {
    if !matches!(view.facts.selftest, SelfTest::Passed) {
        return Some(Refusal::SelfTest);
    }
    stick_in_the_way(view.facts).map(|_| Refusal::PullFirst)
}

impl BackupFlow {
    /// The text typed in `e`.
    pub(crate) fn entry_text(&self, e: Entry) -> &str {
        self.field(e).read(0).text()
    }

    /// The field of `e`.
    pub(crate) fn field(&self, e: Entry) -> &TextField {
        match e {
            Entry::Name => &self.live.name.0,
            Entry::Email => &self.live.email.0,
        }
    }

    /// The GPG key's term chosen, in years; 0 is never.
    pub(crate) fn term(&self) -> u32 {
        self.live.term.unwrap_or(DEFAULT_TERM)
    }

    /// The user ID the name and the email make: "name <email>", the name alone, or "<email>".
    fn user_id(&self) -> Text {
        let name = self.entry_text(Entry::Name).trim();
        let email = self.entry_text(Entry::Email).trim();
        let mut id = Text::with_room(name.len() + email.len() + 3);
        id.push_str(name);
        if !email.is_empty() {
            if !name.is_empty() {
                id.push(' ');
            }
            id.push('<');
            id.push_str(email);
            id.push('>');
        }
        id
    }

    /// The vaults of the plan open, with the vault owner's handle of each, of those in `vaults`.
    pub(crate) fn open_ids(&self, vaults: &[usize]) -> Option<Vec<VaultId>> {
        vaults.iter().map(|&v| self.open_id(v)).collect()
    }

    /// The vaults the round puts the key into: those the plan uses that it is not in.
    pub(crate) fn round_vaults(&self) -> Vec<usize> {
        self.plan
            .used_vaults()
            .into_iter()
            .filter(|v| !self.made_in.contains(v))
            .collect()
    }

    /// Why Make, or the round's **Copy the key**, is refused now; none where it goes. The one
    /// check of every way to it: the button, as drawn and as pressed, and Enter in a field
    /// (`main`'s `flow_make_ask` and `flow_make_work`).
    pub(crate) fn make_refusal(&self, view: &View<'_>) -> Option<Refusal> {
        self.plan_refusal(view)
            .or_else(|| self.entries_refusal())
            .or_else(|| key_refusal(view))
    }

    /// Why Make is refused whatever is typed on its card: said of a restore while its lines are
    /// still being typed.
    pub(crate) fn make_barred(&self, view: &View<'_>) -> Option<Refusal> {
        self.plan_refusal(view).or_else(|| key_refusal(view))
    }

    /// Why the plan's vaults take no key now.
    fn plan_refusal(&self, view: &View<'_>) -> Option<Refusal> {
        // Practice makes no key of this kind a person could take away (A32, DEMO §4). A wallet's
        // keys are Make a new wallet's, and a public seed goes into a vault there (DEMO §5).
        if view.mode.practice && !self.kind.is_wallet() {
            return Some(Refusal::Practice);
        }
        if self.live.wait.live() {
            return Some(Refusal::Making);
        }
        if self.live.writing.is_some() {
            return Some(Refusal::Waiting);
        }
        if let Some(why) = self.plan_short() {
            return Some(why);
        }
        if !self.vaults_open() {
            return Some(Refusal::UnlockFirst);
        }
        None
    }

    /// Why what is typed on the Make card makes no key; the round's copy asks for nothing.
    fn entries_refusal(&self) -> Option<Refusal> {
        if self.adding {
            return None;
        }
        // A key made is made once (`main`'s `flow_make_ask`): a flow of its hold line alone, its
        // vaults not known, goes from here to the round, by any lock.
        if self.made {
            return Some(Refusal::Waiting);
        }
        if self.restoring() {
            // The button is drawn once every line is checked (`onward`).
            return self.lines_missing().then_some(Refusal::Waiting);
        }
        match self.kind {
            Kind::Gpg
                if self.entry_text(Entry::Name).trim().is_empty()
                    && self.entry_text(Entry::Email).trim().is_empty() =>
            {
                Some(Refusal::NameFirst)
            }
            // Secure Boot keys need no owner: with none typed they are named by their GUID.
            Kind::Gpg | Kind::SecureBoot => None,
            // A wallet's keys are made by Make a new wallet.
            Kind::Wallet => Some(Refusal::Waiting),
        }
    }

    /// **Make the key**, or the round's **Copy the key**, on the Make card of the step: a GPG
    /// key is made from bytes the session draws, at the time the person checked this power-on
    /// (Set the time is asked first where it was not).
    pub(crate) fn make(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<BackupFlow>, Refusal> {
        if self.step != Step::Make {
            return Err(Refusal::Waiting);
        }
        if let Some(refusal) = self.make_refusal(&cx.view) {
            return Err(refusal);
        }
        if self.adding {
            return Ok(self.copy_key(cx));
        }
        // A restore's times are its certificate's: it asks for no clock.
        if self.restoring() {
            return Ok(self.restore_key(cx));
        }
        let Some(now) = cx.view.clock.checked() else {
            return Ok(FlowFx::<BackupFlow>::none().out(Out::SetTime));
        };
        if self.kind == Kind::SecureBoot {
            return Ok(self.ask_keys(now));
        }
        let years = self.term();
        let ticket = self.live.wait.begin();
        self.live.make_why = None;
        self.live.asked = Some(Asked {
            now: u32::try_from(now).unwrap_or(u32::MAX),
            user_id: self.user_id(),
            expiry: years.saturating_mul(YEAR),
            into: self.plan.used_vaults(),
            subject: None,
        });
        Ok(FlowFx::<BackupFlow>::none().change(
            Draw {
                what: "backup flow gpg key",
                n: DRAWN,
            },
            ticket,
            |t, drew| FlowMsg::Own(Own::Drew(t, drew)),
        ))
    }

    /// Secure Boot keys asked of the Secure Boot feature for the owner typed, made at `now`.
    fn ask_keys(&mut self, now: u64) -> FlowFx<BackupFlow> {
        let ticket = self.live.wait.begin();
        let owner = Text::of(self.entry_text(Entry::Name));
        self.live.make_why = None;
        self.live.asked = Some(Asked {
            now: u32::try_from(now).unwrap_or(u32::MAX),
            user_id: owner.clone(),
            expiry: 0,
            into: self.plan.used_vaults(),
            subject: None,
        });
        FlowFx::<BackupFlow>::none().out(Out::MakeSecureBoot { by: ticket, owner })
    }

    /// The Secure Boot feature's answer to the Make card's ask: the keys go into every vault of
    /// the plan, all or none, as a GPG key does; none made says why under the card.
    pub(crate) fn keys_made(
        &mut self,
        ticket: Ticket,
        made: Result<MadeKeys, KeysNotMade>,
    ) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        let Some(into) = self.answered(ticket).map(|a| a.into.clone()) else {
            return none;
        };
        let made = match made {
            Ok(made) => made,
            Err(why) => {
                self.live.asked = None;
                self.live.make_why = match why {
                    KeysNotMade::PullFirst => return none.note(Said::PullFirst),
                    KeysNotMade::TimeAsked | KeysNotMade::Stopped => None,
                    KeysNotMade::Clock => Some(MakeWhy::Clock),
                    KeysNotMade::NoRandomness => Some(MakeWhy::NoRandomness),
                    KeysNotMade::Failed => Some(MakeWhy::KeyFailed),
                };
                return none;
            }
        };
        let Some(vaults) = self.open_ids(&into) else {
            self.live.asked = None;
            self.live.make_why = Some(MakeWhy::Refused(PutEveryRefused {
                vault: Text::new(),
                why: faraday_kernel::vaults::PutRefusal::NoVault,
            }));
            return none;
        };
        if let Some(asked) = self.live.asked.as_mut() {
            asked.subject = Some(Subject {
                id: hex(&made.subject),
                name: made.name,
            });
        }
        self.live.public_made = made.public;
        let ticket = self.live.wait.begin();
        none.change(
            PutEvery {
                vaults,
                key: EveryKey::Made(made.record),
            },
            ticket,
            |t, put| FlowMsg::Own(Own::Put(t, put)),
        )
    }

    /// The vault owner's answer to the key's write, then the public files made with Secure Boot
    /// keys asked of the Outbox, each on its own (`main`'s `flow_save_built`).
    pub(crate) fn put_answered(
        &mut self,
        ticket: Ticket,
        put: Result<(), PutEveryRefused>,
        view: &View<'_>,
    ) -> FlowFx<BackupFlow> {
        let wrote = put.is_ok();
        let was_live = self.live.wait.live();
        self.put_answer(ticket, put);
        let mut fx = FlowFx::<BackupFlow>::none();
        // A late answer of an ask given up leaves the ask as it was and puts nothing.
        if !was_live || self.live.wait.live() {
            return fx;
        }
        let mut public = core::mem::take(&mut self.live.public_made);
        if !wrote {
            return fx;
        }
        let admit = match self.kind {
            Kind::Gpg => PublicFile::Gpg,
            Kind::SecureBoot | Kind::Wallet => PublicFile::Enrolment,
        };
        if self.kind == Kind::Gpg {
            // A file of another kind under the key's name stays, and the key's is not put
            // (`main`'s `gpg_put_public`).
            public.retain(|(name, _)| {
                !view.session.outbox().iter().any(|f| {
                    f.kind != FileKind::Gpg && f.name.as_str().eq_ignore_ascii_case(name.as_str())
                })
            });
        }
        self.live.public_asked = public.iter().map(|(name, _)| name.clone()).collect();
        for (at, (name, bytes)) in public.into_iter().enumerate() {
            let ticket = self.live.public_puts.begin(at);
            fx = fx.change(
                PutOutbox {
                    name,
                    bytes: Bytes::new(bytes),
                    admit: Admit::Public(admit),
                },
                ticket,
                |t, done| FlowMsg::Own(Own::PublicPut(t, done)),
            );
        }
        fx
    }

    /// The Outbox's answer to a public file made with the keys: put, it is one of the key's
    /// public files, written on the last stick, or, a GPG key's certificate, on the stick the plan
    /// puts it on, and the person is told it waits.
    pub(crate) fn public_put(
        &mut self,
        ticket: Ticket,
        done: Result<faraday_kernel::FileId, faraday_keys::Refusal>,
        view: &View<'_>,
    ) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        let Some(at) = self.live.public_puts.take(ticket) else {
            return none;
        };
        let Some(name) = self.live.public_asked.get(at).cloned() else {
            return none;
        };
        if done.is_err() {
            return none;
        }
        if !self.public.contains(&name) {
            self.public.push(name.clone());
        }
        if self.kind != Kind::Gpg {
            return none;
        }
        if let Some(k) = self.public_slot()
            && let Some(s) = self.slots.get_mut(k)
            && !s.files.contains(&name)
        {
            s.files.push(name);
        }
        none.note(Said::Certificate(view.facts.medium))
    }

    /// The key's ask, where `ticket` is the answer the Make card waits on: taken, so a late
    /// answer of an ask given up finds none.
    fn answered(&mut self, ticket: Ticket) -> Option<&Asked> {
        if self.live.wait.take(ticket) {
            self.live.asked.as_ref()
        } else {
            None
        }
    }

    /// The bytes drawn for the key: the make job runs with them; none drawn makes nothing, and
    /// neither does a stick put in since the press, which is said (`main`'s `flow_make_work`).
    pub(crate) fn drew(
        &mut self,
        ticket: Ticket,
        drew: Result<Bytes, NoRandomness>,
        view: &View<'_>,
    ) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        let Some((now, user_id, expiry)) = self
            .answered(ticket)
            .map(|a| (a.now, a.user_id.clone(), a.expiry))
        else {
            return none;
        };
        if stick_in_the_way(view.facts).is_some() {
            self.live.asked = None;
            return none.note(Said::PullFirst);
        }
        let input = match drew {
            Ok(drawn) if drawn.expose().len() >= DRAWN => Input {
                ticket: self.live.wait.begin(),
                drawn,
                now,
                user_id,
                expiry,
            },
            Ok(_) | Err(NoRandomness::System | NoRandomness::TooLong) => {
                self.live.asked = None;
                self.live.make_why = Some(MakeWhy::NoRandomness);
                return none;
            }
        };
        none.job(faraday_kernel::Job::new(MAKE, input, work))
    }

    /// The key made: every vault of the plan takes a copy of it, all or none. A vault closed
    /// since makes nothing.
    pub(crate) fn made_key(&mut self, ticket: Ticket, made: gpg::Made) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        let Some(into) = self.answered(ticket).map(|a| a.into.clone()) else {
            return none;
        };
        let Some(vaults) = self.open_ids(&into) else {
            self.live.asked = None;
            self.live.make_why = Some(MakeWhy::Refused(PutEveryRefused {
                vault: Text::new(),
                why: faraday_kernel::vaults::PutRefusal::NoVault,
            }));
            return none;
        };
        if let Some(asked) = self.live.asked.as_mut() {
            asked.subject = Some(Subject {
                id: hex(&made.facts.fingerprint),
                name: asked.user_id.clone(),
            });
        }
        // The public key goes to the Outbox once every vault has the key; the revocation
        // certificate is kept with the key.
        let id = made.facts.user_ids.first().map_or("", |u| u.as_str());
        self.live.public_made = vec![(
            faraday_pgp::public_file_name(id, &made.facts.fingerprint),
            armor(Armor::PublicKey, &made.certificate)
                .as_bytes()
                .to_vec(),
        )];
        let ticket = self.live.wait.begin();
        none.change(
            PutEvery {
                vaults,
                key: EveryKey::Made(made.key),
            },
            ticket,
            |t, put| FlowMsg::Own(Own::Put(t, put)),
        )
    }

    /// The round's **Copy the key**: the record of the key, from any open vault of the plan that
    /// holds it, is copied into the open ones that do not, all or none (`main`'s `flow_copy_key`).
    /// One the flow took for a holder is filled too: a vault's seal counts as the key's copy by
    /// `made_in` here (`sealed_whole`), where `main` looks for the key again as it seals. With the
    /// key in each already the flow goes on.
    fn copy_key(&mut self, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        if self.kind.is_wallet() {
            return self.copy_wallet();
        }
        let none = FlowFx::<BackupFlow>::none();
        let into = self.round_vaults();
        let mut source = None;
        let mut vaults = Vec::new();
        if let Some(sub) = &self.subject {
            let used = self.plan.used_vaults();
            for id in used.into_iter().filter_map(|v| self.open_id(v)) {
                match record_in(cx.view.vaults.open(), id, self.kind, sub) {
                    Some(record) => source = source.or(Some((id, record))),
                    None => vaults.push(id),
                }
            }
        }
        let (Some((vault, record)), Some(_)) = (source, self.open_ids(&into)) else {
            self.live.make_why = Some(MakeWhy::NoCopy);
            return none;
        };
        let asked = Asked {
            now: 0,
            user_id: Text::new(),
            expiry: 0,
            into,
            subject: None,
        };
        if vaults.is_empty() {
            self.key_is_in(asked);
            return none;
        }
        let ticket = self.live.wait.begin();
        self.live.make_why = None;
        self.live.asked = Some(asked);
        none.change(
            PutEvery {
                vaults,
                key: EveryKey::From { vault, record },
            },
            ticket,
            |t, put| FlowMsg::Own(Own::Put(t, put)),
        )
    }

    /// The vault owner's answer to the key's write into the vaults: written into every one, the
    /// flow goes on to the lock; refused, none was written and the vault that refused is named.
    pub(crate) fn put_answer(&mut self, ticket: Ticket, put: Result<(), PutEveryRefused>) {
        if self.answered(ticket).is_none() {
            return;
        }
        let Some(asked) = self.live.asked.take() else {
            return;
        };
        if let Err(refused) = put {
            self.live.make_why = Some(MakeWhy::Refused(refused));
            return;
        }
        self.key_is_in(asked);
    }

    /// The key is in every vault it was `asked` into: the flow goes on to the lock.
    pub(crate) fn key_is_in(&mut self, asked: Asked) {
        if self.adding {
            self.made_in.extend(asked.into);
            self.made_in.sort_unstable();
            self.made_in.dedup();
            self.adding = false;
        } else {
            self.made = true;
            self.made_in = asked.into;
            self.subject = asked.subject;
            self.live.restoring = None;
        }
        self.live.make_why = None;
        self.live.name = Entered::default();
        self.live.email = Entered::default();
        self.live.entry = None;
        self.made_plan_changed(true);
        self.live.enter();
        self.live.open = Some(self.step);
    }

    /// A press on the name or the email: typing goes to it, its caret where the press placed
    /// it, else at its end.
    pub(crate) fn entry(&mut self, e: Entry, at: Option<faraday_text_field::Press>, cx: &Ctx<'_>) {
        if self.shown() != Step::Make || self.made || self.live.wait.live() {
            return;
        }
        let field = self.field_mut(e);
        let msg = at.map_or(FieldMsg::Focus, FieldMsg::Press);
        let _ = faraday_text_field::update(field, msg, cx);
        self.live.entry = Some(e);
    }

    /// The field of `e`, to type in.
    fn field_mut(&mut self, e: Entry) -> &mut TextField {
        match e {
            Entry::Name => &mut self.live.name.0,
            Entry::Email => &mut self.live.email.0,
        }
    }

    /// Why `typed`, a key for the Make card's fields, is refused: Enter makes the key, so it is
    /// refused as Make is, and says why as Make does.
    pub(crate) fn enter_refusal(&self, typed: &Typed, view: &View<'_>) -> Option<Refusal> {
        let makes = typed.key == Key::Enter
            && self.step == Step::Make
            && self.shown() == Step::Make
            && !self.made
            && self.live.entry.is_some();
        makes.then(|| self.make_refusal(view)).flatten()
    }

    /// A key typed into the name or the email, by its route: Enter makes the key.
    pub(crate) fn entry_key(&mut self, typed: Typed, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        if self.shown() != Step::Make || self.made || self.live.wait.live() {
            return none;
        }
        let Some(e) = self.live.entry else {
            return none;
        };
        let field = self.field_mut(e);
        let _ = faraday_text_field::update(field, FieldMsg::Key(typed.key), cx);
        match field.last() {
            faraday_text_field::Last::Enter => self.make(cx).unwrap_or(none),
            faraday_text_field::Last::Nothing
            | faraday_text_field::Last::Typed
            | faraday_text_field::Last::Moved
            | faraday_text_field::Last::Escape
            | faraday_text_field::Last::Ignored
            | faraday_text_field::Last::Refused(_) => none,
        }
    }

    /// A lock began and stopped: the key being made for the Make card is given up, as its job's
    /// answer is dropped (05 §7.2), so Make may be pressed again. One already on its way into the
    /// vaults is answered.
    pub(crate) fn making_stopped(&mut self) {
        let made = |a: &Asked| a.subject.is_some();
        if !self.adding && self.live.asked.as_ref().is_some_and(|a| !made(a)) {
            self.live.wait.forget();
            self.live.asked = None;
        }
    }

    /// The GPG key's term, in years; 0 is never. A term not offered is not taken.
    pub(crate) fn choose_term(&mut self, years: u32) {
        if self.shown() == Step::Make && !self.made && TERMS.contains(&years) {
            self.live.term = Some(years);
        }
    }
}
