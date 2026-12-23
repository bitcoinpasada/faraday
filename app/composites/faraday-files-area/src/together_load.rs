//! The load of a seed that several Inbox files make only together, from the Found panel's row
//! (`main`'s Inbox panel Load): a words file with the passphrase file kept beside it (named
//! `passphrase-<fingerprint>.txt` for the fingerprint the two make, `main`'s rule, which the
//! session owner checked when it listed them), or the SLIP-39 shares or codex32 strings of one
//! split seed. Each file is read back by its handle, one after the other, its text held as a
//! wiping text until the last read is in; then the session is asked for one `AddKey`: the words
//! with the passphrase, or the shares. Nothing of a file is kept past that ask, and nothing is
//! kept of a load a lock, a read refused or a second load ends.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::shared::session::{
    AddKey, FileKind, FoundSeed, KeyInput, ReadFile, passphrase_file,
};
use faraday_kernel::{AtLock, Effects, FileId, KeyId, Public, Ticket, View, Waiting};
use faraday_port::bytes::Bytes;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::update::Refusal;
use crate::{Msg, Out};

/// What one file of the seed holds, as its kind in the Inbox says.
#[derive(Public, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    /// The words file of a pair.
    Words,
    /// The passphrase file kept beside it.
    Passphrase,
    /// One SLIP-39 share or codex32 string of a split seed.
    Share,
    /// A key line: an extended private key, or a master seed in hex (KEY-FORMS §6.3).
    Line,
}

/// The files of one way to a seed, each with what it holds.
pub(crate) type Way = Vec<(FileId, Part)>;

/// The seed of several files the Found panel lists with the fingerprint `of`, by its name, and the
/// ways to it: `None` where there is none, or it is loaded already. By its fingerprint and never by
/// a file: one words file with two passphrase files is in two seeds. Compares only.
pub(crate) fn seed_of(view: &View<'_>, of: Fingerprint) -> Option<(Text, Vec<Way>)> {
    let found = view.session.found();
    let seed = found
        .seeds
        .iter()
        .find(|s| s.fingerprint == of && s.files().count() > 1 && !s.loaded)?;
    let ways = opened_ways(view, seed);
    (!ways.is_empty()).then(|| (seed.label.clone(), ways))
}

/// The ways to a seed the person opened from its row: [`ways_of`], or, for one held only as key
/// lines, each of those, which load when the person opens them (KEY-FORMS §6.3). Compares only.
pub(crate) fn opened_ways(view: &View<'_>, seed: &FoundSeed) -> Vec<Way> {
    let ways = ways_of(view, seed);
    if !ways.is_empty() {
        return ways;
    }
    let line = |id: &FileId| {
        let mut inbox = view.session.inbox().iter();
        inbox.any(|f| f.id == *id && f.kind == FileKind::KeyLine)
    };
    seed.files()
        .filter(line)
        .map(|id| vec![(id, Part::Line)])
        .collect()
}

/// The ways to a seed the session lists, in its order, each loaded by itself: those of shares
/// first, then its words files. Compares only.
pub(crate) fn ways_of(view: &View<'_>, seed: &FoundSeed) -> Vec<Way> {
    let mut ways: Vec<Way> = seed
        .sets
        .iter()
        .filter_map(|set| parts_of(view, set))
        .collect();
    ways.sort_by_key(|way| way.iter().any(|(_, part)| *part != Part::Share));
    ways
}

/// What the files of one way to a seed are read as: the shares of a split seed; else its words
/// file, with the passphrase file paired with it (named `passphrase-<fingerprint>.txt`, as the session owner paired them, whatever its text
/// reads as); none for a key line, which loads only when the person opens one
/// (KEY-FORMS §6.3). Compares only.
fn parts_of(view: &View<'_>, files: &[FileId]) -> Option<Way> {
    let inbox = view.session.inbox();
    let held: Vec<(FileId, FileKind, bool)> = files
        .iter()
        .map(|id| {
            let f = inbox.iter().find(|f| f.id == *id)?;
            let name = f.name.as_str();
            let pass = passphrase_file(name).is_some();
            Some((*id, f.kind, pass))
        })
        .collect::<Option<_>>()?;
    let shares: Vec<(FileId, Part)> = held
        .iter()
        .filter(|(_, k, _)| *k == FileKind::SeedPart)
        .map(|(id, ..)| (*id, Part::Share))
        .collect();
    if !shares.is_empty() {
        return Some(shares);
    }
    let words = held
        .iter()
        .find(|(_, k, pass)| *k == FileKind::Words && !pass)?
        .0;
    let mut parts = vec![(words, Part::Words)];
    if let Some((pass, ..)) = held.iter().find(|(id, _, pass)| *pass && *id != words) {
        parts.push((*pass, Part::Passphrase));
    }
    Some(parts)
}

