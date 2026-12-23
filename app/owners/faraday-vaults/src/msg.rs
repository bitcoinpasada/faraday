use faraday_kernel::{AnyChange, ChangeId, FileId, Message};
use faraday_present::Pressed;
use faraday_text::Text;

/// The messages of the vault area.
#[derive(Message)]
#[expect(
    clippy::large_enum_variant,
    reason = "the enum carries the domain's real types, which differ in size; a value is moved once"
)]
pub enum Msg {
    /// Vaults was pressed on another page: with no vault file to list, Make a new vault opens, the
    /// page's only choice (`docs/VAULT.md` §8).
    Pressed,
    /// Make a new vault was left, by Back, Cancel or its chip.
    CreateLeft,
    /// What this computer has free, MiB (`room`).
    Free(Option<u32>),
    /// A message for the vault list.
    List(faraday_vault_list::Msg),
    /// A message for the unlock page.
    Unlock(faraday_vault_unlock::Msg),
    /// **Open this copy?** answered: `true` for Open, `false` for Keep locked.
    OlderAnswered(bool),
    /// A message for the vault's contents.
    Contents(faraday_vault_contents::Msg),
    /// A message for the seal.
    Seal(faraday_vault_seal::Msg),
    /// A message for the codes.
    Totp(faraday_totp::Msg),
    /// A message for the GPG keys.
    Gpg(faraday_gpg::Msg),
    /// A message for Make a new vault's dice entry.
    Dice(faraday_randomness::Msg),
    /// A press on the page.
    Press(Press),
    /// A key typed: it goes to the page shown (Unlock's passphrase, a form's field, the list's).
    Key(faraday_port::event::Key),
    /// The stick is out that a press of the area waited for (`Top::StickOut`): the press is made.
    StickOut,
    /// The device check cleared a gate the composite asked with (`Top::Reveal`, 06 §7): the child
    /// that asked is answered, if the gate is still its own.
    Cleared(faraday_kernel::Gate),
    /// A child asks the device check to show a secret: the composite asks with a gate of its own.
    #[withheld]
    Asked(crate::Asker, faraday_kernel::Gate),
    /// The GPG page asks the camera for a paperkey's code, or the codes screen for a setup code:
    /// a ticket of the composite's own is asked with, and the answer is taken only for it and
    /// goes to the child that asked.
    #[withheld]
    ScanAsked(crate::Asker, faraday_kernel::ScanFor),
    /// What the camera read for the ask of this ticket (`Top::ScanRead`): the paperkey's code, if
    /// the ask is still out. Withheld: the text is a secret.
    #[withheld]
    Scanned(faraday_kernel::Ticket, faraday_text::secret::SecretText),
    /// A vault the list made, in the Outbox and locked (F301).
    #[withheld]
    Made(Box<faraday_vault_list::Made>),
    /// The Files area's import asks to unlock a vault it brought (`Top::UnlockAsked`): the file the
    /// Inbox holds, the name it keeps it under and the passphrase typed on the import's page.
    /// Unlock's own job opens it, and the answer goes back by the ticket.
    #[withheld]
    UnlockAsked(
        faraday_kernel::Ticket,
        FileId,
        Text,
        faraday_kernel::feature::UnlockText,
    ),
    /// The import gave up the unlock it asked for with this ticket (`Top::UnlockStopped`): nothing
    /// of it opens and nothing is answered.
    UnlockStopped(faraday_kernel::Ticket),
    /// Unlock ended an unlock the import asked for with the vault still locked: the import is told
    /// if this is the file it asked for.
    #[withheld]
    ImportNotOpened(FileId, faraday_kernel::feature::UnlockAnswer),
    /// A vault file of the list is opened.
    OpenFile(FileId, Text),
    /// A setup code or entries a scan read on another page go into the vault named
    /// (`Top::SetupCode`); the answer goes up as `Out::SetupAnswered` with this ticket. Withheld:
    /// they are secrets.
    #[withheld]
    SetupCode(
        faraday_kernel::Ticket,
        faraday_text::secret::SecretText,
        faraday_kernel::feature::SetupInto,
    ),
    /// A vault file's line in Files asks for the vault on that file (`Top::VaultFile`): the file,
    /// the name Files shows it under, and what is asked.
    FileAsked(FileId, Text, faraday_kernel::feature::VaultAsk),
    /// The session's answer to the read Add to vault asked: the file, its name, and its bytes or
    /// the session's refusal. Withheld: the bytes may be a seed.
    #[withheld]
    FileRead(
        FileId,
        Text,
        Result<faraday_port::bytes::Bytes, faraday_keys::Refusal>,
    ),
    /// The session's answer to the read of a vault file of Files whose SHA-256 is taken
    /// (`files_kept`): the file and its bytes or the session's refusal. Withheld: Files' bytes.
    #[withheld]
    FileHashed(
        FileId,
        Result<faraday_port::bytes::Bytes, faraday_keys::Refusal>,
    ),
    /// Save under a key's row of Vaults' pane: the session key, by its handle and the fingerprint
    /// it was marked with, into the one open vault.
    SaveKey(faraday_kernel::KeyId, faraday_bip::keys::Fingerprint),
    /// Save under a wallet's row of Vaults' pane: the session wallet, by its handle, into the one
    /// open vault.
    SaveWallet(faraday_kernel::WalletId),
    /// A session key into the open vault named: the open vault's Save a key, or the sheet that
    /// asked what a seed's record keeps.
    #[withheld]
    PutKey(Box<faraday_vault_contents::KeySave>),
    /// A session wallet into the open vault named: the open vault's Save a wallet.
    #[withheld]
    PutWallet(faraday_keys::vault::VaultId, faraday_kernel::WalletId),
    /// A vault Unlock opened, to be kept.
    #[withheld]
    Opened(Box<faraday_vault_unlock::Opened>),
    /// A file of Files was chosen as a key file by Create or an open vault's page: its name.
    KeyFileUsed(Text),
    /// The key file Unlock used was taken out of Files.
    Removed,
    /// The answer to a change this owner was given.
    #[withheld]
    Given(ChangeId, AnyChange),
    /// The codes screen is opened over the vaults open (the frame's `Page::Codes`).
    #[withheld]
    Codes,
    /// A Tools tile that opens a vault page (`Top::VaultTool`): TOTP codes, Diceware passphrase,
    /// GPG key, KeePass export. With no vault open the list stays, and the tile opens once a
    /// vault is.
    Tool(faraday_kernel::Tool),
    /// **Restore from a paperkey** on the contents: the GPG page's sheet of Files' public keys,
    /// with the name each open vault shows.
    RestoreGpg,
    /// A GPG key's record was opened on the contents: the key's own page is shown.
    #[withheld]
    OpenGpg(faraday_keys::vault::VaultId, usize),
    /// A row of the codes screen opened: the entry, in its vault, on its own page.
    #[withheld]
    OpenEntry(faraday_keys::vault::VaultId, usize),
    /// Add an entry, asked on the codes screen: the entry form of the vault last shown.
    #[withheld]
    AddEntry,
    /// An edit of an open vault the contents page asked for: made here, where the store is, and
    /// counted.
    #[withheld]
    Edit(
        faraday_keys::vault::VaultId,
        Box<faraday_vault_contents::Edit>,
    ),
    /// An edit of an open vault's key file the contents page asked for, for step `n`: made here,
    /// where the store is.
    #[withheld]
    KeyFile(
        u32,
        faraday_keys::vault::VaultId,
        Box<faraday_vault_contents::KeyEdit>,
    ),
    /// Change passphrase's Save or a Memory step the contents page asked for: made here, where
    /// the store is.
    #[withheld]
    Rekey(
        faraday_keys::vault::VaultId,
        Box<faraday_vault_contents::Rekey>,
    ),
    /// The `.keyx` of an open vault's made key file is in the Outbox as this file.
    #[withheld]
    KeyPending(faraday_keys::vault::VaultId, FileId),
    /// The job that works out the fingerprints of an open vault's key records answered, for the
    /// vault at the version it was read at: the keys, the seeds they are, and which are a session wallet's.
    #[withheld]
    KeysRead(
        faraday_keys::vault::VaultId,
        u64,
        (
            Vec<faraday_kernel::vaults::VaultKey>,
            Vec<faraday_kernel::vaults::KnownKey>,
        ),
        Vec<(usize, faraday_kernel::WalletId)>,
    ),
}

