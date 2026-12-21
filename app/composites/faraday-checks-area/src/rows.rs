//! The Check page's rows and the forms of the backup menu, as `main`'s `check/mod.rs` lists them.
//! A row whose tool is not built on this branch is not in the grid.

use faraday_forms::Form;
use faraday_kernel::{Public, Tool};
use faraday_strings::Strings;
use faraday_ways_in::Way;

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
    /// The form a way of Check's backup menu is (`faraday_ways_in::CHECK_BACKUP`), if it is one.
    pub(crate) fn of(way: Way) -> Option<Backup> {
        match way {
            Way::SeedQr => Some(Backup::SeedQr),
            Way::Form(Form::Codex32) => Some(Backup::Codex32),
            Way::Form(Form::Slip39) => Some(Backup::Slip39),
            Way::Form(Form::Xor) => Some(Backup::Xor),
            Way::Form(Form::Krux) => Some(Backup::Krux),
            Way::Form(Form::Words | Form::Xprv | Form::HexSeed | Form::Electrum)
            | Way::Scan
            | Way::Holder(_)
            | Way::Aezeed
            | Way::AddAKey => None,
        }
    }

    /// The form a press of the menu chose, if it chose one.
    pub(crate) fn pressed(press: &faraday_ways_in::Press) -> Option<Backup> {
        match press {
            faraday_ways_in::Press::SeedQr => Backup::of(Way::SeedQr),
            faraday_ways_in::Press::Form(code) => {
                Form::from_code(*code).and_then(|f| Backup::of(Way::Form(f)))
            }
            faraday_ways_in::Press::Scan
            | faraday_ways_in::Press::AddAKey
            | faraday_ways_in::Press::Aezeed
            | faraday_ways_in::Press::OtherForms
            | faraday_ways_in::Press::Field(_)
            | faraday_ways_in::Press::Grid(_) => None,
        }
    }

    /// The tool it needs: a key form is read back on Add a key.
    pub(crate) fn tool(self) -> Tool {
        match self.form() {
            Some(_) => Tool::AddKey,
            None => Tool::SeedQr,
        }
    }

    /// Add a key's form that reads it back (`main`'s `Go::AddKey`); a SeedQR has none.
    pub(crate) fn form(self) -> Option<Form> {
        match self {
            Backup::SeedQr => None,
            Backup::Codex32 => Some(Form::Codex32),
            Backup::Slip39 => Some(Form::Slip39),
            Backup::Xor => Some(Form::Xor),
            Backup::Krux => Some(Form::Krux),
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
