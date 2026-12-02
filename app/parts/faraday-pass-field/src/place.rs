//! Every passphrase field, by the place it lives (`main`'s `pass_field::Where`).

use faraday_kernel::Public;

/// Every passphrase field built on `State`, with the screen or sheet it lives on. A field is made
/// with its place, so a new field is not built until it is listed here, and what the places are
/// is matched with no wildcard arm wherever it is read.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Where {
    /// Add a key's passphrase, and the one again where it is asked twice.
    AddKey,
    /// The seed read sheet's passphrase and the one again.
    SeedRead,
    /// The Krux read's passphrase.
    KefRead,
    /// The Krux code form's passphrase being made and the one again.
    KefMake,
    /// The Krux code form's text to seal.
    KefText,
    /// Make a new wallet's key slot: the passphrase and the one again.
    MakeSlot,
    /// New key's Key card: the passphrase and the one again.
    NewKey,
    /// The seed check's passphrase and the one again.
    SeedCheck,
    /// A passphrase on paper typed back for Check my copy.
    CopyCheck,
    /// The Inbox's possible wallet (the wallet chart's check of a key's passphrase).
    WalletChart,
    /// Lightning: the aezeed's, or the `hsm_secret`'s, passphrase.
    Lightning,
    /// The Bitcoin Core wallet tool's passphrase.
    CoreWallet,
    /// The boot import's sheet: the vault's Unlock passphrase.
    BootImport,
    /// The vault's Unlock passphrase.
    Unlock,
    /// Create a vault's passphrases, each with its repeat.
    VaultCreate,
    /// A secret field of a vault's entry or note.
    VaultItem,
    /// The vault contents' prompt for a key's passphrase.
    VaultPrompt,
    /// The vault contents' KeePass export's passphrase and its check.
    Export,
}

impl Where {
    /// Every place, in the order of the enum.
    pub const ALL: [Where; 18] = [
        Where::AddKey,
        Where::SeedRead,
        Where::KefRead,
        Where::KefMake,
        Where::KefText,
        Where::MakeSlot,
        Where::NewKey,
        Where::SeedCheck,
        Where::CopyCheck,
        Where::WalletChart,
        Where::Lightning,
        Where::CoreWallet,
        Where::BootImport,
        Where::Unlock,
        Where::VaultCreate,
        Where::VaultItem,
        Where::VaultPrompt,
        Where::Export,
    ];
}
