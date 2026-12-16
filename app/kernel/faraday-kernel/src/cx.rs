//! `Ctx`, `View`, the facts, `Show`, the memo and `Derived` (03 §5; 04 §3, §6, §13).

use core::any::{Any, TypeId};
use core::cell::{Cell, RefCell};
use core::hash::Hash;
use std::collections::HashMap;
use std::rc::Rc;

use faraday_bip::keys::Network;
use faraday_crypto::work::Compute;
use faraday_port::bytes::EntropySource;
use faraday_port::camera::CameraInfo;
use faraday_port::event::{Abilities, Machine};
use faraday_port::storage::{BootMedium, StickId, StickInfo};
use faraday_port::system::{Computer, Concern, DevImage, Disk, Installed};
use faraday_port::values::{Anchor, Display, Medium};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::effects::{JobKind, Note};
use crate::lock::{Holds, Losses};
use crate::message::Public;
use crate::shared::{Backups, HeldFiles, Settings, session, vaults};

/// What `refuses`, `update` and `present` read. Shared borrows only; no `Compute` and no
/// wording.
pub struct View<'a> {
    /// The session owner's state.
    pub session: &'a dyn session::Read,
    /// The vault composite's state.
    pub vaults: &'a dyn vaults::Read,
    /// The settings owner's state.
    pub settings: &'a Settings,
    /// Kept by the runtime from port facts.
    pub facts: &'a Facts,
    /// Fixed for one build of the scope (§11).
    pub mode: Mode,
    /// The adapter's time and the person's offset. Read through the view a frame is drawn with,
    /// it says that frame shows the time (05 §2.5).
    pub clock: ClockLent<'a>,
    /// Jobs on the pool now, for busy lines.
    pub running: &'a [Running],
    /// How this build of the scope began (05 §7.5).
    pub started: Started,
}

/// How this build of the scope began.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Started {
    /// The device was powered on.
    Power,
    /// The device was locked.
    Lock,
    /// In process after a failed keep (05 §7.6).
    Rebuilt,
    /// After an empty session's move (03 §7.4, 05 §7.4): no Locked sheet is shown.
    Moved,
}

/// What `update` reads: the view, the token for costly work, and the person's hold where the
/// message handled is the press of a hold held to its end.
pub struct Ctx<'a> {
    /// What the screens read.
    pub view: View<'a>,
    /// `faraday-crypto`'s; minted by the runtime (R2).
    pub compute: &'a Compute,
    /// The completed hold whose press is being handled, once (`Ctx::hold`); none for every other
    /// message.
    pub hold: HoldLent<'a>,
}

impl Ctx<'_> {
    /// The hold held to its end whose press is being handled, once: the first ask takes it, and
    /// any other message has none. What makes a [`session::Consent`].
    #[must_use]
    pub fn hold(&self) -> Option<HoldDone> {
        self.hold.0.and_then(Cell::take)
    }
}

/// A hold held to its end: the person's press (`Ctx::hold`). The runtime makes one for the
/// dispatch of the press that a completed hold sends, and nothing else does: it is not `Clone`,
/// `Public` or `Default`, and its maker is the runtime's alone (`clippy.toml`). It makes the
/// [`session::Consent`] of each file of the act the hold completes, and goes when that act is
/// done; a feature whose act waits on an answer keeps it in its state until then, and a lock
/// drops it with the state.
#[derive(Debug, PartialEq, Eq)]
pub struct HoldDone(());

impl HoldDone {
    /// The runtime's: the press a hold held to its end sent is being handled.
    #[doc(hidden)]
    #[must_use]
    pub fn mint() -> HoldDone {
        HoldDone(())
    }
}

/// A hold kept for an act that waits on an answer holds nothing a lock loses; the lock drops it
/// with the state that keeps it.
impl crate::lock::AtLock for HoldDone {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds::NONE
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {}
}

/// Where a dispatch lends its completed hold, if it has one (`Ctx::hold`).
#[derive(Clone, Copy, Default)]
pub struct HoldLent<'a>(Option<&'a Cell<Option<HoldDone>>>);

impl<'a> HoldLent<'a> {
    /// No hold: every message but a completed hold's press.
    #[must_use]
    pub fn none() -> Self {
        HoldLent(None)
    }

    /// The hold in `cell`, taken at most once.
    #[must_use]
    pub fn lent(cell: &'a Cell<Option<HoldDone>>) -> Self {
        HoldLent(Some(cell))
    }
}

