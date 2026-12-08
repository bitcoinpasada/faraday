//! Faraday's English words for the compact area.

macro_rules! words_compact {
    ([$next:ident $($rest:ident)*] $($acc:tt)*) => {
        $next! {
            [$($rest)*]
            $($acc)*
    // ----- compact (faraday-core/src/compact/mod.rs) -----
    /// Text in `page`.
    compact_home: "Home",
    /// Button in `home`.
    compact_lock: "Lock",
    /// Button in `home`.
    compact_scan: "Scan",
    /// Text in `tiles`.
    compact_wallets: "Wallets",
    /// Text in `tiles`.
    compact_vaults: "Vaults",
    /// Text in `tiles`. `{}`: `n`.
    compact_locked: "{} locked",
    /// Text in `tiles`. `{}`: `o`.
    compact_open: "{} open",
    /// Text in `tiles`.
    compact_files: "Files",
    /// Text in `tiles`.
    compact_guide: "Guide",
    /// Text in `tiles`.
    compact_backups: "Backups",
    /// Check's name in the bar and on the Pi's Home menu.
    compact_check: "Check",
    /// Text in `tiles`.
    compact_tools: "Tools",
    /// Text in `tiles`.
    compact_settings: "Settings",
    /// Text in `home_files_line`: the count, one file.
    compact_file_count_one: "file",
    /// Text in `home_files_line`: the count, other than one.
    compact_file_count_many: "files",
    // ----- compact (faraday-core/src/compact/screen.rs) -----
    /// Button in `wallet_card`.
    compact_rename: "Rename",
    /// Text in `wallet_card`. `{}`: `here`, `m`.
    compact_of_signatures: "{} of {} signatures here",
    /// Chip in `wallet_card`.
    compact_can_spend: "Can spend",
    /// Button in `wallet_card`.
    compact_scan_a_key: "Scan a key",
        }
    };
}
