//! The Inbox and the Outbox: the files the session holds (`main`'s `item.rs` and the lists of
//! `inbox.rs`). A file's bytes are in a wiping buffer, never copied by mistake and never shown;
//! `FileView` is its name, its kind and whether it holds a secret.

use faraday_bip::keys::Network;
use faraday_crypto::sha256;
use faraday_crypto::work::Compute;
use faraday_kernel::session::{
    Admit, Arrival, Arrived, FileKind, FileView, Found, HeldDigest, HeldHash, ProofFile,
    PublicFile, TimestampFile, VaultFiles, WalletView,
};
use faraday_kernel::{
    AtLock, Carried, CarriedFiles, CarryName, CarryValue, FileBox, FileId, Holds, Public, WalletId,
};
use faraday_keys::{Keys, Refusal};
use faraday_port::bytes::Bytes;
use faraday_port::storage::Sha256;
use faraday_secrets::{
    Exposure, Whole, classify, exposure, may_be_secret, picture_files, plain_among_holds_secret,
    public_code, reads_otherwise_as_secret, sheet_holds_secret, text_holds_secret,
};
use faraday_text::Text;

use crate::found::{self, Gives};
use crate::timestamp;
use crate::together::{self, Together};

/// One list of files: the views and, at the same places, the bytes.
#[derive(Default)]
struct List {
    views: Vec<FileView>,
    bytes: Vec<Bytes>,
    /// What each file gave when it came in, at the same places: public facts only.
    gives: Vec<Gives>,
    /// The SHA-256 of each public file of the Outbox but a vault, at the same places.
    shas: Vec<Option<[u8; 32]>>,
}

impl List {
    fn place(&self, id: FileId) -> Option<usize> {
        self.views.iter().position(|v| v.id == id)
    }

    /// The place of the file named `name`, in letters of either case.
    fn named(&self, name: &str) -> Option<usize> {
        self.views
            .iter()
            .position(|v| v.name.as_str().eq_ignore_ascii_case(name))
    }

    fn push(&mut self, view: FileView, bytes: Bytes) {
        self.views.push(view);
        self.bytes.push(bytes);
        self.gives.push(Gives::default());
        self.shas.push(None);
    }

    fn remove(&mut self, at: usize) {
        self.views.remove(at);
        self.bytes.remove(at);
        self.gives.remove(at);
        self.shas.remove(at);
    }

    /// The file at `at` holds a secret: it is marked, and nothing of its bytes is kept beside them.
    fn hold_secret(&mut self, at: usize) {
        self.views[at].secret = true;
        self.shas[at] = None;
    }
}

/// Where a file is: the list and its place in it.
fn lists(files: &Files, id: FileId) -> Option<(&List, usize)> {
    [&files.inbox, &files.outbox]
        .into_iter()
        .find_map(|l| l.place(id).map(|at| (l, at)))
}

/// What a put in the Outbox did: the file's handle, the one it replaced and whether anything
/// changed (the same bytes again change nothing).
pub(crate) struct Put {
    pub file: FileId,
    pub replaced: Option<FileId>,
    pub changed: bool,
}

/// What a put beside did: the file's handle, the name it has and whether anything changed (the
/// same file again changes nothing).
pub(crate) struct Placed {
    pub file: FileId,
    pub name: Text,
    pub changed: bool,
}

/// Costs a classification of each of the bytes' other readings (`faraday_codec::readings`: four, or
/// six where the bytes may be UTF-16, and one of the bytes as they are in lower case, each linear
/// in the file's length), for bytes that pass for UTF-16 with a stretch of plain text among them a
/// `text_holds_secret` of it, and for bytes that read as no text and are
/// not `vouched`, what [`as_said`] costs for an enrolment file, an EFI image and a picture. Whether bytes
/// read as a secret (`main`'s `put_item`, widened by SECURITY-MODEL, "What counts as secret
/// text"): `faraday-secrets` classifies them, or any other reading of them (without a byte-order
/// mark, as UTF-16 of either order, as Latin-1, with stray bytes as spaces, in lower case), as a
/// kind anyone who has the file can use; or a plain text among bytes that pass for UTF-16 holds a
/// seed, a key or a share; or they are of no kind a reader names and read as no
/// text in any of these forms, so nothing can be said of them, unless a whole read vouches for
/// them: `vouched`, a put's own read of what the file is said to be ([`as_said`]), or else a
/// Secure Boot enrolment file, an EFI image signed by a certificate it carries, or a picture
/// whose every code is a public one. What a picture's file holds beside its drawing is read too
/// ([`picture_tells_secret`]), whoever vouches for its codes.
fn reads_as_secret(c: &Compute, name: &str, bytes: &[u8], kind: FileKind, vouched: bool) -> bool {
    let text = || faraday_codec::readings::reads_as_text(bytes);
    reads_as_secret_with(c, name, bytes, kind, vouched, text)
}

/// [`reads_as_secret`], where `text` says whether the bytes read as text: asked only of a file of
/// no kind that nothing vouches for, so that a caller who needs the answer too works it out once.
fn reads_as_secret_with(
    c: &Compute,
    name: &str,
    bytes: &[u8],
    kind: FileKind,
    vouched: bool,
    text: impl FnOnce() -> bool,
) -> bool {
    if exposure(kind) == Exposure::Secret {
        return true;
    }
    if kind == FileKind::Other && !vouched {
        // What passes for UTF-16 text may be a plain one behind a few odd bytes.
        let secret = if text() {
            plain_among_holds_secret(c, bytes)
        } else {
            ![
                PublicFile::Enrolment,
                PublicFile::EfiImage,
                PublicFile::Picture,
            ]
            .into_iter()
            .any(|what| as_said(c, what, bytes, kind))
        };
        if secret {
            return true;
        }
    }
    if picture_tells_secret(c, bytes) {
        return true;
    }
    reads_otherwise_as_secret(c, name, bytes)
}