/// What the screens read of the machine and its adapters.
pub struct Facts {
    /// The screen's size and shape.
    pub display: Display,
    /// The medium the app runs from.
    pub medium: Medium,
    /// What the device can do.
    pub abilities: Abilities,
    /// The machine the app runs on.
    pub machine: Machine,
    /// Whether the root is read-only, if known.
    pub root_read_only: Option<bool>,
    /// Attached, listed, boot medium, problems.
    pub sticks: Sticks,
    /// The cameras found.
    pub cameras: Vec<CameraInfo>,
    /// `HostFact::Downloads`, latest.
    pub downloads: Option<Downloads>,
    /// Where the device gets its entropy, if known.
    pub entropy_source: Option<EntropySource>,
    /// The self-test's outcome.
    pub selftest: SelfTest,
    /// The runtime's clean marker (05, R14).
    pub clean: bool,
    /// What every top state holds now, merged: the runtime reads each `holds()` after each event
    /// and sets it with the clean marker. Not latched: it falls when what was held goes (the idle
    /// lock and the Lock sheet read it, 05 §4.3).
    pub holds: Holds,
    /// The files every top state holds for something under way (a file in a backup), collected
    /// with `holds` after each event; read-only, and not latched (03 §2.3).
    pub held_files: HeldFiles,
    /// What every top state says of the backups under way (a copy checked, a wallet
    /// left part way), collected with `holds` after each event; read-only, and not latched (03 §2.3).
    pub backups: Backups,
    /// What every top state names that a lock changing the mode would lose and a plain lock
    /// carries (`AtLock::lost_by_move`), collected with `holds`; not latched. A move refuses for
    /// any of it but the asker's own (03 §7.4).
    pub lost_by_move: Losses,
    /// The last frame drew a step flow: the flow template marks its step on the frame
    /// (`FrameOut::step`), so every flow sets it by being drawn, and nothing else does. Set after
    /// each frame and cleared at a lock; the idle power-off waits while it is set (05 §1.1).
    pub flow_shown: bool,
    /// A hide of real risk stands (`Top::Hiding`): the device check holds a device that can
    /// capture the screen, or the idle warning has put the secrets away and the person has not
    /// returned. What a key's entries make is not drawn while it is set, and is drawn again with
    /// no press once it falls. A sheet over the page does not set it. Cleared at a lock.
    pub hiding: bool,
    /// The Starter's system facts, latest of each.
    pub system: SystemFacts,
}

impl Facts {
    /// Whether loading a key is allowed now: only once the self-test has passed, and never with a
    /// stick in the way (`main`'s `may_load_keys`).
    pub fn may_load_keys(&self) -> bool {
        matches!(self.selftest, SelfTest::Passed) && !self.stick_in()
    }

    /// A step waits for the stick to be pulled: one is in the way while the session holds what a
    /// lock would lose, which is when the frame shows "Remove the stick to keep working". The host
    /// strip flashes the boot stick's pill while it holds (DESKTOP-HOST §3).
    pub fn asks_stick_out(&self) -> bool {
        self.asks_stick_out_of(false)
    }

    /// A step waits for the stick to be pulled on a page that may take a secret (`private`, the
    /// shown page's own declaration): one is in, and either the session holds what a lock would
    /// lose or the page is such a page. The frame's one notice stands on it (06 §4.4).
    pub fn asks_stick_out_of(&self, private: bool) -> bool {
        self.stick_in() && (private || !self.clean)
    }

    /// Whether a stick is in the way of keys and secrets: one is listed, or storage is attached
    /// that the disk process has not listed yet.
    pub fn stick_in(&self) -> bool {
        self.sticks.attached || !self.sticks.listed.is_empty()
    }

    /// The proof that no stick is in, which a secret's accessor asks for before it lends the
    /// secret to a screen: none while one is (SECURITY-MODEL, "A stick plugged in while a vault
    /// is open").
    #[must_use]
    pub fn no_stick(&self) -> Option<NoStick<'_>> {
        (!self.stick_in()).then_some(NoStick(core::marker::PhantomData))
    }
}

