//! What a lock wipes, and what one build of the scope leaves the next (03 §2.3; 05 §7.3).

use faraday_port::bytes::Bytes;
use faraday_port::storage::{Carry, Files};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::message::Public;
use crate::shared::{Backups, HeldFiles};

pub use faraday_kernel_derive::{AtLock, CarryValue};

/// What a state does at a lock.
pub trait AtLock {
    /// What this state holds now; read by the runtime for the clean marker (`Order::Clean`),
    /// handing a stick out, the idle lock and the Lock sheet.
    fn holds(&self) -> Holds;
    /// Take every secret on show off the screen, keeping what was typed: at Lock pressed (even
    /// while a seal waits), at the idle warning, and at every step change of a flow (§9).
    fn hide(&mut self);
    /// Wipe what a lock wipes. Called after the seal and the carry, before the scope's states
    /// are dropped (05 §7.2).
    fn at_lock(&mut self);
    /// A stick arrived: every passphrase field this state holds empties (`docs/KEYS.md` §2). The
    /// runtime calls it on every top state before the notice; `#[derive(AtLock)]` reaches every
    /// marked child, and a hand-written impl that holds a child forwards it. Only the pass
    /// field's own state acts on it. Required, as `hide` is: an impl with no pass field says so
    /// in one line, and one that forgets it does not build.
    fn stick_arrived(&mut self);
    /// Add the names of the files this state holds for something under way (a file in a backup).
    /// Only reads and keeps no copy of a name past the call; apart from `at_lock`, which it
    /// leaves as it is. Holds no file by default.
    fn held_files(&self, _into: &mut HeldFiles) {}
    /// Say what this state knows of the backups under way (a copy checked, a wallet
    /// left part way). Only reads, and public values only. Says nothing by default.
    fn backups(&self, _into: &mut Backups) {}
    /// What a change of mode the person chose loses that a plain lock and an empty session's move
    /// carry (a backup under way): that change's Lock sheet names it, and no other sheet does
    /// (03 §7.4). None by default.
    fn lost_by_move(&self) -> Losses {
        Losses::NONE
    }
}

/// What a state holds that a lock would lose.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Holds {
    /// A key store or an open vault holds material.
    pub kept: bool,
    /// A secret on its way: typed, rolled, scanned, shown.
    pub typed: bool,
    /// Something a lock loses that is not secret.
    pub session: bool,
    /// A lock would lose these; the Lock sheet names each and asks first.
    pub asks_first: Losses,
    /// A lock the idle timer starts would lose this for good, so the idle lock holds off while
    /// it is set (a person's own Lock still asks first). Merged by or.
    pub holds_idle_off: bool,
}

impl Holds {
    /// Holds nothing.
    pub const NONE: Holds = Holds {
        kept: false,
        typed: false,
        session: false,
        asks_first: Losses::NONE,
        holds_idle_off: false,
    };

    /// A secret on its way where `held`, nothing else.
    #[must_use]
    pub fn secret(held: bool) -> Holds {
        Holds {
            typed: held,
            ..Holds::NONE
        }
    }

    /// What two states hold together: each flag set where either sets it, every loss named once.
    #[must_use]
    pub fn merge(self, other: Holds) -> Holds {
        Holds {
            kept: self.kept || other.kept,
            typed: self.typed || other.typed,
            session: self.session || other.session,
            asks_first: self.asks_first.merge(other.asks_first),
            holds_idle_off: self.holds_idle_off || other.holds_idle_off,
        }
    }

    /// Whether a lock would wipe or lose anything (`main`'s `holds().any()`).
    #[must_use]
    pub fn any(self) -> bool {
        self.kept || self.typed || self.session || !self.asks_first.is_empty()
    }
}

/// What a lock would lose, for the Lock sheet and a flow's Cancel dialog: a name
/// ("<feature>.<what>") and the words for it, which the feature gives when it declares the loss
/// (03 §2.3). Two losses are the same where their names are.
#[derive(Clone, Copy)]
pub struct Loss {
    name: &'static str,
    words: fn(&Strings) -> &'static str,
    sealed_keeps: bool,
}

impl Loss {
    /// A loss named `name`, whose words on the lock screen come from `words`.
    #[must_use]
    pub const fn new(name: &'static str, words: fn(&Strings) -> &'static str) -> Loss {
        Loss {
            name,
            words,
            sealed_keeps: false,
        }
    }

