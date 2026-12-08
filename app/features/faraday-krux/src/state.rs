use faraday_codec::qr::QrMatrix;
use faraday_kernel::View;
use faraday_kernel::reveal::Reveal;
use faraday_kernel::session::FileKind;
use faraday_kernel::{AtLock, FileId, Flow, Holds, KeyId, Public, Waiting, WalletId, Wiped};
use faraday_keys::kef::SealError;
use faraday_pass_field::{Kind, State as Pass};
use faraday_text_field::{Rules, State as TextField};

use crate::read::Read;
use crate::rules::Options;
use crate::update::Step;

/// Which passphrase field a message or a press is for.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Slot {
    /// The passphrase a code is opened with.
    Read,
    /// The text to put in a code.
    Text,
    /// The passphrase the code is made under, typed twice.
    Make,
    /// The passphrase typed once more to check the code made.
    Check,
}

/// The most characters the rounds field takes: 500,000 is six, and a seventh is never valid.
pub(crate) const ROUNDS_CHARS: usize = 7;

/// The rounds of the session's timed run (`faraday-session`'s `TIMED_ROUNDS`).
pub(crate) const TIMED_ROUNDS: u64 = 50_000;

/// Whether the loaded key `id` has a BIP-39 passphrase, which the code of its words leaves out.
pub(crate) fn key_has_passphrase(view: &View<'_>, id: faraday_kernel::KeyId) -> bool {
    view.session.key(id).is_some_and(|k| {
        view.session
            .keys()
            .all()
            .any(|i| i.fingerprint == k.fingerprint && i.has_passphrase)
    })
}

/// A loaded key a code can be made of: its master fingerprint and the bytes its entropy has (16
/// for 12 words, 32 for 24). The words themselves are never read here.
pub(crate) fn key_offer(view: &View<'_>, id: faraday_kernel::KeyId) -> Option<([u8; 4], usize)> {
    let fp = view.session.key(id)?.fingerprint;
    let info = view.session.keys().all().find(|k| k.fingerprint == fp)?;
    info.kef_offered()
        .then(|| (fp.0, if info.word_count == Some(12) { 16 } else { 32 }))
}

/// Which of the Options' typed fields a message or a press is for.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Field {
    /// The rounds.
    Rounds,
    /// The label that is the code's id.
    Label,
}

/// Where Check my code stands on the Code card.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Check {
    /// Not begun.
    Idle,
    /// The passphrase is asked once more.
    Asking,
    /// The code is being opened to compare.
    Comparing,
    /// The code opened under the passphrase typed again and is what it was made from.
    Checked,
    /// The code did not open under that passphrase.
    Failed,
    /// The code opened and holds something other than what it was made from.
    Other,
}

/// A loaded wallet a code can be made of: its checksummed descriptor, which is public, and the
/// fingerprint of its one key where it has exactly one (the id a code of it can take). A silent
/// payments wallet's descriptor is its address and is not offered.
pub(crate) fn wallet_offer(view: &View<'_>, id: WalletId) -> Option<(String, Option<[u8; 4]>)> {
    let w = view.session.wallet(id)?;
    if w.policy.silent().is_some() {
        return None;
    }
    let fp = match faraday_kernel::session::seeds_of(&w.policy).as_slice() {
        [one] => Some(one.0),
        _ => None,
    };
    Some((w.policy.to_descriptor_checksummed().to_string(), fp))
}

impl Check {
    /// The passphrase is asked: for the first time, or again after a refusal.
    pub fn asking(self) -> bool {
        matches!(self, Check::Asking | Check::Failed | Check::Other)
    }
}

/// What the code is made of.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Source {
    /// A loaded wallet's checksummed descriptor, public; with the fingerprint of its one key where
    /// it has exactly one, for the id.
    Wallet(WalletId, Option<[u8; 4]>),
    /// The text typed.
    Typed,
    /// A loaded key's seed entropy, read inside the session's key store and never given out.
    Key(KeyId, [u8; 4]),
}

