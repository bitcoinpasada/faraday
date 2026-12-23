//! Every reveal of `faraday_keys::Reveal` and the flows that end it clean (`tools/lint-leak-reveals.py`
//! reads this file: an arm per variant, no wildcard, the flow names after `=>`).

use faraday_keys::{Part, Reveal};

/// The flows of each reveal: the names of the tests of `flows.rs` and `made.rs` that drive it.
#[expect(
    dead_code,
    reason = "the lint reads the arms; the compiler holds that none is missing"
)]
fn flows(reveal: Reveal) -> &'static [&'static str] {
    match reveal {
        Reveal::Words => &["explore_words_eye"],
        Reveal::Passphrase => &["explore_passphrase_eye"],
        Reveal::SeedQr => &["backup_copy_item_shows_the_seed"],
        Reveal::CopyByHand => &["backup_copy_item_shows_the_seed"],
        Reveal::PaperForm => &["convert_paper_words"],
        Reveal::Bip85Child => &["child_keys_eye"],
        Reveal::LightningKey => &["lightning_node_key"],
        Reveal::GpgPaperkey => &["gpg_paperkey_eye"],
        Reveal::VaultEntry(_) => &[],
        Reveal::VaultLent(_) => &["vault_note_heading"],
        Reveal::OutboxFile(_) => &[],
        Reveal::BackupStick(_) => &[],
        Reveal::SeedShown => &["explore_seed_eye"],
        Reveal::ExtendedPrivateKey => &["explore_xprv_eye"],
        Reveal::AddressKey => &["explore_wif_eye"],
        Reveal::KefCode => &[],
    }
}

/// The parts of a vault entry the app asks for, and the flows that end each clean.
#[expect(
    dead_code,
    reason = "the lint reads the arms; the compiler holds that none is missing"
)]
fn vault_entry(part: Part) -> &'static [&'static str] {
    match part {
        Part::Words => &["vault_key_words_eye"],
        Part::Passphrase => &[],
        Part::SeedQr => &["vault_key_seedqr"],
        Part::Password => &[],
        Part::Totp => &["vault_entry_totp_eye"],
        Part::Note => &[],
        Part::EntryNotes => &[],
        Part::Revocation => &[],
        Part::ScanKey => &["silent_scan_key_out"],
        Part::NodeKey => &["lightning_node_key_saved"],
        Part::Codex32 => &[],
        Part::KeyFile => &[],
    }
}

/// The parts of an Outbox file the app asks for.
#[expect(
    dead_code,
    reason = "the lint reads the arms; the compiler holds that none is missing"
)]
fn outbox_file(part: Part) -> &'static [&'static str] {
    match part {
        Part::Words => &["a_vault_keys_words_let_out_to_a_file"],
        Part::Passphrase => &[],
        Part::SeedQr => &["backup_seedqr_picture_let_out"],
        Part::Password => &[],
        Part::Totp => &[],
        Part::Note => &[],
        Part::EntryNotes => &[],
        Part::Revocation => &["a_kept_revocation_let_out_to_a_file"],
        Part::ScanKey => &["silent_scan_key_out"],
        Part::NodeKey => &["a_node_key_let_out_to_a_file"],
        Part::Codex32 => &[],
        Part::KeyFile => &["a_new_vaults_key_file_let_out"],
    }
}

/// The parts of a backup stick the app asks for.
#[expect(
    dead_code,
    reason = "the lint reads the arms; the compiler holds that none is missing"
)]
fn backup_stick(part: Part) -> &'static [&'static str] {
    match part {
        Part::Words => &[
            "a_vault_keys_words_let_out_to_a_file",
            "backup_seed_let_out_to_its_sticks",
        ],
        Part::Passphrase => &["backup_passphrase_let_out_to_its_stick"],
        Part::SeedQr => &["backup_seed_let_out_to_its_sticks"],
        Part::Password => &[],
        Part::Totp => &[],
        Part::Note => &[],
        Part::EntryNotes => &[],
        Part::Revocation => &[],
        Part::ScanKey => &[],
        Part::NodeKey => &[],
        Part::Codex32 => &["backup_codex32_strings_let_out_to_their_sticks"],
        Part::KeyFile => &[],
    }
}