/// The passphrase a file holds: its text without the one line end an editor adds (as the session
/// owner read it to pair the files).
pub(crate) fn passphrase_of(text: &str) -> SecretText {
    let line = text
        .strip_suffix('\n')
        .map(|t| t.strip_suffix('\r').unwrap_or(t))
        .unwrap_or(text);
    SecretText::of(line)
}

/// One share as the session parses it: a codex32 string as written (BIP 93 refuses mixed case),
/// a SLIP-39 share's words in lower case, as the panel read them.
pub(crate) fn share_of(text: &str) -> SecretText {
    let t = text.trim();
    let codex = t.get(..3).is_some_and(|p| p.eq_ignore_ascii_case("ms1"));
    let mut share = SecretText::new();
    for c in t.chars() {
        if codex {
            share.push(c);
        } else {
            for l in c.to_lowercase() {
                share.push(l);
            }
        }
    }
    share
}

/// What one file of a seed holds, as the session reads it: the words without notes or places, the
/// passphrase without its one line end, a share as [`share_of`] has it. The bytes wipe as they drop.
pub(crate) fn held(part: Part, bytes: &Bytes) -> SecretText {
    let text = core::str::from_utf8(bytes.expose()).unwrap_or_default();
    match part {
        Part::Words => SecretText::of(faraday_intake::file_words(text).as_str()),
        Part::Passphrase => passphrase_of(text),
        Part::Share => share_of(text),
        Part::Line => SecretText::of(text.trim()),
    }
}

/// The one key every file of a seed read makes: the words with the passphrase, or the shares (a
/// SLIP-39 seed's with no passphrase, as the panel worked out its fingerprint; a codex32 set takes
/// none). What was read is moved into the ask; what the ask does not take is wiped.
pub(crate) fn key_of(parts: Vec<Part>, read: Vec<SecretText>) -> (KeyInput, Option<SecretText>) {
    let mut words = SecretText::new();
    let mut kept_beside = None;
    let mut shares = Vec::new();
    let mut line = None;
    for (part, text) in parts.into_iter().zip(read) {
        match part {
            Part::Words => words = text,
            Part::Passphrase => kept_beside = Some(text),
            Part::Share => shares.push(text),
            Part::Line => line = Some(text),
        }
    }
    if let Some(line) = line {
        // A key line is a key by itself and has no passphrase.
        return match faraday_keys::xprv::parse_hex_seed(line.as_str()) {
            Ok(seed) => (KeyInput::Seed(Bytes::new(seed.to_vec())), None),
            Err(_) => (KeyInput::Xprv(line), None),
        };
    }
    if shares.is_empty() {
        (KeyInput::Words(words), kept_beside)
    } else {
        AtLock::at_lock(&mut words);
        AtLock::at_lock(&mut kept_beside);
        (KeyInput::Shares(shares), None)
    }
}

/// The load under way: the files still to read, and what those read hold, wiped at a lock.
#[derive(AtLock, Default)]
pub(crate) struct TogetherLoad {
    /// The step under way (a read, or the add): its ticket, live until it is answered, a second
    /// load or a lock.
    #[lock(session)]
    ask: Waiting,
    /// The files still to read, in the panel's order.
    #[lock(public)]
    left: Way,
    /// The seed's other ways, each tried once the one before it is refused.
    #[lock(public)]
    ways: Vec<Way>,
    /// The file being read now, with what it holds.
    #[lock(public)]
    reading: Option<(FileId, Part)>,
    /// The seed's name, said when it loads.
    #[lock(public)]
    label: Text,
    /// What each file read holds, in the order read.
    #[lock(public)]
    parts: Vec<Part>,
    /// Each file's text as read, beside its part, until the last read is in.
    #[lock(typed)]
    read: Vec<SecretText>,
}

