//! The Tools catalog: every tile, by group, as `main`'s `catalog.rs` lists them. The tile of a
//! tool is an exhaustive `match` over the kernel's `Tool`, so a tool with no tile does not
//! compile (07 §5.4).

use faraday_kernel::Tool;
use faraday_strings::Strings;

/// What a tile shows and Find a tool reads.
pub struct Def {
    /// The group it is listed in.
    pub group: &'static str,
    /// Its name.
    pub name: &'static str,
    /// One line on what it does.
    pub line: &'static str,
    /// Words a newcomer types for it, found as the name is and never drawn.
    pub words: &'static str,
    /// The standards it follows.
    pub tags: &'static [&'static str],
}

fn def(
    group: &'static str,
    name: &'static str,
    line: &'static str,
    words: &'static str,
    tags: &'static [&'static str],
) -> Def {
    Def {
        group,
        name,
        line,
        words,
        tags,
    }
}

/// The groups, in order.
#[must_use]
pub fn groups(s: &Strings) -> [&'static str; 9] {
    [
        s.catalog_common,
        s.catalog_keys_and_seeds,
        s.catalog_wallets,
        s.catalog_transactions,
        s.catalog_messages,
        s.catalog_vaults_group,
        s.catalog_calculators,
        s.catalog_word_lists,
        s.catalog_qr,
    ]
}

