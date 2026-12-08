//! Faraday's English words for the screens home area.

macro_rules! words_screens_home {
    ([$next:ident $($rest:ident)*] $($acc:tt)*) => {
        $next! {
            [$($rest)*]
            $($acc)*
    // ----- home_lead (faraday-core/src/screens/home.rs) -----
    /// Text in `home_lead`.
    home_lead_make_a_new: "Make a new wallet",
    // ----- home_job (faraday-core/src/screens/home.rs) -----
    /// Text in `home_job`. `{}`: `app.inbox[i].name`.
    home_job_sign: "Sign {}",
    // ----- the wide Home's lead and wallet cards (faraday-core/src/screens/home.rs) -----
    /// The lead's button: make a wallet from a key no wallet uses.
    home_btn_make_a_wallet: "Make a wallet",
    /// The lead's line under a backup's name.
    home_card_backup_not_finished: "Backup not finished",
    /// The row on Home that opens Explore.
    home_all_keys: "All keys",
    /// The heading over the session pane's group of what waits.
    session_group_waiting: "Waiting",
    /// The session pane's Files row (`main`'s `files_count`). `{}`: the count, the noun
    /// (`compact_file_count_one` or `_many`), where they go or come from (`medium_*_inline`).
    session_files_count: "{} {} {}",
    /// The heading over the session pane's group of wallets.
    session_group_wallets: "Wallets",
    /// The heading over the session pane's group of keys.
    session_group_keys: "Keys",
    /// The mark on a key or wallet row of Vaults' pane that the one open
    /// vault holds.
    session_mark_in_a_vault: "In a vault",
    /// The mark on a key row of Vaults' pane with a BIP-39 passphrase whose
    /// words alone the one open vault holds.
    session_mark_words_in_a_vault: "Words in a vault",
    /// The mark on a key or wallet row of Vaults' pane that the one open
    /// vault does not hold.
    session_mark_not_saved: "Not saved",
    /// The session pane's one line while nothing is loaded.
    session_nothing_loaded: "Nothing loaded",
    /// A key's line when a wallet uses it. `{}`: the wallet's name.
    home_key_used_by: "Used by {}",
    /// The line under a key no wallet uses.
    home_card_no_wallet_uses_it: "No wallet uses it",
    /// A key's line on Home when it was loaded with a passphrase; the same words without it are another key.
    home_key_passphrase: "passphrase",
    /// A wallet card's line while Files holds a PSBT for it.
    home_card_a_psbt_to_sign: "A PSBT to sign",
    /// A wallet card's line while a key made here waits for its backup.
    home_card_not_backed_up: "Not backed up",
    // ----- home_ways (faraday-core/src/screens/home.rs) -----
    /// Home's one button that opens the three first actions where they do not stand as pills.
    home_ways_start: "Start",
    /// Home's top row button, with an icon.
    home_ways_new_short: "New wallet",
    /// Home's top row button.
    home_ways_restore_short: "Restore",
    /// Home's top row button.
    home_ways_spend_short: "Spend from backup",
    /// Text in `home_ways`.
    home_ways_backups: "Backups",
    /// Text in `home_ways`. `{}`: `without`.
    home_ways_not_backed: "{} not backed up",
    // ----- home (faraday-core/src/screens/home.rs) -----
    /// The heading over Home's box of what is going on.
    home_box_heading: "This session",
    /// Hint in Home's search bar.
    home_search_hint: "Search",
    /// What a result of the one search is, in the line under its name: a tool.
    search_kind_tool: "Tool",
    /// What a result of the one search is: a card of Settings.
    search_kind_setting: "Setting",
    /// What a result of the one search is: a word of the guide's glossary.
    search_kind_word: "Guide word",
    /// The line in the results' tile while the words found nothing.
    search_none: "Nothing found",
    /// Button in `home`.
    home_scan: "Scan",
        }
    };
}