/// Whether `bytes` are hex digits alone, white space at the ends aside.
fn only_hex(bytes: &[u8]) -> bool {
    bytes.trim_ascii().iter().all(u8::is_ascii_hexdigit)
}

/// Costs a `text_holds_secret` of each reading of what a PNG file holds beside its drawing, whole
/// and cut at its zero bytes (a text chunk's name ends in one); nothing for any other file. Whether
/// a picture's file carries a secret as text that its drawing does not show: a remark, or bytes
/// after its end. A compressed text is not looked into.
fn picture_tells_secret(c: &Compute, bytes: &[u8]) -> bool {
    faraday_codec::png::beside_the_drawing(bytes)
        .into_iter()
        .flat_map(|aside| {
            // With no zero byte in it, the stretch is its one piece: the same bytes.
            let pieces = aside.contains(&0).then(|| aside.split(|b| *b == 0));
            core::iter::once(aside).chain(pieces.into_iter().flatten())
        })
        .any(|piece| {
            core::str::from_utf8(piece).is_ok_and(|t| text_holds_secret(c, t))
                || faraday_codec::readings::readings(piece)
                    .iter()
                    .any(|t| text_holds_secret(c, t.as_str()))
        })
}

/// The SHA-256 of each Outbox file the person held to save as it is (F129), carried beside the
/// Outbox so that the next scope marks them again. The mark follows the bytes, never the name: a
/// name can be reused by another file.
#[derive(Public, CarryValue, Default)]
pub(crate) struct Marks(Vec<[u8; 32]>);

pub(crate) const SECRET_OUT: CarryName = CarryName::new("session.secret-out", false);

/// The SHA-256 of each picture of the Inbox a lock keeps
/// ([`Pictured::kept`]), carried beside the Inbox: the next scope keeps the picture by it and does
/// not read its codes again (`main`'s `pictures`).
pub(crate) const PUBLIC_PICTURES: CarryName = CarryName::new("session.public-pictures", false);

/// The names of the Inbox's files that were read from a stick, carried beside the Inbox, where no
/// two files have one name: the next scope still knows which files are on a stick, and a file with
/// no name here is on none that is known.
#[derive(Public, CarryValue, Default)]
struct FromStick(Vec<Text>);

const FROM_STICK: CarryName = CarryName::new("session.from-stick", false);

/// Costs, for a picture, a PNG decoded and searched for codes (`Work::PngDecode`) and a
/// `public_code` of each; for an EFI image, an RSA verification per certificate it carries.
/// Whether bytes are the public file they are said to be, by a parse of the whole file and never
/// by a header alone: a PSBT, a transaction, a signed message, a sealed file, a wallet or a share,
/// and a PGP public key or signature, as the reader reads them (anything the reader cannot name,
/// or names by its header alone, is none); Bitcoin Core's import file of a wallet, which the reader
/// does not take in, byte for byte as Faraday writes it; an EFI image signed over all its bytes by a
/// certificate it carries; Secure Boot's enrolment files read whole (`faraday_sb::efi`); a
/// picture whose every code is a public one; a sheet's PDF the session made itself from its
/// text ([`sheet_pdf`]).
fn as_said(c: &Compute, what: PublicFile, bytes: &[u8], kind: FileKind) -> bool {
    match what {
        PublicFile::Psbt => kind == FileKind::Psbt,
        PublicFile::Transaction => kind == FileKind::Transaction,
        PublicFile::SignedMessage => kind == FileKind::Message,
        PublicFile::Sealed => exposure(kind) == Exposure::Sealed,
        PublicFile::EfiImage => matches!(
            faraday_sb::pe::signer(bytes),
            Ok(faraday_sb::pe::Signer::By(_))
        ),
        PublicFile::Picture => faraday_files::qr_in_png(c, bytes)
            .is_ok_and(|codes| !codes.is_empty() && codes.iter().all(|d| public_code(c, d))),
        PublicFile::Wallet => {
            let import = |text| faraday_bip::core_import::is_import_file(c, text);
            matches!(kind, FileKind::Wallet | FileKind::Share)
                || std::str::from_utf8(bytes).is_ok_and(import)
        }
        PublicFile::AccountKey => kind == FileKind::Key,
        PublicFile::Sheet => kind == FileKind::Pdf,
        PublicFile::Gpg => kind == FileKind::Gpg,
        PublicFile::Enrolment => faraday_sb::efi::is_enrolment_file(bytes),
    }
}

/// What a picture's codes say of it.
struct Pictured {
    /// It holds a code, and every code read is a public one ([`PublicFile::Picture`]).
    public: bool,
    /// A lock keeps it: its codes are files of kinds that cannot hold a secret
    /// ([`picture_files`], [`may_be_secret`]), and no code may be in it that was not read.
    kept: bool,
    /// No code was read in it.
    bare: bool,
}

/// Costs a PNG decode, two searches of the picture, a `public_code` of each code, `picture_files`
/// and what [`reads_as_secret`] costs for each file. What the codes of a picture say of it, read
/// from its bytes alone; `None` for bytes that read as no picture. A lock keeps it by `main`'s
/// rule (`picture_holds`): what its codes are as files, and at least one is. An address, a payment
/// request and a Lightning node's id alone are none or text, so that picture is dropped.
fn pictured(c: &Compute, bytes: &[u8]) -> Option<Pictured> {
    let read = faraday_files::codes_in_png(c, bytes).ok()?;
    let public = !read.codes.is_empty() && read.codes.iter().all(|d| public_code(c, d));
    let clean = |file: &Whole| {
        let name = file
            .named()
            .cloned()
            .unwrap_or_else(|| Text::fill("picture.{}", &[file.ext()]));
        let kind = classify(c, &name, file.bytes());
        !may_be_secret(kind) && !reads_as_secret(c, &name, file.bytes(), kind, false)
    };
    let kept = read.whole
        && picture_files(c, &read.codes).is_some_and(|f| !f.is_empty() && f.iter().all(clean));
    Some(Pictured {
        public,
        kept,
        bare: read.codes.is_empty(),
    })
}