/// No stick is in now: minted only by [`Facts::no_stick`], so a screen that draws a secret behind
/// it cannot draw it with a stick in. Its lifetime is the borrow of the facts it was minted from
/// (`Facts::no_stick`'s `&self`), so it lives no longer than the one view (one frame, one message):
/// no state can keep it for after a stick arrives. It holds no `Facts` itself, which hold secrets.
#[derive(Clone, Copy)]
pub struct NoStick<'v>(core::marker::PhantomData<&'v ()>);

/// The sticks the runtime knows of (`SticksFact`).
pub struct Sticks {
    /// Whether a stick is attached.
    pub attached: bool,
    /// The sticks listed.
    pub listed: Vec<StickInfo>,
    /// The medium the app booted from, if known.
    pub boot_medium: Option<BootMedium>,
    /// A stick the backup flow cannot use, and whether it is read-only.
    pub problems: Vec<(StickId, bool)>,
}

/// `HostFact::Downloads`: the folder and its files with their sizes.
pub struct Downloads {
    /// The downloads folder.
    pub dir: Text,
    /// The files in it, each with its size.
    pub files: Vec<(Text, u64)>,
}

/// The self-test's result.
pub enum SelfTest {
    /// The self-test passed.
    Passed,
    /// The name of the check that failed.
    Failed(&'static str),
    /// The self-test was not run.
    NotRun,
}

/// The latest of each `port::SystemFact` but `WriteProgress`.
pub struct SystemFacts {
    /// The computer, if known.
    pub computer: Option<Computer>,
    /// The disks found.
    pub disks: Vec<Disk>,
    /// Whether there is nothing to write an image with.
    pub no_writer: bool,
    /// What is installed, if known.
    pub installed: Option<Installed>,
    /// The development image, if there is one.
    pub dev_image: Option<DevImage>,
    /// The images still wanted.
    pub images_wanted: Vec<Text>,
    /// What the system raises as a concern.
    pub concerns: Vec<Concern>,
    /// Another disk encryption found, if any.
    pub other_encryption: Option<Text>,
    /// Whether a boot entry exists, if known.
    pub boot_entry: Option<bool>,
}

/// Which fact of `View::facts` changed (`Notice::Facts`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FactsChanged {
    /// The sticks changed.
    Sticks,
    /// The display changed.
    Display,
    /// The cameras changed.
    Cameras,
    /// The time changed.
    Time,
    /// The downloads changed.
    Downloads,
    /// The system facts changed.
    System,
}

/// The clock as a view lends it. The view a frame is drawn with notes each read, so the runtime
/// draws at a new wall second only a screen that shows the time: a clock, a countdown, an
/// elapsed time (05 §2.5). Every other view's reads are not noted.
pub struct ClockLent<'a> {
    clock: Clock,
    read: Option<&'a Cell<bool>>,
}

impl<'a> ClockLent<'a> {
    /// The clock, its reads not noted.
    pub fn new(clock: Clock) -> Self {
        ClockLent { clock, read: None }
    }

    /// The runtime's only: the clock of a frame's view, each read noted in `read`.
    pub fn noted(clock: Clock, read: &'a Cell<bool>) -> Self {
        ClockLent {
            clock,
            read: Some(read),
        }
    }
}

impl From<Clock> for ClockLent<'_> {
    fn from(clock: Clock) -> Self {
        ClockLent::new(clock)
    }
}

impl core::ops::Deref for ClockLent<'_> {
    type Target = Clock;

    fn deref(&self) -> &Clock {
        if let Some(read) = self.read {
            read.set(true);
        }
        &self.clock
    }
}

impl core::ops::DerefMut for ClockLent<'_> {
    fn deref_mut(&mut self) -> &mut Clock {
        if let Some(read) = self.read {
            read.set(true);
        }
        &mut self.clock
    }
}

/// The clock as the runtime reads it.
pub struct Clock {
    /// The monotonic time in milliseconds.
    pub now_ms: u64,
    /// The wall time in seconds since the Unix epoch.
    pub unix_secs: u64,
    /// The offset applied to the wall time, in seconds.
    pub offset_secs: i64,
    /// Whether the wall time was set.
    pub set: bool,
    /// The monotonic time of the last input, in milliseconds.
    pub last_input_ms: u64,
    /// The monotonic time of the key before the one being handled, in milliseconds: every key the
    /// runtime received, whoever took it (0 before a second key).
    pub prev_key_ms: u64,
}

impl Clock {
    /// A reading below this (2020-01-01) is not a time: the Pi has no clock chip and starts at 1970.
    pub const FLOOR: u64 = 1_577_836_800;

