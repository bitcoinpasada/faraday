//! The scanner sheet's state: a scan's parts, the code read last, the read card, and the line
//! worth saying (`main`'s `ScanState`, `Camera` and `scan_key::read_code`).

use faraday_codec::ur;
use faraday_crypto::Zeroizing;
use faraday_crypto::work::Compute;
use faraday_kernel::{AtLock, Holds, ScanFor};
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_qr::{Refusal, Step};

use crate::card::{Card, Gone};
use crate::parts::{self, Parts, Progress, UrFed, UrWhy, Which};
use crate::{Kind, message_secret_kind, on_a_word_list, public_kind, secret_kind};

/// Passes in a row that see a code too fine to read before the sheet says so.
pub const TOO_FINE_PASSES: u32 = 3;

/// Below this, in tenths of a pixel a module, a code is too fine for the camera to read.
pub const TOO_FINE_TENTHS: u16 = 25;

/// Why a code is not taken: the line under the picture says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// A secret this scanner names and never files (F167): a seed in any form, a paperkey, a
    /// private key, words that are no seed.
    Secret(Kind),
    /// The code, a file with secret text beside it, is a secret scan: named, never carded as an
    /// account key or a wallet.
    HoldsSecret,
    /// BBQr, numbered parts or a file envelope refused.
    Qr(Refusal),
    /// A text that starts as a UR and is no part of one.
    NotAPart,
    /// A whole UR of a type the registry does not read.
    UrUnknown(Text),
    /// The registry's refusal of a UR type.
    Registry(faraday_qr::registry::Error),
    /// A code of this kind is not used here ("A transaction to sign · not used here").
    NotHere(Kind),
    /// Text pasted that holds a secret: named, never taken.
    Pasted(Pasted),
    /// A Krux scan read a code that is no Krux code.
    NotKrux,
    /// A code that loads a key was read while a stick is in: the stick comes out first.
    StickIn,
    /// The wallet description read was not loaded, and why, in words (F356 point 9).
    NotLoaded(Text),
}

/// The secret a pasted text holds (`main`'s `pasted_secret`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pasted {
    /// A seed's words, of any list Faraday reads, checksum or not.
    Words,
    /// A private key: an xprv, a silent payments spend key, a WIF.
    PrivateKey,
    /// A SeedQR's digits.
    SeedQr,
    /// A codex32 string or a SLIP-39 share.
    Share,
}

/// The last thing worth saying about what was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    /// A transfer in parts, how far.
    Progress(Progress),
    /// A part began another UR message, which replaced the one being read.
    NewUr,
    /// A code refused.
    Refused(Why),
    /// A code in view for several passes of the whole frame, too fine for the camera.
    TooFine,
    /// Paste found nothing to paste.
    NothingToPaste,
    /// What Transfer's Receive says under the picture of a file it took.
    Receive(Receive),
}

/// What Transfer's Receive says of the file it took, under the picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Receive {
    /// The file is being saved, by its name.
    Saving(Text),
    /// The file was saved, at this path.
    Saved(Text),
    /// A file that holds a secret was saved, at this path.
    SavedSecret(Text),
    /// The computer could not save it.
    NotSaved(faraday_port::Failure),
}

faraday_kernel::plain_at_lock!(Receive);

/// A whole code, once its parts are together: what it is, its name when it brought one, its
/// extension and its bytes, wiped when it is dropped. Not `Clone`.
pub struct Whole {
    kind: Kind,
    named: Option<Text>,
    ext: &'static str,
    data: Zeroizing<Vec<u8>>,
    /// A secret the kind does not show (Transfer's Receive keeps a UR the registry refused as a
    /// private key or a seed, and a file with secret text beside it, whole).
    held: bool,
}

impl core::fmt::Debug for Whole {
    /// The kind and the length, never the bytes.
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        // not shown: a Debug impl, for developers
        write!(f, "Whole({:?}, {} bytes)", self.kind, self.data.len())
    }
}

