use faraday_crypto::work::Compute;
use faraday_kernel::{AtLock, Public, Ticket, Waiting, plain_at_lock};
use faraday_port::Failure;
use faraday_port::bytes::Bytes;
use faraday_scan_part::Receive;
use faraday_secrets::{MAX_TEXT, SecretKind, TextCheck, check};
use faraday_text::Text;
use faraday_text_field::Rules;

/// The most the Send text field holds: four times what it shows as a code, so a longer paste is
/// seen to be too long rather than cut (`main`'s `HOLD`).
pub(crate) const HOLD: usize = 4 * MAX_TEXT;

/// What the check found in the text, as the line under the field says it.
#[derive(Public, Copy, PartialEq, Eq)]
pub(crate) enum Check {
    /// Nothing refused: empty, or fit to show.
    Fine,
    /// Over what Send text shows.
    TooLong,
    /// The whole text is this secret.
    Secret(Kind),
    /// This secret is in the text.
    Inside(Kind),
    /// Part of a code that can hold a secret.
    Partial,
    /// Bare hex of a seed's length.
    SeedHex,
}

/// The kinds of secret the check names, as the line names them.
#[derive(Public, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    SeedWords,
    SeedQr,
    CompactSeedQr,
    Codex32Secret,
    Codex32Share,
    Slip39Share,
    BadChecksum,
    Aezeed,
    Wif,
    Xprv,
    UrSeed,
    Nostr,
    SpendKey,
    Paperkey,
    Totp,
    Entries,
    Wallet,
}

impl Kind {
    fn of(k: SecretKind) -> Kind {
        match k {
            SecretKind::SeedWords => Kind::SeedWords,
            SecretKind::SeedQr => Kind::SeedQr,
            SecretKind::CompactSeedQr => Kind::CompactSeedQr,
            SecretKind::Codex32Secret => Kind::Codex32Secret,
            SecretKind::Codex32Share => Kind::Codex32Share,
            SecretKind::Slip39Share => Kind::Slip39Share,
            SecretKind::BadChecksum => Kind::BadChecksum,
            SecretKind::Aezeed => Kind::Aezeed,
            SecretKind::Wif => Kind::Wif,
            SecretKind::Xprv => Kind::Xprv,
            SecretKind::UrSeed => Kind::UrSeed,
            SecretKind::Nostr => Kind::Nostr,
            SecretKind::SpendKey => Kind::SpendKey,
            SecretKind::Paperkey => Kind::Paperkey,
            SecretKind::Totp => Kind::Totp,
            SecretKind::Entries => Kind::Entries,
            SecretKind::Wallet => Kind::Wallet,
        }
    }
}

impl Check {
    fn of(c: TextCheck) -> Check {
        match c {
            TextCheck::Fine => Check::Fine,
            TextCheck::TooLong => Check::TooLong,
            TextCheck::Secret(k) => Check::Secret(Kind::of(k)),
            TextCheck::Inside(k) => Check::Inside(Kind::of(k)),
            TextCheck::Partial => Check::Partial,
            TextCheck::SeedHex => Check::SeedHex,
        }
    }
}

/// The last part of a path.
pub(crate) fn base_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// Why the last file picked was not sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NotSent {
    /// Over what the file envelope carries.
    Larger,
    /// Nothing in it; the file's name.
    Empty(Text),
    /// The computer could not read it; the file's name and why.
    Unread(Text, Failure),
}

/// A file Receive took, as the answer to its save names it.
#[derive(Public, Copy)]
pub struct Taken {
    /// Its number among the files taken.
    n: u32,
    /// It holds a secret.
    secret: bool,
}

/// What Receive did with one file, as the line under the Receive section says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Saved {
    /// Where it was saved, or why not.
    pub(crate) result: Result<Text, Failure>,
    /// It holds a secret: saved past its hold.
    pub(crate) secret: bool,
}

plain_at_lock!(NotSent, Saved);

impl Saved {
    /// What Receive says of it.
    pub(crate) fn said(&self) -> Receive {
        match &self.result {
            Ok(path) if self.secret => Receive::SavedSecret(path.clone()),
            Ok(path) => Receive::Saved(path.clone()),
            Err(why) => Receive::NotSaved(why.clone()),
        }
    }
}

/// A received file that holds a secret, kept until its hold is held or declined: it is not saved
/// before. A lock wipes it.
#[derive(AtLock)]
pub(crate) struct Held {
    #[lock(public)]
    name: Text,
    #[lock(typed)]
    data: Bytes,
}

impl Held {
    /// The file's name and its bytes.
    pub(crate) fn into_file(self) -> (Text, Bytes) {
        (self.name, self.data)
    }
}

#[derive(AtLock)]
/// The feature's own state: Send text's field, and what its check found, and
/// Send's and Receive's: the file being read, why one was not sent, what Receive saved.
pub struct State {
    #[lock(typed)]
    text: faraday_text_field::State,
    #[lock(public)]
    check: Check,
    /// The file being read to send, by its path.
    #[lock(kept)]
    reading: Option<Text>,
    /// Why the last file picked was not sent.
    #[lock(kept)]
    refused: Option<NotSent>,
    /// Files received without a name of their own so far, for `received-{n}`.
    #[lock(kept)]
    received: u32,
    /// The SHA-256 of the last file Receive took: the camera reads a code held up again and again,
    /// and the device's animated code comes round again, and each file is saved once.
    #[lock(kept)]
    last: Option<[u8; 32]>,
    /// How many files Receive has taken.
    #[lock(kept)]
    taken: u32,
    /// What Receive said last of the file it took last, said again when its code comes round.
    #[lock(kept)]
    said: Option<Receive>,
    /// What was saved this session.
    #[lock(kept)]
    saved: Vec<Saved>,
    /// A received secret that waits for its hold.
    #[lock(typed)]
    held: Option<Held>,
    /// The clipboard's answer to Paste.
    #[lock(public)]
    pasting: Waiting,
}