    /// This loss, which a sealing Lock keeps (a vault's changes): its feature declares it so, and
    /// the Lock sheet leaves it to the lines that name what a Lock loses (05 §1.1).
    #[must_use]
    pub const fn kept_by_seal(mut self) -> Loss {
        self.sealed_keeps = true;
        self
    }

    /// Whether a sealing Lock keeps what is lost.
    #[must_use]
    pub fn sealed_keeps(self) -> bool {
        self.sealed_keeps
    }

    /// The loss's name.
    #[must_use]
    pub fn name(self) -> &'static str {
        self.name
    }

    /// What is lost, as a noun phrase the dialogs and the sheet put into their own sentence.
    #[must_use]
    pub fn words(self, strings: &Strings) -> &'static str {
        (self.words)(strings)
    }
}

impl PartialEq for Loss {
    fn eq(&self, other: &Loss) -> bool {
        self.name == other.name
    }
}

impl Eq for Loss {}

impl core::fmt::Debug for Loss {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Loss({})", self.name)
    }
}

/// The most distinct losses one scope holds at once (each feature declares a few).
pub const MOST_LOSSES: usize = 8;

/// Every loss a lock would cost, each once, in the order they were named.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Losses {
    /// Filled from the first slot without gaps: nothing follows an empty one.
    all: [Option<Loss>; MOST_LOSSES],
}

impl Losses {
    /// The set with no loss.
    pub const NONE: Losses = Losses {
        all: [None; MOST_LOSSES],
    };

    /// This one loss.
    #[must_use]
    pub const fn one(loss: Loss) -> Losses {
        let mut all = [None; MOST_LOSSES];
        all[0] = Some(loss);
        Losses { all }
    }

    /// This loss where `held`, else none.
    #[must_use]
    pub fn when(held: bool, loss: Loss) -> Losses {
        if held {
            Losses::one(loss)
        } else {
            Losses::NONE
        }
    }

    /// These and those, each once. Every frame merges the losses of every state, and nearly all of
    /// them name none, so an empty set on either side costs one look.
    #[must_use]
    pub fn merge(self, other: Losses) -> Losses {
        if other.is_empty() {
            return self;
        }
        if self.is_empty() {
            return other;
        }
        let mut out = self;
        for loss in other.iter() {
            if out.iter().any(|l| l == loss) {
                continue;
            }
            let slot = out.all.iter_mut().find(|s| s.is_none());
            debug_assert!(slot.is_some(), "more than MOST_LOSSES distinct losses");
            if let Some(slot) = slot {
                *slot = Some(loss);
            }
        }
        out
    }

    /// Whether no loss is held.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.all[0].is_none()
    }

    /// Whether a loss is held that `carried` does not name: one its asker does not carry across
    /// a move (03 §7.4).
    #[must_use]
    pub fn beyond(&self, carried: &Losses) -> bool {
        self.iter().any(|loss| !carried.iter().any(|c| c == loss))
    }

    /// Iterates the losses in the order they were added.
    pub fn iter(&self) -> impl Iterator<Item = Loss> + '_ {
        self.all.iter().map_while(|slot| *slot)
    }
}

/// What one build of the scope leaves the next, by name (05 §7.3): `Public` entries alone. The
/// files a lock carries are not in it: they are [`CarriedFiles`], which the runtime holds beside it
/// and hands to the session owner alone, so no other feature can put or take a file.
pub struct Carried {
    entries: Vec<Entry>,
    /// The lock being carried is the idle timer's: no one pressed it.
    idle: bool,
}

/// The Inbox's and Outbox's files a lock carries (05 §7.3, R21). The runtime makes the one that is
/// kept and hands it only to the session owner (`session::FilesOwner`); a feature is never given
/// it, and one it makes for itself goes nowhere.
pub struct CarriedFiles {
    inbox: Files,
    outbox: Files,
    only_copy: bool,
}

impl CarriedFiles {
    /// No file carried.
    #[must_use]
    pub fn empty() -> CarriedFiles {
        CarriedFiles {
            inbox: Vec::new(),
            outbox: Vec::new(),
            only_copy: false,
        }
    }

    /// A held file, its bytes moved, never copied.
    pub fn put_file(&mut self, to: FileBox, name: Text, bytes: Bytes) {
        match to {
            FileBox::Inbox => self.inbox.push((name, bytes)),
            FileBox::Outbox => self.outbox.push((name, bytes)),
        }
    }