impl Whole {
    /// What it is.
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The bytes.
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }

    /// The name a transfer in parts brought.
    pub fn named(&self) -> Option<&Text> {
        self.named.as_ref()
    }

    /// The extension the file it is filed as takes.
    pub fn ext(&self) -> &'static str {
        self.ext
    }

    /// Whether it holds a secret: its kind says so, or Transfer's Receive kept what the registry
    /// refused as a private key or a seed.
    pub fn secret(&self) -> bool {
        self.kind.secret() || self.held
    }

    /// The name, the extension and the bytes it is filed as, which a scan for Transfer's Receive
    /// saves whole.
    pub fn into_file(self) -> (Option<Text>, &'static str, Zeroizing<Vec<u8>>) {
        self.into_parts()
    }

    /// The code a card holds, read as `kind` in place of what it was.
    pub(crate) fn card_of(
        kind: Kind,
        named: Option<Text>,
        ext: &'static str,
        data: Zeroizing<Vec<u8>>,
    ) -> Whole {
        Whole {
            kind,
            named,
            ext,
            data,
            held: false,
        }
    }

    pub(crate) fn into_parts(self) -> (Option<Text>, &'static str, Zeroizing<Vec<u8>>) {
        (self.named, self.ext, self.data)
    }
}

/// What one code did.
#[derive(Debug)]
pub enum Fed {
    /// Part of a transfer: the progress is the note.
    Waiting,
    /// Refused: the reason is the note.
    Refused(Why),
    /// A whole code.
    Whole(Whole),
}

/// How a scan for a purpose treats a secret (`main`'s `read_code` and the scanners that came
/// before it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Secrets {
    /// Named and refused: a scanner for a file, a PSBT, a wallet, or an address never files one.
    Named,
    /// The message scanner's: as `Named`, but 16 or 32 bytes of text no other kind takes are the
    /// message.
    Message,
    /// Sweep's: every secret kind is named but the WIF the scan is for.
    Sweep,
    /// Home's Scan and a new wallet's key slot: a seed in any form, a share, an xprv, an aezeed, vault entries and a setup
    /// code come back whole, for the owner to route; the others are named and refused.
    Routed,
    /// A flow's scan for one public kind (a PSBT, a wallet description, a cosigner's key): a secret
    /// with a way over (a seed, a private key, an aezeed) comes back whole, for the read card
    /// (`main`'s `read_card_here`); the others are named and refused.
    Carded,
    /// A scan for a key or for text to compare: every kind comes back whole.
    Whole,
}

fn secrets_of(ask: ScanFor) -> Secrets {
    match ask {
        ScanFor::Psbt
        | ScanFor::Wallet
        | ScanFor::Cosigner
        | ScanFor::Xpub(_)
        | ScanFor::Address
        | ScanFor::Invoice => Secrets::Carded,
        ScanFor::File
        | ScanFor::CheckSent
        | ScanFor::CheckReturned
        | ScanFor::Krux
        | ScanFor::OtsHeader
        | ScanFor::OtsFileHash
        | ScanFor::MultisigSetup
        | ScanFor::GpgPublic
        | ScanFor::SeedCompare => Secrets::Named,
        // A tool's field takes text, and 16 or 32 bytes of it are text, as the message's are.
        ScanFor::Message | ScanFor::CheckMessage | ScanFor::ToolText => Secrets::Message,
        ScanFor::Any
        | ScanFor::Description
        | ScanFor::Home
        | ScanFor::HomeForSlot
        | ScanFor::SlotKey(_) => Secrets::Routed,
        ScanFor::Sweep => Secrets::Sweep,
        ScanFor::Key
        | ScanFor::WalletKey(_)
        | ScanFor::AddKey
        | ScanFor::Text
        | ScanFor::CheckCopy
        | ScanFor::CheckKef
        | ScanFor::CheckSeedQr { .. }
        | ScanFor::Entries
        | ScanFor::Paperkey
        | ScanFor::Transfer => Secrets::Whole,
    }
}

