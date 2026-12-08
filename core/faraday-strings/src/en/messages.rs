//! Faraday's English words for signing and checking messages, beside the lines `common.rs`
//! already holds for them.

macro_rules! words_messages {
    ([$next:ident $($rest:ident)*] $($acc:tt)*) => {
        $next! {
            [$($rest)*]
            $($acc)*
    /// The Format card's BIP-322 choice.
    messages_bip_322: "BIP-322",
    /// The Format card's BIP-137 choice.
    messages_bip_137: "BIP-137",
    /// The refusal of a press while the session owner signs.
    messages_signing_waits: "Waiting for the signature",
    /// Button on the Address card: the address one before.
    messages_previous_address: "Previous address",
    /// Button on the Address card: the address one after.
    messages_next_address: "Next address",
    /// Refusal of Check a signed message's sample outside Practice.
    messages_sample_practice: "The sample is for Practice",
    /// Line of a signed message's file held back from the stick: the key that signed it waits
    /// for its backup.
    messages_file_waits_backup: "Held back until its key's backup is written",
        }
    };
}