/// Costs a PNG decoded and searched for codes of each picture, and a `public_code` of the text.
/// Whether the pictures are the parts of one public text: each holds one code, a part of one
/// transfer, and the parts together give a whole text that is a public code's.
fn public_parts(c: &Compute, files: &[(Text, Bytes)]) -> bool {
    let mut parts = faraday_qr::Assembler::default();
    for (at, (_, bytes)) in files.iter().enumerate() {
        let Ok(codes) = faraday_files::qr_in_png(c, bytes.expose()) else {
            return false;
        };
        let [code] = codes.as_slice() else {
            return false;
        };
        let Ok(text) = core::str::from_utf8(code) else {
            return false;
        };
        match parts.feed(text) {
            faraday_qr::Step::Part { .. } => {}
            // The text is whole with the last picture and not before: none is left over.
            faraday_qr::Step::Done(
                faraday_qr::Arrived::Text(text) | faraday_qr::Arrived::Descriptor(text),
            ) => return at + 1 == files.len() && public_code(c, text.as_bytes()),
            faraday_qr::Step::Done(_)
            | faraday_qr::Step::Refused(_)
            | faraday_qr::Step::NotMine => return false,
        }
    }
    false
}

/// Costs a `sheet_holds_secret` of the text and `faraday_paper::pdf::sheet`. The bytes a put
/// stores: for a sheet ([`PublicFile::Sheet`]), the PDF the session makes from the sheet's text
/// once the text is found to hold no secret (a guard against a bug that would put secret text
/// behind a PDF's header); any other put's bytes as they are. Text that is no sheet, holds a
/// secret, or makes no PDF is refused.
fn sheet_pdf(c: &Compute, bytes: Bytes, admit: &Admit) -> Result<Bytes, Refusal> {
    if !matches!(admit, Admit::Public(PublicFile::Sheet)) {
        return Ok(bytes);
    }
    let text = core::str::from_utf8(bytes.expose()).map_err(|_| Refusal::SecretNotHeld)?;
    if sheet_holds_secret(c, text) {
        return Err(Refusal::SecretNotHeld);
    }
    faraday_paper::pdf::sheet(c, text)
        .map(Bytes::new)
        .map_err(|_| Refusal::SecretNotHeld)
}

/// Costs a classification. Whether a file put in the Outbox goes in, and whether marked as held
/// (05 R21a): a held file only when the person's hold covers these very bytes, and it is marked; a
/// public file only when its bytes are what it is said to be and do not read as a secret. There
/// is no other way in: a file of a format the session cannot tell needs the hold
/// (`Refusal::SecretNotHeld`).
fn admitted(
    c: &Compute,
    name: &str,
    bytes: &Bytes,
    kind: FileKind,
    admit: &Admit,
) -> Result<bool, Refusal> {
    match admit {
        Admit::Held(consent) if consent.covers(&sha256(bytes.expose())) => Ok(true),
        Admit::Public(what)
            if as_said(c, *what, bytes.expose(), kind)
                && !reads_as_secret(c, name, bytes.expose(), kind, true) =>
        {
            Ok(false)
        }
        Admit::Held(_) | Admit::Public(_) => Err(Refusal::SecretNotHeld),
    }
}

/// The files the session holds, and the count of handles it has minted.
#[derive(Default)]
pub(crate) struct Files {
    inbox: List,
    outbox: List,
    next: u32,
    /// What the Inbox's files give together, worked out when files, wallets or keys change
    /// (`refresh`); public facts only, and gone at a lock with the files.
    found: Found,
    /// The vault files of both lists, worked out with `found` (`refresh`) and gone at a lock with
    /// the files.
    vault_files: VaultFiles,
    /// What several of the Inbox's files give only together (a words file and its passphrase
    /// file, the parts of a split seed), worked out when the list of files changes.
    together: Together,
    /// The Inbox's pictures a lock keeps, by handle ([`Pictured::kept`]), told from their bytes
    /// when they were put.
    public_pictures: Vec<FileId>,
    /// The Inbox's files that were read from a stick, by handle.
    from_stick: Vec<FileId>,
    /// Whether each PSBT of the Inbox spends from each loaded wallet, as worked out so far: a
    /// handle's file and a wallet's policy do not change, so each pair is derived once.
    pays: Vec<(FileId, WalletId, bool)>,
}

/// `name` for suffix 1, else `stem-n.ext` (`main`'s `suffixed`).
fn suffixed(name: &str, n: u32) -> Text {
    if n <= 1 {
        return Text::of(name);
    }
    let (stem, ext) = match name.rfind('.') {
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    };
    Text::of(&format!("{stem}-{n}{ext}")) // public text: a file name
}

/// Whether the file `v` is not named `taken`, in letters of either case.
fn same_name_not(v: &FileView, taken: &str) -> bool {
    !v.name.as_str().eq_ignore_ascii_case(taken)
}

/// `name` as a free name in `list`: itself, or `stem-2.ext`, `stem-3.ext` (`main`'s one
/// case-insensitive name finder).
fn free_name(list: &List, name: &str) -> Text {
    if list.named(name).is_none() {
        return Text::of(name);
    }
    let (stem, ext) = match name.rfind('.') {
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    };
    let mut n: u32 = 2;
    loop {
        let candidate = format!("{stem}-{n}{ext}"); // public text: a file name
        if list.named(&candidate).is_none() {
            return Text::of(&candidate);
        }
        n = n.saturating_add(1);
    }
}

impl Files {
    pub(crate) fn inbox(&self) -> &[FileView] {
        &self.inbox.views
    }

    pub(crate) fn outbox(&self) -> &[FileView] {
        &self.outbox.views
    }

    /// The length of the bytes of file `id`, in either list.
    pub(crate) fn len_of(&self, id: FileId) -> Option<usize> {
        let (list, at) = lists(self, id)?;
        Some(list.bytes[at].expose().len())
    }

