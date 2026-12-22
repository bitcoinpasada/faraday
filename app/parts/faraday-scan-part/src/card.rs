//! The read card (`main`'s `scan_read::ReadCard`, `Way` and `Faraday::read_card`,
//! `docs/SCANNING.md` §5): what a scanner read that it hands over or names, shown in place of the
//! camera's picture. What it says is worked out once, at the read; drawing reads it. The code is
//! kept here, in memory wiped when the card goes, until a way over takes it.

use faraday_crypto::work::Compute;
use faraday_kernel::FileId;
use faraday_keys::vault::VaultId;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_strings::EN;
use faraday_text::secret::SecretText;

use crate::{Kind, Route, Whole, bare_xprv};

/// A way over from the read card to the flow that takes what was read (`docs/SCANNING.md` §4.2,
/// §7.3), each naming the very thing it is for. The ways of an address found (looked further for,
/// made a wallet of or signed from) are Check an address's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Way {
    /// A seed to the seed sheet; a codex32 secret to its form, loaded.
    Key,
    /// A codex32 or SLIP-39 share to its form.
    Share,
    /// A WIF private key to the Sweep sheet.
    Sweep,
    /// An LND aezeed to Lightning, typed in.
    Lightning,
    /// A TOTP setup code or vault entries into this open vault, named.
    AddTo(VaultId, Text),
    /// This vault file unlocked first, named; the code carried through.
    Unlock(FileId, Text),
    /// Create a vault, the code not kept.
    MakeVault,
    /// A PSBT filed, and its spend.
    Sign,
    /// A PSBT of the spend under way, its signatures collected.
    Collect,
    /// A finished transaction filed, and decoded.
    Decode,
    /// A wallet description filed, and loaded.
    Wallet,
    /// Split sheets filed, and the wallet restored from them.
    Restore,
    /// A signed message filed, and checked.
    Check,
    /// A Lightning invoice into Decode a Lightning invoice; the tool files nothing.
    Invoice,
    /// Text into Sign a message as the message, a single-key wallet loaded.
    SignMessage,
    /// Text into the open vault as a note.
    Note,
    /// A public kind filed.
    Keep,
    /// An account key filed: Make a new wallet opens, its Keys card listing it.
    UseKey,
    /// A GPG public key filed: Restore a GPG key opens from it.
    RestoreGpg,
    /// A Krux encrypted code: its passphrase is asked.
    Open,
    /// A Krux encrypted code that is something else: it goes on as an unknown code.
    NotEncrypted,
}

impl Way {
    /// Whether it loads a key or opens a passphrase field for one (a Krux code), and so waits for
    /// the stick to be out.
    pub fn loads_a_key(&self) -> bool {
        matches!(
            self,
            Way::Key | Way::Share | Way::Sweep | Way::Lightning | Way::Open | Way::AddTo(..)
        )
    }
}

/// What a TOTP setup code or vault entries go to: into the open vault; with a vault in Files and
/// none open, unlocking it first; with none, making one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VaultWay {
    /// The open vault, named.
    AddTo(VaultId, Text),
    /// The first vault file in Files, named, to be unlocked first.
    Unlock(FileId, Text),
    /// No vault: Create a vault.
    Make,
}

/// What the owner knows that the card's ways depend on. The part holds no session, so each is
/// asked of the owner when a code is read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Around {
    /// Where a setup code or entries go.
    pub vault: VaultWay,
    /// The key a seed read makes with no passphrase, by its fingerprint.
    pub key: Option<Text>,
    /// The loaded wallet a PSBT spends from, by its name.
    pub spends_from: Option<Text>,
    /// A vault is open: text may go in as a note.
    pub vault_open: bool,
    /// The PSBT is of the spend under way: its signatures are collected.
    pub same_spend: bool,
    /// Sign a message has a wallet to offer: text may be signed as a message.
    pub signs_messages: bool,
    /// The seed check is the page: it never loads a key, so its card has no way over for a key
    /// line.
    pub seed_check: bool,
    /// An armoured GPG public key that Restore a GPG key opens from.
    pub gpg_restorable: bool,
}

impl Around {
    /// Nothing known: no vault, no spend, no wallet, no Krux header.
    pub fn none() -> Around {
        Around {
            vault: VaultWay::Make,
            key: None,
            spends_from: None,
            vault_open: false,
            same_spend: false,
            signs_messages: false,
            seed_check: false,
            gpg_restorable: false,
        }
    }
}