/// Whether a scan with this policy names `kind` and refuses it (`main`'s `secret_note`).
fn names(how: Secrets, kind: Kind) -> bool {
    let named = matches!(
        kind,
        Kind::Paperkey
            | Kind::SeedQr
            | Kind::CompactSeedQr
            | Kind::SeedWords
            | Kind::Wif
            | Kind::Xprv
            | Kind::SpendKey
            | Kind::Nostr
            | Kind::BadChecksum
            | Kind::ElectrumSeed
            | Kind::Aezeed
    );
    match how {
        Secrets::Whole => false,
        Secrets::Carded => {
            named
                && !matches!(kind, Kind::SeedQr | Kind::CompactSeedQr | Kind::SeedWords)
                && !matches!(kind, Kind::Wif | Kind::Xprv | Kind::Aezeed)
        }
        Secrets::Named => named,
        Secrets::Sweep => kind.secret() && kind != Kind::Wif,
        // `main` named every secret the message scan classified.
        Secrets::Message => kind.secret(),
        // Home's Scan routes a seed (Add a key), an xprv, and an aezeed (Lightning).
        Secrets::Routed => {
            named
                && !matches!(kind, Kind::SeedQr | Kind::CompactSeedQr | Kind::SeedWords)
                && !matches!(kind, Kind::Xprv | Kind::Aezeed)
        }
    }
}

/// The scanner sheet's state.
pub struct State {
    pub(crate) parts: Parts,
    /// The last single plain code's own bytes, untrimmed: what Sign a message signs. `None` for
    /// a code in parts or one that is not plain.
    pub(crate) single: Option<Bytes>,
    pub(crate) card: Option<Card>,
    pub(crate) note: Option<Note>,
    /// A UR message under way was replaced by another before it was whole.
    pub(crate) replaced: bool,
    /// Codes read so far.
    pub(crate) reads: usize,
    /// Passes in a row that found a code too fine to read.
    pub(crate) too_fine: u32,
    /// What the last code gave and the owner has not taken.
    pub(crate) fed: Option<Fed>,
    /// A way over was pressed: the card is gone and this is what it takes.
    pub(crate) gone: Option<Gone>,
    /// Scan again was pressed and let through: the owner turns the camera on.
    pub(crate) again: bool,
}

impl Default for State {
    fn default() -> State {
        State::new()
    }
}

impl State {
    /// A scan not begun: no parts, no card, nothing read.
    pub fn new() -> State {
        State {
            parts: Parts::default(),
            single: None,
            card: None,
            note: None,
            replaced: false,
            reads: 0,
            too_fine: 0,
            fed: None,
            gone: None,
            again: false,
        }
    }

    /// A scan begins afresh: the parts, the card and the line of the one before are wiped (a new
    /// UR animation starts, it does not take the last one's parts).
    pub(crate) fn begin(&mut self) {
        *self = State::new();
    }

    /// The scan ends: what it held is wiped.
    pub(crate) fn end(&mut self) {
        *self = State::new();
    }

    /// A code that loads a key came while a stick is in: it is dropped, wiped with what the
    /// scan held of it, and the line says the stick comes out first. The camera stays on.
    pub fn refuse_stick(&mut self) {
        let _ = self.refuse(Why::StickIn);
    }

    /// A whole code of a kind this scan does not take, where the scan names it on its line and
    /// shows no card (Home's Scan, for a kind with no destination yet): it is dropped, wiped with
    /// what the scan held of it, and the line names it. The camera stays on.
    pub fn refuse_kind(&mut self, kind: Kind) {
        let _ = self.refuse(Why::NotHere(kind));
    }

    /// The wallet description the last scan read was not loaded: the line says why, in words.
    pub fn refuse_loaded(&mut self, why: Text) {
        let _ = self.refuse(Why::NotLoaded(why));
    }

    /// Whether a transfer in parts is part-way through.
    pub fn in_parts(&self) -> bool {
        self.parts.busy()
    }

    /// The share of a transfer in parts read so far, for the bar inside the viewfinder.
    pub fn parts_read(&self) -> Option<f32> {
        let (have, of) = self.parts.share()?;
        Some(have as f32 / of as f32)
    }

    /// The card, when one is up.
    pub fn card(&self) -> Option<&Card> {
        self.card.as_ref()
    }

    /// The last thing worth saying.
    pub fn note(&self) -> Option<&Note> {
        self.note.as_ref()
    }

    /// Codes read so far.
    pub fn reads(&self) -> usize {
        self.reads
    }

    /// What the last code gave, once.
    pub fn take_fed(&mut self) -> Option<Fed> {
        self.fed.take()
    }

    /// The card's way over that was pressed, with a copy of the code, once. The card stands until
    /// the scan ends.
    pub fn take_gone(&mut self) -> Option<Gone> {
        self.gone.take()
    }

