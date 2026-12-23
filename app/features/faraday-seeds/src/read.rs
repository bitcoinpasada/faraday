//! The seed passphrase sheet's state (`main`'s `seeds::read`): the words a seed was read as, or
//! a key already loaded, the passphrase typed twice through `faraday-pass-field`, and why the
//! sheet asks. The words wait here, never drawn, until a choice loads them or the sheet closes.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::{AtLock, Holds, Public, WalletId};
use faraday_keys::kef::Envelope;
use faraday_pass_field as pass;
use faraday_text::Text;
use faraday_text::secret::SecretText;

/// What the Spend tab opened the sheet for.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum ForSpendBackup {
    /// A seed the intake scanner read: the camera comes back after.
    Intake,
    /// The seed's passphrase, asked by Check the money: the guess goes on with it.
    Guess,
    /// The seed's passphrase, typed after every kind was tried: the seed is its key with the
    /// passphrase from now on.
    Replace,
    /// A seed that is none of the described wallet's keys: with a passphrase that gives one of
    /// them, it is that key.
    Stray,
}

/// The form a seed was read in, for the sheet's title.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum ReadAs {
    /// The seed was read from a SeedQR.
    SeedQr,
    /// Seed words.
    Words,
    /// A compact SeedQR.
    Compact,
}

/// The words a passphrase is asked for: the ones the camera read, or those of a key already
/// loaded, which stay in the session's keys and are used there.
pub enum Source {
    /// Words the camera read, held here until a choice loads them or the sheet closes.
    Words(SecretText),
    /// The words of the loaded key with this fingerprint.
    Loaded(Fingerprint),
}

/// How a seed read comes to the sheet.
pub struct Opening {
    /// The words the seed is read from.
    pub source: Source,
    /// For a seed read by a wallet's key scanner: the wallet, whose missing keys alone it may
    /// load as. The sheet says why it asks: the seed alone is none of them.
    pub wallet: Option<WalletId>,
    /// Open by the Spend tab, and what for.
    pub spend: Option<ForSpendBackup>,
    /// The form the seed was read in.
    pub read_as: Option<ReadAs>,
    /// The code read is also this Krux encrypted code: the sheet offers it.
    pub kef: Option<Envelope>,
    /// The seed came out of a Krux encrypted code with this id in its header, which the sheet
    /// shows beside the key's fingerprint (`docs/KEF.md` §7.3). Public.
    pub code_id: Option<Vec<u8>>,
}

/// Why the last choice did not load: what the sheet says under its fields.
#[derive(Public, PartialEq)]
pub enum Problem {
    /// The two fields differ.
    Differ,
    /// Both fields are empty.
    TypePassphrase,
    /// The key is already one of the wallet's, at this place (counted from 1).
    KeyAlready(usize),
    /// The key is none of the wallet's: its fingerprint and the wallet's name.
    NotWalletKey(Fingerprint, Text),
    /// The passphrase field refused a key.
    Typing(pass::Refused),
    /// The key store refused.
    Taken(crate::state::Taken),
    /// A stick is attached; carries the medium it is.
    Stick(faraday_port::values::Medium),
}

