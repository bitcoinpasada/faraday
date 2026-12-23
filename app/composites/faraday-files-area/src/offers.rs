//! What a file's menu offers beyond Rename, Details and Remove: the per-kind offers of `main`'s
//! `items::offer` and of the Outbox row's menu. Each opens another feature's page for the file,
//! which this composite asks for with an out (`Out::Open`); the page that answers is the
//! parent's to route.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{FileKind, FileView, Found, SpendOpen, WaitingItem};
use faraday_kernel::vaults::FileIs;
use faraday_kernel::{FileId, Public, View};
use faraday_strings::EN;
use faraday_text::Text;

/// One thing a file's menu opens, for the file it names. A file's handle goes up, never its bytes.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Offer {
    /// Sign the PSBT: its Spend flow opens on it.
    Sign(FileId),
    /// Decode the transaction or PSBT.
    Decode(FileId),
    /// Check a signer against the PSBT or transaction.
    CheckSigner(FileId),
    /// Load the wallet the file describes.
    LoadWallet(FileId),
    /// Check the wallet file as a multisig setup: Check a multisig setup opens on it.
    CheckSetup(FileId),
    /// Spend from the wallet file as a backup.
    SpendFromBackup(FileId),
    /// Make a wallet with the account key the file holds.
    UseKey(FileId),
    /// Load the key the file holds (a key line, or the seed words).
    LoadKey(FileId),
    /// Restore from the seed file.
    Restore(FileId),
    /// Restore the GPG key the public key is for, from its paperkey.
    RestoreGpg(FileId),
    /// Spend from the seed words.
    SpendFromWords(FileId),
    /// Check a backup against the seed file.
    CheckBackup(FileId),
    /// Restore the wallet from the share files together.
    RestoreShares,
    /// Check the signed message.
    CheckMessage(FileId),
    /// Sign the text file's words as a message.
    SignMessage(FileId),
    /// Check an address against a loaded wallet, for the text file.
    CheckAddress(FileId),
    /// Open the Krux code file.
    OpenCode(FileId),
    /// Read the Bitcoin Core wallet file.
    ReadWallet(FileId),
    /// Add the file to the open vault.
    AddToVault(FileId),
    /// Show the file as QR codes.
    ShowQr(FileId),
    /// Back up the loaded wallet the file describes.
    BackUp(FileId),
    /// Make a wallet of the seed the file makes (the Inbox panel's Make it a wallet).
    MakeWallet(FileId, Fingerprint),
    /// Make a watch-only wallet of the account key of the file.
    MakeWatchOnly(FileId),
    /// Add the PSBT's signatures to the open spend, whose transaction it is.
    AddSignatures(FileId),
    /// Unlock the vault file: the vault owner's Unlock on it.
    Unlock(FileId),
    /// View the contents of the vault open from the file.
    ViewContents(FileId),
    /// Load the wallets of the vault open from the file with their keys: how many of its wallets
    /// chosen to load at unlock the session lacks, which the line counts.
    LoadWithKeys(FileId, u16),
    /// Lock, on an open vault's file: the app's Lock, which seals every open vault.
    Lock(FileId),
}

/// The flow a read card's way takes a public code to, once it is filed (`Msg::TakeFor`): the offer
/// that opens it on the file.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum FiledFor {
    /// Sign the PSBT.
    Sign,
    /// Decode the transaction.
    Decode,
    /// Load the wallet it describes.
    LoadWallet,
    /// Restore the wallet from its split sheets, with those held.
    RestoreShares,
    /// Check the signed message.
    CheckMessage,
    /// Make a wallet with the account key.
    UseKey,
    /// Restore the GPG key from its paperkey.
    RestoreGpg,
    /// Keep the text in the open vault as a note.
    AddToVault,
}