    /// Whether Scan again was pressed and let through, once.
    pub fn take_again(&mut self) -> bool {
        core::mem::take(&mut self.again)
    }

    /// The text as scanned: the last single code's own bytes when `read` is what they make,
    /// otherwise `read` itself.
    pub fn scanned_own(&self, read: &[u8]) -> Vec<u8> {
        match &self.single {
            Some(own) if trimmed(own.expose()) == read => own.expose().clone(),
            _ => read.to_vec(),
        }
    }

    /// Puts the card up for `whole`, with the line cleared (the camera is off behind it).
    pub fn show(&mut self, c: &Compute, whole: Whole, around: crate::Around) {
        let own = self.scanned_own(whole.bytes());
        self.card = Some(Card::of(c, whole, own, around));
        self.single = None;
        self.note = None;
    }

    /// Puts the card up for what a code held, read as `kind` with the camera never asked (the
    /// contents of a Krux code opened elsewhere, `main`'s `kef_road_after_seed`), with the line
    /// cleared.
    pub fn show_held(&mut self, c: &Compute, kind: Kind, code: &[u8], around: crate::Around) {
        let whole = Whole {
            kind,
            named: None,
            ext: "txt",
            data: Zeroizing::new(code.to_vec()),
            held: false,
        };
        let card = Card::of(c, whole, code.to_vec(), around);
        self.single = None;
        self.card = Some(card);
        self.note = None;
    }

    /// What a scan pass saw of a code: only a pass over the whole frame can say it is too fine; a
    /// reduced copy is fine because it is small, and leaves the count alone unless it read the
    /// code.
    pub(crate) fn pass(&mut self, read: bool, whole: bool, module_tenths: u16) {
        let fine = module_tenths < TOO_FINE_TENTHS;
        if read || (whole && !fine) {
            self.too_fine = 0;
        } else if whole {
            self.too_fine += 1;
        }
        if self.too_fine >= TOO_FINE_PASSES {
            self.note = Some(Note::TooFine);
        }
    }