/// The flow's own state: the read, the text, the passphrases and the options. Every typed secret
/// is held by a passphrase field (A3) or by the read.
#[derive(AtLock)]
pub struct Krux {
    #[lock(public)]
    pub(crate) at: Step,
    /// The code being read, once a file gave one.
    #[lock(typed)]
    pub(crate) read: Option<Read>,
    /// The eye over the note or bytes a read gave: opens only on the device check's answer to its
    /// own ask. Kept here, not in the read, so its count of asks goes on across reads and a late
    /// answer to an earlier read's ask never opens a later one.
    #[lock(shown)]
    pub(crate) reveal: Reveal<()>,
    #[lock(typed)]
    pub(crate) read_pass: Pass,
    #[lock(typed)]
    pub(crate) text: Pass,
    #[lock(typed)]
    pub(crate) make_pass: Pass,
    #[lock(public)]
    pub(crate) options: Options,
    /// The file asked for from Files, awaited.
    #[lock(session)]
    pub(crate) file: Waiting,
    /// The last file read, or the last code scanned, was not a Krux code.
    #[lock(public)]
    pub(crate) not_code: bool,
    /// The open asked of the session, awaited. Kept here, not in the read, so a read dropped
    /// while it works cannot hand its ticket to the next read.
    #[lock(session)]
    pub(crate) open: Waiting,
    /// The draw for a code to be made, awaited.
    #[lock(session)]
    pub(crate) draw: Waiting,
    /// The seal of the code, awaited.
    #[lock(session)]
    pub(crate) seal: Waiting,
    /// What the Make press said was wrong, or the draw or seal answered.
    #[lock(public)]
    pub(crate) said: Option<Said>,
    /// The code made, once the session sealed it.
    #[lock(typed)]
    pub(crate) made: Option<Made>,
    /// What the code is made of.
    #[lock(public)]
    pub(crate) source: Source,
    /// The bytes of the wallet's descriptor, when a wallet is picked.
    #[lock(public)]
    pub(crate) wallet_len: usize,
    /// The name of the key or wallet picked, carried with the pick for the closed Contents line.
    #[lock(public)]
    pub(crate) key_name: faraday_text::Text,
    /// The short timed run asked of the session, awaited.
    #[lock(session)]
    pub(crate) timing: Waiting,
    /// Milliseconds the timed run took, once it has run: the machine's speed, public.
    #[lock(public)]
    pub(crate) rate: Option<u64>,
    /// An open's contents went to a part that is not built: they were dropped, not shown.
    #[lock(public)]
    pub(crate) handed: bool,
    /// The rounds, as typed.
    #[lock(typed)]
    pub(crate) rounds: TextField,
    /// The label, as typed: public once the code is made, printed on it.
    #[lock(typed)]
    pub(crate) label: TextField,
    /// The passphrase typed once more for Check my code.
    #[lock(typed)]
    pub(crate) check_pass: Pass,
    /// Where Check my code stands.
    #[lock(public)]
    pub(crate) check: Check,
    /// The open of Check my code, awaited.
    #[lock(session)]
    pub(crate) compare: Waiting,
    /// The put of the code's files in the Outbox, awaited.
    #[lock(session)]
    pub(crate) save: Waiting,
    /// The copy grid stands in place of the picture.
    #[lock(public)]
    pub(crate) copying: bool,
    /// The grid's block or row marked.
    #[lock(public)]
    pub(crate) pin: usize,
    /// The grid is marked row by row.
    #[lock(public)]
    pub(crate) by_rows: bool,
    /// The Options' field typing goes to, when it is one of them and not a passphrase field.
    #[lock(public)]
    pub(crate) typing: Option<Field>,
}

/// What the Make press, the draw or the seal said (`main`'s `refusal_line`, `seeds/kef.rs`).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Said {
    /// The adapter had no fresh bytes.
    NoRandom,
    /// Nothing to put in a code.
    Empty,
    /// A passphrase Faraday does not write.
    Passphrase,
    /// The count is refused.
    Count,
    /// The id is refused.
    Id,
    /// The version is refused.
    Version,
    /// Another version gives the same code: the one that works.
    Duplicate(u8),
    /// A NUL ends the text: the version that works.
    NulEnd(u8),
    /// A stick in the way.
    Stick,
    /// The key the code was to be made of is gone or has no 12 or 24 English words.
    NoKey,
    /// The session is moving or the self-test is not passed.
    Held,
}

impl Made {
    /// A code made: the picture is held until a lock empties it.
    pub(crate) fn new(qr: Option<QrMatrix>, version: u8, count: u32, wire: Vec<u8>) -> Made {
        Made {
            qr: Wiped::new(qr, |q| Holds::secret(q.is_some()), |q| *q = None),
            version,
            count,
            wire,
        }
    }

    /// The picture, when the code fits one.
    pub(crate) fn picture(&self) -> Option<&QrMatrix> {
        self.qr.as_ref()
    }
}

impl Said {
    /// What a seal's refusal says (`worker/kef_make.rs:208-217`).
    pub(crate) fn of(e: SealError) -> Said {
        match e {
            SealError::Empty => Said::Empty,
            SealError::Passphrase => Said::Passphrase,
            SealError::Refused(faraday_keys::kef::Refusal::Count) => Said::Count,
            SealError::Refused(faraday_keys::kef::Refusal::IdLength) => Said::Id,
            SealError::Duplicate { instead } => Said::Duplicate(instead),
            SealError::NulEnd { instead } => Said::NulEnd(instead),
            SealError::Refused(_) | SealError::Iv | SealError::Cancelled => Said::Version,
        }
    }
}