/// One open sheet.
pub struct Sheet {
    pub(crate) source: Source,
    /// A key already loaded from these words with no passphrase; none for words the camera read.
    pub(crate) loaded: Option<Fingerprint>,
    /// The key the words make with no passphrase.
    pub(crate) plain: Option<Fingerprint>,
    /// Add a passphrase was pressed: the fields show.
    pub(crate) adding: bool,
    /// The passphrase and the one again.
    pub(crate) pass: pass::State,
    pub(crate) problem: Option<Problem>,
    pub(crate) wallet: Option<WalletId>,
    /// The words alone, with no passphrase, are one of that wallet's keys, all of it.
    pub(crate) plain_is_the_wallets: bool,
    pub(crate) spend: Option<ForSpendBackup>,
    /// The key the passphrase typed twice makes: worked out once typing has paused, never while
    /// drawing. A fingerprint: public.
    pub(crate) with: Option<Fingerprint>,
    pub(crate) read_as: Option<ReadAs>,
    /// "Key 2 of Savings": the loaded wallet that has the key, worked out when the seed was read.
    pub(crate) key_of: Option<(usize, Text)>,
    /// Twelve, 18 or 24 words read, on a plain sheet: it offers Seed XOR.
    pub(crate) xor: bool,
    pub(crate) kef: Option<Envelope>,
    /// The id of the Krux code the seed came out of.
    pub(crate) code_id: Option<Vec<u8>>,
    /// The ticket of the job running for this sheet; an answer of another is stale.
    pub(crate) job: Option<u32>,
    /// The passphrase that job hashes: a choice loads under it and no other, whatever the fields
    /// hold when the answer comes.
    pub(crate) job_pass: Option<SecretText>,
    /// That job only works out the key to show ([`Sheet::with`]): a choice does not wait for it.
    pub(crate) showing: bool,
    /// The clock when the passphrase last changed to one typed twice alike, whose key is still to
    /// be worked out.
    pub(crate) typed_at: Option<u64>,
    /// The job out is the add of the key the session makes: it holds the sheet, and a press, a
    /// key, a stick or Cancel meanwhile would drop the answer with the made key loaded and not in
    /// its slot.
    pub(crate) add_out: bool,
    /// Read by Home's Scan: Use adds the key from the sheet, which stays open on a refusal
    /// (`docs/SCANNING.md` §6), rather than handing the words to Add a key.
    pub(crate) home: bool,
    /// Read on the Scan of this key slot (from 0) of Make a new wallet, where the key goes; it is
    /// added from the sheet as one Home's Scan read is.
    pub(crate) slot: Option<u8>,
    /// Read by Add a key's own Scan: the words and the passphrase chosen go back to it, for what it
    /// was begun for.
    pub(crate) entry: bool,
    /// The fields are open to be typed in, and the keyboard rises for them: Add a passphrase or
    /// a press on a field, or a sheet that opens on empty fields. A passphrase carried in fills
    /// them and asks for no typing until a field is pressed.
    pub(crate) typing: bool,
}

impl Sheet {
    pub(crate) fn new(o: Opening, plain: Option<Fingerprint>, adding: bool) -> Sheet {
        let pass = pass::State::pair(pass::Kind::Bip39, pass::Where::SeedRead);
        let words = match &o.source {
            Source::Words(w) => w.as_str().split_whitespace().count(),
            Source::Loaded(_) => 0,
        };
        let plain_sheet = o.wallet.is_none() && o.spend.is_none();
        let loaded = match &o.source {
            Source::Loaded(fp) => Some(*fp),
            Source::Words(_) => None,
        };
        let start_adding = matches!(
            o.spend,
            Some(ForSpendBackup::Guess | ForSpendBackup::Replace | ForSpendBackup::Stray)
        );
        Sheet {
            xor: plain_sheet && matches!(words, 12 | 18 | 24),
            source: o.source,
            loaded,
            plain,
            adding: adding || start_adding,
            pass,
            problem: None,
            wallet: o.wallet,
            plain_is_the_wallets: false,
            spend: o.spend,
            with: None,
            read_as: o.read_as,
            key_of: None,
            kef: o.kef,
            code_id: o.code_id,
            job: None,
            job_pass: None,
            showing: false,
            typed_at: None,
            add_out: false,
            home: false,
            slot: None,
            entry: false,
            typing: true,
        }
    }

    /// Drops the job out for this sheet: its answer, when it comes, is stale. Called whenever the
    /// passphrase fields change, so no key is worked out for one pair and loaded under another.
    pub(crate) fn cancel_job(&mut self) {
        self.job = None;
        self.job_pass = None;
        self.showing = false;
        self.typed_at = None;
        self.add_out = false;
        self.with = None;
    }

    /// The key the passphrase typed twice makes, once it is typed twice alike.
    #[must_use]
    pub fn with(&self) -> Option<Fingerprint> {
        self.with
    }