    /// Now, in Unix seconds, where the time is known: the reading corrected by the offset a time
    /// set by hand gives it, or, with an offset and no reading, the adapter's ticks counted on from
    /// Set. With no offset, a reading below [`Clock::FLOOR`] is not known.
    pub fn known(&self) -> Option<u64> {
        let raw = if self.unix_secs != 0 {
            self.unix_secs
        } else if self.offset_secs != 0 {
            self.now_ms / 1000
        } else {
            return None;
        };
        if self.offset_secs != 0 {
            let at = i64::try_from(raw)
                .unwrap_or(i64::MAX)
                .saturating_add(self.offset_secs);
            Some(u64::try_from(at).unwrap_or(0))
        } else {
            (raw >= Self::FLOOR).then_some(raw)
        }
    }

    /// Now where the time is known and the person set or kept it this power-on: the one time a
    /// stamp or a code may use.
    pub fn checked(&self) -> Option<u64> {
        if self.set { self.known() } else { None }
    }
}

/// A job that is running.
pub struct Running {
    /// The kind of job.
    pub kind: JobKind,
    /// When it began, in milliseconds.
    pub began_ms: u64,
    /// The steps done.
    pub done: u32,
    /// The steps in all.
    pub of: u32,
}

/// Fixed for one build of the lock scope.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Mode {
    /// The Bitcoin network the build works on.
    pub network: Network,
    /// Whether the app is in Practice.
    pub practice: bool,
    /// Whether the app is online.
    pub online: bool,
    /// What Practice takes (03 §11, A33), as the product that offers it gives it: `None` in
    /// every mode that is not Practice, and the session takes no key in a Practice given none.
    pub samples: Option<&'static PracticeSamples>,
    /// The modes the product offers (06 S9), given by the product with the mode.
    pub offered: Modes,
}

/// The modes a product offers, by `Mode::index` (0 Practice, 1 Mainnet, 2 Testnet, 3 Signet,
/// 4 Regtest), given by the product crate with the mode.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Modes(u8);

impl Modes {
    /// The modes of these indexes; an index above 4 is no mode and is left out.
    #[must_use]
    pub const fn new(indexes: &[u8]) -> Modes {
        let mut bits = 0u8;
        let mut i = 0;
        while i < indexes.len() {
            if indexes[i] <= 4 {
                bits |= 1 << indexes[i];
            }
            i += 1;
        }
        Modes(bits)
    }

    /// Whether the mode of this `Mode::index` is offered.
    #[must_use]
    pub fn has(self, index: u8) -> bool {
        index <= 4 && self.0 & (1 << index) != 0
    }

    /// The mode a network is, when offered: Mainnet, Testnet, Signet or Regtest, never Practice.
    #[must_use]
    pub fn of_network(self, network: Network) -> Option<u8> {
        let index = match network {
            Network::Mainnet => 1,
            Network::Testnet => 2,
            Network::Signet => 3,
            Network::Regtest => 4,
        };
        self.has(index).then_some(index)
    }
}

/// The published samples Practice takes, as data the product gives at the build of the scope:
/// public fingerprints, names and Lightning node ids (`main`'s `Samples::handouts`, `public`
/// and `nodes`).
#[derive(Public, Copy, PartialEq, Eq)]
pub struct PracticeSamples {
    /// What New key hands out.
    pub handouts: &'static [Handout],
    /// Every fingerprint Practice takes: each key's with no passphrase, and with `faraday`.
    pub public: &'static [[u8; 4]],
    /// The Lightning node ids Practice takes, for the mode's network.
    pub nodes: &'static [[u8; 33]],
    /// The PSBTs Check a signer's scanners offer, where the product gives them
    /// (`docs/MODES.md` §5.3).
    pub signer: Option<&'static SignerSamples>,
    /// The text of each sample key as a person types it, for Use a sample on the steps that take a
    /// key (`docs/MODES.md` §6): public data the product gives from its samples; empty where it
    /// has none.
    pub texts: &'static [SampleText],
}

/// The form code of a sample that is an LND cipher seed, which is no form of Add a key.
pub const SAMPLE_AEZEED: u8 = u8::MAX;

