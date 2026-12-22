//! What the intake scanner and the files it puts in Files do (`main`'s `intake_key_part`,
//! `spend_backup_intake_file`, `spend_backup_auto_wallet`): the decisions, from facts the caller
//! reads. The words and the effects are the screens'.

use faraday_kernel::session::FileKind;

use crate::tab::Route;

/// The form of a key part the intake scanner read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PartForm {
    /// A SLIP-39 share.
    Slip39,
    /// A Codex32 share.
    Codex32,
}

impl PartForm {
    /// The form's code in the forms registry.
    #[must_use]
    pub fn code(self) -> u8 {
        match self {
            PartForm::Slip39 => faraday_forms::Form::Slip39.code(),
            PartForm::Codex32 => faraday_forms::Form::Codex32.code(),
        }
    }
}

/// What the scanner does with a code that may be a part of a key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PartRead {
    /// Neither a SLIP-39 share nor a codex32 string: not a part.
    NotAPart,
    /// A part, with keys not loadable now: the sheet says so (`keys_load` text) and takes none.
    KeysCannotLoad,
    /// A part: Add a key opens on this form with it in, and returns here once the key is put
    /// together.
    Take(PartForm),
}

/// The form `bytes` are a part of, if they parse: a SLIP-39 share (read in lower case) or a codex32
/// string as given, since BIP 93 refuses mixed case.
#[must_use]
pub fn part_form(bytes: &[u8]) -> Option<PartForm> {
    let text = String::from_utf8_lossy(bytes);
    let given = text.trim();
    let lower: String = given.chars().flat_map(char::to_lowercase).collect();
    if faraday_bip::slip39::Share::parse(&lower).is_ok() {
        Some(PartForm::Slip39)
    } else if faraday_bip::codex32::Codex32::parse(given).is_ok() {
        Some(PartForm::Codex32)
    } else {
        None
    }
}

/// A code read by the intake scanner or Home's Scan, when keys may or may not load. (My seed
/// makes my wallet takes a part into its own form before this, in the composite.)
#[must_use]
pub fn part_read(bytes: &[u8], may_load_keys: bool) -> PartRead {
    match part_form(bytes) {
        None => PartRead::NotAPart,
        Some(_) if !may_load_keys => PartRead::KeysCannotLoad,
        Some(form) => PartRead::Take(form),
    }
}

/// What a file the intake scanner put in Files is taken as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileTaken {
    /// A wallet file with a described wallet open already: said, and not taken.
    DescriptionRead,
    /// A wallet file with no description loaded: the wallet opens from it.
    UseWallet,
    /// A split sheet: the sheets merge as they are read.
    Sheet,
    /// A public key: it shows the wallet and cannot sign.
    PublicKey,
    /// A transaction to sign, kept for later.
    Transaction,
    /// Any other file: only said to be in Files.
    InFiles,
}

/// How a file of `kind` is taken, with a wallet ready (chosen) and whether it is a described one.
#[must_use]
pub fn file_taken(kind: FileKind, ready: bool, described: bool) -> FileTaken {
    match kind {
        FileKind::Wallet if ready && described => FileTaken::DescriptionRead,
        FileKind::Wallet => FileTaken::UseWallet,
        FileKind::Share => FileTaken::Sheet,
        FileKind::Key | FileKind::KeyWithSecret => FileTaken::PublicKey,
        FileKind::Psbt => FileTaken::Transaction,
        _ => FileTaken::InFiles,
    }
}

/// Rebuild from the split sheets only when no wallet is ready and they merge whole.
#[must_use]
pub fn may_rebuild(ready: bool, whole: bool) -> bool {
    !ready && whole
}

/// A wallet file in Files, for the auto-open: its place, the form that says which wallet it
/// describes (files that describe one wallet in several forms count once) and whether it came in
/// on What do you have?.
pub struct WalletFile<K> {
    /// The file's place in Files.
    pub index: usize,
    /// The form that says which wallet the file describes.
    pub same: K,
    /// Whether the file came in on What do you have?.
    pub came: bool,
}

/// What the tab opens by itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AutoOpen {
    /// Nothing is opened.
    Nothing,
    /// The one wallet file.
    Use(usize),
    /// No wallet file: the split sheets, if they add up.
    Rebuild,
}

/// With no wallet open yet, the description in Files opens by itself when there is just one: one
/// wallet file, or split sheets that add up. Never on the paper route's files not brought in
/// here, the vault route only when every open vault's keys are seeds (`vaults_all_seeds`, false
/// with none open), and only one wallet file; several wait for the person to choose.
#[must_use]
pub fn auto_open<K: PartialEq>(
    route: Option<Route>,
    session_has_wallets: bool,
    vaults_all_seeds: bool,
    files: Vec<WalletFile<K>>,
) -> AutoOpen {
    if session_has_wallets {
        return AutoOpen::Nothing;
    }
    let all = match route {
        Some(Route::Paper) => false,
        Some(Route::Vault) if vaults_all_seeds => true,
        Some(Route::Vault | Route::Words) | None => return AutoOpen::Nothing,
    };
    let mut one: Vec<WalletFile<K>> = Vec::new();
    for f in files {
        if (all || f.came) && !one.iter().any(|x| x.same == f.same) {
            one.push(f);
        }
    }
    match one.as_slice() {
        [only] => AutoOpen::Use(only.index),
        [] => AutoOpen::Rebuild,
        _ => AutoOpen::Nothing,
    }
}