/// A line of fact on the card, never a secret's value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fact {
    /// "Key 73c5da0a": the key a seed read makes with no passphrase, by its fingerprint.
    Key(Text),
    /// "Example · account 1": a TOTP setup code's issuer and account, never its secret.
    Totp(Text, Text),
    /// "2 inputs · Savings": how many inputs a PSBT spends, and the loaded wallet it spends from.
    Psbt(usize, Option<Text>),
    /// "2 of 3 · native SegWit multisig": a wallet description's shape.
    Wallet(Text),
    /// "Share C of NAME · 2 needed": which share of which set a share read is, and how many make
    /// the key.
    Share {
        /// The share's index.
        index: Text,
        /// The set's identifier.
        id: Text,
        /// How many shares make the key.
        needed: Text,
    },
    /// "73c5da0a · m/48h/1h/0h/2h": an account key's master and path.
    Account {
        /// The key's master fingerprint.
        master: Text,
        /// The account's path, if it has one.
        path: Option<Text>,
    },
    /// "Version 20 · AES-GCM": a Krux code's version and its name.
    KruxVersion(u8, &'static str),
    /// "Version 20 · Id 73c5da0a": a Krux code's version and its id on one line, where the line
    /// about a high count takes the room of the version's name.
    KruxVersionId(u8, Text),
    /// "Id 73c5da0a": a Krux code's id, as [`krux_id`] writes it.
    KruxId(Text),
    /// "100000 rounds": a Krux code's count.
    KruxCount(u32),
    /// The count is more than Krux writes ([`KRUX_COUNT_ASKED`]).
    KruxHigh,
}

/// The most rounds Krux itself writes (`docs/KEF.md` §10): above it the person is asked once more
/// before anything runs.
pub const KRUX_COUNT_ASKED: u32 = 550_000;

/// The most characters of a Krux code's id the card and the passphrase sheet show
/// (`docs/KEF.md` §8).
const KRUX_ID_SHOWN: usize = 24;

/// A Krux code's id as a person reads it: its text, or `0x` and its hex where it is none, cut to
/// its first 24 characters (`main`'s `id_shown`).
#[must_use]
pub fn krux_id(id: &[u8]) -> Text {
    let whole = faraday_codec::kef::id_text(id).map_or_else(
        || Text::fill("0x{}", &[&*faraday_crypto::hex::encode_string(id)]),
        Text::of,
    );
    if whole.chars().count() <= KRUX_ID_SHOWN {
        return whole;
    }
    let mut cut: Text = whole.chars().take(KRUX_ID_SHOWN).collect();
    cut.push('\u{2026}');
    cut
}

/// Costs, for base43 text, a base43 decoding of up to 8,192 characters. The facts a Krux code's
/// header gives (`main`'s `facts`), none where `code` is no such code: public, read with no
/// passphrase. The line about a high count takes the room of the version's name.
fn krux_facts(code: &[u8]) -> Option<Vec<Fact>> {
    let envelope = crate::public::krux(code)?;
    let id = krux_id(&envelope.id);
    let count = Fact::KruxCount(envelope.count);
    if envelope.count > KRUX_COUNT_ASKED {
        let version = Fact::KruxVersionId(envelope.version, id);
        return Some(vec![version, count, Fact::KruxHigh]);
    }
    let id = Fact::KruxId(id);
    let name = faraday_codec::kef::spec_of(envelope.version).map_or("", |s| s.name);
    Some(vec![Fact::KruxVersion(envelope.version, name), id, count])
}

/// The read card.
pub struct Card {
    kind: Kind,
    facts: Vec<Fact>,
    ways: Vec<Way>,
    not_kept: bool,
    code: Bytes,
    own: Option<Bytes>,
    around: Around,
    masked: Option<SecretText>,
    shown: bool,
    named: Option<Text>,
    ext: &'static str,
    filed: Option<usize>,
}

/// What a way over offers the flow it leads to: a copy of the code, wiped as it drops. The card
/// keeps its own until that flow says it took the code.
pub struct Gone {
    /// The way the card was taken in.
    pub way: Way,
    /// The kind of secret.
    pub kind: Kind,
    code: Bytes,
    own: Option<Bytes>,
    /// The name the file was given, if any.
    pub named: Option<Text>,
    /// The file's extension.
    pub ext: &'static str,
    /// The place of the file in the list, if it was filed.
    pub filed: Option<usize>,
}