impl FiledFor {
    /// The offer, on the file the code became.
    pub(crate) fn offer(self, file: FileId) -> Offer {
        match self {
            FiledFor::Sign => Offer::Sign(file),
            FiledFor::Decode => Offer::Decode(file),
            FiledFor::LoadWallet => Offer::LoadWallet(file),
            FiledFor::RestoreShares => Offer::RestoreShares,
            FiledFor::CheckMessage => Offer::CheckMessage(file),
            FiledFor::UseKey => Offer::UseKey(file),
            FiledFor::RestoreGpg => Offer::RestoreGpg(file),
            FiledFor::AddToVault => Offer::AddToVault(file),
        }
    }
}

impl Offer {
    /// The file the offer is for, if it is for one.
    pub(crate) fn file(self) -> Option<FileId> {
        match self {
            Offer::Sign(f)
            | Offer::AddSignatures(f)
            | Offer::Decode(f)
            | Offer::CheckSigner(f)
            | Offer::LoadWallet(f)
            | Offer::CheckSetup(f)
            | Offer::SpendFromBackup(f)
            | Offer::UseKey(f)
            | Offer::LoadKey(f)
            | Offer::Restore(f)
            | Offer::RestoreGpg(f)
            | Offer::SpendFromWords(f)
            | Offer::CheckBackup(f)
            | Offer::CheckMessage(f)
            | Offer::SignMessage(f)
            | Offer::CheckAddress(f)
            | Offer::OpenCode(f)
            | Offer::ReadWallet(f)
            | Offer::AddToVault(f)
            | Offer::ShowQr(f)
            | Offer::BackUp(f)
            | Offer::MakeWallet(f, _)
            | Offer::MakeWatchOnly(f)
            | Offer::Unlock(f)
            | Offer::ViewContents(f)
            | Offer::LoadWithKeys(f, _)
            | Offer::Lock(f) => Some(f),
            Offer::RestoreShares => None,
        }
    }
}

impl Offer {
    /// Whether a feature built on this branch takes the file the offer is for: the offers of
    /// features not built here are not drawn, so no line of the menu is a press that does
    /// nothing. The device composite routes exactly these (its test holds the two together).
    #[must_use]
    pub fn routed(self) -> bool {
        match self {
            Offer::Sign(_)
            | Offer::AddSignatures(_)
            | Offer::Decode(_)
            | Offer::CheckSigner(_)
            | Offer::CheckAddress(_)
            | Offer::ReadWallet(_)
            | Offer::CheckMessage(_)
            | Offer::SignMessage(_)
            | Offer::LoadWallet(_)
            | Offer::CheckSetup(_)
            | Offer::Unlock(_)
            | Offer::ViewContents(_)
            | Offer::LoadWithKeys(..)
            | Offer::AddToVault(_)
            | Offer::Lock(_)
            | Offer::SpendFromBackup(_)
            | Offer::SpendFromWords(_)
            | Offer::UseKey(_)
            | Offer::OpenCode(_)
            | Offer::ShowQr(_)
            | Offer::CheckBackup(_)
            | Offer::LoadKey(_)
            | Offer::Restore(_)
            | Offer::RestoreGpg(_)
            | Offer::RestoreShares
            | Offer::BackUp(_)
            | Offer::MakeWallet(..)
            | Offer::MakeWatchOnly(_) => true,
        }
    }

    /// Whether the offer takes the seed or key in its file, which waits until the stick is out
    /// (`main`'s `pull_what`).
    #[must_use]
    pub fn takes_a_secret(self) -> bool {
        matches!(
            self,
            Offer::LoadKey(_)
                | Offer::Restore(_)
                | Offer::CheckBackup(_)
                | Offer::OpenCode(_)
                | Offer::SpendFromWords(_)
                | Offer::MakeWallet(..)
        )
    }
}