    /// Costs what `secret_kind` and the file classification cost, a codex32 or SLIP-39 parse,
    /// and what the parts cost. One code the camera read or Paste gave, for a scan asked for
    /// `ask`: a transfer in parts is put together first; a secret the scan names is refused; a
    /// whole code is classified. What it read is wiped once done with: it may be a seed.
    pub fn feed(&mut self, c: &Compute, ask: ScanFor, code: &[u8]) -> Fed {
        self.reads += 1;
        self.single = None;
        let how = secrets_of(ask);
        let raw = Text::from_utf8_lossy(code);
        let text = Text::of(raw.trim());
        // A wrong arrival is named, not refused generically (`docs/QR.md` §1): a seed in any
        // form, a private key or a paperkey never goes in a box.
        if let Some(kind) = secret_of(c, how, code).filter(|k| names(how, *k)) {
            return self.refuse(Why::Secret(kind));
        }
        // BBQr and numbered parts are put together here; anything else is read as before.
        let mut item: Option<parts::Kept> = None;
        // A seed's raw bytes may lose their edges as text: Receive holds what the code itself is.
        let mut held = ask == ScanFor::Transfer && secret_of(c, how, code).is_some();
        match self.parts.assembler.feed(&raw) {
            Step::Part {
                what,
                have,
                total,
                missing,
            } => {
                self.note = Some(Note::Progress(Progress {
                    what: Which::from(what),
                    have,
                    total,
                    missing,
                }));
                return Fed::Waiting;
            }
            Step::Refused(why) => return self.refuse(Why::Qr(why)),
            Step::Done(arrived) => item = Some(faraday_intake::arrival(arrived)),
            Step::NotMine => {}
        }
        if item.is_none() && ur::is_ur(&text) {
            let message = match parts::ur_feed(&mut self.parts.decoder, &text) {
                Ok(UrFed::Whole { message, restarted }) => {
                    self.replaced |= restarted;
                    message
                }
                Ok(UrFed::More { restarted }) => {
                    self.replaced |= restarted;
                    self.note = Some(if restarted {
                        Note::NewUr
                    } else {
                        match parts::ur_progress(&self.parts.decoder) {
                            Some(p) => Note::Progress(p),
                            None => return Fed::Waiting,
                        }
                    });
                    return Fed::Waiting;
                }
                Err(()) => return self.refuse(Why::NotAPart),
            };
            if ask == ScanFor::Transfer {
                // Receive keeps what it cannot read as the CBOR it carried.
                let (kept, secret) = parts::ur_received(message);
                held |= secret;
                item = Some(kept);
            } else {
                match parts::ur_kept(
                    message,
                    matches!(ask, ScanFor::Message | ScanFor::Text | ScanFor::ToolText),
                ) {
                    Ok(kept) => item = Some(kept),
                    Err(UrWhy::NotText) => return self.refuse(Why::NotHere(Kind::Unreadable)),
                    Err(UrWhy::Unknown(t)) => return self.refuse(Why::UrUnknown(t)),
                    Err(UrWhy::Registry(e)) => return self.refuse(Why::Registry(e)),
                }
            }
        }
        let (named, ext, data) = match item {
            Some(i) => i,
            None if is_psbt(c, code) => (None, "psbt", Zeroizing::new(code.to_vec())),
            None => {
                if ask == ScanFor::Transfer && core::str::from_utf8(code).is_err() {
                    // Receive keeps bytes that are no text as they are.
                    (None, "bin", Zeroizing::new(code.to_vec()))
                // A Krux encrypted code read as raw bytes keeps its bytes, and so do a paperkey in
                // its raw form, which every scanner but its own names, and whatever Scan the
                // paperkey reads: the text above would change each byte that is no UTF-8.
                } else if core::str::from_utf8(code).is_err()
                    && (crate::public::krux(code).is_some()
                        || ask == ScanFor::Paperkey
                        || faraday_keys::gpg::is_paperkey(code))
                {
                    (None, "txt", Zeroizing::new(code.to_vec()))
                } else if matches!(
                    ask,
                    ScanFor::CheckCopy | ScanFor::CheckKef | ScanFor::CheckSeedQr { .. }
                ) && (core::str::from_utf8(code).is_err()
                    || faraday_intake::compact_seedqr(code).is_some())
                {
                    // A copy check compares the code as read: a CompactSeedQR's entropy is
                    // seldom text, and the lossy, trimmed text above would never match it.
                    (None, "txt", Zeroizing::new(code.to_vec()))
                } else if matches!(
                    ask,
                    ScanFor::Key
                        | ScanFor::WalletKey(_)
                        | ScanFor::AddKey
                        | ScanFor::Any
                        | ScanFor::Description
                        | ScanFor::Home
                        | ScanFor::HomeForSlot
                        | ScanFor::SlotKey(_)
                        | ScanFor::Psbt
                        | ScanFor::Wallet
                        | ScanFor::Cosigner
                        | ScanFor::Xpub(_)
                        | ScanFor::Address
                        | ScanFor::Invoice
                ) && faraday_intake::compact_seedqr(code).is_some()
                {
                    // A scan that loads a seed, or cards one, takes a CompactSeedQR's entropy as read: the
                    // lossy text above changes each byte that is no UTF-8, and the seed with it.
                    (None, "txt", Zeroizing::new(code.to_vec()))
                } else if ask == ScanFor::OtsHeader && core::str::from_utf8(code).is_err() {
                    // A block header's 80 bytes are seldom text: the check reads them as read.
                    (None, "txt", Zeroizing::new(code.to_vec()))
                } else if ask == ScanFor::Message && core::str::from_utf8(code).is_err() {
                    // The message is the code's own bytes, which are no text: the lossy text
                    // above would sign something else.
                    return self.refuse(Why::NotHere(Kind::Unreadable));
                } else {
                    // Receive takes the whole code at once and reads nothing of it back.
                    self.single = (ask != ScanFor::Transfer).then(|| Bytes::new(code.to_vec()));
                    let mut arrived = faraday_intake::arrival(faraday_qr::classify_text(&text));
                    // A signed message keeps the bytes as they were read: its text may end in the
                    // white space the trimmed text drops, and that is part of what was signed.
                    if arrived.1 == "txt"
                        && crate::classify(c, "", code)
                            == faraday_kernel::session::FileKind::Message
                    {
                        arrived.2 = Zeroizing::new(code.to_vec());
                    }
                    arrived
                }
            }
        };
        self.whole(c, ask, (named, ext, data), held)
    }