/// The tile of a tool: every tool has one.
#[must_use]
#[deny(clippy::wildcard_enum_match_arm)]
pub fn tile(s: &Strings, tool: Tool) -> Def {
    match tool {
        Tool::Sign => def(
            s.catalog_common,
            s.catalog_sign_a_transaction,
            s.catalog_sign_transaction_line,
            s.catalog_sign_a_transaction_words,
            &["BIP-174", "BIP-143", "BIP-341"],
        ),
        Tool::CreateWallet => def(
            s.catalog_common,
            s.catalog_make_a_new_wallet,
            s.catalog_make_wallet_line,
            s.catalog_make_a_new_wallet_words,
            &["BIP-380"],
        ),
        Tool::AddKey => def(
            s.catalog_common,
            s.catalog_add_a_key,
            s.catalog_add_a_key_line,
            s.catalog_add_a_key_words,
            &["BIP-39", "SeedQR", "BIP-93"],
        ),
        Tool::NewKey => def(
            s.catalog_common,
            s.catalog_make_a_new_key,
            s.catalog_make_or_type,
            s.catalog_make_a_new_key_words,
            &["BIP-39"],
        ),
        Tool::Check => def(
            s.catalog_common,
            s.catalog_check,
            s.catalog_check_line,
            s.catalog_check_words,
            &[],
        ),
        Tool::SeedQr => def(
            s.catalog_keys_and_seeds,
            s.catalog_scan_a_seedqr,
            s.catalog_scan_seedqr_line,
            s.catalog_scan_a_seedqr_words,
            &["SeedQR"],
        ),
        Tool::NewShares => def(
            s.catalog_keys_and_seeds,
            s.catalog_slip_39_shares,
            s.catalog_a_new_key_dealt,
            s.catalog_slip_39_shares_words,
            &["SLIP-39"],
        ),
        Tool::RestoreSlip39 => def(
            s.catalog_keys_and_seeds,
            s.catalog_restore_slip39,
            s.catalog_shares_typed,
            s.catalog_restore_slip39_words,
            &["SLIP-39"],
        ),
        Tool::Sweep => def(
            s.catalog_keys_and_seeds,
            s.catalog_sweep_key,
            s.catalog_sweep_key_line,
            s.catalog_sweep_key_words,
            &["BIP-174"],
        ),
        Tool::Codex32 => def(
            s.catalog_keys_and_seeds,
            s.catalog_codex32,
            s.catalog_codex32_line,
            s.catalog_codex32_words,
            &["BIP-93"],
        ),
        Tool::SeedXor => def(
            s.catalog_keys_and_seeds,
            s.catalog_seed_xor,
            s.catalog_parts_combined,
            s.catalog_seed_xor_words,
            &["Seed XOR", "BIP-39"],
        ),
        Tool::MakeCodex32 => def(
            s.catalog_keys_and_seeds,
            s.catalog_make_codex32,
            s.catalog_make_codex32_line,
            s.catalog_make_codex32_words,
            &["BIP-93"],
        ),
        Tool::MakeSeedXor => def(
            s.catalog_keys_and_seeds,
            s.catalog_make_seed_xor,
            s.catalog_make_seed_xor_line,
            s.catalog_make_seed_xor_words,
            &["Seed XOR", "BIP-39"],
        ),
        Tool::Explore => def(
            s.catalog_keys_and_seeds,
            s.catalog_explore_a_key,
            s.catalog_explore_key_line,
            s.catalog_explore_a_key_words,
            &["BIP-32", "BIP-44", "BIP-84", "BIP-86"],
        ),
        Tool::SeedCheck => def(
            s.catalog_keys_and_seeds,
            s.seed_check_title,
            s.seed_check_line,
            s.seed_check_words,
            &["BIP-32", "BIP-39", "BIP-84"],
        ),
        Tool::Bip85 => def(
            s.catalog_keys_and_seeds,
            s.catalog_child_seeds,
            s.catalog_child_seeds_line,
            s.catalog_child_seeds_words,
            &["BIP-85"],
        ),
        Tool::Convert => def(
            s.catalog_keys_and_seeds,
            s.catalog_convert_a_seed,
            s.catalog_convert_a_seed_line,
            s.catalog_convert_a_seed_words,
            &["BIP-32", "BIP-39"],
        ),
        Tool::KruxCode => def(
            s.catalog_keys_and_seeds,
            s.catalog_krux_code,
            s.catalog_krux_code_line,
            s.catalog_krux_code_words,
            &["KEF"],
        ),
        Tool::Vanity => def(
            s.catalog_keys_and_seeds,
            s.catalog_vanity_address,
            s.catalog_a_first_address,
            s.catalog_vanity_address_words,
            &["BIP-32", "BIP-84", "BIP-86"],
        ),
        Tool::Silent => def(
            s.catalog_keys_and_seeds,
            s.catalog_silent_payments,
            s.catalog_one_address,
            s.catalog_silent_payments_words,
            &["BIP-352"],
        ),
        Tool::LightningNode => def(
            s.catalog_keys_and_seeds,
            s.catalog_lightning_node,
            s.catalog_from_a_key,
            s.catalog_lightning_node_words,
            &["aezeed", "ldk-node"],
        ),
        Tool::SingleKey => def(
            s.catalog_wallets,
            s.catalog_single_key,
            s.catalog_native_segwit,
            s.catalog_single_key_words,
            &["BIP-44", "BIP-49", "BIP-84", "BIP-86"],
        ),
        Tool::Multisig => def(
            s.catalog_wallets,
            s.catalog_multisig,
            s.catalog_k_of_n_keys,
            s.catalog_multisig_words,
            &["BIP-48", "BIP-67", "BIP-383"],
        ),
        Tool::TaprootMultisig => def(
            s.catalog_wallets,
            s.catalog_taproot_multisig,
            s.catalog_k_of_n_in_one,
            s.catalog_taproot_multisig_words,
            &["BIP-341", "BIP-342", "BIP-386", "BIP-387"],
        ),
        Tool::Musig2 => def(
            s.catalog_wallets,
            s.catalog_musig2,
            s.catalog_all_keys_one,
            s.catalog_musig2_words,
            &["BIP-327", "BIP-328", "BIP-390"],
        ),
        Tool::RestoreWallet => def(
            s.catalog_wallets,
            s.catalog_restore_wallet,
            s.catalog_descriptor_wallet,
            s.catalog_restore_wallet_words,
            &["BIP-380", "BIP-388", "BIP-389", "BIP-129"],
        ),
        Tool::BackUpWallet => def(
            s.catalog_wallets,
            s.catalog_back_up_a_wallet,
            s.catalog_seeds_by_hand,
            s.catalog_back_up_a_wallet_words,
            &["SeedQR", "BIP-93", "Seed XOR"],
        ),
        Tool::ReadCoreWallet => def(
            s.catalog_wallets,
            s.catalog_read_core_wallet,
            s.catalog_read_core_wallet_line,
            s.catalog_read_core_wallet_words,
            &["BIP-380", "SQLite"],
        ),
        Tool::MultisigCheck => def(
            s.catalog_wallets,
            s.mscheck_title,
            s.mscheck_line,
            s.mscheck_words,
            &["BIP-380", "BIP-388"],
        ),
        Tool::SpendBackup => def(
            s.catalog_transactions,
            s.catalog_spend_backup,
            s.catalog_spend_backup_line,
            s.catalog_spend_backup_words,
            &["BIP-39"],
        ),
        Tool::NonceCheck => def(
            s.catalog_transactions,
            s.catalog_nonce_check,
            s.catalog_every_signature,
            s.catalog_nonce_check_words,
            &["RFC 6979", "BIP-340"],
        ),
        Tool::SignerCheck => def(
            s.catalog_transactions,
            s.catalog_check_a_signer,
            s.catalog_sent_and_returned,
            s.catalog_check_a_signer_words,
            &["BIP-174", "BIP-373", "BIP-125"],
        ),
        Tool::Decode => def(
            s.catalog_transactions,
            s.catalog_decode_a_transaction,
            s.catalog_what_it_spends,
            s.catalog_decode_a_transaction_words,
            &["BIP-141", "BIP-144"],
        ),
        Tool::Invoice => def(
            s.catalog_transactions,
            s.catalog_decode_a_lightning_invoice,
            s.catalog_what_it_asks,
            s.catalog_decode_a_lightning_invoice_words,
            &["BOLT #11", "BIP-173"],
        ),
        Tool::CheckAddress => def(
            s.catalog_transactions,
            s.catalog_check_an_address,
            s.catalog_check_address_line,
            s.catalog_check_an_address_words,
            &["BIP-173", "BIP-350"],
        ),
        Tool::SignMessage => def(
            s.catalog_messages,
            s.catalog_sign_a_message,
            s.catalog_with_a_single,
            s.catalog_sign_a_message_words,
            &["BIP-322", "BIP-137"],
        ),
        Tool::CheckMessage => def(
            s.catalog_messages,
            s.catalog_check_a_signed,
            s.catalog_check_signed_line,
            s.catalog_check_a_signed_words,
            &["BIP-322", "BIP-137"],
        ),
        Tool::CheckTimestamp => def(
            s.catalog_messages,
            s.catalog_check_timestamp,
            s.catalog_check_timestamp_line,
            s.catalog_check_timestamp_words,
            &["OpenTimestamps"],
        ),
        Tool::Vaults => def(
            s.catalog_vaults_group,
            s.catalog_vaults,
            s.catalog_keys_wallets,
            s.catalog_vaults_words,
            &["Argon2id"],
        ),
        Tool::Codes => def(
            s.catalog_vaults_group,
            s.catalog_totp_codes,
            s.catalog_totp_codes_line,
            s.catalog_totp_codes_words,
            &["RFC 6238"],
        ),
        Tool::Diceware => def(
            s.catalog_vaults_group,
            s.catalog_diceware_passphrase,
            s.catalog_diceware_line,
            s.catalog_diceware_passphrase_words,
            &["EFF lists"],
        ),
        Tool::GpgKey => def(
            s.catalog_vaults_group,
            s.catalog_gpg_key,
            s.catalog_make_sign_revoke,
            s.catalog_gpg_key_words,
            &["OpenPGP", "Ed25519"],
        ),
        Tool::SecureBoot => def(
            s.catalog_vaults_group,
            s.catalog_secure_boot,
            s.catalog_secure_boot_line,
            s.catalog_secure_boot_words,
            &["UEFI", "Authenticode"],
        ),
        Tool::KeepassExport => def(
            s.catalog_vaults_group,
            s.catalog_keepass_export,
            s.catalog_a_vault_entry,
            s.catalog_keepass_export_words,
            &["KDBX 4"],
        ),
        Tool::Hashes => def(
            s.catalog_calculators,
            s.catalog_hashes,
            s.catalog_sha_256_sha,
            s.catalog_hashes_words,
            &["SHA-256"],
        ),
        Tool::Encodings => def(
            s.catalog_calculators,
            s.catalog_encodings,
            s.catalog_what_a_string,
            s.catalog_encodings_words,
            &["Base58", "Bech32"],
        ),
        Tool::Descriptor => def(
            s.catalog_calculators,
            s.catalog_descriptor,
            s.catalog_a_descriptor,
            s.catalog_descriptor_words,
            &["BIP-380"],
        ),
        Tool::ConvertXpub => def(
            s.catalog_calculators,
            s.catalog_convert_xpub,
            s.catalog_every_spelling,
            s.catalog_convert_xpub_words,
            &["SLIP-132"],
        ),
        Tool::Units => def(
            s.catalog_calculators,
            s.catalog_units,
            s.catalog_one_amount,
            s.catalog_units_words,
            &["BTC", "sat"],
        ),
        Tool::Miniscript => def(
            s.catalog_calculators,
            s.catalog_miniscript,
            s.catalog_a_policy_compiled,
            s.catalog_miniscript_words,
            &["BIP-379"],
        ),
        Tool::Bip39Words => def(
            s.catalog_word_lists,
            s.catalog_bip_39_words,
            s.catalog_2048_words,
            s.catalog_bip_39_words_words,
            &["BIP-39"],
        ),
        Tool::EffLarge => def(
            s.catalog_word_lists,
            s.catalog_eff_large_list,
            s.catalog_7776_words,
            s.catalog_eff_large_list_words,
            &["EFF lists", "Diceware"],
        ),
        Tool::EffShort1 => def(
            s.catalog_word_lists,
            s.catalog_eff_short_list_1,
            s.catalog_1296_words_each,
            s.catalog_eff_short_list_1_words,
            &["EFF lists", "Diceware"],
        ),
        Tool::EffShort2 => def(
            s.catalog_word_lists,
            s.catalog_eff_short_list_2,
            s.catalog_1296_words,
            s.catalog_eff_short_list_2_words,
            &["EFF lists", "Diceware"],
        ),
        Tool::Scan => def(
            s.catalog_qr,
            s.catalog_scan_a_qr_code,
            s.catalog_single_or_animated,
            s.catalog_scan_a_qr_code_words,
            &["BC-UR", "BBQr"],
        ),
    }
}