/// The words of an offer's line; the share set's says how many files it restores from.
pub(crate) fn label(offer: Offer, shares: usize) -> Text {
    match offer {
        Offer::Sign(_) => Text::of(EN.inbox_actions_sign),
        Offer::AddSignatures(_) => Text::of(EN.inbox_actions_add_signatures),
        Offer::Decode(_) => Text::of(EN.files_decode),
        Offer::CheckSigner(_) => Text::of(EN.catalog_check_a_signer),
        Offer::CheckSetup(_) => Text::of(EN.files_check_setup),
        Offer::LoadWallet(_) => Text::of(EN.inbox_actions_load_wallet),
        Offer::SpendFromBackup(_) | Offer::SpendFromWords(_) => Text::of(EN.home_ways_spend_short),
        Offer::UseKey(_) => Text::of(EN.read_go_use_key),
        Offer::LoadKey(_) => Text::of(EN.inbox_actions_load),
        Offer::Restore(_) => Text::of(EN.home_ways_restore_short),
        Offer::RestoreGpg(_) => Text::of(EN.gpg_restore_files_action),
        Offer::CheckBackup(_) => Text::of(EN.files_check_a_backup),
        Offer::RestoreShares => Text::fill(EN.inbox_actions_restore, &[&shares.to_string()]),
        Offer::CheckMessage(_) => Text::of(EN.inbox_actions_check),
        Offer::SignMessage(_) => Text::of(EN.files_sign_this_message),
        Offer::CheckAddress(_) => Text::of(EN.files_check_an_address),
        Offer::OpenCode(_) => Text::of(EN.inbox_actions_open_code),
        Offer::ReadWallet(_) => Text::of(EN.inbox_actions_read_wallet),
        Offer::AddToVault(_) => Text::of(EN.add_to_vault_button),
        Offer::ShowQr(_) => Text::of(EN.show_as_qr),
        Offer::BackUp(_) => Text::of(EN.backups_back_up),
        Offer::MakeWallet(..) | Offer::MakeWatchOnly(_) => Text::of(EN.inbox_panel_make_wallet),
        Offer::Unlock(_) => Text::of(EN.inbox_actions_unlock),
        Offer::ViewContents(_) => Text::of(EN.vault_view_contents),
        Offer::LoadWithKeys(_, 1) => Text::of(EN.vault_load_wallet_keys),
        Offer::LoadWithKeys(_, n) => Text::fill(EN.vault_load_wallets, &[&n.to_string()]),
        Offer::Lock(_) => Text::of(EN.vault_lock),
    }
}

/// Whether an Outbox file can go as a QR transfer (`main`'s `qr_fits`): what a wallet reads goes
/// as itself, anything else in the file envelope. A vault goes by stick only, whatever its size.
/// A file whose length the session does not give is not offered (`len` is `None`).
pub(crate) fn qr_fits(kind: FileKind, len: Option<usize>) -> bool {
    match kind {
        FileKind::Vault => false,
        FileKind::Psbt | FileKind::Wallet | FileKind::Key | FileKind::Message | FileKind::Share => {
            true
        }
        _ => len.is_some_and(|n| n != 0 && n <= faraday_qr::envelope::MAX_FILE),
    }
}

/// The offers of a file waiting for the stick, likeliest first; `len` is its length in bytes.
pub(crate) fn outbox(file: &FileView, len: Option<usize>, keys: Option<usize>) -> Vec<Offer> {
    let id = file.id;
    let mut list = Vec::new();
    if qr_fits(file.kind, len) {
        list.push(Offer::ShowQr(id));
    }
    if matches!(file.kind, FileKind::Psbt | FileKind::Transaction) {
        list.push(Offer::CheckSigner(id));
        list.push(Offer::Decode(id));
    }
    // `main`'s `multisig_check::menu_line`, which the Inbox's wallet files have too ([`wallet`]).
    if file.kind == FileKind::Wallet && !file.secret && keys.is_some_and(|n| n > 1) {
        list.push(Offer::CheckSetup(id));
    }
    list
}

/// Whether the Inbox's PSBT `file` is another signer's copy of the open spend, whoever signed it,
/// and not the file that spend came from (`main`'s `items::psbt`).
fn of_the_spend(open: Option<&SpendOpen>, file: &FileView, found: &Found) -> bool {
    open.is_some_and(|open| open.source != file.name && found.psbts.contains(&(file.id, open.txid)))
}

