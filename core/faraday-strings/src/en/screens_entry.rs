//! Faraday's English words for the screens entry area.

macro_rules! words_screens_entry {
    ([$next:ident $($rest:ident)*] $($acc:tt)*) => {
        $next! {
            [$($rest)*]
            $($acc)*
    // ----- entry (faraday-core/src/screens/entry.rs) -----
    /// Text in `entry`.
    entry_add_a_key: "Add a key",
    /// Text in `entry`.
    entry_other_forms: "Other forms",
    /// Button under Other forms on Add a key: a word count.
    entry_words_n: "{} words",
    /// Button on every screen that takes a key in words: its way in.
    entry_type_the_words: "Type the words",
    /// Button in `entry`.
    entry_scan_a_seedqr: "Scan a SeedQR",
    // ----- entry_status (faraday-core/src/screens/entry.rs) -----
    /// Text in `entry_status`. `{}`: `n`.
    entry_status_words: "{} words",
    // ----- entry_finish (faraday-core/src/screens/entry.rs) -----
    /// Button in `entry_finish`.
    entry_finish_add_key: "Add a key",
    /// Button in `entry_finish`.
    entry_finish_clear: "Clear",
    // ----- entry_form (faraday-core/src/screens/entry.rs) -----
    /// Text in `entry_form`.
    entry_form_nothing: "Nothing in yet",
    /// Refusal of Add a key begun for a key that must be checked against a wallet, a slot or a
    /// fingerprint: the check is not built.
    entry_form_no_check: "This key cannot be checked here yet",
    /// Text in `entry_form`.
    entry_form_count_one: "1 in",
    /// Text in `entry_form`. `{}`: `n`.
    entry_form_count_many: "{} in",
    /// Button in `entry_form`.
    entry_form_add_share: "Add this one",
        }
    };
}