/// One sample key's typed text (`docs/MODES.md` §6): what a press of Use a sample puts into the
/// step that takes the key, as if typed.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct SampleText {
    /// The form it is typed on: a code of the forms registry, or [`SAMPLE_AEZEED`].
    pub form: u8,
    /// What is typed, one text per part: the phrase, the shares, the codex32 strings, the Seed XOR
    /// parts' words, the hex master seed, the cipher seed's words.
    pub parts: &'static [&'static str],
    /// The master fingerprint with no passphrase; none for a cipher seed.
    pub plain: Option<[u8; 4]>,
    /// The master fingerprint with the passphrase `faraday`, for a form that takes one.
    pub with_passphrase: Option<[u8; 4]>,
}

impl SampleText {
    /// How many words the first part has: a words sample's count.
    #[must_use]
    pub fn words(&self) -> usize {
        self.parts
            .first()
            .map_or(0, |p| p.split_whitespace().count())
    }

    /// Whether the session holds this key, with the passphrase or without it.
    #[must_use]
    pub fn held(&self, keys: &faraday_keys::Keys) -> bool {
        [self.plain, self.with_passphrase]
            .into_iter()
            .flatten()
            .any(|fp| keys.position_of(fp).is_some())
    }
}

impl PracticeSamples {
    /// The sample out of those `of` takes that a press gives: the first not held from `cursor` on,
    /// wrapping; the one at `cursor` when all are held. With the cursor to leave afterwards. A
    /// lookup against the keys held, never a derivation (MODES §6, Cost).
    #[must_use]
    pub fn next_text(
        &self,
        keys: &faraday_keys::Keys,
        cursor: u8,
        of: impl Fn(&SampleText) -> bool,
    ) -> Option<(&'static SampleText, u8)> {
        let found: Vec<&'static SampleText> = self.texts.iter().filter(|t| of(t)).collect();
        let n = found.len();
        if n == 0 {
            return None;
        }
        let start = usize::from(cursor) % n;
        let at = (0..n)
            .map(|k| (start + k) % n)
            .find(|&i| !found[i].held(keys))
            .unwrap_or(start);
        let next = u8::try_from((at + 1) % n).unwrap_or(0);
        Some((found[at], next))
    }
}

/// Check a signer's sample pairs in Practice (`docs/MODES.md` §5.3): each scanner hands over
/// its side of a pair as Load sample PSBT, and of the pair signed elsewhere as Load sample PSBT,
/// signed elsewhere. Each is a PSBT, in base64 text or binary, as a scan reads one.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct SignerSamples {
    /// Sample Spending's unsigned spend, as Sent.
    pub sent: &'static [u8],
    /// That spend signed by sample key 1, as a clean Returned.
    pub returned: &'static [u8],
    /// `demo-regtest.psbt`, as Sent of the pair signed elsewhere.
    pub elsewhere_sent: &'static [u8],
    /// `signer-random-nonce.psbt`, its Returned: signed by the "abandon … about" key, which
    /// Practice does not load at the start, with a nonce RFC 6979 does not give.
    pub elsewhere_returned: &'static [u8],
}

/// One sample New key hands out: the word it is made of, its word count and its two fingerprints.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Handout {
    /// The handout's name.
    pub name: &'static str,
    /// The number of words.
    pub words: u8,
    /// The key's master fingerprint without a passphrase.
    pub plain: [u8; 4],
    /// The key's master fingerprint with its passphrase.
    pub with_passphrase: [u8; 4],
}

impl Mode {
    /// The mode as a number the settings owner carries: 0 Practice, 1 Mainnet, 2 Testnet,
    /// 3 Signet, 4 Regtest (`main`'s `modes::Mode`, whose Practice is Testnet's public set).
    #[must_use]
    pub fn index(&self) -> u8 {
        if self.practice {
            return 0;
        }
        match self.network {
            Network::Mainnet => 1,
            Network::Testnet => 2,
            Network::Signet => 3,
            Network::Regtest => 4,
        }
    }
}

/// What present has beside `View`. Built only by the runtime.
pub struct Show<'a> {
    strings: &'static Strings,
    memo: &'a Memo,
    note: Option<NoteUp<'a>>,
    refused: Option<(&'a Note, u8, Anchor)>,
}