/// The offers of a file with the spend `open` on Spend's page: a copy of its transaction leads
/// with Add to signatures, in place of Sign, which would open it as a spend of its own.
pub(crate) fn beside_spend(
    offers: Vec<Offer>,
    open: Option<&SpendOpen>,
    file: &FileView,
    found: &Found,
) -> Vec<Offer> {
    if !of_the_spend(open, file, found) {
        return offers;
    }
    let others = offers.into_iter().filter(|o| *o != Offer::Sign(file.id));
    core::iter::once(Offer::AddSignatures(file.id))
        .chain(others)
        .collect()
}

/// The offers of a file that came from the stick, likeliest first.
pub(crate) fn inbox(view: &View<'_>, file: &FileView) -> Vec<Offer> {
    inbox_with(view, file, view.session.found())
}

/// [`inbox`] with what the Inbox's files give together named, which decides Load and Check an
/// address for a wallet file.
pub(crate) fn inbox_with(view: &View<'_>, file: &FileView, found: &Found) -> Vec<Offer> {
    let id = file.id;
    // Add to vault only while a vault is open (`main`'s `vault_way` is `None`).
    let vault_open = view
        .vaults
        .current()
        .is_some_and(|now| view.vaults.open().ids().any(|v| v == now));
    let into_vault = move || vault_open.then_some(Offer::AddToVault(id));
    match file.kind {
        // Sign only while a loaded wallet can sign it and a key here is left to; else only the
        // checks (`main`'s `items::psbt`).
        FileKind::Psbt => found
            .to_sign
            .contains(&id)
            .then_some(Offer::Sign(id))
            .into_iter()
            .chain([Offer::CheckSigner(id), Offer::Decode(id)])
            .collect(),
        FileKind::Transaction => vec![Offer::Decode(id), Offer::CheckSigner(id)],
        FileKind::Wallet | FileKind::SecretWallet => {
            // A wallet file is not added to a vault here: the confirmation hold `main` asked
            // before keeping a wallet of several keys is not built, so the press would do nothing
            // (nor is a wallet with private keys, or a part of a split seed below).
            let plain = file.kind == FileKind::Wallet;
            wallet(plain, found, id, None)
        }
        FileKind::Key | FileKind::KeyWithSecret => vec![Offer::UseKey(id)],
        FileKind::KeyLine => vec![Offer::LoadKey(id)],
        FileKind::Words => [
            Offer::LoadKey(id),
            Offer::Restore(id),
            Offer::SpendFromWords(id),
            Offer::CheckBackup(id),
        ]
        .into_iter()
        .chain(into_vault())
        .collect(),
        FileKind::SeedPart => vec![
            Offer::Restore(id),
            Offer::CheckBackup(id),
            Offer::LoadKey(id),
        ],
        FileKind::Share => vec![Offer::RestoreShares],
        FileKind::Message => vec![Offer::CheckMessage(id)],
        FileKind::Text => signs_messages(view)
            .then_some(Offer::SignMessage(id))
            .into_iter()
            .chain([Offer::CheckAddress(id)])
            .chain(into_vault())
            .collect(),
        FileKind::KruxCode => vec![Offer::OpenCode(id)],
        FileKind::CoreWallet => vec![Offer::ReadWallet(id)],
        FileKind::Vault => vault(view, id),
        FileKind::Sheet
        | FileKind::Entries
        | FileKind::EfiImage
        | FileKind::Kdbx
        | FileKind::KdbxOther
        | FileKind::Pdf
        // A public key's Restore from its paperkey is offered once it is read (`offered_in`).
        | FileKind::Gpg
        | FileKind::Other => Vec::new(),
    }
}