    /// Takes the files of one box out of the carry.
    pub fn take_files(&mut self, from: FileBox) -> Files {
        match from {
            FileBox::Inbox => core::mem::take(&mut self.inbox),
            FileBox::Outbox => core::mem::take(&mut self.outbox),
        }
    }

    /// Something carried has no other copy (05 §7.6).
    pub fn mark_only_copy(&mut self) {
        self.only_copy = true;
    }

    /// The runtime's: whether something carried has no other copy.
    #[must_use]
    pub fn only_copy(&self) -> bool {
        self.only_copy
    }
}

/// The runtime's own entry (05 §7.4): this lock was an empty session's move.
pub const MOVED: CarryName = CarryName::new("runtime.moved", false);

/// The settings owner's entry of the mode asked for, which a chosen change is for (05 §7.4).
pub const MODE_ASKED: CarryName = CarryName::new("settings.mode", false);

/// The devices feature's entry of the inputs' counts: what a device did at the door is known
/// whatever the mode, as `main` keeps it beside its boxes and not in them (05 §7.4).
pub const INPUT_COUNTS: CarryName = CarryName::new("devices.input-counts", false);

/// All that a change of mode the person chose carries (`docs/MODES.md` §2, item 6): no other
/// entry and no file. The names stand here, and not in their features, so that nothing is let
/// through by the feature it belongs to.
const KEPT_BY_A_CHANGE: [CarryName; 2] = [MODE_ASKED, INPUT_COUNTS];

/// What the runtime's moved entry holds: nothing but that it is there.
#[derive(Public, CarryValue, Copy, PartialEq, Eq)]
pub struct Moved;

/// One named entry: the encoding of a `Public` value, with the flags of its name.
struct Entry {
    name: Text,
    first: bool,
    bytes: Bytes,
}

/// "<feature>.<entry>", a constant of the feature's crate. Compared by `name` alone.
#[derive(Public, Copy)]
pub struct CarryName {
    name: &'static str,
    first: bool,
}

impl CarryName {
    /// A feature's crate declares each of its names as a `const` (09 §4.1).
    pub const fn new(name: &'static str, first: bool) -> Self {
        CarryName { name, first }
    }
}

impl PartialEq for CarryName {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

/// A carried value: Public, so no secret crosses a lock in an entry. Written by its derive (05 R28);
/// by hand only where a record that does not read whole must still give what it can.
pub trait CarryValue: Public + Sized {
    /// The value as bytes.
    fn encode(&self) -> Bytes;
    /// The value from bytes, or none if they are not its.
    fn decode(bytes: &[u8]) -> Option<Self>;
}

/// Where a held file lives.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileBox {
    /// The folder of files the person brought in.
    Inbox,
    /// The folder of files the app made for the person to take out.
    Outbox,
}

/// What goes through a lock, and the files in it.
impl Carried {
    /// What the first build of a process starts from: nothing carried (05 §7.5).
    pub fn empty() -> Carried {
        Carried {
            entries: Vec::new(),
            idle: false,
        }
    }

    /// An entry under `name`; one already under that name is replaced.
    pub fn put<V: CarryValue>(&mut self, name: CarryName, value: &V) {
        let bytes = value.encode();
        self.entries
            .retain(|entry| entry.name.as_str() != name.name);
        self.entries.push(Entry {
            name: Text::of(name.name),
            first: name.first,
            bytes,
        });
    }

    /// Once; then `None`. An entry that cannot be read is gone all the same (05 R22).
    pub fn take<V: CarryValue>(&mut self, name: CarryName) -> Option<V> {
        let at = self
            .entries
            .iter()
            .position(|entry| entry.name.as_str() == name.name)?;
        let entry = self.entries.remove(at);
        V::decode(entry.bytes.expose())
    }

    /// The runtime's: what the carry and its files map onto (05 §7.3). Each entry is a file of
    /// `kept` named by its name, the entries marked `first` before the rest; `only_copy` is not in
    /// it.
    pub fn into_carry(mut self, mut files: CarriedFiles) -> Carry {
        let mut kept: Files = Vec::with_capacity(self.entries.len());
        let entries = core::mem::take(&mut self.entries);
        let (first, rest): (Vec<Entry>, Vec<Entry>) =
            entries.into_iter().partition(|entry| entry.first);
        for entry in first.into_iter().chain(rest) {
            kept.push((entry.name, entry.bytes));
        }
        Carry {
            inbox: core::mem::take(&mut files.inbox),
            outbox: core::mem::take(&mut files.outbox),
            kept,
        }
    }

