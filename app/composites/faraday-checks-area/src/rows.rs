//! The Check page's rows and the forms of the backup menu, as `main`'s `check/mod.rs` lists them.
//! A row whose tool is not built on this branch is not in the grid.

use faraday_kernel::{Public, Tool};
use faraday_strings::Strings;

use crate::Press;

/// A form in the backup menu: what `main`'s menu for checking a backup offers (SeedQR and the
/// table's SLIP-39, Seed XOR, codex32 and Krux). The words, an xprv and a hex seed are typed on
/// Add a key's own tile, so they are not a choice here and have no variant.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Backup {
    /// A SeedQR file, the backup form that is a QR code of the seed's words.
    SeedQr,
    /// A codex32 share set.
    Codex32,
    /// A SLIP-39 share set.
    Slip39,
    /// A Seed XOR set.
    Xor,
    /// A Krux backup.
    Krux,
}

impl Backup {
    /// The forms shown first, then those under Other forms, in `main`'s order.
    pub(crate) const UP_FRONT: [Backup; 2] = [Backup::SeedQr, Backup::Codex32];
    pub(crate) const OTHER: [Backup; 3] = [Backup::Slip39, Backup::Xor, Backup::Krux];

    /// Its label in the menu.
    pub(crate) fn label(self, s: &Strings) -> &'static str {
        match self {
            Backup::SeedQr => s.check_menu_seedqr,
            Backup::Codex32 => s.check_menu_codex32,
            Backup::Slip39 => s.check_menu_slip39,
            Backup::Xor => s.check_menu_xor,
            Backup::Krux => s.check_menu_krux,
        }
    }

    /// The tile that leads to it (the Add a key forms are the tiles of their names).
    pub(crate) fn tool(self) -> Tool {
        match self {
            Backup::SeedQr => Tool::SeedQr,
            Backup::Codex32 => Tool::Codex32,
            Backup::Slip39 => Tool::RestoreSlip39,
            Backup::Xor => Tool::SeedXor,
            Backup::Krux => Tool::KruxCode,
        }
    }
}

/// A row of the grid.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Row {
    SeedCheck,
    Multisig,
    Address,
    Transaction,
    Signed,
    Signatures,
    Dice,
    Backup,
    Message,
    Child,
    Xpub,
}

impl Row {
    /// Whether the tool the row opens is built on this branch (a tool with no `Built` line in
    /// the manifest is not): a row whose tool is not built is not drawn.
    pub(crate) fn built(self) -> bool {
        match self {
            // Check a signer and the nonce check are on `faraday-decode`'s Open line: its pages
            // for them show Decode's own, so the rows go in with the tools.
            Row::Signed | Row::Signatures => false,
            Row::SeedCheck
            | Row::Multisig
            | Row::Address
            | Row::Transaction
            | Row::Dice
            | Row::Backup
            | Row::Message
            | Row::Child
            | Row::Xpub => true,
        }
    }

    /// What a press on the row sends.
    pub(crate) fn press(self) -> Press {
        match self {
            Row::SeedCheck => Press::Check(Tool::SeedCheck),
            Row::Multisig => Press::Check(Tool::MultisigCheck),
            Row::Address => Press::Check(Tool::CheckAddress),
            Row::Transaction => Press::Check(Tool::Decode),
            Row::Signed => Press::Check(Tool::SignerCheck),
            Row::Signatures => Press::Check(Tool::NonceCheck),
            Row::Dice => Press::Check(Tool::NewKey),
            Row::Backup => Press::Backup,
            Row::Message => Press::Check(Tool::CheckMessage),
            Row::Child => Press::Check(Tool::Bip85),
            Row::Xpub => Press::Check(Tool::ConvertXpub),
        }
    }

    /// Marked Seed: the row works from the seed.
    pub(crate) fn seed(self) -> bool {
        matches!(self, Row::SeedCheck | Row::Dice | Row::Backup | Row::Child)
    }

    /// Its name and the line under it.
    pub(crate) fn words(self, s: &Strings) -> (&'static str, &'static str) {
        match self {
            Row::SeedCheck => (s.seed_check_title, s.check_seed_line),
            Row::Address => (s.catalog_check_an_address, s.check_address_line),
            Row::Transaction => (s.catalog_decode_a_transaction, s.check_transaction_line),
            Row::Signed => (s.catalog_check_a_signer, s.check_signed_line),
            Row::Signatures => (s.catalog_nonce_check, s.check_signatures_line),
            Row::Dice => (s.catalog_check_dice_seed, s.check_dice_line),
            Row::Multisig => (s.mscheck_title, s.check_multisig_line),
            Row::Backup => (s.catalog_check_a_backup, s.check_backup_line),
            Row::Message => (s.catalog_check_a_signed, s.check_message_line),
            Row::Child => (s.catalog_child_seeds, s.check_child_line),
            Row::Xpub => (s.catalog_convert_xpub, s.check_xpub_line),
        }
    }
}

/// The groups in order, each with its rows.
pub(crate) fn groups(s: &Strings) -> [(&'static str, Vec<Row>); 4] {
    [
        (s.check_group_wallet, vec![Row::SeedCheck, Row::Address]),
        (
            s.check_group_signing,
            vec![Row::Transaction, Row::Signed, Row::Signatures],
        ),
        (
            s.check_group_setup,
            vec![Row::Dice, Row::Multisig, Row::Backup],
        ),
        (
            s.check_group_messages,
            vec![Row::Message, Row::Child, Row::Xpub],
        ),
    ]
}