impl<'a> Show<'a> {
    /// The strings of the product's language.
    pub fn strings(&self) -> &'static Strings {
        self.strings
    }

    /// `medium`'s words, in every form a sentence takes them: the one table.
    pub fn medium(&self, medium: Medium) -> crate::medium::Words<'static> {
        crate::medium::Words::of(self.strings, medium)
    }

    /// The memo the page is drawn from.
    pub fn memo(&self) -> &'a Memo {
        self.memo
    }

    /// The note shown, if any.
    pub fn note(&self) -> Option<NoteUp<'a>> {
        self.note
    }

    /// The last refused press's reason, the layer it was pressed on and what that layer showed
    /// (its step, page or sheet; 04 §12.6.2, V26): kept until the next press, Back, a lock or a
    /// frame where that layer shows something else; the template of that layer draws it at its
    /// foot.
    pub fn refused(&self) -> Option<(&'a Note, u8, Anchor)> {
        self.refused
    }

    /// The runtime's and test support's only (clippy `disallowed-methods`).
    pub fn new(
        strings: &'static Strings,
        memo: &'a Memo,
        note: Option<NoteUp<'a>>,
        refused: Option<(&'a Note, u8, Anchor)>,
    ) -> Self {
        Show {
            strings,
            memo,
            note,
            refused,
        }
    }
}

/// The note on show, with the id its rise and fade are keyed by.
#[derive(Clone, Copy)]
pub struct NoteUp<'a> {
    /// The note being shown.
    pub note: &'a Note,
    /// The note's number.
    pub id: u32,
    /// How long the note stays up, in ms; the runtime fills it.
    pub left_ms: u64,
}

/// Entries keyed by (slot, the value's type, key); interior mutability, the runtime its only
/// owner.
pub struct Memo(RefCell<Store>);

/// One bucket for each (slot, value type, key type), so a key of any type is kept as itself.
type Store = HashMap<(Slot, TypeId, TypeId), Box<dyn Bucket>>;

trait Bucket {
    /// Drops the entries no frame used since the last call, and marks the rest unused.
    fn end_frame(&mut self);
    fn as_any(&mut self) -> &mut dyn Any;
    fn is_empty(&self) -> bool;
}

struct Entries<K, V> {
    map: HashMap<K, (Rc<V>, bool)>,
}

impl<K: Eq + Hash + 'static, V: 'static> Bucket for Entries<K, V> {
    fn end_frame(&mut self) {
        self.map.retain(|_, (_, used)| core::mem::take(used));
    }

    fn as_any(&mut self) -> &mut dyn Any {
        self
    }

    fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

/// "<feature>.<what>", a constant of the feature's crate.
#[derive(Public, Copy, PartialEq, Eq, Hash)]
pub struct Slot(pub &'static str);

impl Memo {
    /// The runtime's only: the one store, empty. No `Default`, which would make one anywhere.
    #[expect(
        clippy::new_without_default,
        reason = "only the runtime makes the memo (01 R1)"
    )]
    pub fn new() -> Memo {
        Memo(RefCell::new(HashMap::new()))
    }

    /// The runtime's only, at a frame's end: every entry that frame did not use is dropped.
    pub fn end_frame(&self) {
        let mut store = self.0.borrow_mut();
        for bucket in store.values_mut() {
            bucket.end_frame();
        }
        store.retain(|_, bucket| !bucket.is_empty());
    }

    /// The runtime's only, at every lock and every end: every entry dropped.
    pub fn clear(&self) {
        self.0.borrow_mut().clear();
    }

    /// The value kept for (`slot`, `V`, `key`), or `fill(input)` kept and returned. `fill` is a
    /// function, not a closure: it sees only what `input` gives it.
    #[cfg(not(debug_assertions))]
    pub fn get<K, I, V>(&self, slot: Slot, key: K, input: I, fill: fn(I) -> V) -> Rc<V>
    where
        K: Public + Eq + Hash,
        I: Public,
        V: Public + 'static,
    {
        if let Some(kept) = self.hit::<K, V>(slot, &key) {
            return kept;
        }
        self.keep(slot, key, fill(input))
    }

    /// In debug builds `get` fills again on every call and asserts the value equals the kept one.
    #[cfg(debug_assertions)]
    pub fn get<K, I, V>(&self, slot: Slot, key: K, input: I, fill: fn(I) -> V) -> Rc<V>
    where
        K: Public + Eq + Hash,
        I: Public,
        V: Public + PartialEq + 'static,
    {
        match self.hit::<K, V>(slot, &key) {
            Some(kept) => {
                assert!(
                    *kept == fill(input),
                    "memo entry {slot:?} is not what its input fills"
                );
                kept
            }
            None => self.keep(slot, key, fill(input)),
        }
    }

