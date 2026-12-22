use faraday_kernel::View;
use faraday_kernel::reveal::Reveal;
use faraday_kernel::{AtLock, Flow, KeyId, Public, Waiting, WalletId};
use faraday_keys::kef::SealError;
use faraday_pass_field::{Kind, State as Pass, Where};
use faraday_text_field::{Rules, State as TextField};

use crate::read::Read;
use crate::rounds::Rounds;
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
    key_offered(view.session, id)
}

/// [`key_offer`] from the session alone, for a pick's closure.
pub(crate) fn key_offered(
    session: &dyn faraday_kernel::session::Read,
    id: faraday_kernel::KeyId,
) -> Option<([u8; 4], usize)> {
    let fp = session.key(id)?.fingerprint;
    let info = session.keys().all().find(|k| k.fingerprint == fp)?;
    info.kef_offered()
        .then(|| (fp.0, if info.word_count == Some(12) { 16 } else { 32 }))
}

/// A key or a wallet is loaded: Contents has something to pick beside Type it.
pub(crate) fn any_held(view: &View<'_>) -> bool {
    !view.session.key_ids().is_empty() || !view.session.wallets().is_empty()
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
/// What Check my code has come to, and a code made: as every maker of a code keeps them.
pub use faraday_present::kef_code::{Check, Made};

/// The files the Outbox took for the code made, which the take-away offers to write: their names
/// are public, and they outlast the picture, which a stick's arrival drops.
#[derive(Public, PartialEq, Eq)]
pub struct Took {
    /// The picture's name in the Outbox, where the code has one.
    pub(crate) png: Option<faraday_text::Text>,
    /// The `.kef` file's name in the Outbox.
    pub(crate) file: faraday_text::Text,
    /// The take-away's Write was pressed: a file that leaves the Outbox is then written.
    pub(crate) wrote: bool,
}

/// What the code is made of.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Source {
    /// The text typed.
    Typed,
    /// A loaded key's seed entropy, read inside the session's key store and never given out.
    Key(KeyId, [u8; 4]),
    /// A loaded wallet's checksummed descriptor, which is public.
    Wallet(WalletId),
}

/// What a loaded wallet gives a code, worked out once as it is picked: its name, its descriptor
/// and the fingerprint offered as the id where it has one key. All public; a lock empties it with
/// the wallets it came from.
pub(crate) struct OfWallet {
    pub(crate) name: faraday_text::Text,
    pub(crate) text: faraday_text::Text,
    pub(crate) fp: Option<[u8; 4]>,
}

impl OfWallet {
    pub(crate) fn none() -> OfWallet {
        OfWallet {
            name: faraday_text::Text::new(),
            text: faraday_text::Text::new(),
            fp: None,
        }
    }
}

/// Generate with dice's place on the Make card (`main`'s `kef_form`): whether the entry stands in
/// place of the passphrase and the options. The entry, its rolls and its words are the
/// randomness feature's, hosted by the composite; nothing of them is here.
#[derive(Public, Copy, Default, PartialEq, Eq)]
pub(crate) struct Dice {
    pub(crate) open: bool,
}

// A lock wipes the entry where it is held, so the card goes back to the passphrase.
faraday_kernel::reset_at_lock!(OfWallet => OfWallet::none(), Dice => Dice::default());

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
    #[lock(session)]
    pub(crate) dice: Dice,
    /// The version, low error correction and id chosen. Its count is never read: the count is
    /// the Rounds field's (`Krux::options`), so a lock cannot leave the two apart.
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
    /// The name of the key picked, carried with the pick for the closed Contents line.
    #[lock(public)]
    pub(crate) key_name: faraday_text::Text,
    /// The wallet picked, as its descriptor: emptied when something else is picked.
    #[lock(session)]
    pub(crate) of_wallet: OfWallet,
    /// The short timed run asked of the session, awaited.
    #[lock(session)]
    pub(crate) timing: Waiting,
    /// Milliseconds the timed run took, once it has run: the machine's speed, public.
    #[lock(public)]
    pub(crate) rate: Option<u64>,
    /// Why an open's contents went nowhere, once the parent said: they were dropped, not shown,
    /// and the read says why.
    #[lock(public)]
    pub(crate) handed: Option<crate::Handed>,
    /// The rounds, as the field shows them, and the one count Make seals with (`Krux::options`
    /// reads it): a public count, never typed text held. It shows 100000 when the flow starts,
    /// again whenever it is reset and after a lock (its own lock rule, `Rounds`), so the field and
    /// what Make seals stay in step by construction.
    #[lock(session)]
    pub(crate) rounds: Rounds,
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
    /// The files the Outbox took for the code, once it answered.
    #[lock(public)]
    pub(crate) took: Option<Took>,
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
    /// The wallet the code was to be made of is gone.
    NoWallet,
    /// The address the code was to be made of waits for its key's backup.
    NoAddress,
    /// The session is moving or the self-test is not passed.
    Held,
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

/// The state of the flow: the kernel's part and the flow's own.
pub type State = Flow<Krux>;

impl Krux {
    pub(crate) fn new() -> Krux {
        Krux {
            at: Step::Read,
            read: None,
            reveal: Reveal::new(0),
            read_pass: Pass::new(Kind::KefRead, Where::KefRead),
            text: Pass::new(Kind::Vault, Where::KefText),
            make_pass: Pass::pair(Kind::KefMake, Where::KefMake),
            dice: Dice::default(),
            options: Options::default(),
            file: Waiting::default(),
            not_code: false,
            open: Waiting::default(),
            draw: Waiting::default(),
            seal: Waiting::default(),
            said: None,
            made: None,
            handed: None,
            source: Source::Typed,
            key_name: faraday_text::Text::of(""),
            of_wallet: OfWallet::none(),
            timing: Waiting::default(),
            rate: None,
            rounds: Rounds::new(),
            label: TextField::new(Rules::public().capped(faraday_keys::kef::ID_MAX)),
            check_pass: Pass::new(Kind::KefMake, Where::KefCheck),
            check: Check::Idle,
            compare: Waiting::default(),
            save: Waiting::default(),
            took: None,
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
}