/// A code made: its picture, and what it says under it. Public (`docs/QR.md` §7.1).
#[derive(AtLock)]
pub struct Made {
    /// The picture, when the code fits one.
    #[lock(typed)]
    pub(crate) qr: Wiped<Option<QrMatrix>>,
    #[lock(public)]
    pub(crate) version: u8,
    #[lock(public)]
    pub(crate) count: u32,
    /// The code's own bytes, which are public: the file's, and what Check my code opens.
    #[lock(public)]
    pub(crate) wire: Vec<u8>,
}

/// The state of the flow: the kernel's part and the flow's own.
pub type State = Flow<Krux>;

impl Krux {
    pub(crate) fn new() -> Krux {
        Krux {
            at: Step::Read,
            read: None,
            reveal: Reveal::new(0),
            read_pass: Pass::new(Kind::KefRead),
            text: Pass::new(Kind::Vault),
            make_pass: Pass::pair(Kind::KefMake),
            options: Options::default(),
            file: Waiting::default(),
            not_code: false,
            open: Waiting::default(),
            draw: Waiting::default(),
            seal: Waiting::default(),
            said: None,
            made: None,
            handed: false,
            source: Source::Typed,
            wallet_len: 0,
            key_name: faraday_text::Text::of(""),
            timing: Waiting::default(),
            rate: None,
            rounds: TextField::new(Rules::any().capped(ROUNDS_CHARS)),
            label: TextField::new(Rules::any().capped(faraday_keys::kef::ID_MAX)),
            check_pass: Pass::new(Kind::KefMake),
            check: Check::Idle,
            compare: Waiting::default(),
            save: Waiting::default(),
            copying: false,
            pin: 0,
            by_rows: false,
            typing: None,
        }
    }

    /// Everything the flow holds goes; the awaited file's ticket is forgotten and its count goes
    /// on, so a late answer is never taken for a newer ask's.
    pub(crate) fn reset(&mut self) {
        let mut file = core::mem::take(&mut self.file);
        let mut open = core::mem::take(&mut self.open);
        let mut draw = core::mem::take(&mut self.draw);
        let mut seal = core::mem::take(&mut self.seal);
        let mut timing = core::mem::take(&mut self.timing);
        let mut compare = core::mem::take(&mut self.compare);
        let mut save = core::mem::take(&mut self.save);
        let rate = self.rate;
        let mut reveal = core::mem::replace(&mut self.reveal, Reveal::new(0));
        reveal.forget();
        timing.forget();
        compare.forget();
        save.forget();
        file.forget();
        open.forget();
        draw.forget();
        seal.forget();
        *self = Krux {
            file,
            open,
            draw,
            seal,
            timing,
            compare,
            save,
            rate,
            reveal,
            ..Krux::new()
        };
    }

    pub(crate) fn pass_mut(&mut self, slot: Slot) -> &mut Pass {
        match slot {
            Slot::Read => &mut self.read_pass,
            Slot::Text => &mut self.text,
            Slot::Make => &mut self.make_pass,
            Slot::Check => &mut self.check_pass,
        }
    }

    pub(crate) fn pass(&self, slot: Slot) -> &Pass {
        match slot {
            Slot::Read => &self.read_pass,
            Slot::Text => &self.text,
            Slot::Make => &self.make_pass,
            Slot::Check => &self.check_pass,
        }
    }

    /// The step open.
    pub fn step(&self) -> Step {
        self.at
    }

    /// The code being read.
    pub fn read(&self) -> Option<&Read> {
        self.read.as_ref()
    }

    /// Whether the note or bytes a read gave are on show: the eye opened on the device check's
    /// answer to its own ask.
    pub fn contents_shown(&self) -> bool {
        self.read.as_ref().is_some_and(|r| {
            matches!(
                r.stage(),
                crate::read::Stage::Note | crate::read::Stage::Bytes
            )
        }) && self.reveal.is_open(())
    }

    /// The files on offer to read: held files that may be a Krux code (`main`'s kinds Text, Other
    /// and KruxCode), by their place among them.
    pub(crate) fn files(view: &View<'_>) -> Vec<FileId> {
        view.session
            .inbox()
            .iter()
            .filter(|f| {
                matches!(
                    f.kind,
                    FileKind::KruxCode | FileKind::Text | FileKind::Other
                )
            })
            .map(|f| f.id)
            .collect()
    }
}