    /// The kept value, marked used.
    fn hit<K: Eq + Hash + 'static, V: 'static>(&self, slot: Slot, key: &K) -> Option<Rc<V>> {
        let mut store = self.0.borrow_mut();
        let bucket = store.get_mut(&(slot, TypeId::of::<V>(), TypeId::of::<K>()))?;
        let entries = bucket.as_any().downcast_mut::<Entries<K, V>>()?;
        let (value, used) = entries.map.get_mut(key)?;
        *used = true;
        Some(Rc::clone(value))
    }

    fn keep<K: Eq + Hash + 'static, V: 'static>(&self, slot: Slot, key: K, value: V) -> Rc<V> {
        let value = Rc::new(value);
        let mut store = self.0.borrow_mut();
        let bucket = store
            .entry((slot, TypeId::of::<V>(), TypeId::of::<K>()))
            .or_insert_with(|| {
                Box::new(Entries::<K, V> {
                    map: HashMap::new(),
                })
            });
        if let Some(entries) = bucket.as_any().downcast_mut::<Entries<K, V>>() {
            entries.map.insert(key, (Rc::clone(&value), true));
        }
        value
    }
}

/// How many times an owner or a feature has changed what it holds.
#[derive(Public, Copy, PartialEq, Eq, Hash)]
pub struct Edits(u64);

impl Edits {
    /// The count of a part that has changed nothing: what the empty readers answer (05 R26).
    pub const NONE: Edits = Edits(0);

    /// The count after one more change; only an owner calls it.
    #[must_use]
    pub fn after(self) -> Edits {
        Edits(self.0.wrapping_add(1))
    }
}

/// A costly value kept on a state by the inputs it came from. Public, so a state field of it is
/// marked `#[lock(public)]`. The session's edits are part of the key a feature puts (an
/// `Edits` count moves when the session changes), so a value worked out before an edit is not
/// read after it; a lock puts the state back to empty.
#[derive(Public)]
pub struct Derived<K: Public + Eq, V: Public> {
    key: Option<K>,
    value: Option<V>,
}

impl<K: Public + Eq, V: Public> Default for Derived<K, V> {
    fn default() -> Self {
        Derived {
            key: None,
            value: None,
        }
    }
}

impl<K: Public + Eq, V: Public> Derived<K, V> {
    /// Present reads; `None` when missing or stale.
    pub fn get(&self, key: &K) -> Option<&V> {
        if self.key.as_ref() == Some(key) {
            self.value.as_ref()
        } else {
            None
        }
    }

    /// Update: worked out with `cx`'s `Compute`, or a job's answer. Replaces what was kept.
    pub fn put(&mut self, key: K, value: V) {
        self.key = Some(key);
        self.value = Some(value);
    }
}

impl<K: Public + Eq, V: Public> crate::lock::AtLock for Derived<K, V> {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> crate::lock::Holds {
        crate::lock::Holds::NONE
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        *self = Derived::default();
    }
}

#[cfg(test)]
mod derived_tests {
    use super::{Derived, Edits};
    use crate::lock::AtLock;

    /// Invariant: A value kept under a key is read back under that key and under no other; a key whose edits count has moved reads nothing.
    /// Regression: `get` ignored the key and answered the value worked out for inputs since changed.
    /// Owner: app
    #[test]
    fn a_value_is_read_back_only_under_its_key() {
        let mut d: Derived<(u8, Edits), u32> = Derived::default();
        assert!(d.get(&(1, Edits::NONE)).is_none());
        d.put((1, Edits::NONE), 7);
        assert_eq!(d.get(&(1, Edits::NONE)), Some(&7));
        assert!(d.get(&(2, Edits::NONE)).is_none());
        assert!(d.get(&(1, Edits::NONE.after())).is_none());
        d.put((2, Edits::NONE), 9);
        assert!(d.get(&(1, Edits::NONE)).is_none());
        assert_eq!(d.get(&(2, Edits::NONE)), Some(&9));
    }

    /// Invariant: After a lock a derived value is gone, whatever key asks.
    /// Regression: The kept value survived `at_lock`.
    /// Owner: app
    #[test]
    fn nothing_is_read_after_a_lock() {
        let mut d: Derived<u8, u32> = Derived::default();
        d.put(1, 7);
        d.at_lock();
        assert!(d.get(&1).is_none());
    }
}