/// The one offer a file from the stick has as its row's button: the first of its menu, for a kind
/// with one obvious next step (`main`'s `Offer::button`). None for text, a loaded wallet's file
/// and an open vault's, for a file whose first offer opens a feature not built here, and for a
/// wallet file the Found panel above has a Load for.
pub(crate) fn button(view: &View<'_>, file: &FileView, open: Option<&SpendOpen>) -> Option<Offer> {
    let found = view.session.found();
    let first = beside_spend(inbox(view, file), open, file, found)
        .into_iter()
        .next()?;
    let has = match first {
        Offer::LoadWallet(_) => !crate::panel::loads(view, file.id),
        Offer::CheckSetup(_)
        | Offer::SpendFromBackup(_)
        | Offer::SignMessage(_)
        | Offer::CheckAddress(_)
        | Offer::ViewContents(_) => false,
        // One share of a seed has the button once the shares held make the seed.
        Offer::Restore(_) if file.kind == FileKind::SeedPart => {
            view.session.found().shares_enough(file.id)
        }
        _ => true,
    };
    (has && first.routed()).then_some(first)
}

/// A vault file, in `main`'s order, as the vault owner reads it (`vaults::Read::file_is`, which
/// compares only): Unlock while no vault open now came from it and no stick is in (Unlock refuses
/// a stick in the way); while one did, View contents, Load wallet with keys while that vault keeps
/// a wallet chosen to load at unlock that the session lacks, counted, and Lock.
fn vault(view: &View<'_>, id: FileId) -> Vec<Offer> {
    match view.vaults.file_is(id) {
        FileIs::Locked => (!view.facts.stick_in())
            .then_some(Offer::Unlock(id))
            .into_iter()
            .collect(),
        FileIs::Open { unloaded } => [Offer::ViewContents(id)]
            .into_iter()
            .chain((unloaded > 0).then_some(Offer::LoadWithKeys(id, unloaded)))
            .chain([Offer::Lock(id)])
            .collect(),
    }
}

/// A wallet file, in `main`'s order. Load the wallet and Add to vault only while its wallet is
/// not loaded (the wallet decides, not the file's name); Check this setup for a file of several
/// keys; Check an address and Back up only for
/// a loaded wallet's file; Spend from backup for a file the flow takes as a wallet file, which a
/// secret one is not.
fn wallet(plain: bool, found: &Found, id: FileId, vault: Option<Offer>) -> Vec<Offer> {
    let loaded = found.loaded_for(id).is_some();
    let mut list = Vec::new();
    if !loaded {
        list.push(Offer::LoadWallet(id));
        list.extend(vault);
    }
    // The setup check takes a file read as a wallet of several keys that holds no secret
    // (`main`'s `multisig_check::menu_line`), loaded or not.
    if plain
        && found
            .wallets
            .iter()
            .any(|w| w.files.contains(&id) && w.keys.len() > 1)
    {
        list.push(Offer::CheckSetup(id));
    }
    if loaded {
        list.push(Offer::CheckAddress(id));
        if plain {
            list.push(Offer::BackUp(id));
        }
    }
    if plain {
        list.push(Offer::SpendFromBackup(id));
    }
    list
}

/// Whether Sign this message is offered for a text file: a single-key wallet whose key is loaded
/// and not held for its backup (`main`'s `message_offered`, the same rule as the Sign a message
/// flow's wallet list in `faraday-messages`).
fn signs_messages(view: &View<'_>) -> bool {
    view.session.wallets().iter().any(|w| {
        let keys = w.policy.keys();
        let single = w.policy.silent().is_none()
            && keys.len() == 1
            && matches!(
                &*w.policy.template_text(),
                "pkh(@0/**)" | "sh(wpkh(@0/**))" | "wpkh(@0/**)" | "tr(@0/**)"
            );
        let Some(fp) = keys.first().and_then(|k| k.fingerprint()).map(|f| f.0) else {
            return false;
        };
        let held = view.session.waiting().iter().any(|item| {
            matches!(item, WaitingItem::Held(id)
                if view.session.key(*id).is_some_and(|k| k.held && k.fingerprint.0 == fp))
        });
        single && view.session.keys().position_of(fp).is_some() && !held
    })
}

/// How many share files the Inbox holds: the number the share set's offer says.
pub(crate) fn share_files(view: &View<'_>) -> usize {
    view.session
        .inbox()
        .iter()
        .filter(|f| f.kind == FileKind::Share)
        .count()
}
