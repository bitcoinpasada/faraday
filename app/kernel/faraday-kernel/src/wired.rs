//! What is wired: the one place that says whether a feature can be opened (spec 04, a press whose
//! feature is not wired is not drawn).
//!
//! A tile, button or way in whose feature is not wired is not drawn at all, never drawn refused
//! (owner, 2026-12-02). Drawing, the press's update and the parent's route all read this module, so
//! a feature cannot be drawn live where its route drops the press.

use crate::Tool;

/// The Spend from a backup page's flow: its ways in are not wired, so nothing opens it.
pub const SPEND_BACKUP: bool = false;
/// The Secure boot sheet (the keys area's); the Secure Boot keys tile is not it.
pub const SECURE_BOOT: bool = false;

impl Tool {
    /// Whether pressing this tool's tile opens something: its page, flow or sheet is built and the
    /// composite routes it. A tool that is not wired has no tile, no search hit and no route.
    #[must_use]
    #[deny(clippy::wildcard_enum_match_arm)]
    pub const fn wired(self) -> bool {
        match self {
            Tool::SpendBackup => SPEND_BACKUP,
            // The tile opens the backup flow, which asks for no vault first (FLOWS "Secure
            // Boot"); the sheet is `SECURE_BOOT`'s.
            Tool::SecureBoot => true,
            // Steps of a flow on a page, and the scan, have no page of their own yet.
            Tool::SeedQr
            | Tool::NewShares
            | Tool::RestoreSlip39
            | Tool::Sweep
            | Tool::Codex32
            | Tool::SeedXor
            | Tool::MakeCodex32
            | Tool::MakeSeedXor
            | Tool::SingleKey
            | Tool::Multisig
            | Tool::TaprootMultisig
            | Tool::Musig2
            | Tool::Codes
            | Tool::Diceware
            | Tool::GpgKey
            | Tool::KeepassExport
            | Tool::Bip39Words
            | Tool::EffLarge
            | Tool::EffShort1
            | Tool::EffShort2
            | Tool::Scan => false,
            Tool::Sign
            | Tool::NonceCheck
            | Tool::CreateWallet
            | Tool::AddKey
            | Tool::NewKey
            | Tool::Check
            | Tool::Explore
            | Tool::SeedCheck
            | Tool::Bip85
            | Tool::Convert
            | Tool::KruxCode
            | Tool::Vanity
            | Tool::Silent
            | Tool::LightningNode
            | Tool::RestoreWallet
            | Tool::BackUpWallet
            | Tool::ReadCoreWallet
            | Tool::MultisigCheck
            | Tool::Decode
            | Tool::SignerCheck
            | Tool::Invoice
            | Tool::CheckAddress
            | Tool::SignMessage
            | Tool::CheckMessage
            | Tool::CheckTimestamp
            | Tool::Vaults
            | Tool::Hashes
            | Tool::Encodings
            | Tool::Descriptor
            | Tool::ConvertXpub
            | Tool::Units
            | Tool::Miniscript => true,
        }
    }
}
