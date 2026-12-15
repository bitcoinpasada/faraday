//! The Make card's presses (`docs/BACKUP-FLOW.md` §4.4, §4.8, §15.8): a GPG key made from its
//! name, email and term as a job, from bytes the session draws, and written into every vault of
//! the plan at once through the vault owner (`vaults::PutEvery`), all or none; and, in the round
//! for a vault added after the key was made, **Copy the key**: the record an open vault holds is
//! copied into the round's vaults, all or none.
//!
//! A Secure Boot key is made by the Secure Boot feature (its make job); its answer does not reach
//! the flow yet, so the flow's Make waits for it.

use faraday_crypto::Zeroizing;
use faraday_crypto::work::Compute;
use faraday_kernel::session::{Draw, NoRandomness};
use faraday_kernel::vaults::{EveryKey, PutEvery, PutEveryRefused};
use faraday_kernel::{AtLock, Ctx, FlowFx, FlowMsg, JobKind, Public, Ticket, plain_at_lock};
use faraday_keys::gpg;
use faraday_keys::vault::{RecordView, VaultId, gpg_facts, sb_field};
use faraday_port::bytes::Bytes;
use faraday_port::event::Typed;
use faraday_text::Text;
use faraday_text_field::{Msg as FieldMsg, Rules, State as TextField};

use crate::kind::Kind;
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

plain_at_lock!(Entry, MakeWhy, Asked);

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
fn names(id: &str, bytes: &[u8]) -> bool {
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
    fn open_ids(&self, vaults: &[usize]) -> Option<Vec<VaultId>> {
        vaults
            .iter()
            .map(|v| {
                self.live
                    .opened
                    .iter()
                    .find(|(w, _)| w == v)
                    .map(|(_, id)| *id)
            })
            .collect()
    }

    /// The vaults the round puts the key into: those the plan uses that it is not in.
    fn round_vaults(&self) -> Vec<usize> {
        self.plan
            .used_vaults()
            .into_iter()
            .filter(|v| !self.made_in.contains(v))
            .collect()
    }

    /// Why Make, or the round's **Copy the key**, is refused now; none where it goes.
    pub(crate) fn make_refusal(&self) -> Option<Refusal> {
        if self.live.wait.live() || self.live.writing.is_some() {
            return Some(Refusal::Waiting);
        }
        if !self.vaults_open() {
            return Some(Refusal::UnlockFirst);
        }
        if self.adding {
            return None;
        }
        match self.kind {
            Kind::Gpg
                if self.entry_text(Entry::Name).trim().is_empty()
                    && self.entry_text(Entry::Email).trim().is_empty() =>
            {
                Some(Refusal::NameFirst)
            }
            Kind::Gpg => None,
            // Secure Boot keys are made by the Secure Boot feature; a wallet's by Make a new
            // wallet.
            Kind::SecureBoot | Kind::Wallet => Some(Refusal::Waiting),
        }
    }

    /// **Make the key**, or the round's **Copy the key**, on the Make card of the step: a GPG
    /// key is made from bytes the session draws, at the time the person checked this power-on
    /// (Set the time is asked first where it was not).
    pub(crate) fn make(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<BackupFlow>, Refusal> {
        if self.step != Step::Make {
            return Err(Refusal::Waiting);
        }
        if let Some(refusal) = self.make_refusal() {
            return Err(refusal);
        }
        if self.adding {
            return Ok(self.copy_key(cx));
        }
        let Some(now) = cx.view.clock.checked() else {
            return Ok(FlowFx::<BackupFlow>::none().out(Out::SetTime));
        };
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

    /// The key's ask, where `ticket` is the answer the Make card waits on: taken, so a late
    /// answer of an ask given up finds none.
    fn answered(&mut self, ticket: Ticket) -> Option<&Asked> {
        if self.live.wait.take(ticket) {
            self.live.asked.as_ref()
        } else {
            None
        }
    }

    /// The bytes drawn for the key: the make job runs with them; none drawn makes nothing.
    pub(crate) fn drew(
        &mut self,
        ticket: Ticket,
        drew: Result<Bytes, NoRandomness>,
    ) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        let Some((now, user_id, expiry)) = self
            .answered(ticket)
            .map(|a| (a.now, a.user_id.clone(), a.expiry))
        else {
            return none;
        };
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

    /// The round's **Copy the key**: the record of the key an open vault holds is copied into the
    /// round's vaults, all or none.
    fn copy_key(&mut self, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        let into = self.round_vaults();
        let source = self.subject.as_ref().and_then(|sub| {
            let open = cx.view.vaults.open();
            self.made_in.iter().find_map(|v| {
                let (_, id) = self.live.opened.iter().find(|(w, _)| w == v)?;
                let record = open
                    .records(*id)
                    .of(self.kind.record_kind())
                    .find(|(_, r)| known_by(*r).is_some_and(|k| names(sub.id.as_str(), &k)))
                    .map(|(i, _)| i)?;
                Some((*id, record))
            })
        });
        let (Some((vault, record)), Some(vaults)) = (source, self.open_ids(&into)) else {
            self.live.make_why = Some(MakeWhy::NoCopy);
            return none;
        };
        let ticket = self.live.wait.begin();
        self.live.make_why = None;
        self.live.asked = Some(Asked {
            now: 0,
            user_id: Text::new(),
            expiry: 0,
            into,
            subject: None,
        });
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
        if self.adding {
            self.made_in.extend(asked.into);
            self.made_in.sort_unstable();
            self.made_in.dedup();
            self.adding = false;
        } else {
            self.made = true;
            self.made_in = asked.into;
            self.subject = asked.subject;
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

    /// The GPG key's term, in years; 0 is never. A term not offered is not taken.
    pub(crate) fn choose_term(&mut self, years: u32) {
        if self.shown() == Step::Make && !self.made && TERMS.contains(&years) {
            self.live.term = Some(years);
        }
    }
}