    /// The runtime's: a carry read back, each file of `kept` an entry by its name, and its files.
    /// `only_copy` is the runtime's to say, which it held aside (05 §7.3).
    pub fn from_carry(carry: Carry, only_copy: bool) -> (Carried, CarriedFiles) {
        let Carry {
            inbox,
            outbox,
            kept,
        } = carry;
        let carried = Carried {
            entries: kept
                .into_iter()
                .map(|(name, bytes)| Entry {
                    name,
                    first: false,
                    bytes,
                })
                .collect(),
            idle: false,
        };
        (
            carried,
            CarriedFiles {
                inbox,
                outbox,
                only_copy,
            },
        )
    }

    /// The runtime's: a copy of the entries alone. Entries are `Public` values, so the
    /// copy holds nothing secret; the runtime reads the mode asked for from it.
    pub fn entries_only(&self) -> Carried {
        Carried {
            entries: self
                .entries
                .iter()
                .map(|entry| Entry {
                    name: Text::of(entry.name.as_str()),
                    first: entry.first,
                    bytes: Bytes::new(entry.bytes.expose().clone()),
                })
                .collect(),
            idle: false,
        }
    }

    /// The runtime's: this lock is the idle timer's. A press a person made to wait through a lock
    /// is given up by it, since no one is there to see it written.
    pub fn mark_idle(&mut self) {
        self.idle = true;
    }

    /// Whether the lock being carried is the idle timer's (`Lock::idle`).
    #[must_use]
    pub fn idle(&self) -> bool {
        self.idle
    }

    /// The runtime's: a change of mode the person chose carries [`KEPT_BY_A_CHANGE`] and nothing
    /// else (05 §7.3). The files, which are not in it, the runtime drops beside this.
    pub fn keep_for_a_change(&mut self) {
        self.entries.retain(|entry| {
            KEPT_BY_A_CHANGE
                .iter()
                .any(|kept| entry.name.as_str() == kept.name)
        });
    }
}

// What a field of a struct state may be, so that `#[derive(AtLock)]` marks it (03 §2.3, rule A11).

/// `AtLock` for a value that holds nothing a lock counts and that a lock puts back to its default.
macro_rules! resets {
    ($($t:ty),* $(,)?) => {
        $(
            impl AtLock for $t {
                // No passphrase field.
                fn stick_arrived(&mut self) {}

                fn holds(&self) -> Holds {
                    Holds::NONE
                }

                fn hide(&mut self) {}

                fn at_lock(&mut self) {
                    *self = <$t>::default();
                }
            }
        )*
    };
}

resets!(
    bool, char, u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize, Text
);

/// `AtLock` for a type of a feature's own that holds no secret: a lock counts nothing for it and
/// does nothing to it. It is for a value an `Option` or a `Vec` holds (they drop it at a lock) or
/// one that needs no reset; never for a type that holds a secret.
#[macro_export]
macro_rules! plain_at_lock {
    ($($t:ty),* $(,)?) => {
        $(
            impl $crate::AtLock for $t {
                fn holds(&self) -> $crate::Holds {
                    $crate::Holds::NONE
                }

                fn hide(&mut self) {}

                // No passphrase field.
                fn stick_arrived(&mut self) {}

                fn at_lock(&mut self) {}
            }
        )*
    };
}

plain_at_lock!(faraday_port::storage::StickMake);

/// `AtLock` for a type of a feature's own that holds no secret and that a lock puts back to one
/// value: a lock counts nothing for it and sets it to `$v` (a sheet shut, a stream off, a list of
/// public rows emptied). Never for a type that holds a secret.
#[macro_export]
macro_rules! reset_at_lock {
    ($($t:ty => $v:expr),* $(,)?) => {
        $(
            impl $crate::AtLock for $t {
                fn holds(&self) -> $crate::Holds {
                    $crate::Holds::NONE
                }

                fn hide(&mut self) {}

                // No passphrase field.
                fn stick_arrived(&mut self) {}

                fn at_lock(&mut self) {
                    *self = $v;
                }
            }
        )*
    };
}

/// Held bytes are a secret on their way while any are in; a lock wipes and empties them.
impl AtLock for Bytes {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            typed: !self.expose().is_empty(),
            ..Holds::NONE
        }
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        faraday_crypto::Zeroize::zeroize(self);
    }
}