impl State {
    /// An empty field, no code.
    pub(crate) fn new() -> State {
        State {
            text: faraday_text_field::State::new(Rules::public().capped(HOLD).multiline()),
            check: Check::Fine,
            reading: None,
            refused: None,
            received: 0,
            last: None,
            taken: 0,
            said: None,
            saved: Vec::new(),
            held: None,
            pasting: Waiting::default(),
        }
    }

    /// The field, for its part's update.
    pub(crate) fn text_mut(&mut self) -> &mut faraday_text_field::State {
        &mut self.text
    }

    /// The field.
    pub(crate) fn text(&self) -> &faraday_text_field::State {
        &self.text
    }

    /// Costs the text check (`faraday_secrets::check`). The text changed: its check is worked
    /// out again.
    pub(crate) fn changed(&mut self, c: &Compute) {
        self.check = Check::of(check(c, self.text.secret().as_str()));
    }

    /// What the check found.
    pub(crate) fn check(&self) -> Check {
        self.check
    }

    /// Whether Show as QR shows the text: something to show and nothing refused
    /// (`main`'s `sendable`).
    pub(crate) fn sendable(&self) -> bool {
        !self.text.secret().as_str().trim().is_empty() && self.check == Check::Fine
    }

    /// The field is cleared: a paste not answered yet goes with what it held.
    pub(crate) fn paste_ends(&mut self) {
        self.pasting.forget();
    }

    /// The page is left: a paste and a file not answered yet, and a received secret that was not
    /// saved, go.
    pub(crate) fn left(&mut self) {
        self.pasting.forget();
        self.reading = None;
        self.held = None;
    }

    /// Paste asks for the clipboard.
    pub(crate) fn paste_begins(&mut self) -> Ticket {
        self.pasting.begin()
    }

    /// Whether the clipboard's answer is the one waited for, once.
    pub(crate) fn pasted(&mut self, ticket: Ticket) -> bool {
        self.pasting.take(ticket)
    }

    /// The file being read to send, by its path.
    pub(crate) fn reading(&self) -> Option<&Text> {
        self.reading.as_ref()
    }

    /// Why the last file picked was not sent.
    pub(crate) fn refused(&self) -> Option<&NotSent> {
        self.refused.as_ref()
    }

    /// What Receive saved this session, oldest first.
    pub(crate) fn saved(&self) -> &[Saved] {
        &self.saved
    }

    /// The file asked for is being read.
    pub(crate) fn read_begins(&mut self, path: Text) {
        self.refused = None;
        self.reading = Some(path);
    }

    /// The file is not sent, and why.
    pub(crate) fn not_sent(&mut self, why: NotSent) {
        self.reading = None;
        self.refused = Some(why);
    }

    /// The file asked for came back: whether it is the one asked for, which ends the wait.
    pub(crate) fn read_answers(&mut self, path: &Text) -> bool {
        if self.reading.as_ref() != Some(path) {
            return false;
        }
        self.reading = None;
        true
    }

    /// Receive begins afresh: nothing taken last, nothing refused.
    pub(crate) fn receive_begins(&mut self) {
        self.last = None;
        self.said = None;
        self.refused = None;
    }

    /// Whether `digest` is the file Receive took last; else it becomes that.
    pub(crate) fn took_before(&mut self, digest: [u8; 32]) -> bool {
        if self.last == Some(digest) {
            return true;
        }
        self.last = Some(digest);
        self.taken += 1;
        self.said = None;
        false
    }

    /// The name of the next file that brought none.
    pub(crate) fn next_received(&mut self) -> u32 {
        self.received += 1;
        self.received
    }

    /// The file Receive took last, `secret` when it holds one, for its save's answer.
    pub(crate) fn taken(&self, secret: bool) -> Taken {
        Taken {
            n: self.taken,
            secret,
        }
    }

    /// The computer answered the save of `of`: what Receive says of it, said again when its code
    /// comes round only while no other file was taken after it.
    pub(crate) fn saved_as(&mut self, of: Taken, result: Result<Text, Failure>) -> Receive {
        let saved = Saved {
            result,
            secret: of.secret,
        };
        let line = saved.said();
        self.saved.push(saved);
        if of.n == self.taken {
            self.said = Some(line.clone());
        }
        line
    }

    /// What Receive said last of the file it took last: nothing of a secret not saved.
    pub(crate) fn said(&self) -> Option<&Receive> {
        self.said.as_ref()
    }

    /// Receive says this of the file it took last.
    pub(crate) fn says(&mut self, line: Receive) -> Receive {
        self.said = Some(line.clone());
        line
    }

    /// Whether a received secret waits for its hold: no other file is taken until it is answered.
    pub(crate) fn holding(&self) -> bool {
        self.held.is_some()
    }

    /// A received secret waits for its hold.
    pub(crate) fn hold(&mut self, name: Text, data: Bytes) {
        self.held = Some(Held { name, data });
    }

    /// The secret that waited for its hold, once.
    pub(crate) fn take_held(&mut self) -> Option<Held> {
        self.held.take()
    }
}