    /// The key the words make with no passphrase.
    #[must_use]
    pub fn plain(&self) -> Option<Fingerprint> {
        self.plain
    }

    /// Add a passphrase was pressed: the fields show.
    #[must_use]
    pub fn adding(&self) -> bool {
        self.adding
    }

    /// Whether the passphrase fields are open to be typed in (the keyboard rises for them).
    pub fn typing(&self) -> bool {
        self.typing
    }

    /// The passphrase pair.
    #[must_use]
    pub fn pass(&self) -> &pass::State {
        &self.pass
    }

    /// Why the last choice did not load.
    #[must_use]
    pub fn problem(&self) -> Option<&Problem> {
        self.problem.as_ref()
    }

    /// Whether the job of a choice is out for this sheet.
    #[must_use]
    pub fn busy(&self) -> bool {
        self.job.is_some() && !self.showing
    }

    /// Whether the sheet offers Seed XOR.
    #[must_use]
    pub fn xor(&self) -> bool {
        self.xor
    }

    /// Whether the sheet offers the Krux code.
    #[must_use]
    pub fn kef(&self) -> bool {
        self.kef.is_some()
    }

    /// The id of the Krux code the seed came out of, if it did.
    #[must_use]
    pub fn code_id(&self) -> Option<&[u8]> {
        self.code_id.as_deref()
    }

    /// The form it was read in.
    #[must_use]
    pub fn read_as(&self) -> Option<ReadAs> {
        self.read_as
    }

    /// The wallet that has the key, as "Key 2 of Savings".
    #[must_use]
    pub fn key_of(&self) -> Option<&(usize, Text)> {
        self.key_of.as_ref()
    }

    /// Whether the words alone are one of that wallet's keys.
    #[must_use]
    pub fn plain_is_the_wallets(&self) -> bool {
        self.plain_is_the_wallets
    }

    /// The wallet whose key scanner read the seed.
    #[must_use]
    pub fn wallet(&self) -> Option<WalletId> {
        self.wallet
    }

    /// What the Spend tab opened it for.
    #[must_use]
    pub fn spend(&self) -> Option<ForSpendBackup> {
        self.spend
    }

    /// Whether the sheet is a plain one: no wallet, no Spend tab.
    #[must_use]
    pub fn plain_sheet(&self) -> bool {
        self.wallet.is_none() && self.spend.is_none()
    }
}

/// The sheet, and what stays across a lock (nothing secret does).
#[derive(Default)]
pub struct Read {
    pub(crate) sheet: Option<Sheet>,
    /// A passphrase carried from an opened code to the next seed's fields.
    pub(crate) carried: Option<SecretText>,
    /// The next ticket.
    pub(crate) seq: u32,
}

impl Read {
    /// The sheet, while it is open.
    #[must_use]
    pub fn sheet(&self) -> Option<&Sheet> {
        self.sheet.as_ref()
    }

    pub(crate) fn ticket(&mut self) -> u32 {
        self.seq = self.seq.wrapping_add(1);
        self.seq
    }
}

impl AtLock for Read {
    /// A sheet open holds the words; a carried passphrase is a secret too.
    fn holds(&self) -> Holds {
        let typed = self.sheet.is_some() || self.carried.is_some();
        Holds {
            kept: false,
            typed,
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    /// The passphrase's eye closes; what was typed stays.
    fn hide(&mut self) {
        if let Some(s) = self.sheet.as_mut() {
            AtLock::hide(&mut s.pass);
        }
    }

    /// The sheet's passphrase fields empty, and a carried passphrase goes: it waited for a seed
    /// read with no stick in (`main` e867840c5).
    fn stick_arrived(&mut self) {
        if let Some(s) = self.sheet.as_mut() {
            AtLock::stick_arrived(&mut s.pass);
        }
        self.carried = None;
    }

    /// The sheet's words, its passphrase pair and any carried passphrase are dropped.
    fn at_lock(&mut self) {
        self.sheet = None;
        self.carried = None;
    }
}
