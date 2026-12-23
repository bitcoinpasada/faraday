//! Every feature the device composite holds and the flows that show it leaves no secret behind (07
//! TS18): a feature added there does not compile here until it has a flow or a line saying it holds
//! no secret.

use faraday_device::frame::Child;

/// What is said of one feature.
#[expect(dead_code, reason = "the lines are for a reader")]
enum Holds {
    /// It holds a secret, and these tests of this crate walk it.
    Walked(&'static [&'static str]),
    /// It holds no secret: what it holds instead.
    Nothing(&'static str),
}

#[expect(dead_code, reason = "the compiler holds that no feature is missing")]
fn holds(child: Child) -> Holds {
    use Holds::{Nothing, Walked};
    match child {
        Child::Home => Nothing("the places to go and what waits"),
        Child::Power => Nothing("the choices of the sheet"),
        Child::Devices => Walked(&["an_unknown_keyboards_code_and_letters"]),
        Child::Scan => Walked(&["scanned_secret_on_its_card"]),
        Child::GuideSheet => Nothing("the guide's place"),
        Child::KeyGen => Walked(&["new_key_words_and_entries"]),
        Child::Randomness => Walked(&["secure_boot_record_and_own_rolls"]),
        Child::CodexShares => Walked(&["codex32_shares_made"]),
        Child::AddKey => Walked(&["add_a_key_typed_and_left_is_gone_after_a_lock"]),
        Child::Krux => Walked(&["krux_opened_seed_and_note"]),
        Child::Bip85 => Walked(&["child_keys_eye"]),
        // Its other forms (a WIF, a hex seed, a code) go the same way.
        Child::Convert => Walked(&["convert_paper_words"]),
        // What was found is a character or two, too short to look for alone: the flow looks for the
        // passphrase it makes.
        Child::Vanity => Walked(&["vanity_passphrase_found"]),
        Child::SecureBoot => Walked(&[
            "secure_boot_keys_made_here",
            "secure_boot_record_and_own_rolls",
        ]),
        // Its chart can check a passphrase, but no control on `next` opens that field.
        Child::Wallets => Nothing("the names typed on its chart"),
        Child::Create => Walked(&["create_key_on_its_card"]),
        // It holds no secret of its own: a seed for its slot is typed on Add a key.
        Child::Restore => Walked(&["a_seed_typed_for_restores_slot"]),
        Child::Seeds => Walked(&["krux_opened_seed_and_note"]),
        Child::PublicFiles => Nothing("a wallet's public files"),
        Child::CoreImport => Walked(&["a_calculators_text_and_a_core_wallets_passphrase"]),
        Child::Addresses => Walked(&[
            "explore_words_eye",
            "explore_passphrase_eye",
            "explore_seed_eye",
            "explore_xprv_eye",
            "explore_wif_eye",
        ]),
        Child::Silent => Walked(&["silent_scan_key_out"]),
        Child::Backup => Walked(&[
            "backup_copy_item_shows_the_seed",
            "backup_seed_words_let_out",
            "backup_seedqr_picture_let_out",
        ]),
        Child::BackupFlow => Walked(&[
            "gpg_restore_lines_after_a_lock",
            "gpg_restore_lines_after_cancel",
            "gpg_restore_code_after_a_lock",
        ]),
        Child::BackupsList => Nothing("the names of the files and what each holds"),
        // It holds no secret of its own: the seeds' sheet over it takes them.
        Child::SpendBackup => Walked(&["a_passphrase_typed_to_check_a_spend_from_a_backup"]),
        Child::Spend => Walked(&["a_musig2_rounds_secret_nonces"]),
        Child::Decode => Nothing("a transaction, read as text"),
        Child::Messages => Nothing("the message to sign or check"),
        Child::SeedChecks => Walked(&["a_seed_checks_words_and_passphrase"]),
        Child::Calculators => Walked(&["a_calculators_text_and_a_core_wallets_passphrase"]),
        Child::Lightning => Walked(&["lightning_node_key", "lightning_node_key_saved"]),
        Child::OtsCheck => Nothing("a timestamp and the file it is of"),
        Child::BootImport => Nothing("the names of the files a stick brought"),
        Child::StickVisit => Nothing("the names of the files to copy"),
        Child::Zeroing => Nothing("the files to delete"),
    }
}