    /// The SHA-256 of a file put in the Outbox, moved to the Inbox since or not; `None` for a vault, for
    /// a file that holds a secret and for one that came into the Inbox.
    pub(crate) fn file_sha(&self, id: FileId) -> Option<[u8; 32]> {
        let (list, at) = lists(self, id)?;
        list.shas[at]
    }

    /// What the PSBT `id` said when it came in; `None` for any other file.
    pub(crate) fn psbt_seen(&self, id: FileId) -> Option<&faraday_psbt::verify::PsbtSeen> {
        let (list, at) = lists(self, id)?;
        list.gives[at].psbt()
    }

    /// How many signatures the PSBT `id` carried when it came in; `None` for any other file.
    pub(crate) fn signatures_of(&self, id: FileId) -> Option<usize> {
        self.psbt_seen(id).map(|seen| seen.sigs)
    }

    /// How many keys the wallet the file `id` describes has; `None` for any other file.
    pub(crate) fn keys_of(&self, id: FileId) -> Option<usize> {
        let (list, at) = lists(self, id)?;
        list.gives[at].wallet_keys()
    }

    /// What the file `id` is to Check a timestamp, as told when it came in.
    pub(crate) fn timestamp_file(&self, id: FileId) -> TimestampFile {
        lists(self, id)
            .map(|(list, at)| list.gives[at].timestamp)
            .unwrap_or_default()
    }

    /// The bytes of the file `id` where it is a whole proof or a block header, in a wiping buffer
    /// of their own; no byte of any other file (`session::ReadTimestamp`).
    pub(crate) fn timestamp_bytes(&self, id: FileId) -> Result<Bytes, Refusal> {
        let told = self.timestamp_file(id);
        let bytes = self.take(id).ok_or(Refusal::NoSuchFile)?;
        if told.header || told.proof == Some(ProofFile::Whole) {
            Ok(bytes)
        } else {
            Err(Refusal::SecretNotHeld)
        }
    }

    /// What the Inbox's files give together, as of the last `refresh`.
    pub(crate) fn found(&self) -> &Found {
        &self.found
    }

    /// The vault files of both lists, as of the last `refresh`.
    pub(crate) fn vault_files(&self) -> &VaultFiles {
        &self.vault_files
    }

    /// `name`, or the first free name beside it in the Outbox ([`free_name`]).
    pub(crate) fn outbox_free_name(&self, name: &str) -> Text {
        free_name(&self.outbox, name)
    }

    /// Costs a script derivation for each place stated by a PSBT, once for each PSBT and loaded
    /// wallet. Puts what the Inbox's files gave together with the session's wallets and keys
    /// again (each file was read when it came in); asked when any of the three changes.
    pub(crate) fn refresh(&mut self, c: &Compute, wallets: &[WalletView], keys: &Keys) {
        let files: Vec<_> = self.inbox.views.iter().zip(&self.inbox.gives).collect();
        self.found = found::assemble(&files, wallets, keys, &self.together);
        self.found.psbts = files
            .iter()
            .filter_map(|(view, gives)| gives.psbt().map(|seen| (view.id, seen.txid)))
            .collect();
        self.found.to_sign = found::to_sign(c, &files, wallets, keys, &mut self.pays);
        let mut vaults = self
            .inbox
            .views
            .iter()
            .chain(&self.outbox.views)
            .filter(|f| f.kind == FileKind::Vault);
        self.vault_files = match (vaults.next(), vaults.next()) {
            (None, _) => VaultFiles::None,
            (Some(one), None) => VaultFiles::One(one.name.clone()),
            (Some(_), Some(_)) => VaultFiles::Several,
        };
    }

    /// Costs a PBKDF2 for each words and passphrase file pair and each split seed that adds up.
    /// What the Inbox's files give together, worked out again: asked whenever the list of Inbox
    /// files or a name in it changes.
    pub(crate) fn read_together(&mut self, c: &Compute) {
        let files: Vec<_> = self.inbox.views.iter().zip(&self.inbox.bytes).collect();
        self.together = together::read(c, &files);
    }

    fn mint(&mut self) -> FileId {
        let id = FileId::minted(self.next);
        self.next = self.next.saturating_add(1);
        id
    }

    /// Takes the files the last build carried, each read again once: of the Inbox, those of kinds
    /// that cannot hold a secret and the pictures whose mark says the last build kept them; of the
    /// Outbox, every one that was held or does not read as a secret. The lists of marks, and which
    /// files were read from a stick, are entries of `from`.
    pub(crate) fn carried(
        c: &Compute,
        network: Network,
        from: &mut Carried,
        files_in: &mut CarriedFiles,
    ) -> Files {
        let mut files = Files::default();
        let pictures: Marks = from.take(PUBLIC_PICTURES).unwrap_or_default();
        let FromStick(read) = from.take(FROM_STICK).unwrap_or_default();
        for (name, bytes) in files_in.take_files(FileBox::Inbox) {
            let from_stick = read.contains(&name);
            let kind = classify(c, name.as_str(), bytes.expose());
            // What was carried was public; a file that now reads as one that may hold a secret
            // is not kept.
            let picture = kind == FileKind::Other
                && !pictures.0.is_empty()
                && pictures.0.contains(&sha256(bytes.expose()));
            if picture || !may_be_secret(kind) {
                let mut gave = found::read(c, name.as_str(), bytes.expose(), kind);
                gave.timestamp = timestamp::read(c, network, bytes.expose(), false);
                let id = files.add(FileBox::Inbox, name, bytes, kind);
                if picture {
                    files.public_pictures.push(id);
                }
                if from_stick {
                    files.from_stick.push(id);
                }
                if let Some(at) = files.inbox.place(id) {
                    files.inbox.gives[at] = gave;
                }
            }
        }
        files.read_together(c);
        let marks: Marks = from.take(SECRET_OUT).unwrap_or_default();
        for (name, bytes) in files_in.take_files(FileBox::Outbox) {
            let kind = classify(c, name.as_str(), bytes.expose());
            // A file the person held for these bytes keeps its mark; one that reads as a secret
            // without a hold has no consent and is dropped here (`bytes` wipes as it drops).
            let secret = marks.0.contains(&sha256(bytes.expose()));
            if !secret && reads_as_secret(c, name.as_str(), bytes.expose(), kind, false) {
                continue;
            }
            let id = files.add_outbox(c, name, bytes, kind);
            if secret && let Some(at) = files.outbox.place(id) {
                files.outbox.hold_secret(at);
            }
        }
        files
    }