/// A typed line is a secret on its way while it is not empty; a lock wipes it.
impl AtLock for faraday_text::secret::SecretText {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            typed: !self.is_empty(),
            ..Holds::NONE
        }
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        self.clear();
    }
}

/// What the value inside holds, whole and unchanged: a state boxed to keep a large one off the
/// stack behaves at a lock exactly as it did unboxed.
impl<T: AtLock + ?Sized> AtLock for Box<T> {
    fn holds(&self) -> Holds {
        (**self).holds()
    }

    fn hide(&mut self) {
        (**self).hide();
    }

    fn at_lock(&mut self) {
        (**self).at_lock();
    }

    fn stick_arrived(&mut self) {
        (**self).stick_arrived();
    }

    fn held_files(&self, into: &mut HeldFiles) {
        (**self).held_files(into);
    }

    fn backups(&self, into: &mut Backups) {
        (**self).backups(into);
    }

    fn lost_by_move(&self) -> Losses {
        (**self).lost_by_move()
    }
}

/// What the value inside holds; a lock wipes it and puts `None`.
impl<T: AtLock> AtLock for Option<T> {
    fn holds(&self) -> Holds {
        self.as_ref().map_or(Holds::NONE, AtLock::holds)
    }

    fn hide(&mut self) {
        if let Some(v) = self {
            v.hide();
        }
    }

    fn at_lock(&mut self) {
        if let Some(v) = self {
            v.at_lock();
        }
        *self = None;
    }

    fn stick_arrived(&mut self) {
        if let Some(v) = self {
            v.stick_arrived();
        }
    }

    fn held_files(&self, into: &mut HeldFiles) {
        if let Some(v) = self {
            v.held_files(into);
        }
    }

    fn backups(&self, into: &mut Backups) {
        if let Some(v) = self {
            v.backups(into);
        }
    }

    fn lost_by_move(&self) -> Losses {
        self.as_ref().map_or(Losses::NONE, AtLock::lost_by_move)
    }
}

/// What the items hold together; a lock wipes each and empties the list (its room stays).
impl<T: AtLock> AtLock for Vec<T> {
    fn holds(&self) -> Holds {
        self.iter().fold(Holds::NONE, |h, v| h.merge(v.holds()))
    }

    fn hide(&mut self) {
        self.iter_mut().for_each(AtLock::hide);
    }

    fn at_lock(&mut self) {
        self.iter_mut().for_each(AtLock::at_lock);
        self.clear();
    }

    fn stick_arrived(&mut self) {
        self.iter_mut().for_each(AtLock::stick_arrived);
    }

    fn held_files(&self, into: &mut HeldFiles) {
        self.iter().for_each(|v| v.held_files(into));
    }

    fn backups(&self, into: &mut Backups) {
        self.iter().for_each(|v| v.backups(into));
    }

    fn lost_by_move(&self) -> Losses {
        self.iter()
            .fold(Losses::NONE, |l, v| l.merge(v.lost_by_move()))
    }
}

/// What the items hold together; a lock wipes each.
impl<T: AtLock, const N: usize> AtLock for [T; N] {
    fn holds(&self) -> Holds {
        self.iter().fold(Holds::NONE, |h, v| h.merge(v.holds()))
    }

    fn hide(&mut self) {
        self.iter_mut().for_each(AtLock::hide);
    }

    fn at_lock(&mut self) {
        self.iter_mut().for_each(AtLock::at_lock);
    }

    fn stick_arrived(&mut self) {
        self.iter_mut().for_each(AtLock::stick_arrived);
    }

    fn held_files(&self, into: &mut HeldFiles) {
        self.iter().for_each(|v| v.held_files(into));
    }

    fn backups(&self, into: &mut Backups) {
        self.iter().for_each(|v| v.backups(into));
    }

    fn lost_by_move(&self) -> Losses {
        self.iter()
            .fold(Losses::NONE, |l, v| l.merge(v.lost_by_move()))
    }
}