impl TogetherLoad {
    /// What was read goes, wiped, and the step's answer will be dropped.
    fn clear(&mut self) {
        AtLock::at_lock(self);
        self.left.clear();
        self.ways.clear();
        self.parts.clear();
        self.reading = None;
        self.label = Text::new();
    }

    /// The Found panel's load of the seed with the fingerprint `of`: every file of its first way
    /// read, then one `AddKey`; a way that is refused gives its place to the next. A load under way
    /// is given up for it. Nothing for a seed no longer listed (the message is refused before it
    /// comes here).
    pub(crate) fn start(&mut self, of: Fingerprint, view: &View<'_>) -> Effects<Msg, Out> {
        self.clear();
        let Some((label, mut ways)) = seed_of(view, of) else {
            return Effects::none();
        };
        self.label = label;
        self.left = ways.remove(0);
        self.ways = ways;
        self.next()
    }

    /// The way under way is refused: what it read goes, wiped, and the seed's next way is begun, or
    /// the load ends, said with why.
    fn refused(&mut self, why: Option<Text>) -> Effects<Msg, Out> {
        let mut ways = std::mem::take(&mut self.ways);
        let label = std::mem::take(&mut self.label);
        self.clear();
        if ways.is_empty() {
            return Effects::none().note(Refusal::TogetherNotLoaded(why));
        }
        self.left = ways.remove(0);
        self.ways = ways;
        self.label = label;
        self.next()
    }

    /// The next file read, or, with every one read, the key asked for.
    fn next(&mut self) -> Effects<Msg, Out> {
        if self.left.is_empty() {
            return self.add();
        }
        let (id, part) = self.left.remove(0);
        self.reading = Some((id, part));
        let ticket = self.ask.begin();
        Effects::none().change(ReadFile(id), ticket, |ticket, done| {
            Msg::TogetherRead(ticket, done.map_err(|r| r.file_text().unwrap_or_default()))
        })
    }

    /// A file read back: its text is held as what it is, and the next is read. A refused read
    /// ends that way to the seed; an answer of another ticket is dropped (its bytes wipe as they drop).
    pub(crate) fn read(
        &mut self,
        ticket: Ticket,
        answer: Result<Bytes, Text>,
    ) -> Effects<Msg, Out> {
        if !self.ask.take(ticket) {
            return Effects::none();
        }
        let Some((_, part)) = self.reading.take() else {
            return Effects::none();
        };
        let bytes = match answer {
            Ok(bytes) => bytes,
            Err(why) => return self.refused((!why.is_empty()).then_some(why)),
        };
        self.parts.push(part);
        self.read.push(held(part, &bytes));
        self.next()
    }

    /// Every file is read: one `AddKey`, the words with the passphrase, or the shares (a SLIP-39
    /// seed's with no passphrase, as the panel worked out its fingerprint; a codex32 set takes
    /// none). What was read is moved into the ask and nothing of it stays here.
    fn add(&mut self) -> Effects<Msg, Out> {
        let parts = std::mem::take(&mut self.parts);
        let (key, passphrase) = key_of(parts, std::mem::take(&mut self.read));
        let ticket = self.ask.begin();
        Effects::none().change(AddKey { key, passphrase }, ticket, |ticket, done| {
            Msg::TogetherAdded(ticket, done.map_err(|r| r.file_text()))
        })
    }

    /// The session's answer to the add: the seed's name said as loaded, or why not. An answer of
    /// another ticket is dropped.
    pub(crate) fn added(
        &mut self,
        ticket: Ticket,
        answer: Result<KeyId, Option<Text>>,
        view: &View<'_>,
    ) -> Effects<Msg, Out> {
        if !self.ask.take(ticket) {
            return Effects::none();
        }
        match answer {
            Ok(id) => {
                let label = std::mem::take(&mut self.label);
                self.clear();
                // The key that came, not the one asked for, names itself.
                let key = view.session.key(id).map(|k| k.fingerprint);
                Effects::none().note(Refusal::TogetherLoaded(label, key))
            }
            Err(why) => self.refused(why),
        }
    }
}