    /// Costs a `read_wallet` for a wallet's file. A file added to the Outbox, with the wallet one that
    /// holds no secret describes, which its menu asks; no other file there is read for what it gives.
    fn add_outbox(&mut self, c: &Compute, name: Text, bytes: Bytes, kind: FileKind) -> FileId {
        let gives = if kind == FileKind::Wallet {
            found::read(c, name.as_str(), bytes.expose(), kind)
        } else {
            Gives::default()
        };
        let sha = (kind != FileKind::Vault).then(|| sha256(bytes.expose()));
        let id = self.add(FileBox::Outbox, name, bytes, kind);
        if let Some(at) = self.outbox.place(id) {
            self.outbox.gives[at] = gives;
            self.outbox.shas[at] = sha;
        }
        id
    }

    pub(crate) fn add(&mut self, to: FileBox, name: Text, bytes: Bytes, kind: FileKind) -> FileId {
        let id = self.mint();
        let list = match to {
            FileBox::Inbox => &mut self.inbox,
            FileBox::Outbox => &mut self.outbox,
        };
        let name = free_name(list, name.as_str());
        list.push(
            FileView {
                id,
                name,
                kind,
                secret: false,
            },
            bytes,
        );
        id
    }

    /// Costs a classification, for a vault a read of its header, for a file that starts as a proof
    /// a `Proof::parse` ([`timestamp::read`]). By the clock, in a release build on the build
    /// machine: 0.2 to 0.5 s for a binary file of 18 MiB, 0.14 s for a picture of 4 MB, and 0.14 to
    /// 1.2 s, by what is written, for each MiB a picture of public codes holds beside its drawing
    /// ([`picture_tells_secret`]).
    /// A file that came from a stick or a scan (`main`'s `put_item` into the Inbox). A file of a
    /// name the Inbox has, in letters
    /// of either case, with the same bytes, is that file read again: nothing changes. With other
    /// bytes it is kept under the first free `stem-2.ext` and the answer says so. A file `main`
    /// takes for a vault by its length and tag (`is_vault_file`) whose own header does not read
    /// is an ordinary file: it is not offered as a vault. A file that reads as a secret is held
    /// as one, so that a lock drops it. What the file is to Check a timestamp is told here once
    /// ([`timestamp::read`]); a binary file held as a secret may be compared unless a code was
    /// read in it.
    pub(crate) fn put_inbox(
        &mut self,
        c: &Compute,
        network: Network,
        name: &Text,
        bytes: Bytes,
        scanned: bool,
    ) -> Arrived {
        let arrived = self.read_in(c, network, name, bytes, scanned);
        // The same file read from a stick after a scan of it is on that stick from then on.
        if !scanned && !self.read_from_stick(arrived.file) {
            self.from_stick.push(arrived.file);
        }
        arrived
    }

    /// Whether file `id` was read from a stick.
    pub(crate) fn read_from_stick(&self, id: FileId) -> bool {
        self.from_stick.contains(&id)
    }

    /// Costs what [`Files::put_inbox`] does, whose work this is.
    fn read_in(
        &mut self,
        c: &Compute,
        network: Network,
        name: &Text,
        bytes: Bytes,
        scanned: bool,
    ) -> Arrived {
        if let Some(at) = self.inbox.named(name.as_str())
            && self.inbox.bytes[at].expose() == bytes.expose()
        {
            return Arrived {
                file: self.inbox.views[at].id,
                name: self.inbox.views[at].name.clone(),
                how: Arrival::Already,
            };
        }
        let mut kind = classify(c, name.as_str(), bytes.expose());
        if kind == FileKind::Vault && faraday_vault::file::inspect(bytes.expose()).is_err() {
            kind = FileKind::Other;
        }
        // `main`'s `hex_code_is_text`: a scanned code of hex digits is no key to load, and a lock
        // drops it as it does any text.
        let hash = scanned && kind == FileKind::KeyLine && only_hex(bytes.expose());
        if hash {
            kind = FileKind::Text;
        }
        // A picture is what its codes hold: one whose every code is public is vouched for by that
        // read, one a lock keeps is too, and any other is held as a secret.
        let picture = (kind == FileKind::Other)
            .then(|| pictured(c, bytes.expose()))
            .flatten();
        let read = core::cell::OnceCell::new();
        let text = || *read.get_or_init(|| faraday_codec::readings::reads_as_text(bytes.expose()));
        let secret = match &picture {
            Some(p) if !p.public && !p.kept => true,
            // In capitals too, which the readings below put in small letters and read as a key's
            // line.
            _ if hash => false,
            vouch => {
                let vouched = vouch.is_some();
                reads_as_secret_with(c, name.as_str(), bytes.expose(), kind, vouched, text)
            }
        };
        // A file held as a secret is anything to Check a timestamp only where it is of no kind and
        // reads as no text: a words file can pass for a header on Regtest. A picture that was
        // decoded is none.
        let told = !secret || kind == FileKind::Other && (picture.is_some() || !text());
        let timestamp = if !told {
            TimestampFile::default()
        } else {
            TimestampFile {
                compared: secret && picture.as_ref().is_none_or(|p| p.bare),
                ..timestamp::read(c, network, bytes.expose(), secret)
            }
        };
        let taken = self.inbox.named(name.as_str()).is_some();
        let file = self.add(FileBox::Inbox, name.clone(), bytes, kind);
        let Some(at) = self.inbox.place(file) else {
            return Arrived {
                file,
                name: name.clone(),
                how: Arrival::Listed,
            };
        };
        self.inbox.views[at].secret = secret;
        if !secret && picture.is_some_and(|p| p.kept) {
            self.public_pictures.push(file);
        }
        self.inbox.gives[at] = found::read(c, name.as_str(), self.inbox.bytes[at].expose(), kind);
        self.inbox.gives[at].timestamp = timestamp;
        self.read_together(c);
        Arrived {
            file,
            name: self.inbox.views[at].name.clone(),
            how: if taken {
                Arrival::Renamed
            } else {
                Arrival::Listed
            },
        }
    }

