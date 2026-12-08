//! Faraday's English words for the lightning area.

macro_rules! words_lightning {
    ([$next:ident $($rest:ident)*] $($acc:tt)*) => {
        $next! {
            [$($rest)*]
            $($acc)*
    // ----- lightning (faraday-core/src/lightning/mod.rs) -----
    /// Error in `lightning_resolve`.
    lightning_this_key: "This key has no BIP-39 seed",
    /// Error in `lightning_resolve`. `{}`: `words.len()`.
    lightning_an_aezeed: "An aezeed is 24 words; {} are typed",
    /// Error in `lightning_resolve`. `{}`: `k + 1`.
    lightning_word_not_in_list: "Word {} is not on the list",
    /// Text in `lightning_resolve`. `{}`: `e`.
    lightning_not_an_aezeed: "Not an aezeed for this passphrase: {}",
    /// Text in `lightning_act`.
    lightning_whoever_has: "Whoever has it controls the node, its channels and the money in them",
    // ----- lightning (faraday-core/src/lightning/screen.rs) -----
    /// Title in `header`.
    lightning_lightning_node: "Lightning node key",
    /// Text in `body`. `{}`: `crate::wallet::key_line(fp, &k.label)`.
    lightning_ldk_node: "ldk-node · {}",
    /// Text in `body`. `{}`: `crate::wallet::key_line(fp, &k.label)`.
    lightning_cln_node: "Core Lightning · {}",
    /// Button in `body`.
    lightning_read_button: "Read it",
    /// Line in `body`.
    lightning_node_id: "Node id",
    /// Line in `body`.
    lightning_private_key: "Private key",
    /// Text in `body`.
    lightning_hide: "Hide",
    /// Text in `body`.
    lightning_show: "Show",
    /// Text in `body`: starts the node key again.
    lightning_another: "Another",
    /// Text in `body`.
    lightning_the_words: "The 12 to 24 words",
    /// Text in `body`. `{}`: `n`.
    lightning_words_typed: "{} words",
    /// Error in `read_done`: the mnemonic form's words.
    lightning_hsm_words: "The words in the file are not English BIP-39 words in Core Lightning's form",
    /// Error in `read_done`.
    lightning_hsm_passphrase: "Wrong passphrase",
    /// Error in `read_done`.
    lightning_hsm_passphrase_long: "The passphrase is longer than 256 bytes",
    /// Error in `read_done`, and when the file chosen changed in Files.
    lightning_hsm_opening: "Wrong passphrase or a changed file",
    /// Error in `read_done`.
    lightning_hsm_memory: "Not enough memory to open the file",
    /// Error in `resolve` and `read_words`.
    lightning_hsm_not_english: "Core Lightning takes English words only",
        }
    };
}
