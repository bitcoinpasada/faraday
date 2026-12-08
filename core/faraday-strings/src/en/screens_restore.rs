//! Faraday's English words for the screens restore area.

macro_rules! words_screens_restore {
    ([$next:ident $($rest:ident)*] $($acc:tt)*) => {
        $next! {
            [$($rest)*]
            $($acc)*
    // ----- restore (faraday-core/src/screens/restore.rs) -----
    /// Text in `restore_screen`. `{}`: `s.m`, `s.n`.
    restore_threshold: "{} of {}",
    /// Text in `restore_screen`.
    restore_none: "None",
    /// Text in `restore_screen`. `{}`: `here`, `all`.
    restore_of_filled: "{} of {} filled",
    /// Text in `restore_body`.
    restore_have_description: "I have the descriptor",
    /// Text in `restore_body`.
    restore_scan_button: "Scan it",
    /// Text in `restore_body`.
    restore_continue: "Continue",
    /// Text in `restore_body`.
    restore_it_matches: "It matches",
    /// Restore's Check card for a wallet made from the seeds alone: the button.
    restore_it_matches_record: "It matches my record",
    /// Restore's Check card for a wallet made from the seeds alone: the other way on.
    restore_nothing_to_compare: "I have nothing to compare",
    /// Restore's Check card, a line on a wallet made from the seeds alone: its
    /// kind, account and path, which the seeds do not say.
    restore_made_from_seed: "Made from the seed alone: {}, account {}, {}",
    /// Restore's Check card, the same line for a custom path.
    restore_made_from_seed_path: "Made from the seed alone: {}, path {}",
    /// Line in `restore_body`.
    restore_make_the_wallet: "Make the wallet first",
    /// Text in `restore_body`.
    restore_back_up_button: "Back up this wallet",
    /// Text in `restore_body`.
    restore_wallets: "Wallets",
    /// Text in `restore_body`: New wallet from this one, on Done.
    restore_another_wallet: "Another wallet from these seeds",
    // ----- restore_description (faraday-core/src/screens/restore.rs) -----
    /// Text in `restore_description`.
    restore_description_i_have: "I have the seed",
    /// Text in `restore_description`.
    restore_description_i: "I do not have it",
    /// Text in `restore_description`. `{}`: `m.have.len()`, `m.n`, `m.have` joined by " ".
    restore_description_progress: "{} of {} keys in hand · {}",
    // ----- restore_seeds (faraday-core/src/screens/restore.rs) -----
    /// Text in `restore_seeds`. `{}`: `k + 1`.
    restore_seeds_key_number: "Key {} of the wallet",
    /// Button in `restore_seeds`.
    restore_seeds_change: "Change",
    /// Button in `restore_seeds`.
    restore_seeds_not_here: "Not here",
    /// Text in `restore_seeds`.
    restore_seeds_here: "Here",
    /// Row in `restore_seeds`.
    restore_seeds_empty: "Empty",
    /// Text in `restore_seeds`.
    restore_seeds_its_xpub: "Its xpub",
    /// Text in `restore_seeds`.
    restore_seeds_make: "Make the wallet",
    // ----- the quorum's buttons (faraday-restore) -----
    /// Button on Restore's Quorum card: one fewer signature or key.
    restore_fewer: "Fewer",
    /// Button on Restore's Quorum card: one more signature or key.
    restore_more: "More",
    // ----- Make the wallet, Check and Done (faraday-restore) -----
    /// Restore's Account row, at the foot of Quorum or the head of Keys.
    restore_account: "Account",
    /// Button on Restore's Custom path row: back to the kind's standard path and the account.
    restore_path_clear: "Clear",
    /// Button under Restore's Custom path field: the path typed is taken, as Enter takes it.
    restore_use_path: "Use this path",
    /// A row of Your choices with the account. `{}`: the row's value, the account.
    restore_with_account: "{} · account {}",
    /// Heading on Restore's Check over the wallet's first receive addresses.
    restore_first_addresses: "First addresses",
    /// Why Make the wallet or Check was refused: the wallet is not in the session.
    restore_not_made_yet: "Not made yet",
    // ----- a description scanned on Kind or Description (faraday-restore) -----
    /// The frame's note: the scanned text is no wallet description.
    restore_scan_not_description: "Not a wallet description",
    /// The frame's note: a key of the description has no fingerprint and path.
    restore_scan_no_origin: "A key has no fingerprint and path: nothing says whose key it is",
    /// The frame's note: one piece names a fingerprint twice. `{}`: the fingerprint.
    restore_scan_key_twice: "Key {} is named twice",
    /// The frame's note: the piece is of another wallet than the pieces in hand.
    restore_scan_other_wallet: "Of another wallet than the pieces in hand",
    /// The frame's note: a key's version names another script. `{}`: its fingerprint.
    restore_scan_wrong_script: "Key {} is written for another script than the wallet's",
    /// The frame's note: the wallet is of another network.
    restore_scan_network: "A wallet of another network",
    /// The frame's note: an export that does not say which key is the wallet's.
    restore_scan_ambiguous: "It does not say which of its keys is the wallet's",
    /// The frame's note: more keys than a wallet holds.
    restore_scan_too_many: "More keys than a wallet holds",
    /// The frame's note: a wallet of a kind Restore does not make.
    restore_scan_kind: "A kind of wallet Restore does not make",
    /// The frame's note: Its xpub's scan holds no extended public key.
    restore_xpub_not_a_key: "Not an extended public key",
    /// The frame's note: Its xpub is at another path. `{}`: its path, the kind's.
    restore_xpub_other_path: "Its key is at {}, not at {}",
    /// The frame's note: Its xpub is a key of another network than the session's.
    restore_xpub_network: "A key of another network",
    /// The frame's note: the key is one a slot already holds. `{}`: that slot's number.
    restore_key_in_hand: "Key {} is already in hand",
    // ----- restore_open_slot (faraday-core/src/screens/restore.rs) -----
    /// Text in `restore_open_slot`.
    restore_open_slot_scan: "Scan a SeedQR",
    // ----- restore_sources (faraday-core/src/screens/restore.rs) -----
    /// Text in `restore_sources_compact`.
    restore_sources_wallet: "Wallet",
        }
    };
}