    /// Costs a classification. A file waiting to go to a stick. One of the same name, in letters
    /// of either case, is replaced by it (`main`'s `put_item`); the same file again is not
    /// listed twice. A file goes in only as `admit` lets it ([`admitted`]): a held one is kept
    /// marked, and anything else is refused.
    pub(crate) fn put_outbox(
        &mut self,
        c: &Compute,
        name: &Text,
        bytes: Bytes,
        admit: &Admit,
    ) -> Result<Put, Refusal> {
        let bytes = sheet_pdf(c, bytes, admit)?;
        let kind = classify(c, name.as_str(), bytes.expose());
        let secret = admitted(c, name.as_str(), &bytes, kind, admit)?;
        Ok(self.put_over(c, name.clone(), bytes, kind, secret))
    }

    /// A file let in, put in the Outbox over its namesake; the same file again changes nothing.
    fn put_over(
        &mut self,
        c: &Compute,
        name: Text,
        bytes: Bytes,
        kind: FileKind,
        secret: bool,
    ) -> Put {
        let mut replaced = None;
        if let Some(at) = self.outbox.named(name.as_str()) {
            let same = self.outbox.bytes[at].expose() == bytes.expose();
            if same && self.outbox.views[at].secret == secret {
                return Put {
                    file: self.outbox.views[at].id,
                    replaced: None,
                    changed: false,
                };
            }
            replaced = Some(self.outbox.views[at].id);
            self.outbox.remove(at);
        }
        let file = self.add_outbox(c, name, bytes, kind);
        if secret && let Some(at) = self.outbox.place(file) {
            self.outbox.hold_secret(at);
        }
        Put {
            file,
            replaced,
            changed: true,
        }
    }

    /// Costs what `public_parts` costs, and a classification and a `reads_as_secret` of each file.
    /// The pictures of one public text's parts, put as [`Files::put_outbox`] puts a file, a
    /// namesake of each replaced; where the parts together are no public text, or one picture's own
    /// bytes read as a secret, none is put.
    pub(crate) fn put_outbox_parts(
        &mut self,
        c: &Compute,
        files: Vec<(Text, Bytes)>,
    ) -> Result<Vec<Put>, Refusal> {
        if !public_parts(c, &files) {
            return Err(Refusal::SecretNotHeld);
        }
        let kinds: Vec<FileKind> = files
            .iter()
            .map(|(name, bytes)| classify(c, name.as_str(), bytes.expose()))
            .collect();
        if files.iter().zip(&kinds).any(|((name, bytes), kind)| {
            reads_as_secret(c, name.as_str(), bytes.expose(), *kind, true)
        }) {
            return Err(Refusal::SecretNotHeld);
        }
        Ok(files
            .into_iter()
            .zip(kinds)
            .map(|((name, bytes), kind)| self.put_over(c, name, bytes, kind, false))
            .collect())
    }

    /// Costs a classification. A file waiting to go to a stick that goes beside a different file
    /// of its name and never over it (`main`'s `put_outbox_beside`): the name is the first free
    /// one of `name`, `stem-2.ext`, `stem-3.ext`, found and taken in this one change, so no other
    /// put lands between. A file of that name holding the same bytes (and the same hold) is left
    /// as it is and answered. It goes in only as in [`Files::put_outbox`].
    pub(crate) fn put_outbox_beside(
        &mut self,
        c: &Compute,
        name: &Text,
        bytes: Bytes,
        admit: &Admit,
    ) -> Result<Placed, Refusal> {
        let bytes = sheet_pdf(c, bytes, admit)?;
        let kind = classify(c, name.as_str(), bytes.expose());
        let secret = admitted(c, name.as_str(), &bytes, kind, admit)?;
        // `main` compared the name as it is written, not in letters of either case.
        if let Some(at) = self
            .outbox
            .views
            .iter()
            .position(|v| v.name.as_str() == name.as_str())
            && self.outbox.bytes[at].expose() == bytes.expose()
            && self.outbox.views[at].secret == secret
        {
            return Ok(Placed {
                file: self.outbox.views[at].id,
                name: self.outbox.views[at].name.clone(),
                changed: false,
            });
        }
        let file = self.add_outbox(c, name.clone(), bytes, kind);
        let at = self.outbox.place(file);
        if secret && let Some(at) = at {
            self.outbox.hold_secret(at);
        }
        let name = at.map_or_else(|| name.clone(), |at| self.outbox.views[at].name.clone());
        Ok(Placed {
            file,
            name,
            changed: true,
        })
    }