impl Msg {
    /// The sheet of the seeds the open vaults keep with no passphrase, for a wallet short of a key
    /// (`Top::VaultSeeds`).
    #[must_use]
    pub fn seeds(wallet: faraday_kernel::WalletId) -> Msg {
        Msg::Contents(faraday_vault_contents::Msg::PassSeeds(wallet))
    }

    /// A key's details' Add to vault (`Top::VaultSave`): the vault list's own Save of that key,
    /// with every check its pane's Save makes.
    #[must_use]
    pub fn save_key(key: faraday_kernel::KeyId, fp: faraday_bip::keys::Fingerprint) -> Msg {
        Msg::List(faraday_vault_list::Msg::Press(
            faraday_vault_list::Press::SaveKey(key, fp),
        ))
    }

    /// Set the time is done and the vault page that asked for it shown again (F63): GPG asks
    /// again for the files whose read the trip dropped.
    #[must_use]
    pub fn set_time_done() -> Msg {
        Msg::Gpg(faraday_gpg::Msg::TimeBack)
    }
}

impl Msg {
    /// The GPG keys the app's backup flow made and how far each is written, where that is not
    /// what `state` was last told (`Root::follows`).
    #[must_use]
    pub fn gpg_backups(
        state: &crate::State,
        now: Vec<faraday_kernel::vaults::GpgBackup>,
    ) -> Option<Msg> {
        (state.gpg.backups() != now).then(|| Msg::Gpg(faraday_gpg::Msg::Backups(now)))
    }
}

impl From<Press> for Msg {
    /// The other children's pages press nothing yet; the ticket that fills one routes its press
    /// here as the list's is.
    fn from(press: Press) -> Msg {
        match press {
            Press::List(p) => Msg::List(p.into()),
            Press::Unlock(p) => Msg::Unlock(p.into()),
            Press::Contents(p) => Msg::Contents(p.into()),
            Press::Seal(p) => match p {},
            Press::Totp(p) => Msg::Totp(p.into()),
            Press::Gpg(p) => Msg::Gpg(p.into()),
        }
    }
}

pub use faraday_kernel::Top as Out;

impl Press {
    /// The list and place of a word of Generate with dice pressed, which the frame opens the word
    /// list at ([`faraday_vault_list::Press::dice_word`]).
    #[must_use]
    pub fn dice_word(&self) -> Option<(u8, u16)> {
        match self {
            Press::List(p) => p.dice_word(),
            _ => None,
        }
    }
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A press on the vault list.
    List(faraday_vault_list::Press),
    /// A press on the unlock page.
    Unlock(faraday_vault_unlock::Press),
    /// A press on the vault's contents.
    Contents(faraday_vault_contents::Press),
    /// A press on the seal.
    Seal(faraday_vault_seal::Press),
    /// A press on the codes.
    Totp(faraday_totp::Press),
    /// A press on the GPG keys.
    Gpg(faraday_gpg::Press),
}