impl Gone {
    /// The code read, wiped when this is dropped.
    pub fn code(&self) -> &[u8] {
        self.code.expose()
    }

    /// The code as scanned, white space at its ends kept: what Sign a message signs.
    pub fn own(&self) -> &[u8] {
        self.own.as_ref().unwrap_or(&self.code).expose()
    }
}

impl Card {
    /// Costs a codex32 or a SLIP-39 parse for a share, a parse for a PSBT and for a wallet description. The read card for `whole`, worked out
    /// once: its facts and its ways over (`main`'s `read_card`). `own` is the code as scanned,
    /// kept where it differs from what was read of it (`State::scanned_own`).
    pub fn of(c: &Compute, whole: Whole, own: Vec<u8>, around: Around) -> Card {
        let own = Bytes::new(own);
        let kind = whole.kind();
        let text = Text::of(Text::from_utf8_lossy(whole.bytes()).trim());
        let mut facts = Vec::new();
        let mut not_kept = false;
        let ways =
            match kind {
                k if matches!(k.route(), Route::Load(_)) => {
                    facts.extend(around.key.clone().map(Fact::Key));
                    vec![Way::Key]
                }
                k if matches!(k.route(), Route::Part(_)) => {
                    facts.extend(share_fact(&text));
                    vec![Way::Share]
                }
                // The seed check never loads a key: its card has no way over.
                k if matches!(k.route(), Route::Line(_))
                    && bare_xprv(&text)
                    && !around.seed_check =>
                {
                    vec![Way::Key]
                }
                Kind::Wif => vec![Way::Sweep],
                Kind::Aezeed => vec![Way::Lightning],
                Kind::Totp | Kind::Entries => {
                    let way = match &around.vault {
                        VaultWay::AddTo(id, v) => Way::AddTo(*id, v.clone()),
                        VaultWay::Unlock(file, v) => Way::Unlock(*file, v.clone()),
                        VaultWay::Make => Way::MakeVault,
                    };
                    not_kept = way == Way::MakeVault;
                    facts.extend(
                        faraday_vault::entries::otpauth_names(&text)
                            .map(|(issuer, account)| Fact::Totp(issuer, account)),
                    );
                    vec![way]
                }
                Kind::Psbt => {
                    facts.extend(faraday_psbt::Psbt::read(c, whole.bytes()).map(|p| {
                        Fact::Psbt(p.unsigned_tx().input.len(), around.spends_from.clone())
                    }));
                    vec![if around.same_spend {
                        Way::Collect
                    } else {
                        Way::Sign
                    }]
                }
                Kind::Transaction => vec![Way::Decode],
                Kind::Wallet => {
                    facts.extend(faraday_intake::wallet::read_wallet(c, &text).ok().map(
                        |policy| Fact::Wallet(faraday_kernel::session::kind_line(&policy, &EN)),
                    ));
                    vec![Way::Wallet]
                }
                Kind::SplitSheets => vec![Way::Restore],
                Kind::AccountKey => {
                    facts.extend(crate::read_key(&text).and_then(|key| account_fact(&key)));
                    vec![Way::UseKey]
                }
                k if k.route() == Route::Sheet => match krux_facts(whole.bytes()) {
                    Some(lines) => {
                        facts.extend(lines);
                        vec![Way::NotEncrypted, Way::Open]
                    }
                    None => Vec::new(),
                },
                Kind::Invoice => vec![Way::Invoice],
                Kind::Message => vec![Way::Check],
                Kind::Gpg if around.gpg_restorable => vec![Way::RestoreGpg],
                Kind::Gpg | Kind::File => vec![Way::Keep],
                Kind::Text => {
                    let mut ways = vec![Way::Keep];
                    if around.vault_open {
                        ways.push(Way::Note);
                    }
                    // A single-key wallet signs it as a message; a code whose own bytes are not
                    // valid UTF-8 is not one, whatever text was read of it.
                    if around.signs_messages && core::str::from_utf8(own.expose()).is_ok() {
                        ways.push(Way::SignMessage);
                    }
                    ways
                }
                _ => Vec::new(),
            };
        // Unrecognised text is shown masked behind its eye, kept here as read so drawing makes
        // nothing.
        let masked = (kind == Kind::Text).then(|| SecretText::of(&text));
        let own = (own.expose().as_slice() != whole.bytes()).then_some(own);
        let (named, ext, mut data) = whole.into_parts();
        Card {
            kind,
            facts,
            ways,
            not_kept,
            code: Bytes::new(core::mem::take(&mut *data)),
            own,
            around,
            masked,
            shown: false,
            named,
            ext,
            filed: None,
        }
    }