    /// Costs a classification and a SHA-256 of each file of the name tried. A file waiting to go
    /// to a stick that replaces its own earlier copy and nothing else (`main`'s seal, ca8d2fddb):
    /// the Outbox's file of `name` (in letters of either case) is replaced when its SHA-256 is
    /// among `copies`; any other file keeps its name and this one takes the first of `name`,
    /// `stem-2.ext`, `stem-3.ext` that is free in the Outbox and in the Inbox, or held in the
    /// Outbox by one of `copies`, which it replaces. The replaced file is answered as gone; the
    /// put is refused as in [`Files::put_outbox`] before anything is taken out.
    pub(crate) fn put_outbox_over(
        &mut self,
        c: &Compute,
        name: &Text,
        bytes: Bytes,
        admit: &Admit,
        copies: &[[u8; 32]],
    ) -> Result<Put, Refusal> {
        let bytes = sheet_pdf(c, bytes, admit)?;
        let kind = classify(c, name.as_str(), bytes.expose());
        let secret = admitted(c, name.as_str(), &bytes, kind, admit)?;
        let copy =
            |this: &Files, at: usize| copies.contains(&sha256(this.outbox.bytes[at].expose()));
        let mut n = 1;
        let (taken, replaced) = loop {
            let taken = suffixed(name.as_str(), n);
            match self.outbox.named(taken.as_str()) {
                Some(at) if copy(self, at) => break (taken, Some(at)),
                Some(_) => {}
                None if self.inbox.named(taken.as_str()).is_none() => break (taken, None),
                None => {}
            }
            n += 1;
        };
        let replaced = replaced.map(|at| {
            let id = self.outbox.views[at].id;
            self.outbox.remove(at);
            id
        });
        let file = self.add_outbox(c, taken, bytes, kind);
        if secret && let Some(at) = self.outbox.place(file) {
            self.outbox.hold_secret(at);
        }
        Ok(Put {
            file,
            replaced,
            changed: true,
        })
    }

    /// Costs a classification of each file. A pair of files that share a stem goes beside the
    /// Outbox's and Files' (`main`'s `put_outbox_pair_beside_files`): the first suffix (none,
    /// `-2`, `-3`, ...) at which each name is free in the Outbox and in the Inbox, in letters of
    /// either case, or held by a file of the same bytes, is used for both, so the pair keeps one
    /// stem. A file of the same bytes already waiting in the Outbox under the name is left as it
    /// is. The picture goes in as a public code's ([`PublicFile::Picture`]) and the file as
    /// `admit` lets it, as in [`Files::put_outbox`]; where either is refused nothing is put.
    pub(crate) fn put_outbox_pair_beside(
        &mut self,
        c: &Compute,
        png: Option<(Text, Bytes)>,
        file: (Text, Bytes),
        admit: &Admit,
    ) -> Result<(Option<Placed>, Placed), Refusal> {
        let picture = Admit::Public(PublicFile::Picture);
        let admits: Vec<&Admit> = png.iter().map(|_| &picture).chain([admit]).collect();
        let files: Vec<(Text, Bytes)> = png.into_iter().chain([file]).collect();
        let has_png = files.len() == 2;
        // Each file's own mark, in the order of `files`.
        let mut marks = Vec::new();
        for ((name, bytes), admit) in files.iter().zip(admits) {
            let kind = classify(c, name.as_str(), bytes.expose());
            marks.push(admitted(c, name.as_str(), bytes, kind, admit)?);
        }
        // A name is free when no file of the Outbox holds it, or the one that does is the same
        // file (the same bytes and the same hold), and when no Inbox file of other bytes holds it.
        let fits = |n: u32, this: &Files| {
            files.iter().zip(&marks).all(|((name, bytes), &secret)| {
                let taken = suffixed(name.as_str(), n);
                let same = |v: &FileView, b: &Bytes| {
                    !v.name.as_str().eq_ignore_ascii_case(taken.as_str())
                        || b.expose() == bytes.expose()
                };
                this.outbox
                    .views
                    .iter()
                    .zip(&this.outbox.bytes)
                    .all(|(v, b)| same(v, b) && (v.secret == secret || same_name_not(v, &taken)))
                    && this
                        .inbox
                        .views
                        .iter()
                        .zip(&this.inbox.bytes)
                        .all(|(v, b)| same(v, b))
            })
        };
        let mut n = 1;
        while !fits(n, self) {
            n += 1;
        }
        let mut placed = Vec::new();
        for ((name, bytes), secret) in files.into_iter().zip(marks) {
            let name = suffixed(name.as_str(), n);
            // The same file waiting, in either case of its name, is left as it is.
            if let Some(at) = self.outbox.named(name.as_str())
                && self.outbox.bytes[at].expose() == bytes.expose()
                && self.outbox.views[at].secret == secret
            {
                placed.push(Placed {
                    file: self.outbox.views[at].id,
                    name: self.outbox.views[at].name.clone(),
                    changed: false,
                });
                continue;
            }
            let kind = classify(c, name.as_str(), bytes.expose());
            let file = self.add_outbox(c, name.clone(), bytes, kind);
            let at = self.outbox.place(file);
            if secret && let Some(at) = at {
                self.outbox.hold_secret(at);
            }
            placed.push(Placed {
                file,
                name: at.map_or(name, |at| self.outbox.views[at].name.clone()),
                changed: true,
            });
        }
        let file = placed.pop().ok_or(Refusal::NoSuchFile)?;
        Ok((has_png.then(|| placed.pop()).flatten(), file))
    }

    /// The bytes of file `id`, in a wiping buffer of their own; the file stays. `None` for a file
    /// that is not here.
    pub(crate) fn take(&self, id: FileId) -> Option<Bytes> {
        let (list, at) = lists(self, id)?;
        Some(Bytes::new(list.bytes[at].expose().clone()))
    }

    /// The size of file `id` and whether it is held, for `held::start`.
    pub(crate) fn size_of(&self, id: FileId) -> Option<usize> {
        let (list, at) = lists(self, id)?;
        Some(list.bytes[at].expose().len())
    }

    /// What file `id` is to the digest (see `session::HeldIsDigest`): read in place, nothing
    /// copied and nothing given out. Costs a pass over the file (`held::compare`).
    pub(crate) fn is_digest(
        &self,
        c: &Compute,
        id: FileId,
        kind: HeldHash,
        digest: &[u8],
    ) -> HeldDigest {
        match lists(self, id) {
            Some((list, at)) => crate::held::compare(c, list.bytes[at].expose(), kind, digest),
            None => HeldDigest::Gone,
        }
    }

    /// File `id`'s bytes for a job, in a wiping buffer of their own that the job drops.
    pub(crate) fn copy_for_job(&self, id: FileId) -> Option<Bytes> {
        self.take(id)
    }