macro_rules! at_lock_tuples {
    ($(($($t:ident $i:tt),+))*) => {
        $(
            impl<$($t: AtLock),+> AtLock for ($($t,)+) {
                fn holds(&self) -> Holds {
                    Holds::NONE$(.merge(self.$i.holds()))+
                }

                fn hide(&mut self) {
                    $(self.$i.hide();)+
                }

                fn at_lock(&mut self) {
                    $(self.$i.at_lock();)+
                }

                fn stick_arrived(&mut self) {
                    $(self.$i.stick_arrived();)+
                }

                fn held_files(&self, into: &mut HeldFiles) {
                    $(self.$i.held_files(into);)+
                }

                fn backups(&self, into: &mut Backups) {
                    $(self.$i.backups(into);)+
                }

                fn lost_by_move(&self) -> Losses {
                    Losses::NONE$(.merge(self.$i.lost_by_move()))+
                }
            }
        )*
    };
}

at_lock_tuples! {
    (A 0, B 1)
    (A 0, B 1, C 2)
}

/// A value a lock loses and that is no secret, such as the mark of a read or a write under way:
/// it is "something a lock loses" (`Holds::session`) for as long as it exists. The `Option` that
/// holds it drops it at a lock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Underway;

impl AtLock for Underway {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            session: true,
            ..Holds::NONE
        }
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {}
}

/// A value of a type that carries its own wiping (a library's collection of secrets, a dice
/// entry), with the lock rule beside it: what it counts as held and how a lock empties it. It
/// reads and writes through `Deref` as the value does.
pub struct Wiped<T> {
    value: T,
    held: fn(&T) -> Holds,
    wipe: fn(&mut T),
    /// Made by `dropped`: it holds nothing from its wipe until it is written to again.
    by_drop: bool,
    /// A lock has wiped it and nothing has written to it since.
    spent: bool,
}

impl<T> Wiped<T> {
    /// A value that counts as `held` says and that `wipe` empties. The caller states both and
    /// nothing checks them: a `held` that says nothing, or a `wipe` that leaves the value
    /// standing, leaves a secret behind a lock, so each must match what the type holds.
    pub fn new(value: T, held: fn(&T) -> Holds, wipe: fn(&mut T)) -> Self {
        Wiped {
            value,
            held,
            wipe,
            by_drop: false,
            spent: false,
        }
    }

    /// The value, out of its wrapper.
    pub fn into_inner(self) -> T {
        self.value
    }
}

impl<T: faraday_crypto::Zeroize + faraday_crypto::ZeroizeOnDrop> Wiped<T> {
    /// A secret that wipes itself, held from the time it is made until a lock wipes it; it holds
    /// nothing after that, alone in a struct as in an `Option` or a `Vec`, until it is written to
    /// again (through `DerefMut`).
    pub fn dropped(value: T) -> Self {
        Wiped {
            value,
            held: |_| Holds::secret(true),
            wipe: faraday_crypto::Zeroize::zeroize,
            by_drop: true,
            spent: false,
        }
    }
}

impl<T> core::ops::Deref for Wiped<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T> core::ops::DerefMut for Wiped<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.spent = false;
        &mut self.value
    }
}

impl<T> AtLock for Wiped<T> {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        if self.by_drop && self.spent {
            return Holds::NONE;
        }
        (self.held)(&self.value)
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        (self.wipe)(&mut self.value);
        self.spent = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: A scope holding as many distinct losses as a scope may declare names every one of them; none is dropped.
    /// Regression: `merge` dropped a loss past the cap without saying so, so a Lock or Cancel dialog left a loss unnamed while still asking.
    /// Owner: app
    #[test]
    fn a_scope_holding_the_most_losses_names_each() {
        const NAMES: [&str; MOST_LOSSES] = ["a", "b", "c", "d", "e", "f", "g", "h"];
        let all = NAMES.iter().fold(Losses::NONE, |all, name| {
            all.merge(Losses::one(Loss::new(name, |s| s.flow_loss_spend)))
        });
        assert_eq!(all.iter().map(Loss::name).collect::<Vec<_>>(), NAMES);
        let again = all.merge(all);
        assert_eq!(again, all, "a loss named twice is named once");
    }

    /// Invariant: Losses merged with a state after them that names none are the same losses in the same order.
    /// Regression: `merge`'s way out for an empty set gave back the empty side, so the Lock sheet asked about nothing.
    /// Owner: app
    #[test]
    fn a_state_that_loses_nothing_leaves_the_losses_as_they_were() {
        let loss = |name| Losses::one(Loss::new(name, |s| s.flow_loss_spend));
        let both = loss("b").merge(loss("a"));
        let merged = both.merge(Losses::NONE);
        assert_eq!(
            merged.iter().map(Loss::name).collect::<Vec<_>>(),
            ["b", "a"]
        );
    }
}