    /// What was read.
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The lines that say which one it is.
    pub fn facts(&self) -> &[Fact] {
        &self.facts
    }

    /// The ways over, the one filled last.
    pub fn ways(&self) -> &[Way] {
        &self.ways
    }

    /// The code is not carried on ("Not kept · scan it again once the vault is open").
    pub fn not_kept(&self) -> bool {
        self.not_kept
    }

    /// The unrecognised text, to be shown behind its eye, and whether the eye is open.
    pub fn masked(&self) -> Option<(&str, bool)> {
        self.masked.as_ref().map(|t| (t.as_str(), self.shown))
    }

    /// The Inbox file Home's Scan put it in, already there: Done in place of Cancel.
    pub fn filed(&self) -> Option<usize> {
        self.filed
    }

    /// Notes the Inbox file the code was put in.
    pub fn set_filed(&mut self, at: usize) {
        self.filed = Some(at);
    }

    /// Not encrypted pressed: the card of the same code gone on as an unknown one, which is never
    /// offered to be opened again (`main`'s `read_go_kef`, `docs/KEF.md` §8).
    pub(crate) fn not_encrypted(self, c: &Compute) -> Card {
        let kind = crate::unknown_kind(self.code.expose());
        let own = self.own.as_ref().unwrap_or(&self.code).expose().clone();
        let data = faraday_crypto::Zeroizing::new(self.code.expose().clone());
        Card::of(
            c,
            Whole::card_of(kind, self.named, self.ext, data),
            own,
            self.around,
        )
    }

    /// The eye: the masked text shown, or hidden again.
    pub(crate) fn toggle_eye(&mut self) {
        self.shown = !self.shown;
    }

    /// The text masked again (a lock's hide).
    pub(crate) fn hide(&mut self) {
        self.shown = false;
    }

    /// Way `i` with a copy of the code; the card stays as it is.
    pub(crate) fn offer(&self, i: usize) -> Option<Gone> {
        let copy = |b: &Bytes| Bytes::new(b.expose().clone());
        let way = self.ways.get(i)?.clone();
        Some(Gone {
            way,
            kind: self.kind,
            code: copy(&self.code),
            own: self.own.as_ref().map(copy),
            named: self.named.clone(),
            ext: self.ext,
            filed: self.filed,
        })
    }

    /// Whether the card holds a secret: the code of a secret kind, or text kept to be shown.
    pub(crate) fn holds_secret(&self) -> bool {
        self.kind.secret() || self.masked.is_some()
    }
}

/// Costs a codex32 or a SLIP-39 parse. "Share C of NAME · 2 needed": which share of which set a
/// share read is, and how many make the key.
fn share_fact(text: &str) -> Option<Fact> {
    if let Ok(s) = faraday_bip::codex32::Codex32::parse(text) {
        let id: Text = Text::from_utf8_lossy(&s.identifier())
            .chars()
            .flat_map(char::to_uppercase)
            .collect();
        let index = char::to_ascii_uppercase(&char::from(s.share_index()));
        return Some(Fact::Share {
            index: faraday_text::text!("{}", index),
            id,
            needed: faraday_text::text!("{}", s.threshold()),
        });
    }
    let lower: Text = text.chars().flat_map(char::to_lowercase).collect();
    let s = faraday_bip::slip39::Share::parse(&lower).ok()?;
    Some(Fact::Share {
        index: faraday_text::text!("{}", (u64::from(s.member_index()) + 1)),
        id: faraday_text::text!("{}", s.identifier()),
        needed: faraday_text::text!("{}", s.member_threshold()),
    })
}

/// "73c5da0a · m/48h/1h/0h/2h": an account key's master and path, from its first line's origin.
fn account_fact(key: &str) -> Option<Fact> {
    let origin = key.strip_prefix('[')?.split(']').next()?;
    Some(match origin.split_once('/') {
        Some((fp, path)) => Fact::Account {
            master: Text::of(fp),
            path: Some(Text::of(path)),
        },
        None => Fact::Account {
            master: Text::of(origin),
            path: None,
        },
    })
}