    /// File `id` goes, its bytes wiped. Whether it was here.
    pub(crate) fn remove(&mut self, c: &Compute, id: FileId) -> bool {
        let went = [&mut self.inbox, &mut self.outbox]
            .into_iter()
            .find_map(|list| list.place(id).map(|at| list.remove(at)))
            .is_some();
        if went {
            self.read_together(c);
        }
        went
    }

    /// File `id` is called `name` from now on: refused for a file that is not here, and for a
    /// name another file of its list has, in letters of either case. The syntax of a name is
    /// the Files feature's.
    pub(crate) fn rename(&mut self, c: &Compute, id: FileId, name: &Text) -> Result<(), Refusal> {
        let renamed = 'named: {
            for list in [&mut self.inbox, &mut self.outbox] {
                let Some(at) = list.place(id) else {
                    continue;
                };
                if list.named(name.as_str()).is_some_and(|other| other != at) {
                    break 'named Err(Refusal::NameTaken(name.clone()));
                }
                list.views[at].name = name.clone();
                break 'named Ok(());
            }
            Err(Refusal::NoSuchFile)
        };
        if renamed.is_ok() {
            self.read_together(c);
        }
        renamed
    }

    /// Outbox file `id` was written to the stick as `sha` says: it goes from the Outbox, its bytes
    /// wiped. Refused when the bytes held are not those written.
    pub(crate) fn mark_written(&mut self, id: FileId, sha: &Sha256) -> Result<(), Refusal> {
        let Some(at) = self.outbox.place(id) else {
            return Err(Refusal::NoSuchFile);
        };
        if sha256(self.outbox.bytes[at].expose()) != sha.0 {
            return Err(Refusal::OtherBytes(self.outbox.views[at].name.clone()));
        }
        self.outbox.remove(at);
        Ok(())
    }

    /// Outbox file `id` goes to the Inbox as it is, under its own id and with its secret mark, in the
    /// place of a file of its name there, which goes, wiped (`main`'s `flow_finish`). Which file went.
    /// A picture of the Outbox that is no secret was put there as public, so a lock keeps it.
    pub(crate) fn move_to_files(
        &mut self,
        c: &Compute,
        id: FileId,
    ) -> Result<Option<FileId>, Refusal> {
        let at = self.outbox.place(id).ok_or(Refusal::NoSuchFile)?;
        let (view, bytes, gives, sha) = (
            self.outbox.views.remove(at),
            self.outbox.bytes.remove(at),
            self.outbox.gives.remove(at),
            self.outbox.shas.remove(at),
        );
        let over = self.inbox.named(view.name.as_str()).map(|old| {
            let gone = self.inbox.views[old].id;
            self.inbox.remove(old);
            gone
        });
        if view.kind == FileKind::Other && !view.secret {
            self.public_pictures.push(id);
        }
        self.inbox.push(view, bytes);
        if let (Some(last), Some(of)) = (self.inbox.gives.last_mut(), self.inbox.shas.last_mut()) {
            (*last, *of) = (gives, sha);
        }
        self.read_together(c);
        Ok(over)
    }

    /// Whether the Outbox holds a sealed vault: the only copy of what the vault holds.
    pub(crate) fn holds_sealed_vault(&self) -> bool {
        self.outbox.views.iter().any(|v| v.kind == FileKind::Vault)
    }

    /// Whether a file of the Inbox is one a lock drops.
    pub(crate) fn drops(&self) -> bool {
        AtLock::holds(self).session
    }

    /// Whether a lock drops this file of the Inbox: one held as a secret, and one of a kind that
    /// may be one unless it is a picture whose every code was read and is public (`main`'s
    /// `dropped_at_lock`).
    fn dropped_at_lock(&self, view: &FileView) -> bool {
        view.secret || (may_be_secret(view.kind) && !self.public_pictures.contains(&view.id))
    }

    /// What one build leaves the next: each file of the Outbox, and each of the Inbox that a lock
    /// does not drop, its bytes moved. The Inbox's other files are dropped, wiped
    /// (`main`'s `dropped_at_lock`). The Outbox holds only files the person held for or public
    /// files said by kind (R21a), so a secret crosses only where the person held the button for it.
    pub(crate) fn carry(&mut self, into: &mut Carried, files: &mut CarriedFiles) {
        let inbox = core::mem::take(&mut self.inbox);
        let mut pictures = Marks::default();
        let mut read = FromStick::default();
        for (view, bytes) in inbox.views.into_iter().zip(inbox.bytes) {
            if self.dropped_at_lock(&view) {
                continue;
            }
            if self.public_pictures.contains(&view.id) {
                pictures.0.push(sha256(bytes.expose()));
            }
            if self.from_stick.contains(&view.id) {
                read.0.push(view.name.clone());
            }
            files.put_file(FileBox::Inbox, view.name, bytes);
        }
        if !read.0.is_empty() {
            into.put(FROM_STICK, &read);
        }
        if !pictures.0.is_empty() {
            into.put(PUBLIC_PICTURES, &pictures);
        }
        let outbox = core::mem::take(&mut self.outbox);
        let mut marks = Marks::default();
        for (view, bytes) in outbox.views.into_iter().zip(outbox.bytes) {
            if view.secret {
                marks.0.push(sha256(bytes.expose()));
            }
            files.put_file(FileBox::Outbox, view.name, bytes);
        }
        if !marks.0.is_empty() {
            into.put(SECRET_OUT, &marks);
        }
    }
}

impl AtLock for Files {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    /// A file of the Inbox that a lock drops is something the lock loses.
    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: false,
            session: self.inbox.views.iter().any(|v| self.dropped_at_lock(v)),
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    fn hide(&mut self) {}

    /// Every file of both lists goes, its bytes wiped: what is to cross the lock was moved into
    /// the carry first.
    fn at_lock(&mut self) {
        self.inbox = List::default();
        self.outbox = List::default();
        self.found = Found::default();
        self.vault_files = VaultFiles::None;
        self.together = Together::default();
        self.public_pictures = Vec::new();
        self.from_stick = Vec::new();
        self.pays = Vec::new();
    }
}