/// Every tool's tile, by group, in the order the page lists them.
pub const TILES: &[Tool] = &[
    Tool::Sign,
    Tool::CreateWallet,
    Tool::AddKey,
    Tool::NewKey,
    Tool::Check,
    Tool::SeedQr,
    Tool::NewShares,
    Tool::RestoreSlip39,
    Tool::Sweep,
    Tool::Codex32,
    Tool::SeedXor,
    Tool::MakeCodex32,
    Tool::MakeSeedXor,
    Tool::Explore,
    Tool::SeedCheck,
    Tool::Bip85,
    Tool::Convert,
    Tool::KruxCode,
    Tool::Vanity,
    Tool::Silent,
    Tool::LightningNode,
    Tool::SingleKey,
    Tool::Multisig,
    Tool::TaprootMultisig,
    Tool::Musig2,
    Tool::RestoreWallet,
    Tool::BackUpWallet,
    Tool::ReadCoreWallet,
    Tool::MultisigCheck,
    Tool::SpendBackup,
    Tool::NonceCheck,
    Tool::SignerCheck,
    Tool::Decode,
    Tool::Invoice,
    Tool::CheckAddress,
    Tool::SignMessage,
    Tool::CheckMessage,
    Tool::CheckTimestamp,
    Tool::Vaults,
    Tool::Codes,
    Tool::Diceware,
    Tool::GpgKey,
    Tool::SecureBoot,
    Tool::KeepassExport,
    Tool::Hashes,
    Tool::Encodings,
    Tool::Descriptor,
    Tool::ConvertXpub,
    Tool::Units,
    Tool::Miniscript,
    Tool::Bip39Words,
    Tool::EffLarge,
    Tool::EffShort1,
    Tool::EffShort2,
    Tool::Scan,
];