    /// The kind of a whole code, a secret first and then what Files files it as.
    fn whole(
        &mut self,
        c: &Compute,
        ask: ScanFor,
        (named, ext, data): parts::Kept,
        held: bool,
    ) -> Fed {
        let how = secrets_of(ask);
        if let Some(kind) = secret_of(c, how, &data) {
            if names(how, kind) {
                return self.refuse(Why::Secret(kind));
            }
            if ask == ScanFor::Krux {
                return self.refuse(Why::NotKrux);
            }
            self.note = None;
            return Fed::Whole(Whole {
                kind,
                named,
                ext,
                data,
                held,
            });
        }
        let filed_as = crate::classify(c, "", &data);
        let mut held = held;
        if named.is_none()
            && matches!(
                filed_as,
                faraday_kernel::session::FileKind::SecretWallet
                    | faraday_kernel::session::FileKind::KeyWithSecret
            )
        {
            // Receive keeps it whole for its hold.
            if ask != ScanFor::Transfer {
                // A file with secret text beside it is a secret scan: named, never carded as an
                // account key or a wallet.
                return self.refuse(Why::HoldsSecret);
            }
            held = true;
        }
        let kind = public_kind(filed_as, named.is_some(), &data);
        if ask == ScanFor::Krux && kind != Kind::Kef {
            return self.refuse(Why::NotKrux);
        }
        self.note = None;
        Fed::Whole(Whole {
            kind,
            named,
            ext,
            data,
            held,
        })
    }

    /// The line about the last code goes, where why there is no picture is to be said in its place.
    /// Why a wallet did not load, and where Receive put a file, are said nowhere else: they stay.
    pub fn drop_line(&mut self) {
        if !matches!(
            self.note,
            Some(Note::Refused(Why::NotLoaded(_)) | Note::Receive(_))
        ) {
            self.note = None;
        }
    }

    /// Receive's own line under the picture, until the next code is read.
    pub fn say(&mut self, line: Receive) {
        self.note = Some(Note::Receive(line));
    }

    /// Whether the last Paste found nothing to paste; the note is taken, so the line under the
    /// picture does not keep it (the owner says it once).
    pub fn take_nothing_to_paste(&mut self) -> bool {
        if self.note == Some(Note::NothingToPaste) {
            self.note = None;
            return true;
        }
        false
    }

    /// Costs what [`Self::feed`] costs and what `secret_text` and `seed_in_code` cost. The
    /// clipboard's text, asked for by Paste: nothing says so; a secret is refused and named
    /// (`main`'s `pasted_secret`, `docs/QR.md` §8 item 5); anything else goes where a QR the
    /// camera read goes. A scan that loads a seed (`Key`, `Any`) takes a seed's own forms as
    /// typed or scanned (F75), refusing only a private key; its words go on as one space
    /// between each, in lower case.
    pub fn paste(&mut self, c: &Compute, ask: ScanFor, text: &[u8]) -> Fed {
        let raw = Text::from_utf8_lossy(text);
        let t = raw.trim();
        if t.is_empty() {
            self.note = Some(Note::NothingToPaste);
            return Fed::Waiting;
        }
        let seeds = matches!(
            ask,
            ScanFor::Key
                | ScanFor::WalletKey(_)
                | ScanFor::AddKey
                | ScanFor::Any
                | ScanFor::Description
                | ScanFor::Home
                | ScanFor::HomeForSlot
                | ScanFor::SlotKey(_)
        );
        if let Some(why) = pasted_secret(c, t, seeds, ask == ScanFor::Sweep) {
            return self.refuse(Why::Pasted(why));
        }
        self.note = None;
        if seeds && t.contains(char::is_whitespace) {
            let lower = Text::lowercase(t);
            if let Some(words) = faraday_intake::seed_in_code(c, lower.as_bytes()) {
                return self.feed(c, ask, words.as_bytes());
            }
        }
        // A text that reads as a signed message is taken as pasted: it may end in the white
        // space the trim drops, and that was signed.
        if crate::classify(c, "", text) == faraday_kernel::session::FileKind::Message {
            return self.feed(c, ask, text);
        }
        self.feed(c, ask, t.as_bytes())
    }

