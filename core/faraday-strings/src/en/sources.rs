//! Faraday's English words for the sources area.

macro_rules! words_sources {
    ([$next:ident $($rest:ident)*] $($acc:tt)*) => {
        $next! {
            [$($rest)*]
            $($acc)*
    // ----- New key's sources, checks and dice lists, the self-test, BIP-85's applications, Tools' calculators, Explore's path -----
    /// Source: a six-sided die.
    create_source_dice: "Dice",
    /// Source: coin flips.
    create_source_coins: "Coin flips",
    /// Source: typed hex.
    create_source_hex: "Hex entropy",
    /// Source: a shuffled deck.
    create_source_cards: "Playing cards",
    /// Source: the device's own generator.
    create_source_device: "This device",
    /// Label: heads.
    create_heads: "Heads",
    /// Label: tails.
    create_tails: "Tails",
    /// That Choice: the rolls hashed as ASCII digits.
    dice_procedure_hashed: "Hashed (Coldcard, SeedSigner)",
    /// That Choice: every 6 written as a 0, then hashed.
    dice_procedure_six_as_zero: "Six as zero, hashed (Keystone)",
    /// The shutter under it.
    create_camera_shutter: "Take a picture",
    /// The generator on a device with no secure element.
    create_device_os: "operating system",
    /// Application 39': a child key of words.
    bip85_app_words: "Words",
    /// Application 2': an HD-seed WIF.
    bip85_app_wif: "WIF",
    /// Application 32': an extended private key.
    bip85_app_xprv: "Extended private key",
    /// Application 128169': raw bytes.
    bip85_app_hex: "Hex",
    /// Application 707764': a password in base64.
    bip85_app_base64: "Password (base64)",
    /// Application 707785': a password in base85.
    bip85_app_base85: "Password (base85)",
    /// Row: the hash functions.
    tools_hashes: "Hashes",
    /// Row: base58, bech32, hex, binary.
    tools_encodings: "Encodings",
    /// Row: the descriptor checksum.
    tools_descriptor_checksum: "Descriptor checksum",
    /// Row: xpub to SLIP-132 and back.
    tools_convert_key: "Convert an xpub",
    /// Row: the unit converter.
    tools_units: "Units",
    /// Tools row: the miniscript policy compiler.
    tools_miniscript: "Miniscript compiler",
    /// Title of the Choice that picks the list.
    dice_list_title: "Which list?",
    /// Row: the 7776-word list.
    dice_list_large: "Long list",
    /// Row: the first 1296-word list.
    dice_list_short1: "Short list",
    /// Row: the second 1296-word list.
    dice_list_short2: "Short list 2",
    /// A path with two slashes in a row.
    explore_path_empty: "Two slashes in a row.",
    /// A path that ends with a slash.
    explore_path_unfinished: "Type an index after the slash.",
    /// A level that is not a number.
    explore_path_not_a_number: "A level is a number, with h for hardened.",
    /// An index of two to the thirty-first or more.
    explore_path_too_large: "The largest index is 2147483647.",
    /// More than ten levels.
    explore_path_too_deep: "At most ten levels.",
    /// Button and title: the account's addresses, a page at a time.
    explore_addresses: "Addresses",
    /// Button and title: look for an address among the account's.
    explore_find: "Find an address",
    /// Button: make the wallet of the account explored.
    explore_make_wallet: "Make a wallet",
    /// Button: open the wallet already made for the account explored.
    explore_open_wallet: "Open the wallet",
    /// Under the button: the wallet's first address is not the key's; `{}` the account's path.
    made_wallet_differs: "Its first address is not the one this key gives at {}: not added",
    /// Button on the made wallet's dialog: back to the page.
    made_wallet_done: "Done",
    /// Label: the account the addresses are of.
    explore_account: "Account",
    /// The account: `{}` its path without `m/`, `{}` its script.
    explore_account_path: "m/{} · {}",
    /// Button: the receive chain.
    explore_receive: "Receive",
    /// Button: the change chain.
    explore_change: "Change",
    /// Label: the list's first index, typed.
    explore_from_index: "From index",
    /// Button: the page before; `{}` how many addresses a page holds.
    explore_previous_n: "Previous {}",
    /// Button: the page after; `{}` how many addresses a page holds.
    explore_next_n: "Next {}",
    /// Label: how many indices of each chain the search looks at.
    explore_look_through: "Look through",
    /// Button: a search's depth; `{}` the indices of each chain.
    explore_first_n: "First {}",
    /// Button: start the search.
    explore_search: "Search",
    /// Button: stop the search where it is.
    explore_stop: "Stop",
    /// A search under way: `{}` the indices looked at, `{}` how many it looks at, on each chain.
    explore_searched: "Searched {} of {} on each chain",
    /// A search that found nothing: `{}` the indices looked at on each chain.
    explore_not_in_the_first: "Not in the first {} receive and change addresses",
    /// A search's matches: `{}` how many.
    explore_found_n: "{} found",
    /// Matches past the ones listed: `{}` how many.
    explore_more_n: "{} more not listed",
    /// A paste with a character no address has, or too long for one.
    explore_not_an_address: "Not an address",
    /// Label beside the eye on the key's own secret: its words and passphrase, or its seed.
    explore_secret: "Secret",
    /// Label: the key's seed words, numbered.
    explore_words: "Words",
    /// Label: the key's BIP-39 passphrase.
    explore_passphrase: "Passphrase",
    /// Label: a key's master seed, in hex.
    explore_master_seed: "Master seed",
    /// Label: a key's codex32 secret.
    explore_codex32_secret: "codex32 secret",
    /// Label: a codex32 share: `{}` its share index.
    explore_codex32_share: "codex32 share {}",
    /// Label beside the eye on an address's private key, and over the key shown.
    explore_wif: "Private key (WIF)",
    /// Line under an address's private key at an unhardened path.
    explore_wif_gives_account: "With the account's extended public key, this key gives every key of the account",
    /// Label beside the eye on the root's and the account's extended private keys.
    explore_xprvs: "Extended private keys",
    /// Label: the root's extended private key.
    explore_xprv_root: "Root",
    /// Label: an extended private key's path: `{}` the path without `m/`.
    explore_path_m: "m/{}",
    /// Label: the self-test result.
    settings_selftest: "Self-test",
    /// The self-test passed: `{}` is the check count.
    settings_selftest_passed: "passed · {} checks",
    /// The self-test failed: `{}` is the check.
    settings_selftest_failed: "failed · {}",
    /// Action that runs the self-test again.
    settings_selftest_run: "Run again",
    /// Failure title.
    selftest_failed_title: "Self-test failed",
    /// Row label: the check that did not reproduce.
    selftest_check_row: "Check",
    /// The only button.
    selftest_exit: "Exit",
        }
    };
}