/// The tiles the page draws: every tile whose tool is wired. A tool that is not wired is not
/// drawn, found or pressed (`faraday_kernel::wired`).
pub fn drawn() -> impl Iterator<Item = Tool> {
    TILES.iter().copied().filter(|t| t.wired())
}

/// Letters, digits and spaces, lower-cased: punctuation like the hyphen in "BIP-85" is dropped,
/// so it does not have to be typed to find a tile ("bip85" and "bip-85" search alike).
fn fold(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Whether every word of `find` is in `text`, case and punctuation not counting.
fn words_in(text: &str, find: &str) -> bool {
    let hay = fold(text);
    find.split_whitespace().all(|w| hay.contains(&fold(w)))
}

/// Whether a tile matches what is typed in Find a tool: every word of it is in the name, line,
/// group, a standard or its everyday words ("85" finds BIP-85).
#[must_use]
pub fn matches(s: &Strings, tool: Tool, find: &str) -> bool {
    let t = tile(s, tool);
    words_in(
        &format!(
            "{} {} {} {} {}",
            t.name,
            t.line,
            t.group,
            t.tags.join(" "),
            t.words
        ),
        find,
    )
}

/// The tiles Find a tool finds for what is typed, in the page's order; none for nothing typed.
/// Home's search takes its tiles from here.
#[must_use]
pub fn found(s: &Strings, find: &str) -> Vec<Tool> {
    if find.trim().is_empty() {
        return Vec::new();
    }
    drawn().filter(|&t| matches(s, t, find)).collect()
}