    /// A code refused is wiped: nothing of it is held beside the line that names it.
    fn refuse(&mut self, why: Why) -> Fed {
        self.single = None;
        self.note = Some(Note::Refused(why.clone()));
        Fed::Refused(why)
    }
}

/// The secret kind `code` is, by the policy's classifier.
fn secret_of(c: &Compute, how: Secrets, code: &[u8]) -> Option<Kind> {
    match how {
        Secrets::Message => message_secret_kind(c, code),
        Secrets::Named | Secrets::Sweep | Secrets::Routed | Secrets::Carded | Secrets::Whole => {
            secret_kind(c, code)
        }
    }
}

/// Costs a codex32 and a SLIP-39 parse and a WIF's checksum. The secret a pasted text holds: a
/// seed's words, a SeedQR's digits, an extended private key, a WIF, a codex32 string or a SLIP-39
/// share. A scan that loads a seed (`seeds`) refuses only a private key.
fn pasted_secret(c: &Compute, text: &str, seeds: bool, wif_ok: bool) -> Option<Pasted> {
    let t = text.trim();
    let words: Vec<&str> = t.split_whitespace().collect();
    if !seeds && matches!(words.len(), 12 | 15 | 18 | 21 | 24) && on_a_word_list(&words).is_some() {
        return Some(Pasted::Words);
    }
    match faraday_intake::secret_text(c, t) {
        Some(faraday_intake::TextSecret::Words) if !seeds => return Some(Pasted::Words),
        Some(
            faraday_intake::TextSecret::ExtendedPrivateKey
            | faraday_intake::TextSecret::SilentSpendKey,
        ) => return Some(Pasted::PrivateKey),
        Some(faraday_intake::TextSecret::Wif) if !wif_ok => return Some(Pasted::PrivateKey),
        _ => {}
    }
    if !wif_ok && faraday_keys::identity::is_wif(t) {
        return Some(Pasted::PrivateKey);
    }
    if seeds {
        return None;
    }
    if matches!(t.len(), 48 | 96) && t.bytes().all(|b| b.is_ascii_digit()) {
        return Some(Pasted::SeedQr);
    }
    let lower = Text::lowercase(t);
    (faraday_bip::codex32::Codex32::parse(&lower).is_ok()
        || faraday_bip::slip39::Share::parse(&lower).is_ok())
    .then_some(Pasted::Share)
}

/// A PSBT in its binary form.
fn is_psbt(c: &Compute, code: &[u8]) -> bool {
    code.starts_with(b"psbt\xff")
        && crate::classify(c, "", code) == faraday_kernel::session::FileKind::Psbt
}

/// The trimmed text of a code.
fn trimmed(bytes: &[u8]) -> Vec<u8> {
    Text::from_utf8_lossy(bytes).trim().as_bytes().to_vec()
}

/// What a lock does: the scan whole goes (its parts, the code, the card), and `hide` shuts the
/// card's eye.
impl AtLock for State {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: self.parts.busy()
                || self.single.is_some()
                || self.card.as_ref().is_some_and(Card::holds_secret)
                || self.fed.is_some()
                || self.gone.is_some(),
            session: self.card.is_some() || self.note.is_some() || self.reads > 0,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    fn hide(&mut self) {
        if let Some(card) = self.card.as_mut() {
            card.hide();
        }
    }

    fn at_lock(&mut self) {
        self.end();
    }
}

/// Costs what one read of a scan for a key costs. What the contents of a Krux code opened under
/// its passphrase are, as a scan for a key would name them (`main`'s `kef_road_after_seed`, which
/// handed them to its scanner): a code in parts, or one the scan refuses, is of no kind it knows.
/// A public key or a wallet with a secret beside it is named as what it looks like; whoever asks
/// refuses it for the secret (`faraday_secrets::check`).
pub fn opened_kind(c: &Compute, code: &[u8]) -> Kind {
    match State::new().feed(c, ScanFor::Key, code) {
        Fed::Whole(whole) => whole.kind(),
        Fed::Refused(Why::HoldsSecret) => {
            crate::public_kind(crate::classify(c, "", code), false, code)
        }
        Fed::Waiting | Fed::Refused(_) => crate::unknown_kind(code),
    }
}
